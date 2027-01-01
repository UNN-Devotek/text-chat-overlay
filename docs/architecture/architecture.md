# Overlay architecture

One resident Rust process owns the Tauri 2 `overlay` window on Windows and Linux x64. React panels share its system webview (WebView2 or WebKitGTK 4.1). Only Rust accesses credentials, files, the desktop and the [relay](../api/backend-api-spec.md). IPC is internal.

## Execution and ownership

`src-tauri` is one Cargo package: a library and a thin entry point. The `desktop` feature (default) gates Tauri, its plugins and the platform bindings, so the domain modules build without a display.

The coordinator `app::App` runs on the main thread and owns all state and native handles. It queues every input, applies it, then publishes changed state and arms one timer for the earliest reducer deadline. On a tick the bridge runs before chat, so the relay knows the server before a message to it.

- Commands and Windows shortcut presses run directly on the main thread. Workers and X11 shortcuts use `run_on_main_thread`.
- Workers handle files, helpers and links. Credential access blocks, so it runs on a worker, one operation at a time.
- Two sampler threads watch the game: `presence` every 2.5 s and the foreground sampler. On Linux a `shortcuts` thread waits for key presses on its own X11 connection.
- One transport task handles control frames through authentication and playback. Each accepted frame gets one write result, in order, before `Closed`. A full write queue returns `busy`. A full output queue closes the connection, which reconnects.

| Sole owner | State and flow |
| --- | --- |
| `account` | Installation, sign-in, selected account, credential, rejected secret, refresh baseline, account generation. Commits are fenced before a switch. |
| `session` | Authentication exchange, connection phase, socket generation, deadlines, retry, playback cursor. |
| `chat` | Ordered feed, row keys, view, revealed channels, attention, last peer, drafts, queue, echo hint, missed-messages notice, 3 s sound gap. |
| `settings` | Validated preferences, layouts, ignores, recent emoji, dirty state. A completed write clears only its own edits. |
| `desktop` | Registered shortcuts, registration status, capture suspension, tray availability. |
| `lifecycle` | Phases, committed presence and focus, debounce counts, visibility intent, manual hide, socket demand, grace deadline. |
| `window` | Presentation, geometry, input, gestures, layout and collapse generations. |
| `bridge` | Files, held values and snapshot. It passes the [sendable channels](../bridge/server-bridge.md#overlay-state-and-send-rule) by value to chat, for sending only. |
| React | DOM edits, caret, selection, scroll anchors, mounted projection, idle timer, transitions, menus, audio. It plays every `sound`. |

A completion carries its account, socket, game or operation generation. Stale completions are discarded. Deadlines follow the [activation contract](../overlay/window-and-rendering.md#platform-boundary).

## Repository and dependency rule

Only `app` wires adapters. Only adapters import Tauri, platform or transport libraries. Domain modules take values and return decisions.

| Module under `src-tauri/src/` | Responsibility |
| --- | --- |
| `main.rs`, `lib.rs` | Entry point and pure domain. `prod` with `loopback-relay` fails to compile. |
| `config`, `ids` | Compile-time values (channel, relay and sign-in URL, token file name). Decimal-string IDs, `Channel`, `Now`. |
| `app` | Events, startup and exit (`desktop` feature). |
| `ipc` | Receives invokes, sends the projection, holds the contract types. |
| `account`, `session`, `chat`, `settings`, `lifecycle`, `window` | The owners above. |
| `bridge` | Exports, held values, snapshots, [bridge mode](../bridge/server-bridge.md#bridge-mode) switch, server and player list messages. |
| `relay`, `format` | TLS, WebSocket framing and JSON codecs. Message bodies to inert spans. |
| `storage` | Bounded reads and atomic writes (`files.rs`). Both [credential sources](../auth/auth-and-token-storage.md#credential-sources), polled every 2 s while no account is usable and reread before each connection attempt, and the [refresh transaction](../auth/auth-and-token-storage.md#refresh-transaction) (`credentials`). `fn discover(game: Option<&GameSample>, roots: &Roots) -> Vec<Installation>` (`installations`). |
| `desktop` | Tray, shortcuts, notifications, picker, opener, login registration, [sign-in listener](../auth/auth-and-token-storage.md#sign-in-with-the-service). |
| `platform` | The traits below, and `windows` and `linux` implementations that sample the desktop, control windows and recover desktop state. |
| `diagnostics` | The log and the profiling probes. |

The page invokes and subscribes only through `src/ipc/`, and only `src/ipc/backend.ts` calls Tauri. `src/shared/commands.json` holds the chat command and event tables once: Rust reads it with `include_str!`, TypeScript imports it. `tests/` holds the tests, the fixtures and the mock relay, `experiments/` the [browser preview](#test-seams) and the performance scripts, `packaging/` the distribution scripts and `bridge-mod/` the Haxe source of the [bridge mod](../bridge/server-bridge.md#bridge-mod).

`build.rs` stops the build when a dev URL breaks the [build variables](../build/build-and-packaging.md#build-variables) or names `relay.fo76.chat`, when the channel feature does not match the Tauri identifier and name (`prod`: `text-chat-overlay`, `Text Chat Overlay`; Dev: `text-chat-overlay.dev`, `Text Chat Overlay Dev`), or when the Tauri version differs from the crate version, which the relay headers carry. It registers the commands below, `probe` only with `perf-probes`.

## Edge contracts

| Traits | Owner | Implementations |
| --- | --- | --- |
| `GameDetector` | [Lifecycle](../overlay/game-lifecycle.md#rust-state-machine) | Tool Help, procfs, scripted samples in tests |
| `ForegroundSampler`, `OverlayWindow`, `OutputStacking` | [Platform boundary](../overlay/window-and-rendering.md#platform-boundary) | Win32 and X11 sampling and windows, KWin and Hyprland stacking |

The presence sampler supplies `GameSample { pids: Vec<u32>, input_grab: Option<InputGrab> }`. Nonempty PIDs mean running. A sampling error leaves the state unknown.

## IPC contract

Follow the [trust boundary](../auth/auth-and-token-storage.md#tauri-2-trust-boundary). `src-tauri/src/ipc/types.rs` and `src/ipc/types.ts` implement the types below.

- One handler (`ipc::commands::handle`) receives every command on the main thread, in call order, after the Tauri permission check. There are no generated async handlers, because a thread pool can reorder gestures, drafts and slider edits.
- An argument that does not parse rejects with `invalid`. The parser message is dropped, because it can quote the submitted value.
- A command with `accountGeneration` rejects with `stale` on a different generation. After shutdown starts, and for a dropped reply, a command answers `closing`.
- A command resolves on the listed completion. The main thread never waits for it.
- `Result<T, Fault>` resolves with `T` or rejects with `Fault`. `()` is `null`. Raw errors and submitted values never enter a fault. Later failures arrive as state or notices.

| Command | Arguments | Result | Completion |
| --- | --- | --- | --- |
| `subscribe` | `{stream: Channel<Update>}` | `null` | Initial snapshot sent |
| `account` | `{input: AccountOp}` | `null` | Requested discovery, picker or account transaction complete. `signIn` returns when the browser is open |
| `bridge_mode` | `{input: BridgeModeOp}` | `BridgeMode` | [Bridge mode](../bridge/server-bridge.md#bridge-mode) of the Text Chat mod after the operation |
| `panel` | `{input: PanelOp}` | `null` | Open applied, close flushed or setup committed |
| `preferences` | `{accountGeneration: Id, input: PreferenceOp}` | `null` | Continuous edit accepted, discrete commit or recall complete |
| `binding` | `{input: BindingOp}` | `null` | Capture applied or registration plan and save complete |
| `navigate` | `{accountGeneration: Id, input: Navigation}` | `null` | Local action applied |
| `draft` | `{accountGeneration: Id, input: {view: View, text: string}}` | `Draft` | Route resolved |
| `submit` | `{accountGeneration: Id, input: {view: View, text: string, route: Route}}` | `Submission` | Write returned, queue accepted or local action complete |
| `surface` | `{input: SurfaceOp}` | `Bounds \| null` | Actual bounds on matching size event or 250 ms readback for size, otherwise null on acceptance |
| `layout` | `{input: Measurement}` | `null` | Regions applied |
| `gesture` | `{input: Gesture}` | `"native" \| "captured" \| null` | Mode on begin (`denied` if none), otherwise null |
| `open_link` | `{input: LinkOp}` | `null` | Opener returned |
| `probe` | `{input: Probe}` | `number` | Monotonic host milliseconds. [Profiling builds](#capabilities-and-content-policy) only |

### Serialization

Rust structs serialize camelCase keys. The TypeScript shapes are the contract.

- Literal unions are string enums. Objects distinguished by `kind` use `#[serde(tag = "kind")]`, except `Section` and `Change`, which use `tag = "kind", content = "value"`. `Update` flattens `accountGeneration` beside its tagged body.
- Every input struct and enum has `deny_unknown_fields`. Fieldless variants still ignore extra keys. Nullable input keys are required (`deserialize_with = "Option::deserialize"`).
- Rect, Measurement, collapse and probe numbers are `f64`. `size` is whole logical pixels (`u32`). Counts are `u32`.
- Settings keep their [storage types and ranges](../settings/settings-reference.md#persistence-contract), with sets as arrays and map keys as strings. Bounds positions are `i32` or null, sizes `u32`. Opacity, intensity and volume are `f32`. Font size and idle seconds are `u8`. Presets are eight slots in order.
- IDs, generations and wire timestamps are decimal strings.
- `tests/fixtures/ipc.json` has one fixture per input, result, fault code and update variant. `tests/app/ipc/fixtures.ts` generates it (`vitest -u`). Rust tests round-trip it.

```ts
type Id = string
type Code =
  | "denied" | "invalid" | "stale" | "busy" | "closing" | "disconnected"
  | "unavailable" | "storage" | "cancelled" | "conflict" | "warning" | "native"
  | "offline" | "tooLong" | "wrongTarget" | "unwritten" | "uncertain"
  | "usage" | "noReplyPeer" | "noBridge" | "noGameRoute" | "gameNotRunning" | "notQueueable"
  | "unconfigured" | "slowSignIn" | "rateLimited" | "transport" | "certificate"
  | "protocol" | "readOnly" | "corrupt" | "incompatible"
  | "focusDenied" | "inputGrab" | "renewed" | "sentCommand" | "deliveryUnconfirmed"
  | "missedMessages" | "signInFailed"
type Fault = {code: Code, owner: BindingTarget | null}
type AccountRef = {source: "service" | "mod", id: Id}
type AccountOp =
  | {kind: "discover" | "pickFolder" | "retry" | "retrySave" | "signIn" | "cancelSignIn" | "signOut"}
  | {kind: "chooseRoot", index: number}
  | {kind: "setName", name: string}
type BridgeModeOp = {kind: "check" | "turnOn" | "turnOff"}
type BridgeMode = "needsMod" | "off" | "on"
type PanelOp = {kind: "openSettings" | "openAccount" | "close" | "finish"}
type Action = "focus" | "toggle" | "settings" | "nextChannel" | "prevChannel"
  | "clanChat" | "goGlobal" | "clickThrough"
type BindingTarget = Action | "preset1" | "preset2" | "preset3" | "preset4"
  | "preset5" | "preset6" | "preset7" | "preset8"
type Accelerator = string
type Binding = {action: BindingTarget, keybind: Accelerator, accepted: boolean}
type BindingOp = {kind: "begin", action: BindingTarget} | {kind: "cancel"}
  | {kind: "commit", binding: Binding}
type Key = {action: BindingTarget, keybind: Accelerator,
  status: "active" | "suspended" | "conflicting" | "unavailable" | "pending"}
type Bounds = {x: number | null, y: number | null, width: number, height: number}
type Preset = {keybind: Accelerator, bounds: Bounds | null, look: Appearance | null}
type Paint = string | string[]
type ColorPart = "ownName" | "otherNames" | "timestamps" | "messageText" | "inputText" | "inputLine" | "inputIcons" | "helpText"
  | "tabs" | "selectedTab" | "unreadDots" | "badges"
  | "frame" | "lines" | "background" | "accent"
  | "popupBackground" | "popupText" | "popupAccent" | "popupFrame"
type Appearance = {
  themeId: "fo76-wasteland" | "text-chat" | "chevrons" | "shadows" | "vault-tec-green" | "amber" | "white"
  fontId: "theme" | "system" | "arial" | "verdana" | "mono"
  fontSize: number, windowOpacity: number, textOpacity: number, scanlineIntensity: number
  showHints: boolean, showUnreadDots: boolean, showTimestamps: boolean, timestampFormat: "12h" | "24h"
  mentionColor: string | null, colors: Partial<Record<ColorPart, Paint>>
}
type MessageSound = "none" | "terminal-key" | "terminal-scroll" | "typewriter-key" | "menu-tick" | "relay-switch" | "bottle-cap" | "geiger-ticks"
type NotificationSound = "none" | "terminal-confirm" | "terminal-alert" | "teletype" | "bottle-caps" | "geiger-burst" | "radio-tune" | "brass-bell"
type Notifications = {
  notifyKeywords: string[], messageSound: MessageSound, messageVolume: number
  notificationSound: NotificationSound, notificationVolume: number
}
type LayoutEdit = {order: number[], hidden: number[],
  defaultKey: number | null, colors: Record<string, string>}
type Layout = LayoutEdit & {ignoredSenders: string[], alwaysShowServerStats: boolean, stayOpen: boolean, recentEmoji: string[]}
type Idle = {fadeWhenIdle: boolean, autoHideMode: "tabs" | "full", idleCollapseSeconds: number}
type Replacement<T> = {[K in keyof T]: {kind: K, value: T[K]}}[keyof T]
type Change = Replacement<Appearance & Notifications & Idle & {alwaysShowServerStats: boolean, stayOpen: boolean, layout: LayoutEdit}>
type PreferenceOp = {kind: "edit", change: Change}
  | {kind: "resetDefaults" | "resetLayout" | "retrySave"}
  | {kind: "savePreset" | "saveLook" | "clearPreset" | "recallPreset", slot: number}
```


- Rust rechecks offered accounts and zero-based root indices. Preset slots run from 1 through 8.
- A binding on `Tab`, `Space`, `E`, `R`, `Q`, `F`, `C`, `V`, `T`, `W`, `A`, `S` or `D` needs `accepted: true`, or the commit fails with `warning`. Only conflicts set the fault owner.
- Capture suspends grabs until completion, cancellation, blur or a page reload.

```ts
type View = {kind: "combined" | "inbox"} | {kind: "channel", id: 0 | 1 | 3 | 4 | 5 | 6 | 7}
  | {kind: "whisper", peer: string}
type Navigation = {kind: "select", view: View} | {kind: "jump", key: Id}
  | {kind: "ignore" | "unignore", sender: string} | {kind: "recent", emoji: string}
type Target = {kind: "wiki", term: string | null}
  | {kind: "camp" | "nukecodes" | "serverstatus" | "updates" | "hudmodloader" | "textchat" | "register"}
type LinkOp = {kind: "chat", key: Id, span: number} | {kind: "app", target: Target} | {kind: "documents"}
type Route = {kind: "message" | "command", channel: number, peer: string | null}
  | {kind: "help" | "keybinds" | "hide"} | {kind: "lookup", target: Target}
  | {kind: "unavailable", reason: Code}
type Draft = {view: View, text: string, route: Route, used: number, limit: number | null}
type Submission = "written" | "queued" | "help" | "keybinds" | "opened" | "hidden"
type Rect = {x: number, y: number, width: number, height: number}
type Measurement = {generation: Id, width: number, height: number, regions: Rect[],
  context: "normal" | "editor" | "menu" | "picker" | "capture"}
type SurfaceOp = {kind: "hide" | "minimize" | "toggleMaximize" | "returnFocus" | "expand" | "quit"}
  | {kind: "collapse", height: number} | {kind: "settled", generation: Id}
  | {kind: "size", width: number, height: number} | {kind: "startWithSystem", enabled: boolean}
type Gesture = {kind: "begin", edge: "drag" | "n" | "ne" | "e" | "se" | "s" | "sw" | "w" | "nw"}
  | {kind: "move" | "end" | "cancel"}
type Probe = {mark: "shellCommit" | "inputReady" | "rangeCommit" | "composerFocus" | "sync",
  time: number, first: Id | null, last: Id | null, count: number}
```


The page serializes edits by view, coalesces pending input and keeps newer DOM text. Rust resolves the submitted text again and rejects a route or peer mismatch with `wrongTarget`. Chat links resolve from retained spans.

- The first CSS pixel layout signals readiness. On Linux it has width and height 0, because an unmapped window has no size, so the page measures again after the map. Stale layouts get a new measurement request. The window shrinks only on a matching settlement.
- Context `editor` applies while an editable element has focus and no menu or picker is open. A double click on a drag area requests `toggleMaximize`.
- The page sends `move`, `end` and `cancel` only during capture. A `move` has no position. Rust reads the pointer itself. Rust also [ends a gesture](../overlay/window-and-rendering.md#moving-and-resizing) itself. On Windows it starts no move if the button is already released.

### Stream events

```ts
type State = {
  build: {version: string, channel: "dev" | "prod", platform: "windows" | "linux",
    portable: boolean, profiling: boolean, update: string | null}
  account: {roots: string[], selectedRoot: string | null,
    selected: AccountRef | null, name: string | null, status: "none" | "signingIn" | "unreadable" | "ready" | "expired"
      | "invalid" | "unregistered" | "nameNeeded" | "signedOut" | "registering", expiryMs: string | null,
    nameEntry: string | null, registrationCode: string | null, canSignIn: boolean, signInFailed: boolean,
    refreshUnsaved: boolean, onboarded: boolean}
  session: {phase: "stopped" | "connecting" | "authenticating" | "connected" | "backoff"
    | "reauthenticationRequired" | "unconfigured", problem: Code | null, moderator: boolean}
  window: {running: boolean, visible: boolean, focused: boolean,
    mode: "expanded" | "collapsing" | "collapsed",
    pointer: "normal" | "manual" | "automatic", panel: "none" | "setup" | "account" | "settings",
    generation: Id, collapseGeneration: Id, tray: boolean, startWithSystem: boolean | null, bounds: Bounds}
  preferences: Idle & {appearance: Appearance, notifications: Notifications,
    layout: Layout | null, presets: Preset[], keys: Key[], dirty: boolean, problem: Code | null}
  chat: {view: View, dots: number[], mentions: Id[], jump: Id | null, unread: Id[], queued: number, revealed: number[]}
  bridge: {status: "waiting" | "live" | "expired", names: string[], count: number, sendable: number[]}
}
type Section = Replacement<State>
type ChatSpan = {kind: "text", value: string, style?: TextStyle} | {kind: "break"}
  | {kind: "link", label: string, url: string}
type TextStyle = {bold: boolean, italic: boolean, underline: boolean,
  color: "mention" | {rgb: string} | null}
type Row = {key: Id, timestamp: Id, channel: number, sender: string, tag: string | null,
  tagColor: string | null, color: string | null, msgColor: string | null, peer: string | null, spans: ChatSpan[],
  mention: boolean, keyword: boolean, playback: boolean}
type UiAction = {kind: "focus" | "blur" | "wake" | "remeasure" | "activity"}
  | {kind: "sound", cue: "message" | "notification"}
  | {kind: "center", key: Id} | {kind: "notice", code: Code, verb: string | null}
type Update = {accountGeneration: Id} & (
  | {kind: "snapshot", state: State, rows: Row[], drafts: Draft[]}
  | {kind: "state", change: Section}
  | {kind: "feed", remove: Id[], append: Row[]}
  | {kind: "draft", value: Draft}
  | {kind: "action", value: UiAction}
)
```

- `canSignIn` is false in a build without a sign-in page (`config::SIGN_IN_URL`), which includes every Prod build.
- `roots` and `selectedRoot` are display labels, not paths.
- React derives expiry warnings from the selected choice's decimal Unix milliseconds. A saved renewal emits a `renewed` notice. Only `sentCommand` carries a verb, without arguments.
- `startWithSystem` is null where the package cannot register. `layout` is null without an account. The page matches layout to `window.generation` and settlement to `window.collapseGeneration`. `dots` and `revealed` hold channel IDs. `unread` holds PM row keys.
- `bridge.names` is the own name followed by the live [server names](../bridge/server-bridge.md#overlay-state-and-send-rule). `count` is their number. Both are empty and 0 without live data.
- The page subscribes on load, after `stale`, and again when the snapshot does not arrive within 3 s. Each further attempt waits twice as long. After the snapshot it also subscribes again when an update is missing 3 s after a later one arrived, because Tauri would hold back every update behind it. The end of the stream in use counts as a loss too. Each subscription releases the callback of the previous one. Rust sends nothing to an unloaded or ended page. It replaces its projection atomically and ignores superseded replies. On load it resets gestures, temporary constraints and callbacks and replaces the projection before it enables input. An account change clears DOM state.
- Nothing is sent before the snapshot. After it, each changed section is sent once.

| Update | Emission |
| --- | --- |
| snapshot | Subscription, account reset, ignore or keyword change. Ignored rows stay in Rust only. Replay has no side effects. |
| state | One complete section, after a transition. |
| feed | Evicted or purged keys to remove, then an ordered batch to append. |
| draft | Restore, clear or reroute outside an edit reply. |
| action | One-shot UI request or feedback. |

## Capabilities and content policy

`app.security.capabilities` selects `overlay`. `capabilities/overlay.json` grants window and webview `overlay` one `allow-<command>` permission per command, in kebab case, matching the commands that `build.rs` registers. `permissions/default.toml` grants nothing. It exists because Tauri checks app commands only when an app permission file exists.

`tauri.conf.json` sets `freezePrototype: true`, the isolation pattern (hook in `src-tauri/isolation/`), `devtools: false` and `browserAcceleratorKeys: false`. The window is created in code, hidden, transparent, without decorations, shadow or focus. The CSP is:

```text
default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; font-src 'self'; media-src 'self'; connect-src 'self' ipc: http://ipc.localhost; object-src 'none'; base-uri 'none'; form-action 'none'
```

The window navigates only to its own pages: `tauri://localhost`, `isolation-*` frames, `about:blank`, `about:srcdoc`, and on Windows `http://tauri.localhost` and `http://isolation-*.localhost` without a port. Downloads and new windows are denied. Links open in the browser through `open_link`.

`probe` is not in `overlay.json`. A build with `perf-probes` and without `prod` handles it, and `tauri.perf.conf.json` adds the inline capability `local-performance` with `allow-probe`. Capture needs `TCO_PROFILE_LOCAL=1`. Releases carry no probe.

The isolation hook passes the commands, `probe` in every build and `plugin:__TAURI_CHANNEL__|fetch`. For any other name it replaces `cmd` with `denied`, so the promise rejects. It never throws. The page makes no plugin invokes. The notification and dialog plugins inject scripts that cannot be disabled, and their calls are denied. Expect one denied `is_permission_granted` per Linux page load.

## Direct Rust dependencies

Versions are exact (`=`). The lockfile is committed. The `desktop` feature enables the optional crates.

- All platforms: tauri 2.13.1 (`tray-icon`, `isolation`), tauri-plugin-single-instance 2.5.5 (registered first, for launch recovery), tauri-plugin-notification 2.8.1, tauri-plugin-dialog 2.9.0, log 0.4.35 (`kv`, `release_max_level_debug`), serde 1.0.230 (`derive`), serde_json 1.0.157, tokio 1.55.0 (`macros`, `time`, `sync`, `net`, `io-util`), tokio-tungstenite 0.30.0 (`rustls-tls-native-roots`), rustls 0.23.49 (no defaults; `ring`, `std`, `tls12`), futures-util 0.3.34 (`sink`), rand 0.10.5, sha2 0.11.3, base64 0.23.1, secrecy 0.10.3, html5ever 0.40.1, url 2.5.9.
- Build: tauri-build 2.8.1 (`isolation`), serde_json 1.0.157. Development: `mock-relay` (`tests/relay`).
- Windows: windows 0.62.2 (`Win32_Foundation`, `Win32_Graphics_Dwm`, `Win32_Graphics_Gdi`, `Win32_Security_Cryptography`, `Win32_System_Com`, `Win32_System_Diagnostics_ToolHelp`, `Win32_System_Registry`, `Win32_System_Threading`, `Win32_UI_Accessibility`, `Win32_UI_Input_KeyboardAndMouse`, `Win32_UI_Shell`, `Win32_UI_WindowsAndMessaging`), webview2-com 0.39.1, global-hotkey 0.8.0, auto-launch 0.6.1, tauri-plugin-opener 2.7.3.
- Linux: gtk 0.19.0, gdkx11 0.19.0, x11-dl 2.21.0, x11rb 0.13.2 (`xkb`), webkit2gtk 3.1.0, tokio `signal`.

Choices:

- `auto-launch` registers for the current user only. The Tauri plugin is not used, because an elevated run registers the app for all users and the uninstaller cannot remove that entry. Linux writes its own autostart entry.
- `global-hotkey` is not used on Linux, because it ignores the next press after a lost key release. Linux grabs keys with `x11rb`.
- `tauri-plugin-opener` is called as a library with no plugin registered. Linux starts `xdg-open`, then `gio open`, without the library paths of the AppImage.
- The package has no second runtime, HTTP client library, store, keyring, updater, process inventory library, generic shell plugin or JavaScript file access.

## Failure, exit and restart

Connection and retry follow the [connection lifecycle](../api/backend-api-spec.md#connection-lifecycle), including whole-second `Retry-After`. Account storage never derives `Debug` or `Serialize` for the secret. Storage failures offer Retry. The log takes only records whose target starts with the crate name. The [log rules](../overlay/game-lifecycle.md#desktop-integration-and-failure-handling) own its content.

1. A failed startup exits with code 1, a message on stderr and, on Windows, a dialog (not in a portable build with `TCO_PORTABLE_NO_DIALOG=1`). The [lifecycle](../overlay/game-lifecycle.md#start-up-failure) lists the messages.
2. A portable build keeps all data in `TCOData/<channel>/` beside the executable, webview data in `Session` there. The folder must be writable and no link may lead out of it. Before `Builder::build`, the identifier becomes the channel identifier, a dot and the first 8 bytes of the SHA-256 of the canonical folder in hex. An installed build uses the Tauri app config and log folders.
3. Setup loads settings, installs the log, creates the hidden window and clears desktop state that a crash left (`panel-recovery.json`, owned window rules). Then it starts the account, login registration and samplers. Early launch recovery waits for the first layout.
4. Close hides. Quit runs the [shutdown rules](../overlay/game-lifecycle.md#desktop-integration-and-failure-handling) once. The account closes after the connection, because the relay can renew the token until then. The process exits when settings are saved and shortcuts, account and desktop are done, or after 12 s. The log is flushed before the tray is disposed. When Windows ends the session, the exit event saves unsaved settings.
5. Restart is a fresh launch. The disk is revalidated and desktop state recovered before any change. A page reload keeps the socket.

## Test seams

Reducers take time and input as values: `handle(now, event)` with `Now { mono, unix_ms }` (`mono` never goes back, `unix_ms` can), jitter inside the event and scripted `GameSample` values. The bridge takes parsed `Export` documents, not files.

- `npm run dev` serves `/experiments/preview/`: the shell with an in-browser replacement of the Rust process behind the `Backend` interface. It is not part of a build.
- The Dev-only `loopback-relay` feature compiles in `wss://localhost:18443`, the sign-in page `https://localhost:18443/signin` and the test CA of `tests/relay/tls`. With `prod` it fails with `compile_error!`. There is no runtime override. A release must not contain the CA ([build rules](../build/build-and-packaging.md)). The transport tests run only with this feature, against the [mock relay](../api/mock-relay.md).

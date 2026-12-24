# Overlay architecture

One resident Rust process owns the Tauri 2 `overlay` window on Windows and Linux x64. React panels share its system webview. Only Rust accesses credentials, files, desktop and [relay](../api/backend-api-spec.md). IPC is internal.

## Execution and ownership

- Use one `src-tauri` Cargo package with library and thin desktop entry point. Gate Tauri, plugins, platform bindings and build setup behind `desktop`.
- Pure library tests require no desktop features, display, network or filesystem fixtures.

The main-thread coordinator owns application state and native handles. `dispatch(event)` runs nonblocking reducers, then window effects. Queue reentrant events and drain them before the outer call returns.

- Dispatch commands and Windows shortcut callbacks directly. Workers and X11 shortcuts use `run_on_main_thread`.
- Windows main thread owns the shortcut manager.
- On Linux one `shortcuts` thread waits for key presses on its own X11 connection. Workers register one key at a time.

- Workers parse and handle files, helpers and sockets. Serialize writes per file. Use one nonoverlapping sampler.
- One transport task handles control frames through authentication and playback. Preserve receive and write-result order.
- Bound queues. Coalesce layouts and samples. Reject excess submissions. Reconnect on transport overload. Never silently drop accepted traffic.

| Sole owner | State and flow |
| --- | --- |
| `account` | Installation, sign-in, choices, selected account, credential, rejected secret, refresh baseline and account generation. Fence commits before switching. |
| `session` | Authentication exchange, connection phase, socket generation, deadlines, retry and playback cursor. |
| `chat` | Ordered feed, row keys, view, revealed channels, attention, last peer, drafts, queue, echo hint, missed-messages notice and 3000 ms sound gap. |
| `settings` | Validated preferences, layouts, ignores, recent emoji and dirty state. A completed write clears only its own edits. |
| `desktop` | Registered shortcuts, registration status, capture suspension and tray availability. |
| `lifecycle` | Setup and other phases, committed presence and focus, debounce counts, visibility intent, manual hide, socket demand and grace deadline. Consume window outcomes as events. |
| `window` | Presentation, geometry, input, gestures, modal recovery, layout and collapse generations. Compute same-output once for lifecycle and stacking. Derive the setup panel from lifecycle. |
| `bridge` | Snapshot and cursor. Pass [sendable channels](../bridge/server-bridge.md#overlay-state-and-send-rule) by value to chat for sending only. |
| React | DOM edits, caret, selection, scroll anchors, mounted projection, idle timer, transitions, menus and audio. Play every `ping`. |

Tag completions with applicable account, socket, game and operation generations. Discard stale work. The coordinator owns deadlines under the [activation contract](../overlay/window-and-rendering.md#platform-boundary).

## Repository and dependency rule

Only `app` wires concrete adapters. Only adapters import Tauri, platform or transport libraries. Domain modules take values and return decisions.

| Rust module under `src-tauri/src/` | Responsibility |
| --- | --- |
| `main.rs`, `lib.rs` | Bootstrap and expose the pure domain. |
| `app` | Coordinate events, startup and exit. |
| `ipc` | Validate invokes and stream sanitized projections. |
| `account` | Sign in, select accounts, sign out and coordinate renewal. |
| `session` | Reduce demand, authentication, playback and retry events. |
| `chat` | Apply [chat rules](../chat/chat-functionality.md). |
| `bridge` | Locate exports, validate snapshots, advance the cursor and build relay contexts. |
| `settings` | Validate, migrate and merge edits. |
| `lifecycle` | Derive visibility and connection demand. |
| `window` | Compute logical bounds, input regions and transitions. |
| `relay` | Handle TLS, WebSocket framing and directional JSON codecs. |
| `format` | Convert message bodies to inert spans. |
| `storage/files.rs` | Bounded reads and atomic writes. |
| `storage/credentials.rs` | Read and write both [credential sources](../auth/auth-and-token-storage.md#credential-sources). Poll the mod file every 2 s while no account is usable. Reread it before each connection attempt. Execute the [refresh transaction](../auth/auth-and-token-storage.md#refresh-transaction). |
| `storage/installations.rs` | Share platform discovery via `fn discover(game: Option<&GameSample>, roots: &Roots) -> Vec<Installation>`. |
| `desktop` | Integrate tray, shortcuts, notifications, picker, opener, login launch and the [sign-in listener](../auth/auth-and-token-storage.md#sign-in-with-the-service). |
| `platform/windows`, `platform/linux` | Sample the desktop, control windows and recover desktop state. |
| `diagnostics` | Filter logs and capture optional numeric probes. |

Under `src/`, invoke and subscribe only through `ipc/`. Use `shell/` for layout and focus, `chat/` for chat, `settings/` for preferences and setup, `styles/` for bundled styles.

Store chat command and event tables once in `src/shared/commands.json`. Rust uses `include_str!` and TypeScript imports the file. Keep fixtures and the loopback harness in `tests/`, distribution scripts in `packaging/` and the Haxe source of the [bridge mod](../bridge/server-bridge.md#bridge-mod) in `bridge-mod/`.

## Edge contracts

| Traits | Owner | Implementations |
| --- | --- | --- |
| `GameDetector` | [Lifecycle](../overlay/game-lifecycle.md#rust-state-machine) | Tool Help, procfs or scripted samples |
| `ForegroundSampler`, `OverlayWindow`, `OutputStacking` | [Platform boundary](../overlay/window-and-rendering.md#platform-boundary) | Win32 and X11 sampling and windows, KWin and Hyprland stacking |

The sampling worker supplies `GameSample { pids: Vec<u32>, input_grab: Option<InputGrab> }` for discovery and cursor diagnostics. Nonempty PIDs mean running. Sampling errors remain unknown.

## IPC contract

Follow the [trust boundary](../auth/auth-and-token-storage.md#tauri-2-trust-boundary). Import Channel from `@tauri-apps/api/core` and `tauri::ipc`. Reject stale account generations before dispatch.

- One handler in `ipc/commands.rs` receives every command on the main thread in call order, after the Tauri permission check. Do not generate async handlers. They run on a thread pool, which can reorder gestures, drafts and slider edits.
- A command resolves on the listed completion. The main thread never waits for it.
- Rust `Result<T, Fault>` resolves with T or rejects with `Fault`. Map `()` to `null`.
- Exclude raw errors and submitted values from faults. Report later failures via state or notices.

| Command | Arguments | Result | Completion |
| --- | --- | --- | --- |
| `subscribe` | `{stream: Channel<Update>}` | `null` | Initial snapshot sent |
| `account` | `{input: AccountOp}` | `null` | Requested discovery, picker or account transaction complete. `signIn` returns when the browser is open |
| `bridge_mod` | `{input: BridgeModOp}` | `BridgeMod` | [State of the mod](../bridge/server-bridge.md#installation) after the operation |
| `panel` | `{input: PanelOp}` | `null` | Open applied, close flushed or setup committed |
| `preferences` | `{accountGeneration: Id, input: PreferenceOp}` | `null` | Continuous edit accepted, discrete commit or recall complete |
| `binding` | `{input: BindingOp}` | `null` | Capture applied or registration plan and save complete |
| `navigate` | `{accountGeneration: Id, input: Navigation}` | `null` | Local action applied |
| `draft` | `{accountGeneration: Id, input: {view: View, text: string}}` | `Draft` | Route resolved |
| `submit` | `{accountGeneration: Id, input: {view: View, text: string, route: Route}}` | `Submission` | Write returned, queue accepted or local action complete |
| `surface` | `{input: SurfaceOp}` | `Bounds \| null` | Actual bounds on matching size event or 250 ms readback for size, otherwise null on acceptance |
| `layout` | `{input: Measurement}` | `null` | Regions applied |
| `gesture` | `{input: Gesture}` | `"native" \| "captured" \| null` | Mode on begin, otherwise null |
| `open_link` | `{input: LinkOp}` | `null` | Opener returned |
| `probe` | `{input: Probe}` | `number` | Monotonic host milliseconds |

### Serialization

Use the strict TypeScript shapes below. Rust structs serialize camelCase keys.

- Literal unions are string enums. Objects distinguished by `kind` use `#[serde(tag = "kind")]` except `Section` and `Change`, which use `#[serde(tag = "kind", content = "value")]`. Expand grouped tags to separate variants.
- Put `deny_unknown_fields` on every input struct and enum. Fieldless variants still ignore extra keys.
- Require nullable input keys with `#[serde(deserialize_with = "Option::deserialize")]`. Include separate rejection fixtures for an extra key and a missing nullable key.

Map object intersections to flat structs, strings to `String`, booleans to `bool`, arrays to `Vec`, records to `BTreeMap` and numbers to `u32`.

Use finite `f64` for Rect coordinates and dimensions, Measurement dimensions, gesture deltas, collapse height and probe times in both directions. Size and modalSize take whole logical pixels.

Settings retain their [storage types and ranges](../settings/settings-reference.md#persistence-contract), with sets as arrays and map keys as strings. Bounds positions use signed i32, opacity, intensity and volume use f32, and font size and idle seconds use u8. Presets occupy eight slots in order.

Encode IDs, generations and wire timestamps as decimal strings. Match JSON fixtures for every variant in both languages.

```ts
type Id = string
type Code =
  | "denied" | "invalid" | "stale" | "busy" | "closing" | "disconnected"
  | "unavailable" | "storage" | "cancelled" | "conflict" | "warning" | "native"
  | "offline" | "tooLong" | "wrongTarget" | "unwritten" | "uncertain"
  | "usage" | "noReplyPeer" | "noBridge" | "noGameRoute" | "noGameChannels" | "gameNotRunning" | "gameRunning" | "notQueueable"
  | "unconfigured" | "slowSignIn" | "rateLimited" | "transport" | "certificate"
  | "protocol" | "unsupportedMessage" | "readOnly" | "corrupt" | "incompatible"
  | "focusDenied" | "inputGrab" | "renewed" | "sentCommand" | "deliveryUnconfirmed"
  | "missedMessages" | "signInFailed"
type Fault = {code: Code, owner: BindingTarget | null}
type AccountRef = {source: "service" | "mod", id: Id}
type AccountOp =
  | {kind: "discover" | "pickFolder" | "retry" | "retrySave" | "signIn" | "cancelSignIn" | "signOut"}
  | {kind: "chooseRoot", index: number} | {kind: "chooseAccount", account: AccountRef}
  | {kind: "setName", name: string}
type BridgeModOp = {kind: "check" | "install" | "remove"}
type BridgeMod = "unavailable" | "needsLoader" | "absent" | "outdated" | "installed"
type PanelOp = {kind: "openSettings" | "openAccount" | "close"}
  | {kind: "finish", bindings: Binding[]}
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
type Preset = {keybind: Accelerator, bounds: Bounds | null}
type Appearance = {
  themeId: "fo76-wasteland" | "vault-tec-green" | "amber" | "white"
  fontId: "theme" | "system" | "arial" | "verdana" | "mono"
  fontSize: number, windowOpacity: number, textOpacity: number, scanlineIntensity: number
  showHints: boolean, showUnreadDots: boolean, showTimestamps: boolean, timestampFormat: "12h" | "24h"
}
type Notifications = {notifyKeywords: string[], notifySoundEnabled: boolean, notifySoundVolume: number}
type LayoutEdit = {orders: Record<string, number[]>, hidden: number[],
  defaultKey: number | null, colors: Record<string, string>}
type Layout = LayoutEdit & {ignoredSenders: string[], alwaysShowServerStats: boolean, recentEmoji: string[]}
type Idle = {fadeWhenIdle: boolean, autoHideMode: "subtabs" | "full", idleCollapseSeconds: number}
type Replacement<T> = {[K in keyof T]: {kind: K, value: T[K]}}[keyof T]
type Change = Replacement<Appearance & Notifications & Idle & {alwaysShowServerStats: boolean, layout: LayoutEdit}>
type PreferenceOp = {kind: "edit", change: Change}
  | {kind: "resetDefaults" | "resetLayout" | "retrySave"}
  | {kind: "savePreset" | "recallPreset", slot: number}
```

- Recheck offered accounts and zero-based root indices. Slots run from 1 through 8.
- Commit setup bindings together. Require explicit warning acceptance. Only conflicts set fault owner.
- Suspend grabs through capture until completion, cancellation, blur or a page reload.

```ts
type View = {kind: "combined" | "inbox"} | {kind: "channel", id: 0 | 1 | 3 | 4 | 5 | 6 | 7}
  | {kind: "whisper", peer: string}
type Navigation = {kind: "select", view: View} | {kind: "jump" | "dismiss", key: Id}
  | {kind: "ignore" | "unignore", sender: string} | {kind: "recent", emoji: string}
type Target = {kind: "wiki", term: string | null}
  | {kind: "camp" | "minerva" | "nukecodes" | "serverstatus" | "updates" | "hudmodloader"}
type LinkOp = {kind: "chat", key: Id, span: number} | {kind: "app", target: Target}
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
  | {kind: "size" | "modalSize", width: number, height: number}
type Gesture = {kind: "begin", edge: "drag" | "n" | "ne" | "e" | "se" | "s" | "sw" | "w" | "nw"}
  | {kind: "move", dx: number, dy: number} | {kind: "end" | "cancel"}
type Probe = {mark: "shellCommit" | "inputReady" | "rangeCommit" | "composerFocus" | "sync",
  time: number, first: Id | null, last: Id | null, count: number}
```

Serialize edits by view and coalesce pending input. Preserve newer DOM text. Rust resolves the submitted text again and rejects any route or peer mismatch with `wrongTarget`. Resolve chat links from retained spans.

- First CSS pixel layout signals readiness. On Linux it has width and height 0, because a window without a first map has no size. The page measures again after the map. Request remeasurement on stale layouts. Shrink only on matching settlement.
- Only composer focus sets `editor`. Header double-click requests `toggleMaximize`.
- Send move, end and cancel only during capture. Rust ends gestures on `WM_EXITSIZEMOVE` or first X11 sample without pressed buttons. On Windows it starts no move if the button is already released.

### Stream events

```ts
type Choice = {account: AccountRef, expiryMs: string | null, available: boolean}
type State = {
  build: {version: string, channel: "dev" | "prod", platform: "windows" | "linux",
    portable: boolean, profiling: boolean, gameChannels: boolean}
  account: {roots: string[], selectedRoot: string | null, choices: Choice[],
    selected: AccountRef | null, status: "none" | "signingIn" | "unreadable" | "ready" | "expired"
      | "invalid" | "nameNeeded" | "signedOut", nameEntry: string | null, canSignIn: boolean, signInFailed: boolean,
    refreshUnsaved: boolean, onboarded: boolean}
  session: {phase: "stopped" | "connecting" | "authenticating" | "connected" | "backoff"
    | "reauthenticationRequired" | "unconfigured", problem: Code | null}
  window: {running: boolean, visible: boolean, focused: boolean,
    mode: "expanded" | "collapsing" | "collapsed" | "expanding",
    pointer: "normal" | "manual" | "automatic", panel: "none" | "setup" | "account" | "settings",
    generation: Id, collapseGeneration: Id, tray: boolean, bounds: Bounds}
  preferences: Idle & {appearance: Appearance, notifications: Notifications,
    layout: Layout | null, presets: Preset[], keys: Key[], dirty: boolean, problem: Code | null}
  chat: {view: View, dots: number[], mentions: Id[], jump: Id | null, unread: Id[], queued: number, revealed: number[]}
  bridge: {status: "waiting" | "live" | "expired" | "conflicting", names: string[], count: number, sendable: number[]}
}
type Section = Replacement<State>
type ChatSpan = {kind: "text", value: string} | {kind: "break"}
  | {kind: "link", label: string, url: string}
type Row = {key: Id, timestamp: Id, channel: number, sender: string, tag: string | null,
  tagColor: string | null, color: string | null, peer: string | null, spans: ChatSpan[],
  mention: boolean, keyword: boolean, playback: boolean}
type UiAction = {kind: "focus" | "blur" | "wake" | "remeasure" | "ping" | "activity"}
  | {kind: "center", key: Id} | {kind: "notice", code: Code, verb: string | null}
type Update = {accountGeneration: Id} & (
  | {kind: "snapshot", state: State, rows: Row[], drafts: Draft[]}
  | {kind: "state", change: Section}
  | {kind: "feed", remove: Id[], append: Row[]}
  | {kind: "draft", value: Draft}
  | {kind: "action", value: UiAction}
)
```

`canSignIn` is false in a build without a sign-in page. Roots are offered display labels. The selected root is its pinned display label. React derives expiry warnings from the selected choice’s decimal Unix milliseconds. A saved renewal emits a `renewed` notice. Only `sentCommand` carries a verb, without arguments.

Layout is null without an account. Match layout to `window.generation` and settlement to `window.collapseGeneration`. Dots and revealed tabs use channel IDs. Unread keys identify PM rows.

Use [live bridge names](../bridge/server-bridge.md#overlay-state-and-send-rule) including `ownName` (maximum 24). Count 0 without a live export.

- Subscribe only on load or `stale`. Replace the ordered stream atomically. Ignore superseded replies.
- Reset gestures, temporary constraints and callbacks on load. Replace projection before enabling input. Clear DOM state on account change.

| Update | Emission |
| --- | --- |
| snapshot | Subscription, account reset, ignore or keyword change. Keep ignored rows in Rust only. Replay without side effects. |
| state | Replace one complete section after a transition. |
| feed | Remove evicted or purged keys before appending an ordered batch. |
| draft | Restore, clear or reroute outside an edit reply. |
| action | One-shot UI request or feedback. Reissue focus only under WIN-015. |

## Capabilities and content policy

Select `overlay` in `app.security.capabilities`. Generate one allow permission per command in `src-tauri/capabilities/overlay.json` using kebab case. Register matching handlers and `tauri_build::AppManifest::commands`.

Exclude `probe` from that file. Only builds with the `perf-probes` Cargo feature register it and use `tauri.perf.conf.json` to add an inline capability granting `allow-probe`. Require `TCO_PROFILE_LOCAL=1` for capture. Exclude probes from releases.

The hook in `src-tauri/isolation/` permits the command table and `plugin:__TAURI_CHANNEL__|fetch`. It may list probe in every build. The ACL rejects unregistered commands. For any other name, return the message with `cmd` replaced by unregistered `denied` so the promise rejects. Never throw.

Renderer code makes no plugin invokes. Notification and dialog inject scripts that cannot be disabled. Deny their calls. Expect one denied `is_permission_granted` per Linux page load. Packaged isolation compatibility is **Unverified**.

## Direct Rust dependencies

Commit the resolved lockfile and verify feature compatibility during Phase 0. Use platform-specific menu bindings for WIN-040.

| Crate | Purpose |
| --- | --- |
| [tauri 2.13.1](https://docs.rs/crate/tauri/2.13.1) | Desktop event loop, webview, tray-icon, menus, isolation and IPC |
| [tauri-build 2.8.1](https://docs.rs/crate/tauri-build/2.8.1) | Build script, isolation assets and command permissions |
| [tauri-plugin-single-instance 2.5.5](https://docs.rs/crate/tauri-plugin-single-instance/2.5.5) | Register first for launch recovery |
| [auto-launch 0.6.1](https://docs.rs/crate/auto-launch/0.6.1) | Windows login registration. The Tauri plugin is not used, because an elevated run registers the app for all users and the uninstaller cannot remove that entry. |
| [global-hotkey 0.8.0](https://docs.rs/crate/global-hotkey/0.8.0) | Global key registration on Windows. It is not used on Linux, because it ignores the next press after a lost key release. |
| [tauri-plugin-notification 2.8.1](https://docs.rs/crate/tauri-plugin-notification/2.8.1) | Setup and cursor notices |
| [tauri-plugin-dialog 2.9.0](https://docs.rs/crate/tauri-plugin-dialog/2.9.0) | Native picker for the installation folder |
| [tauri-plugin-opener 2.7.3](https://docs.rs/crate/tauri-plugin-opener/2.7.3) | Open the fixed log folder and validated external links on Windows. Call it as a library and register no plugin. Linux starts `xdg-open`, then `gio open`, without the library paths of the AppImage. |
| [log 0.4.35](https://docs.rs/crate/log/0.4.35) | Enable `release_max_level_debug` |
| [serde 1.0.230](https://docs.rs/crate/serde/1.0.230) | Typed wire, file and IPC serialization |
| [serde_json 1.0.157](https://docs.rs/crate/serde_json/1.0.157) | JSON decoding and credential updates |
| [tokio 1.55.0](https://docs.rs/crate/tokio/1.55.0) | Select over socket, deadlines and bounded queues on the existing runtime |
| [tokio-tungstenite 0.30.0](https://docs.rs/crate/tokio-tungstenite/0.30.0) | One async WebSocket with rustls-tls-native-roots and automatic Pong handling |
| [rustls 0.23.49](https://docs.rs/crate/rustls/0.23.49) | Disable defaults. Enable `ring`, `std`, `tls12` to select the crypto provider and TLS support. |
| [futures-util 0.3.34](https://docs.rs/crate/futures-util/0.3.34) | Stream and sink extension methods for the socket |
| [rand 0.10.5](https://docs.rs/crate/rand/0.10.5) | Full jitter samples, sign-in `state` and PKCE verifier |
| [sha2 0.11.3](https://docs.rs/crate/sha2/0.11.3) | PKCE challenge |
| [base64 0.23.1](https://docs.rs/crate/base64/0.23.1) | URL-safe encoding of the PKCE values |
| [secrecy 0.10.3](https://docs.rs/crate/secrecy/0.10.3) | SecretString for selected and rejected secrets |
| [html5ever 0.40.1](https://docs.rs/crate/html5ever/0.40.1) | Inert HTML tokenization and character reference decoding |
| [url 2.5.9](https://docs.rs/crate/url/2.5.9) | Link validation. Tauri uses the same version. |
| [windows 0.62.2](https://docs.rs/crate/windows/0.62.2) | Windows process, focus, stacking, pointer, file and credential encryption APIs. Tauri, Tao and Wry use the same release series. |
| [gtk 0.19.0](https://docs.rs/crate/gtk/0.19.0) | GTK 3, GDK input shaping and window class on the UI thread, D-Bus calls to KWin |
| [gdkx11 0.19.0](https://docs.rs/crate/gdkx11/0.19.0) | Resolve the GTK top-level XID |
| [x11-dl 2.21.0](https://docs.rs/crate/x11-dl/2.21.0) | X11 activation requests |
| [x11rb 0.13.2](https://docs.rs/crate/x11rb/0.13.2) | Global key grabs on Linux |
| [webkit2gtk 3.1.0](https://docs.rs/crate/webkit2gtk/3.1.0) | Transparent webview events, renderer recovery and the Linux editing menu |
| [webview2-com 0.39.1](https://docs.rs/crate/webview2-com/0.39.1) | Renderer recovery and the Windows editing menu |

Use standard file, process, collection and time primitives where sufficient. Use Tauri's path resolver, runtime and tray. Omit a second runtime, HTTP client, store, keyring, updater, process inventory library, generic shell plugin and JS filesystem access. Use direct platform bindings only for operations missing from Tauri.

## Failure, exit and restart

Follow [connection and retry rules](../api/backend-api-spec.md#connection-lifecycle), including whole-second `Retry-After`. Never derive Debug or Serialize on account storage. Offer Retry for storage failures.

Accept only log targets starting with the application crate name. Use one `diagnostics` implementation of `log::Log` and one file under [LIFE-046–051](../overlay/game-lifecycle.md). Test renewal at maximum verbosity. Neither token may appear.

1. Select channel, profile and Linux backend. Before `Builder::build`, portable builds set `context.config_mut().identifier` to the channel identifier plus a hash of the canonical folder. Use only `TCOData/<channel>/` and set the webview data directory explicitly. Verify coexistence in Phase 2.
2. Restore pending panel modes from `panel-recovery.json`, reconcile owned rules, load settings and account state, create the hidden surface and install tray and input policy. Queue early launch recovery until layout. Start detection.
3. Close hides. Quit once under [shutdown rules](../overlay/game-lifecycle.md#desktop-integration-and-failure-handling). Cancel probes and helpers, settle credential commits before clearing secrets, abort transport if needed and retain failed recovery data. Flush diagnostics before final tray disposal.
4. Restart only by fresh launch. Revalidate disk and recover desktop state before mutations. Page reload preserves the socket.

## Test seams

Drive pure reducers with monotonic time, wall-clock skew, jitter and scripted samples. Check effect order and stale completions. Exercise concurrent replacements in disposable roots. Pass parsed snapshots to the bridge cursor.

- `src/ipc/backend.ts` is the only frontend module that calls Tauri. `npm run dev` serves `/dev/` with an in-browser replacement of the Rust process. It is not part of a build.
- Dev-only `loopback-relay` embeds `wss://localhost:18443`, loopback sign-in and test CA. Use `compile_error!` with Prod. Reject releases containing the CA. No runtime override.
- Test framing, Pong, playback, ambiguous writes, sign-in and renewal with synthetic accounts.

Verify denied labels, redaction, large snapshots and reload during playback in both packaged webviews. Test CHAT-038 in Phase 1. Only if browser copying fails, add `{kind: "copy", key: Id, part: "body" | "sender"}` to Navigation and write retained plain text in Rust. Native trials establish focus, transparency and compositor support.

## References

- [Webview focus](https://docs.rs/tauri/2.13.1/tauri/webview/struct.Webview.html#method.set_focus), [Rust rename](https://doc.rust-lang.org/std/fs/fn.rename.html) and [login registration modes](https://docs.rs/auto-launch/0.6.1/auto_launch/enum.WindowsEnableMode.html)
- [Tauri process model](https://v2.tauri.app/concept/process-model/), [async runtime](https://docs.rs/tauri/2.13.1/tauri/async_runtime/), [main thread](https://docs.rs/tauri/2.13.1/tauri/struct.AppHandle.html#method.run_on_main_thread) and [window builder](https://docs.rs/tauri/2.13.1/tauri/webview/struct.WebviewWindowBuilder.html)
- [Application manifest](https://docs.rs/tauri-build/2.8.1/tauri_build/struct.AppManifest.html), [permission generator](https://docs.rs/crate/tauri-utils/2.11.1/source/src/acl/build.rs), [capabilities](https://v2.tauri.app/security/capabilities/), [permissions](https://v2.tauri.app/security/permissions/), [channels](https://v2.tauri.app/develop/calling-frontend/#channels) and [channel fetch implementation](https://docs.rs/tauri/2.13.1/src/tauri/ipc/channel.rs.html)
- [Isolation](https://v2.tauri.app/concept/inter-process-communication/isolation/), [CSP](https://v2.tauri.app/security/csp/), [security configuration](https://v2.tauri.app/reference/config/#securityconfig), [single instance source](https://docs.rs/crate/tauri-plugin-single-instance/2.5.5/source/src/platform_impl/windows.rs)
- [Isolation hook](https://docs.rs/crate/tauri-utils/2.11.1/source/src/pattern/isolation.js), [notification script](https://docs.rs/crate/tauri-plugin-notification/2.8.1/source/src/init-iife.js), [dialog initialization](https://docs.rs/crate/tauri-plugin-dialog/2.9.0/source/src/lib.rs) and [ACL validation](https://docs.rs/crate/tauri-build/2.8.1/source/src/acl.rs)
- [Reference shell](https://github.com/UNN-Devotek/FCM-Fallout-Chat-Mod/tree/22b24032333aa7d5d247210d861126e7c6f0f6a6/cross-platform-overlay), especially overlay-core.js nextPresenceState and src/main.tsx hide handling
- [Window platform evidence](../overlay/window-and-rendering.md#references), [lifecycle](../overlay/game-lifecycle.md#references), [credential filesystem contracts](../auth/auth-and-token-storage.md#references) and [package profiles](../build/build-and-packaging.md)

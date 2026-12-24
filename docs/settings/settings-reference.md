# Settings reference

Rust owns settings and global shortcuts. The webview receives only validated display state and sends typed changes.

## Control rules

- The font picker must preview the selected stack without fetching fonts. Theme uses system sans for fo76-wasteland and monospace otherwise. System uses Segoe UI then system-ui. Arial falls back to Liberation Sans, Verdana to DejaVu Sans and monospace to Courier New then Courier. Tab closes the picker without trapping focus.
- Layout, tab context and overflow menus share one account layout. Use [channel IDs](../chat/chat-functionality.md#channel-model).
- The first incoming row on 0, 4 or 7 or the [bridge](../bridge/server-bridge.md#overlay-state-and-send-rule) reveals the corresponding tab.
- A preference cannot grant access or make Alert sendable. Keep unavailable choices dormant per [chat functionality](../chat/chat-functionality.md). Visibility controls presentation only. No command may transmit layout or color settings.
- Apply order and visibility without reconnecting. Reveal explicitly selected defaults. Reapply Server [when it becomes available](../chat/chat-functionality.md#default-channel).
- When hiding the default, choose visible Global, then first visible, then combined feed with layout access.

## Keyboard contract

Windows and Linux share defaults. Each action or preset accepts one accelerator or an empty string. See SET-025 for slot defaults. All start without coordinates.

Collapse has no separate key. Delete is manual hide, Insert restores and expands. Return focus to the game after sending per [CHAT-042](../chat/chat-functionality.md#composition-and-feed). Bare Escape in focused text entry must blur and return focus through the send path. Home opens Settings, or closes Settings that are on screen. Settings reopen on the last section of the session.

### Capture and conflicts

1. Suspend grabs during capture. Consume the next valid keydown. Escape clears only that binding. Cancel on loss of capture or a press outside the binding, and restore the previous registrations. A closed picker or menu must restore normal handling.
2. Follow `O/src/shell-core.ts` `accelFromEvent`. Ignore every key that cannot be registered. Fold Control or Meta into CommandOrControl, then add Alt and Shift. Display Ctrl on both targets. Normalize letters to uppercase, space to Space, Arrow directions to direction names and Enter to Return. Translate canonical values to supported native key codes before registration. Do not split a literal plus into empty tokens.
3. Ignore modifier-only Control, Shift, Alt, Meta, AltGraph, Hyper and Super. Ignore CapsLock, NumLock, ScrollLock, Pause, ContextMenu, Unidentified, Dead prefixes, Process, Compose, brightness, keyboard backlight, power, standby, wake, hibernate and sleep keys. Keep listening.
4. For bare Tab (Pip-Boy), Space (jump), E (interact), R (reload), Q (quick action), F (melee/take all), C (crouch), V (bash), T (voice) and WASD (movement), show the game action and warn that capture can prevent game input or the game may also respond. Suggest a modifier. Require explicit acceptance. Declining retains the old binding. Warn for actions and presets.
5. Rust must reject normalized duplicates across all actions and slots, naming the owner. Test eligible changes before committing. Roll back failed replacements and report failed restoration. If testing must wait for focus, mark pending and report failure when registration is attempted. Keep a usable route to Settings.
6. Fire on Pressed only. Suppress repeat while held and throttle each action independently for 250 ms as in `O/main.js` `registerHotkeys`. Ignore events from obsolete registrations.

### Registration scope

Rust must own all registrations, through `global-hotkey` on Windows and `x11rb` on Linux, on the threads named in the [execution model](../architecture/architecture.md#execution-and-ownership). Supported keys, including Insert, need no modifier. Parsing a bare key does not guarantee OS delivery. Unsupported key codes, OS reservations and conflicts must produce visible failures. Never ask the webview to register global keys.

| Context | Required behavior |
| --- | --- |
| Game foreground | Register nonempty actions and saved preset accelerators. Manual hide must leave summon actions usable. |
| Overlay focused | Keep eligible commands except bare printable characters. Include Space during text input. An editor, menu or picker keeps the arrows, Tab, Return and Backspace with any modifier. A menu or picker also keeps Home, End, Delete, PageUp and PageDown. |
| Another application foreground | Release all grabs. With no tray, keep only focus and toggle where supported, matching Electron recovery. Warn if these intercept input outside the game. |
| Capture, rebind, reset, shutdown | Release suspended or obsolete grabs before replacement. On shutdown unregister all owned shortcuts. Recompute after focus, game, tray or configuration changes. Skip unchanged sets. |
| No working summon route | Keep setup accessible. Restore on a second launch or tray Show. Do not strand the user behind a hidden window. |

Apply [lifecycle](../overlay/game-lifecycle.md) rules. Use Windows foreground process or stabilized Linux game focus. Fall back to game presence without detection or on unreadable Linux foreground. Ignore overlayOnly for settings, cycling and presets.

- **Windows** uses RegisterHotKey. Treat a registered key as swallowed from ordinary game keyboard input while held by the overlay. Never promise pass-through. F12 is reserved for the debugger. **Unverified** whether each game input mode also observes raw events. Test with actual game focus before release.
- **X11** uses passive root-window grabs, one for each state of Caps Lock and Num Lock. XWayland sends no key release when the focus moves while a grabbed key is held. Read the key state of the X server to end a press, then release the active grab. Each grabbed key sends the focused window a focus loss and a focus gain. Read the input focus of the X server instead of these events. A conflicting grab may fail. Under XWayland these grabs apply to the X server receiving the events. Delivery depends on compositor routing and the game sharing that X server. **Unverified** across compositors and exclusive grabs.
- **Native Wayland** is not supported (WIN-042). Without XWayland show global actions as unavailable. Do not claim that an XWayland registration controls native clients.

### Migration precedence

Rust must use one schema version and default map. Default missing keys once. Retain explicit clears. Never reapply either Electron reset.

## Setup gates

Setup works without the game. Back preserves unsaved choices. Closing early hides the overlay and leaves onboarded false.

1. **Sign in.** Offer the accounts of the mod, and **Sign in** in a build with a sign-in page, under the [account rules](../auth/auth-and-token-storage.md#account-and-session-states). Present IDs, source, expiry and availability only. Never advance without a usable account. A network outage alone must not erase setup.
2. **Set up the server bridge.** Explain that only Local, Party and Server sends need the [bridge mod](../bridge/server-bridge.md#bridge-mod) and offer its [installation](../bridge/server-bridge.md#installation). Allow skipping.
   - Revalidate the saved root, discover installations and offer a native picker. Accept Fallout76.exe or Project76_GamePass.exe.
   - Require selection among multiple installations. Show local bridge status.
3. **Choose keys.** Show defaults, conflicts and platform limits. Recommend separate overlay and mod chat keys. Allow clears and verify recovery.
   - Finish commits validated choices and onboarded together, restores visibility policy and shows setup status. Show one notice that names the keys that other programs hold.
   - Chat requires authentication. Repeat only necessary recovery or account selection.

## Persistence contract

Rust must own one UTF-8 JSON file per profile. Use camelCase field names and integer `schemaVersion` 1. Installed builds use Tauri `app_config_dir()` and the channel-specific bundle identifier. See [packaging](../build/build-and-packaging.md).

| Distribution | File |
| --- | --- |
| Installed Windows | `%APPDATA%\<bundle-identifier>\settings.json` |
| Installed Linux | `$XDG_CONFIG_HOME/<bundle-identifier>/settings.json`, falling back to `$HOME/.config/<bundle-identifier>/settings.json` |
| Portable | `TCOData/<channel>/settings.json` beside the executable. Windows only. Refuse unsafe or unwritable roots. Never fall back to installed settings. |

An account map key is a canonical decimal player ID. `names` holds the [names for the sign-in](../auth/auth-and-token-storage.md#name-for-the-sign-in). Never copy a token, a [credential file](../auth/auth-and-token-storage.md#credential-sources), an authentication response, old provider data or token fingerprints into settings, diagnostics, recovery copies or IPC.

```rust
struct Settings {
    schema_version: u32,
    setup: Setup,
    window: WindowPrefs,
    appearance: Appearance,
    notifications: Notifications,
    shortcuts: Shortcuts,
    desktop: Desktop,
    accounts: BTreeMap<PlayerId, Layout>,
}
struct Setup {
    game_directory: Option<PathBuf>, last_game_directory: Option<PathBuf>,
    active_account: Option<AccountRef>,
    onboarded: bool, signed_out: bool,
    names: BTreeMap<PlayerId, String>,
}
struct AccountRef { source: Source, id: PlayerId }
struct WindowPrefs { bounds: Bounds, fade_when_idle: bool, auto_hide_mode: HideMode, idle_collapse_seconds: u8 }
struct Bounds { x: Option<i32>, y: Option<i32>, width: u32, height: u32 }
struct Appearance {
    theme_id: Theme, font_id: Font, font_size: u8, window_opacity: f32,
    text_opacity: f32, scanline_intensity: f32, show_hints: bool,
    show_unread_dots: bool, show_timestamps: bool, timestamp_format: ClockFormat,
}
struct Notifications { notify_keywords: Vec<String>, notify_sound_enabled: bool, notify_sound_volume: f32 }
struct Shortcuts { keybinds: BTreeMap<Action, Accelerator>, presets: [Preset; 8] }
struct Preset { keybind: Accelerator, bounds: Option<Bounds> }
struct Desktop {
    auto_launch: Option<bool>, debug_logging: bool, kde_panel_hide_in_game: bool,
    cursor_lock_prompted: bool,
}
struct Layout {
    ignored_senders: BTreeSet<String>, always_show_server_stats: bool,
    orders: BTreeMap<Group, Vec<Channel>>, hidden: BTreeSet<Channel>,
    default_key: Option<Channel>, colors: BTreeMap<Channel, Rgb>,
    recent_emoji: Vec<String>,
}
```

- Load before creating controls or registering shortcuts. A missing file starts at defaults. Default missing fields independently, including individual actions and preset slots. Only an absent binding inherits a default.
- Validate exact types, finite values, steps, ranges, enums, canonical account IDs, channel IDs, six-digit colors, unique bindings and complete preset rectangles.
- Deduplicate layout lists in first-seen order. Preserve negative monitor coordinates. Apply [window constraints](../overlay/window-and-rendering.md) before restore.
- Reject invalid commands without changing state. For invalid saved fields use the field default and surface a sanitized warning. Ignore unknown fields in a known schema. Migrate supported older versions in order and stamp only on successful write. Never rewrite an unknown newer version. Show an incompatibility notice.
- Serialize updates in Rust. Paint accepted changes immediately. Coalesce continuous edits and window moves for 400 ms after the latest change. Commit discrete changes immediately, cancel stale timers and flush pending changes on panel close and orderly exit. Skip identical writes.
- Write a private, uniquely created sibling temporary file, flush and sync it, then atomically replace the destination on the same filesystem. Sync the directory where supported. Never truncate the live file first. On failure retain the previous file, clean up the temporary file, keep unsaved state marked dirty and offer Retry. At startup remove temporary files that another process of the overlay left.
- On malformed JSON or an invalid root, preserve the original under a unique `settings.corrupt-<timestamp>.json` name before writing defaults. Report recovery without logging contents. If quarantine fails, keep defaults in memory and block overwrite. While overwrite is blocked, require only a usable account, not the other setup steps. Read errors must never be mistaken for a fresh profile.

# Settings reference

Rust owns settings and global shortcuts. The webview gets only validated display state and sends typed changes. No command sends settings to the relay.

## Settings

The panel has the tabs General, Keybinds and Appearance. It starts on General and reopens on the last tab of the session. A key is a field of [`settings.json`](#persistence-contract) as `section.field`. Keys under `accounts.<id>` belong to one account.

### General

| Setting | Key | Values | Default |
| --- | --- | --- | --- |
| Game directory | `setup.gameDirectory` | Absolute path or null | null |
| Last game directory | `setup.lastGameDirectory` | Absolute path or null | null |
| Active account | `setup.activeAccount` | `{source, id}`: source `service` or `mod`, id a decimal player ID; or null | null |
| In-game name | `setup.names` | Map from player ID to a name of 1 to 64 UTF-16 units without control characters | empty |
| Signed out | `setup.signedOut` | true or false | false |
| Onboarded | `setup.onboarded` | true or false | false |
| Start with Windows, or Start with Linux | `desktop.autoLaunch` | true, false or null | null |
| Stay open without the game | `accounts.<id>.stayOpen` | true or false | false |
| Always show observed server players | `accounts.<id>.alwaysShowServerStats` | true or false | true |
| Notify keywords | `notifications.notifyKeywords` | List of trimmed texts | empty |
| New message sound | `notifications.messageSound` | `none`, `terminal-key` (Terminal keys), `terminal-scroll`, `typewriter-key` (Typewriter), `menu-tick`, `relay-switch`, `bottle-cap`, `geiger-ticks` | `none` |
| New message volume | `notifications.messageVolume` | 0 to 1, step 0.01 | 0.5 |
| Notification sound | `notifications.notificationSound` | `none`, `terminal-confirm`, `terminal-alert`, `teletype`, `bottle-caps`, `geiger-burst`, `radio-tune`, `brass-bell` | `terminal-confirm` |
| Notification volume | `notifications.notificationVolume` | 0 to 1, step 0.01 | 0.2 |
| Ignored players | `accounts.<id>.ignoredSenders` | Set of trimmed sender names | empty |
| Auto-hide chat when idle | `window.fadeWhenIdle` | true or false | false |
| Auto-hide mode | `window.autoHideMode` | `tabs` (COLLAPSE TO TABS) or `full` (FULL AUTO-HIDE) | `tabs` |
| Auto-hide delay | `window.idleCollapseSeconds` | Whole number 5 to 120, seconds | 25 |
| Show message timestamps | `appearance.showTimestamps` | true or false | true |
| Time format | `appearance.timestampFormat` | `12h` or `24h` | `12h` |

- The [bridge](../bridge/server-bridge.md) and mod accounts use the game directory. After a choice Rust checks the [token file](../auth/auth-and-token-storage.md#locate-the-file) and refreshes the accounts. The last game directory serves a start without the game.
- For the start with the system, null means that the overlay has not registered yet, and it is on. The panel shows it only where the [package can register](../overlay/game-lifecycle.md#start-with-the-system).
- Switching the active account disconnects, clears account state and queue, then authenticates.
- `names` holds the [name for the sign-in](../auth/auth-and-token-storage.md#name-for-the-sign-in) of mod accounts.
- Sign-out saves `signedOut` at once and stops automatic sign-in until the player signs in. Only Finish in the [setup gates](#setup-gates) sets `onboarded`.
- Only a moderator sees [Stay open without the game](../overlay/game-lifecycle.md#staying-open-without-the-game).
- The tab also switches the [bridge mode](../bridge/server-bridge.md#bridge-mode) of the Text Chat mod.
- Always show observed server players pins the observed count of the [bridge file](../bridge/server-bridge.md#bridge-file) while available.
- Keywords follow the [attention rules](../chat/chat-functionality.md#attention-and-ignore-rules). The field adds a chip on Enter or Tab and removes the last chip on Backspace in an empty field. It refuses a keyword under two characters with "Use at least 2 characters." Rust trims keywords and drops empty and case-insensitive duplicate entries.
- [Chat functionality](../chat/chat-functionality.md#attention-and-ignore-rules) defines which sound plays. Each sound in a list has a play button that uses the volume of its slider and selects nothing. The right arrow key plays the focused one.
- Ignores match the exact trimmed sender name. See the [ignore rules](../chat/chat-functionality.md#attention-and-ignore-rules).
- Turning off auto-hide expands at once. `tabs` keeps the channel row, `full` hides all. Activity or an incoming message restores the window but never overrides a manual hide.
- The time format shows only while timestamps are on, and its value is kept while they are off.

### Keybinds

An action or preset takes one accelerator or an empty string (unbound). The footer hints omit unbound actions and keys that another program or action holds or the system refuses. If Open chat input and Show / hide overlay are both unbound and there is no tray, the Keybinds tab warns that a hidden overlay stays hidden. See [Keyboard contract](#keyboard-contract).

| Setting | Key under `shortcuts.keybinds` | Default |
| --- | --- | --- |
| Open chat input | `focus` | `Insert` |
| Show / hide overlay | `toggle` | `Delete` |
| Open settings | `settings` | `Home` |
| Cycle channel (next) | `nextChannel` | `PageDown` |
| Cycle channel (prev) | `prevChannel` | `PageUp` |
| Open clan chat | `clanChat` | none |
| Go to Global | `goGlobal` | none |
| Toggle click-through | `clickThrough` | `End` |

- Open chat input clears manual hide, expands and focuses the composer. Show / hide is a manual hide. Open settings closes the panel when it is on screen.
- Cycling covers All, the visible channels and PM, wrapping. Clan and Global open when available or visible.
- Toggle click-through turns automatic mode off and inverts pass-through at once. **Click-through (always)** in the tray menu does the same. Opening the chat input or the settings turns it off.
- Collapse has no key.

| Setting | Key | Values | Default |
| --- | --- | --- | --- |
| Preset 1 to 8 key | `shortcuts.presets[i].keybind` | Accelerator or empty | `Shift+F1` to `Shift+F8` |
| Preset 1 to 8 geometry (SET POS) | `shortcuts.presets[i].bounds` | `{x, y, width, height}` or null | null |
| Preset 1 to 8 look (SET LOOK) | `shortcuts.presets[i].look` | All settings of `appearance`, or null | null |

- SET POS saves the expanded window geometry in logical pixels. Recall applies the same clamps as Apply size. A slot can hold a geometry, a look or both, and recall applies what it holds. Clear empties the slot and keeps its key. An empty slot registers no key, and recall shows "This action is currently unavailable."

### Appearance

| Setting | Key | Values | Default |
| --- | --- | --- | --- |
| Width (px) | `window.bounds.width` | Whole number, at least 1 | 520 |
| Height (px) | `window.bounds.height` | Whole number, at least 1 | 500 |
| Position | `window.bounds.x`, `window.bounds.y` | Signed logical integers or null | null |
| Theme | `appearance.themeId` | `fo76-wasteland` (Fallout 76 (amber)), `text-chat` (Text Chat), `chevrons` (Chevrons), `shadows` (Shadows), `vault-tec-green` (Vault-Tec Green), `amber`, `white` | `fo76-wasteland` |
| Font | `appearance.fontId` | `theme` (Theme default), `system`, `arial`, `verdana`, `mono` | `theme` |
| Colors | `appearance.colors` | Map from [part](#colors) to `#RRGGBB`, or to a list of two to six of them for a gradient | empty |
| Mention color | `appearance.mentionColor` | `#RRGGBB` or null for the theme accent | null |
| Background Opacity | `appearance.windowOpacity` | 0 to 1, step 0.01 | 0.9 |
| Text Opacity | `appearance.textOpacity` | 0.3 to 1, step 0.01 | 1 |
| Scanline Intensity | `appearance.scanlineIntensity` | 0 to 1, step 0.01 | 0.08 |
| Scale (font size) | `appearance.fontSize` | Whole number 9 to 22, shown in pt | 14 |
| Show footer hints | `appearance.showHints` | true or false | true |
| Show unread channel dots | `appearance.showUnreadDots` | true or false | true |

- Apply size clamps to the work area and a minimum of 320 by 280. The fields show the size that applied. The position restores on a usable monitor. Only expanded bounds are saved.
- Mention color applies to `@name` tokens, to marked rows and to text that the relay sends in the [mention color](../chat/chat-functionality.md#safe-text-and-media). Reset returns to the theme accent.
- Background Opacity sets the alpha of the chrome, independent of text. Popovers keep at least 0.96. Scanline Intensity 0 turns the [scanlines](../overlay/window-and-rendering.md#appearance) off.
- Every slider changes the overlay while it moves.
- Scale zooms the chat root and the panels of settings and setup by `fontSize / 14`, clamped to 0.5 to 2.5. A factor within 0.005 of 1 clears the zoom. A panel keeps its width on the screen, and its focused control keeps its place, so that the slider stays under the pointer.

RESET DEFAULTS asks for confirmation. It resets `appearance`, `notifications`, `window.fadeWhenIdle`, `window.autoHideMode`, `window.idleCollapseSeconds` and `shortcuts`, including the preset geometry. It discards slider edits that are not sent yet and waits for edits in progress. It keeps `setup`, `desktop`, `window.bounds` and the account layouts. CLOSE flushes pending edits first.

#### Colors

A part without an entry in `appearance.colors` follows the theme. Each part has a color picker and, once it has an entry, a reset. The picker opens inside the panel and has a field for saturation and brightness, a hue slider and a hex field. It is part of the page, because the picker of the system is a window of its own. An incomplete hex entry changes nothing.

| Part | Key | Applies to | Without an entry |
| --- | --- | --- | --- |
| Your name | `ownName` | Own name in the feed, if the relay sends no color | Accent |
| Other names | `otherNames` | Names of other players in the feed, if the relay sends no color, in the inbox and in the conversation header | Accent |
| Message text | `messageText` | Message text without a color of the relay, and inbox previews | Theme text |
| Timestamps | `timestamps` | Times in the feed and the inbox | Theme text at 45% |
| Input text | `inputText` | Typed text and placeholder of the composer and the inbox search | Theme text, placeholder in the accent |
| Line above input | `inputLine` | Line between the chat and the input | Lines |
| Input icons | `inputIcons` | Arrow before the input, text cursor, emoji button and character counter. Near and over the limit the counter keeps the warning colors | Accent, the text cursor in the input text |
| Help text | `helpText` | Keys and version below the input | Accent. In the themes with a gradient the one of the tabs |
| Tabs | `tabs` | Tabs that are not selected | Accent at 72% |
| Selected tab | `selectedTab` | Selected or hovered tab | Accent |
| Unread dots | `unreadDots` | Dots on tabs with new messages | Accent |
| Notification badges | `badges` | Numbers for mentions, keywords and private messages | Accent |
| Frame | `frame` | Window border | Accent at 25% |
| Lines | `lines` | Dividers, such as the line below the tabs, and the outline of the selected tab | Accent at 45% |
| Background | `background` | Chat, popups, settings and setup. Background Opacity still sets the alpha of the chat | Theme background |
| Accent | `accent` | Buttons, scrollbars, links and every part above that follows the accent | Theme accent |
| Pop-up background | `popupBackground` | Everything that opens over the chat: right-click menus, dropdowns, the status popup, the emoji picker, suggestions, toasts, settings and setup | Background |
| Pop-up text | `popupText` | Text in them | Theme text |
| Pop-up accent | `popupAccent` | Menu entries, headings, buttons and controls in them | Accent |
| Pop-up frame | `popupFrame` | Their border | Pop-up accent |

- The colors stay when the theme changes. They apply on top of every theme and at once while the picker is open.
- [Chat functionality](../chat/chat-functionality.md#safe-text-and-media) defines the order of these colors and those of the relay, and the contrast rule. The picker shows the chosen color, the chat the readable one. Frames and lines are no text and keep the chosen colors.
- Your name, other names, line above input, help text, tabs, selected tab, frame, lines and pop-up frame can show a gradient. The other parts take its first color. A gradient runs over the window for frame and lines, over the popup for its frame, over the row for tabs, and over the name or the selected tab. Text gets one color per letter, because transparent text turns black on Linux.
- The picker of these parts adds and removes colors and offers four gradients of the logo: Rainbow, Chevrons, Shadows and Gold.
- The theme Text Chat is Fallout 76 (amber) with the gold frame of the logo and with lines and tabs in the colors of the flag. Chevrons and Shadows use the gradient of the same name for frame, lines and tabs. All three show the help text in the colors of the tabs. Typed text always keeps the text color of the theme, unless the player chooses another one.
- On an own background the parts that show at a reduced strength get stronger where the contrast rule needs it.
- An own background also replaces the background of the panels. On a light one the outline of the text is white.
- The contrast rule matches the pop-up colors to the pop-up background.
- Reset all colors clears `appearance.colors` and `appearance.mentionColor`. Channel colors stay.

#### Channel layout

The panel lists All, every channel in order with visibility, move buttons, default and color, then Alert with its color. All can only be the default. Without an active account it shows "Sign in to customize channel order, visibility and colors." All keys here are under `accounts.<id>`.

| Setting | Key | Values | Default |
| --- | --- | --- | --- |
| Order | `order` | List of channel IDs, no Alert or DM | empty |
| Visibility | `hidden` | Set of channel IDs, no Alert or DM | empty |
| Default channel | `defaultKey` | Channel ID, no Alert or DM, or null for All | null |
| Channel color | `colors` | Map from channel ID to `#RRGGBB` | empty |
| Recent emoji | `recentEmoji` | At most 16 distinct emoji tokens, newest first | empty |

- Channels that `order` does not name follow in the [default order](../chat/chat-functionality.md#channel-model). Channels without a tab keep their slots.
- A hidden channel leaves navigation and All but keeps receiving.
- A color overrides channel labels. Typed text keeps the [input color](#colors). Reset removes it and restores the theme color. Sender and tag colors stay.
- Recent emoji hold native selections and the emoji of sent messages. The [picker rules](../chat/chat-functionality.md#emoji-and-media) apply on load and change.
- Reset layout clears `order`, `hidden` and `defaultKey` and keeps `colors`.

### Tray and desktop

| Setting | Key | Values | Default |
| --- | --- | --- | --- |
| Hide taskbar while in-game (KDE) | `desktop.kdePanelHideInGame` | true or false | false |
| Debug logging (verbose) | `desktop.debugLogging` | true or false | false |
| Cursor lock notice shown | `desktop.cursorLockPrompted` | true or false | false |

- Hide taskbar is Linux only. See [Plasma panels](../overlay/window-and-rendering.md#plasma-panels).
- Redaction applies at every log level.
- Rust sets the cursor lock flag once per profile, when the notice appears. See [Proton cursor lock](../overlay/window-and-rendering.md#proton-cursor-lock). The repair itself is an explicit tray action and not a setting.
- The tray menu also holds Show, Hide, Reset position and size, Focus to chat, Click-through (always), Auto click-through (interactive on hover), Fix FO76 cursor lock (Wayland, Linux), Open log folder and Quit.

### Session-only state

These values are never saved and start fresh on every launch.

| State | Starts as | Rule |
| --- | --- | --- |
| Click-through (always), auto click-through | off | Kept until changed. |
| Manual hide | off | An explicit restore, an eligible mention or a game launch clears it. |
| Collapsed | expanded | The window never saves collapsed dimensions. |
| Selected channel | the account default | Follows the channel ID in the session. Account change or restart resets it. |
| Dismissed mentions | none | Local message handles. |

## Control rules

- The font picker previews the selected stack without fetching fonts. Theme default is system sans for `fo76-wasteland`, `text-chat`, `chevrons` and `shadows` and monospace otherwise. System is Segoe UI, then system-ui. Arial falls back to Liberation Sans, Verdana to DejaVu Sans, and monospace to Courier New, then Courier. Arrow keys, Home and End move in the picker. Escape closes it and returns focus to its button. Tab closes it without trapping focus.
- The channel row and the settings share one account layout.
- A preference cannot grant access or make Alert sendable. Visibility changes presentation only. Unavailable choices stay dormant per [chat functionality](../chat/chat-functionality.md).
- Order and visibility apply without reconnecting. Selecting a default reveals it. Server is reapplied [when it becomes available](../chat/chat-functionality.md#default-channel).
- Hiding the default channel makes All the default. Hiding any other channel keeps the default. A layout that hides a newly selected default reveals it instead.
- Layout and ignore edits need an active account that is not signed out. Otherwise Rust rejects them as unavailable.

## Keyboard contract

Windows and Linux share the defaults.
Escape is not a bindable key. With no panel open, bare Escape in a focused control blurs it and returns focus to the game. With a panel open, a capture or picker takes Escape first, then the panel.

### Capture and conflicts

1. Selecting a binding starts capture, and Rust suspends all grabs. The next valid keydown commits. Escape clears only that binding. A press outside the binding, a lost window focus or a closed page cancels the capture and restores the registrations. A closed picker or menu restores normal handling.
2. The panel turns an event into a canonical accelerator and ignores every key Rust cannot register. It folds Control and Meta into `CommandOrControl`, then adds `Alt` and `Shift`. Letters are uppercase, space is `Space`, Arrow keys are `Left`, `Right`, `Up` and `Down`, and Enter is `Return`. It shows `Ctrl` on both platforms. Shifted punctuation folds into its physical key plus `Shift`. A literal plus is a key, not a separator.
3. Rust accepts one printable ASCII character, `F1` to `F24`, `Space`, `Return`, `Tab`, `Backspace`, `Insert`, `Delete`, `Home`, `End`, `PageUp`, `PageDown`, `Left`, `Right`, `Up`, `Down`, `PrintScreen`, `Numpad0` to `Numpad9` and `NumpadAdd`, `NumpadSubtract`, `NumpadMultiply`, `NumpadDivide`, `NumpadDecimal` and `NumpadEnter`. The numpad is separate from the main keys. Windows reports it without Num Lock as the ordinary Insert, Home and so on, and cannot tell its Enter from Return. Modifier-only presses and all other keys leave the capture listening.
4. A bare Tab (Pip-Boy), Space (jump), E (interact), R (reload), Q (quick action), F (melee or take all), C (crouch), V (bash), T (voice), W, A, S or D (movement) needs confirmation, for actions and presets. The panel names the game action, warns that capture can block game input or the game may also respond, and suggests a modifier. Rust answers with a warning until the request carries the confirmation. "Keep previous" retains the old binding. A modifier removes the warning.
5. A key that another program holds keeps that state until the overlay tries it again. Rust rejects normalized duplicates across all actions and slots and names the owner. It plans the whole change before it commits. A failed registration restores the previous binding and reports the failure.
6. A key fires on press only. The platform adapters suppress repeats while the key is held, and each action is throttled for 250 ms.

A key is active, pending (waiting for focus or registration), suspended (not eligible now), unavailable (cannot be parsed or registered) or conflicting (duplicate, or held by another program). The panels label only unavailable and conflicting keys, because the overlay pauses other keys itself, for example while the panel has the focus. One notice names all keys held by other programs, once per key.

### Registration scope

Rust owns all registrations (`global-hotkey` on Windows, `x11rb` on Linux) on the threads of the [execution model](../architecture/architecture.md#execution-and-ownership). Supported keys, including Insert, need no modifier. A parsed bare key is not a guarantee of OS delivery. The webview never registers global keys.

| Context | Registered keys |
| --- | --- |
| Game foreground | All nonempty actions and presets that have saved geometry. |
| Overlay focused | The same, except single characters, Space and numpad keys, alone or with Shift, because they type text. An editor also gives up bindings whose key, with any modifier, is Left, Right, Up, Down, Tab, Return or Backspace. A menu or picker also gives up Home, End, Delete, PageUp and PageDown. |
| Another application foreground | None. Without a tray, Open chat input and Show / hide overlay stay registered as the summon route. |
| Capture, rebind, reset, shutdown | Suspended grabs are released before a replacement. Shutdown unregisters every owned shortcut. Rust recomputes the set after a change of focus, game, tray or settings and skips an unchanged set. |

The [lifecycle](../overlay/game-lifecycle.md) supplies foreground and game presence. A second launch or tray Show restores a hidden window.

- The overlay reads no controller. A controller does not affect the keys, and a key that a controller mapper such as Steam Input sends counts as a key press.
- **Windows** uses `RegisterHotKey`. The overlay swallows a registered key from ordinary game keyboard input while it holds it. F12 is reserved for the debugger.
- **X11** uses passive root-window grabs, one per state of Caps Lock and Num Lock. XWayland sends no key release when the focus moves while a grabbed key is held, so the listener reads the key state of the X server to end the press and releases the active keyboard grab. A conflicting grab fails. Under XWayland the grabs apply to the X server that receives the events. Delivery depends on compositor routing and on the game sharing that X server.
- **Native Wayland** is not supported. The overlay does not start without an X11 or XWayland display. A shortcut registered through XWayland does not control native clients.

## Setup gates

Setup works without the game. The head shows the name of the page between two arrows that turn the pages. Next in the footer goes on too. On the first two pages the footer also offers Quit, because the setup covers the actions menu. Closing setup early hides the overlay and leaves `onboarded` false. Setup opens while `onboarded` is false or `signedOut` is true, and at a start where an account of an earlier session has no stored credential. The player can turn every page and finish without an account, for example while the game is closed. The chat then shows how to link one. When the setup opens again later, a usable account closes it.

1. **Account.** Shows the selected account, or the steps to link one with the Text Chat mod. A build with a sign-in page offers **Sign in**. The [account rules](../auth/auth-and-token-storage.md#account-and-session-states) apply. It shows the ID and source only.
   - Without an account the footer says “Waiting for your account…”. When the account becomes usable, the setup goes on to step 2 by itself. A network outage alone does not erase setup.
   - Without a usable account it also revalidates the saved folder, detects installations and offers a native folder picker. The picker accepts a folder with `Fallout76.exe` or `Project76_GamePass.exe`. Otherwise it says "Choose the folder that contains Fallout76.exe or Project76_GamePass.exe."
2. **Bridge mode.** Offers the [bridge mode](../bridge/server-bridge.md#bridge-mode) of the Text Chat mod and says what it changes. It offers the folder choice only while no folder is selected. It also explains how to turn it on in the game: **XSCAL PLUGINS** below Settings in the main menu, then **Text Chat**. Both change the same line. A change in the game needs a restart only if the player already entered a world in this session. Before an account is linked, the page says to link it first instead. The step can be passed without a change.
3. **Settings.** Holds all tabs of the settings panel: General, Keybinds and Appearance. The settings apply at once, also when the player closes the setup early.
   - Finish stores `onboarded`, restores the visibility policy and shows setup status. One notice names the keys that other programs hold.

## Persistence contract

Rust owns one UTF-8 JSON file per profile, with camelCase field names. Installed builds use Tauri `app_config_dir()` and the channel-specific bundle identifier. See [packaging](../build/build-and-packaging.md).

| Distribution | File |
| --- | --- |
| Installed Windows | `%APPDATA%\<bundle-identifier>\settings.json` |
| Installed Linux | `$XDG_CONFIG_HOME/<bundle-identifier>/settings.json`, falling back to `$HOME/.config/<bundle-identifier>/settings.json` |
| Portable | `settings.json` in the channel's `.portable` app folder under Windows local application data. [Legacy import](../build/build-and-packaging.md#windows-installation-and-portability) copies settings from an older portable profile. |

The root holds `schemaVersion` and the sections `setup`, `window`, `appearance`, `notifications`, `shortcuts`, `desktop` and `accounts`. Bounds positions are signed 32-bit integers, width and height unsigned 32-bit, opacity, intensity and volume 32-bit floats, and font size and idle seconds unsigned 8-bit. Sets are arrays and map keys are strings. `shortcuts.presets` always has eight slots.

An account map key is a canonical decimal player ID. A token, [credential file](../auth/auth-and-token-storage.md#credential-sources) content, authentication response, old provider data or token fingerprint never goes into settings, diagnostics, recovery copies or IPC.

**Load**

- Settings load before the controls exist and before shortcuts register. A missing file means defaults.
- Each missing field takes its default on its own, including single actions and preset slots. Only an absent binding inherits a default. An empty string is an explicit clear.
- Rust validates exact types, finite values, steps, ranges, enums, canonical account IDs, channel IDs, color parts, six-digit colors, absolute folder paths without NUL, unique bindings and complete preset rectangles (x, y, and a positive width and height).
- An invalid saved field takes its default and raises the warning "Some saved settings were invalid. Their defaults are in use." A binding that repeats an earlier one is cleared. More than eight preset slots also raise the warning.
- Layout lists drop duplicates and keep first-seen order. Negative monitor coordinates stay. [Window constraints](../overlay/window-and-rendering.md) apply before a restore.
- `schemaVersion` is 1. A file without it is version 0: missing keys take their defaults and Rust writes the file back stamped. Unknown fields are ignored on load and kept on write. Unknown or invalid entries of a color map are dropped, and the other entries stay.
- A version above 1 blocks the profile for this run. Changes are refused, nothing is overwritten, and the panel shows "Saved settings use a newer format and cannot be overwritten."
- The file is read up to 8 MiB, and a byte order mark is skipped. A symbolic link or an unreadable file blocks the profile. Only a missing file is a fresh profile. A read error is never taken for one.
- On malformed JSON, a root that is not an object or a `schemaVersion` that is not an integer, Rust first copies the original to `settings.corrupt-<unix milliseconds>.json` in the same folder, then writes the defaults and shows "Saved settings were corrupted and reset to defaults." If the copy fails, the defaults stay in memory and the profile is blocked. While the profile is blocked, setup opens only at a start without a stored credential, because its choices cannot be saved.

**Write**

- Continuous edits (scale, background and text opacity, scanline intensity, both volumes, auto-hide delay, colors, mention color, channel layout and window bounds) coalesce for 400 ms after the latest change. The panel sends sliders after 400 ms or on release. Discrete changes write at once and cancel stale timers. Pending changes flush when the panel closes and on an orderly exit. An identical state is not written again.
- Rust writes a private temporary file beside the target, flushes and syncs it, then replaces the target atomically on the same filesystem. It syncs the folder where the system supports that. It never truncates the file first. A file is at most 8 MiB.
- On failure the previous file stays, the temporary file is removed and the state stays dirty. A newer pending edit keeps its write deadline. The panel shows "Could not save changes. Check permissions and retry." or "File is read-only. Check file permissions and retry." with Retry save.

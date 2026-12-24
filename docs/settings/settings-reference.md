# Settings reference

Rust owns settings and global shortcuts. The webview receives only validated display state and sends typed changes.

## Reading the inventory

Unless specified otherwise, a retained control must keep its label, key, values and timing. IDs are strings unless marked numeric. A dash means absent. New controls are local choices and must never extend the [wire protocol](../api/backend-api-spec.md).

| Code | Electron storage and timing |
| --- | --- |
| S | `fcm_shell_settings` in localStorage and `overlay-state.json` under `settings`. Changes commit immediately. Live sliders paint on input and debounce the native write by 400 ms. |
| W | Also mirrored into `fcm_web_overlay_settings` before React mounts and on local changes. |
| K | S plus `keybinds.cfg` in the user-data directory. Capture commits immediately. |
| R | Root of `overlay-state.json`. Updates on the stated event. |
| N | Native-only value inside `settings`. Changes immediately. |
| L | Renderer localStorage. Changes immediately. |
| T | L under `fcm-subtabs-v1:<encoded origin>:<encoded account ID>`. |
| A | Old account service. Updates on action unless indicated. |
| M | Session memory only. Changes immediately. |

Rust must merge typed changes so sliders preserve tray choices. [Reference](https://github.com/UNN-Devotek/FCM-Fallout-Chat-Mod/tree/22b24032333aa7d5d247210d861126e7c6f0f6a6) prefixes are `O/` for `cross-platform-overlay/` and `C/` for `admin-dashboard/src/features/chat/`.

## Identity

| ID | Feature | Existing behavior | New behavior | Disposition | Source |
| --- | --- | --- | --- | --- | --- |
| SET-001 | Fallout 76 · playsFo76 | Opt-in reveals name field. | Service registration supplies the name. | Dropped | O/src/shell.ts buildSettingsPanel |
| SET-002 | Fallout 76 character name · fo76Name | S string empty, trimmed, max 32. Change saves locally. SAVE NAME registers it. | Requires an authenticated rename operation and conflict result. Show account ID instead. | Follow-up | O/src/shell.ts buildSettingsPanel |
| SET-003 | Display name · resolvedDisplayName | Profile name updates after rename. | No display name in connected. | Dropped | O/src/main.tsx onStatus |
| SET-004 | Link Discord · discordLinked | Link, refresh or unlink. | Remove provider login and logout controls. | Dropped | O/src/shell.ts buildSettingsPanel |
| SET-005 | Discord · discordName | Linked name. | No Discord profile. | Dropped | O/src/shell.ts buildSettingsPanel |
| SET-006 | discordDisplayName | Name fallback. | No provider fallback. | Dropped | O/src/shell.ts buildSettingsPanel |
| SET-007 | discordUsername | Cached username. | No provider handle. | Dropped | O/main.js startRelay |
| SET-008 | discordAvatarUrl | Status image. | No provider image. | Dropped | O/src/shell.ts buildSettingsPanel |
| SET-009 | Link Steam · steamLinked | Link, refresh or unlink. | Remove Steam login. | Dropped | O/src/shell.ts buildSettingsPanel |
| SET-010 | steamDisplayName | Display fallback. | No Steam lookup. | Dropped | O/src/shell.ts buildSettingsPanel |
| SET-011 | New · Game directory · gameDirectory | — | Optional absolute path, initially null. Used by the [bridge](../bridge/server-bridge.md) and mod accounts. On confirmation Rust checks the [token file](../auth/auth-and-token-storage.md#locate-the-file) and refreshes accounts. `lastGameDirectory` holds the folder in use for a start without the game. | Adapted | docs/api/backend-api-spec.md auth |
| SET-012 | New · Active account · activeAccount | — | Save optional source (service or mod) and account ID, initially null. Expose decimal strings. Switching offered accounts disconnects, clears account state and queue, then authenticates. | Adapted | docs/api/backend-api-spec.md auth |

The tab also offers the [installation of the bridge mod](../bridge/server-bridge.md#installation).

## Keybinds

| ID | Feature | Existing behavior | New behavior | Disposition | Source |
| --- | --- | --- | --- | --- | --- |
| SET-013 | Open chat input · focus | K Insert. Summon, expand and focus composer. | Clear manual hide and focus input. | Parity | O/main.js focusToChat |
| SET-014 | Show / hide overlay · toggle | K Delete. Hide to tray or restore. | Return keyboard focus to game on hide. Restore for reading during gameplay. | Parity | O/main.js toggleWindow |
| SET-015 | Open settings · settings | K Home. Opens panel. | Open Identity. | Parity | O/main.js registerHotkeys |
| SET-016 | Cycle channel (next) · nextChannel | K PageDown. Cycles forward. | Cycle available visible channels and DM, wrapping. | Adapted | O/main.js nextChannel |
| SET-017 | Cycle channel (prev) · prevChannel | K PageUp. Reverse cycle. | Reverse SET-016. | Adapted | O/main.js prevChannel |
| SET-018 | Open guild chat · guildChat | K empty. Opens Guild. | Rename to Open clan chat (clanChat). Open Clan (5) when available. No directory. | Adapted | O/main.js guildChat |
| SET-019 | Go to Fallout 76 tab · goFo76 | Opens General. | Go to Global (goGlobal), unbound. Open visible Global (1). | Adapted | O/main.js GO_FO76_SHORTCUT and O/src/shell.ts DEFAULT_SHELL_SETTINGS |
| SET-020 | Toggle click-through · clickThrough | K End. Disable automatic mode and invert pass-through. | Apply immediately. | Parity | O/main.js registerHotkeys |
| SET-021 | Blocked users | Searchable account chips. | Manage local ignores by exact trimmed sender per account. Apply [ignore rules](../chat/chat-functionality.md#attention-and-ignore-rules). | Adapted | O/src/shell.ts accountBlockField |
| SET-022 | Notify keywords · notifyKeywords | S W string list empty. Add trimmed chips with Enter or Tab. Ignore empty and case duplicates. Remove by chip or Backspace. | Keep chips. Refuse a keyword with fewer than two characters. Match prefixes in decoded text per [CHAT-028](../chat/chat-functionality.md#attention-and-ignore-rules). | Adapted | O/src/shell.ts chipField |
| SET-023 | Play a sound on mentions and keywords · notifySoundEnabled | S W bool false. Rate-limited ping. | Use the same switch for incoming matches. | Parity | O/src/shell.ts buildSettingsPanel |
| SET-024 | Notification volume · notifySoundVolume | S W number 0.5, 0–1 step 0.01. Live percent. | Set ping volume. | Parity | O/src/shell.ts buildSettingsPanel |
| SET-025 | Preset 1–8 · presets[i].keybind | S accelerator string Shift+F1 through Shift+F8 respectively. Escape clears until reload restores a blank to default. | Persist explicit clears. Register only populated slots. | Adapted | O/src/shell.ts loadShellSettings |
| SET-026 | SET POS · presets[i].{x,y,w,h} | S optional integer rectangle, initially absent. Save current geometry on click. | Save expanded logical pixels, step 1. Clamp on recall like Apply size. | Parity | O/src/shell.ts buildSettingsPanel |

## Appearance

| ID | Feature | Existing behavior | New behavior | Disposition | Source |
| --- | --- | --- | --- | --- | --- |
| SET-027 | Width (px) · bounds.width | R integer 520. Positive step 1. Apply size. | Clamp to work area and 320 minimum. Show actual width. | Parity | O/src/shell.ts buildSettingsPanel |
| SET-028 | Height (px) · bounds.height | R integer 500. Positive step 1. Apply size. | Clamp to work area and 280 minimum. Show actual expanded height. | Parity | O/src/shell.ts buildSettingsPanel |
| SET-029 | Always show FCM online count · alwaysShowOnlineStats | Pinned online count. | Protocol excludes counts. Keep only connection status. | Dropped | C/OverlayHeaderControls.tsx alwaysOnline |
| SET-030 | Always show observed server players · alwaysShowServerStats | S W bool true. Pins observed count when bound. | Pin the observed count from the [local export](../bridge/server-bridge.md) while available. Show observed names on demand. | Adapted | C/OverlayHeaderControls.tsx alwaysServer |
| SET-031 | Show unread channel dots · showUnreadDots | S W bool true. Live unread badges. | Toggle dots on visible channels. | Parity | O/src/shell.ts buildSettingsPanel |
| SET-032 | Theme · themeId | S W ID fo76-wasteland (Fallout 76 amber), vault-tec-green, amber or white. First is default. | Retint chat and shell on selection. | Parity | O/src/shell.ts THEMES |
| SET-033 | Font · fontId | S W ID theme (default), system, arial, verdana or mono. Live picker. | Preview local fonts. Invalid IDs use theme. | Parity | C/overlayFonts.ts FONT_OPTIONS |
| SET-034 | Background Opacity · windowOpacity | S number 0.9, 0–1 step 0.01. Live chrome alpha. W fixed 1. | Change backgrounds independently of text. Keep popovers opaque. | Parity | O/src/shell.ts applyWindowVisual |
| SET-035 | Text Opacity · textOpacity | S W number 1, 0.3–1 step 0.01. Live preview, commit on release. | Enforce slider limits in storage. | Adapted | O/src/shell.ts buildSettingsPanel |
| SET-036 | Scanline Intensity · scanlineIntensity | S number 0.08, 0–1 step 0.01. Live CRT layer. | Update the [scanlines](../overlay/window-and-rendering.md) live. 0 turns them off. | Parity | O/src/shell.ts buildSettingsPanel |
| SET-037 | Scale (font size) · fontSize | S integer 14, 9–22 step 1, displayed in pt. W fixed 14. Live. | Zoom only the chat root by fontSize / 14, clamped to 0.5–2.5. Clear zoom within 0.005 of 1. Keep settings and onboarding at native scale. | Parity | O/src/shell-core.ts BASE_FONT |
| SET-038 | Show footer hints (keybind bar at the bottom) · showHints | S W bool true. Toggle hints. | Omit unbound actions. | Parity | O/src/shell.ts buildSettingsPanel |
| SET-039 | Auto-hide chat when idle · fadeWhenIdle | S bool false. Switch idle timer. | Expand immediately when disabled. | Parity | O/src/shell.ts buildSettingsPanel |
| SET-040 | Auto-hide mode · autoHideMode | S enum subtabs (default, retain navigation) or full (hide all). | Apply at idle. Restore on activity or incoming message without overriding manual hide. | Parity | O/src/shell.ts buildSettingsPanel |
| SET-041 | Show typing indicator while collapsed · showTypingWhenCollapsed | S W bool false. Retain typing in tab strip. | Requires typing events from backend. | Follow-up | O/src/shell.ts buildSettingsPanel |
| SET-042 | Auto-hide delay · idleCollapseSeconds | S integer 25 seconds, 5–120 step 1. Live, commit on release. | Update idle threshold. | Parity | O/src/shell.ts buildSettingsPanel |
| SET-043 | Show message timestamps · showTimestamps | S W bool false. Toggle message times and format selector. | Render local times from message timestamps. | Parity | O/src/shell.ts buildSettingsPanel |
| SET-044 | Time format · timestampFormat | S W enum 12h default or 24h. Live. | Remember while timestamps are off. | Parity | O/src/shell.ts buildSettingsPanel |
| SET-045 | Disable animated name effects · disableNameMotion | Freezes supporter effects. | Static colors only. | Dropped | O/src/shell.ts buildSettingsPanel |
| SET-046 | Name colour · colorPresetId | Swatch selection and reset. | No supporter catalog or write API. | Dropped | O/src/supporterAppearance.ts mountSupporterAppearance |
| SET-047 | Custom colour · customColorHex | Hidden custom color. | No custom profile editor. | Dropped | O/src/supporterAppearance.ts applyOptimisticCosmetics |
| SET-048 | Supporter star colour · starColorPresetId | Star swatch selection. | No supporter stars. | Dropped | O/src/supporterAppearance.ts mountSupporterAppearance |
| SET-049 | Effects · effectId | Effect selection. | No animation metadata. | Dropped | O/src/supporterAppearance.ts mountSupporterAppearance |
| SET-050 | Overseer tag · customTag | Save or clear tag. | No tag editor. Render incoming tag as text. | Dropped | O/src/supporterAppearance.ts mountSupporterAppearance |
| SET-051 | cosmeticsEnabled | Enables stored effects. | No entitlement service. | Dropped | O/src/supporterAppearance.ts applyOptimisticCosmetics |
| SET-052 | RESET DEFAULTS | Resets most settings and onboarding. | Reset appearance, auto-hide, notifications, actions and presets. Preserve account setup, tray, bounds and separate layout. CLOSE must flush. | Adapted | O/src/shell.ts buildSettingsPanel |

## Appearance · Channel layout and hidden channels

| ID | Feature | Existing behavior | New behavior | Disposition | Source |
| --- | --- | --- | --- | --- | --- |
| SET-053 | Move left/right · orders | T map from parent to ID list, initially empty. Drag or menu commits. | Order by protocol channel ID within each group. Retain unavailable slots and append new channels. | Adapted | C/subtabPreferences.ts orderedTabs |
| SET-054 | New · Channel visibility · hidden | Hide channels or toggle checkboxes. | Per-account numeric IDs, all available visible initially. Skip hidden tabs in navigation and combined feed. Keep receiving messages. | Adapted | C/subtabPreferences.ts hideTab |
| SET-055 | Set as default · defaultKey | T nullable ID null. Hidden defaults become visible. | See [control rules](#control-rules). | Adapted | C/subtabPreferences.ts defaultTabTransition |
| SET-056 | Reset layout | T immediate. Clears order, hidden and default. | Restore all three independently of appearance. | Parity | C/subtabPreferences.ts emptyTabPreferences |
| SET-057 | New · Channel color · colors | — | Account map, initially empty. Live #RRGGBB override for channel labels and shortcut drafts. Reset removes override and restores theme. Preserve sender and tag colors. | Adapted | docs/api/backend-api-spec.md channels and limits |
| SET-058 | channelFilters | Hidden names. | Replace with hidden IDs. No second filter. | Adapted | C/useSubtabPreferences.ts useSubtabPreferences |
| SET-059 | mutedGuildIds | Moderator exclusions. | No cross-guild feed. | Dropped | C/ChatOverlay.tsx DEFAULT_SETTINGS |
| SET-060 | Server mutes | Locally muted rooms. | FCM-only multi-room feed. | Dropped | C/ChatOverlay.tsx roomMutes |

## Tray and hidden state

| ID | Feature | Existing behavior | New behavior | Disposition | Source |
| --- | --- | --- | --- | --- | --- |
| SET-061 | Start with Windows · autoLaunch | Windows default on for installed, off for portable. Linux installer. | Keep autoLaunch null until the user chooses Start at login. Apply package defaults per [LIFE-001, LIFE-002 and LIFE-034](../overlay/game-lifecycle.md). | Adapted | O/main.js isAutoLaunchEnabled |
| SET-062 | Click-through (always) · clickThrough | M bool false. Disables auto mode. | Keep session-only. | Parity | O/main.js rebuildTrayMenu |
| SET-063 | Auto click-through (interactive on hover) · autoClickThrough | M bool false. Disable restores interactive mode. | Keep session-only. | Parity | O/main.js rebuildTrayMenu |
| SET-064 | Start overlay (no game) · forceVisible | Privileged bypass. | Remove FCM role gate and override. | Dropped | O/main.js rebuildTrayMenu |
| SET-065 | Hide taskbar while in-game (KDE) · kdePanelHideInGame | N bool false. Hide and restore panels. | Keep Linux-only. Restore prior state on exit. | Parity | O/main.js rebuildTrayMenu |
| SET-066 | Panel recovery | Restores panel modes. | Save prior modes in sibling panel-recovery.json before hiding panels. Follow LIFE-056 on restore. | Adapted | O/main.js syncPanelHideInGame |
| SET-067 | Fix FO76 cursor lock (Wayland) | Manual action writes Wine grabfullscreen=y and GrabPointer=Y in game prefix on click. | Keep explicit action outside settings storage. | Parity | O/main.js fixFo76CursorLock |
| SET-068 | cursorLockPrompted | N bool false. Set on first eligible notice. | Persist once per profile. | Parity | O/main.js maybePromptCursorLockFix |
| SET-069 | Debug logging (verbose) · debugLogging | N bool false. Enable verbose logs subject to launch overrides. | Keep redaction at every level. | Parity | O/overlay-core.js resolveLogLevel |
| SET-070 | Position · bounds.x, bounds.y | R signed logical integers, step 1, initially unset. On move/resize or quit. | Restore on a usable monitor. Persist expanded bounds only. | Parity | O/main.js persistBounds |
| SET-071 | collapsed | M bool false, expandedHeight initially 500. Idle collapse remembers full height. | Restart expanded. Never save collapsed or modal dimensions. | Parity | O/main.js persistBounds |
| SET-072 | userHidden | M bool false. Delete, tray Hide or /hide sets it. | Clear on explicit restore, eligible mention or game launch. | Parity | O/main.js toggleWindow |
| SET-073 | Selected main tab · lastSelectedMainId | M string empty. Kept across React remounts. | Reset on account change or restart. | Parity | C/ChatOverlay.tsx lastSelectedMainId |
| SET-074 | Selected subtab · lastSelectedSubId | Selection survives remount. | Use channel ID in session, apply default on restart. | Adapted | C/ChatOverlay.tsx lastSelectedSubId |
| SET-075 | Dismissed mentions | Saved dismissals. | Session-only local message handles. Persistent exact matching requires stable wire message IDs. | Adapted | C/ChatOverlay.tsx dismissedMentionIdsRef |
| SET-076 | onboarded | S bool false. Finish sets true. | Set only after successful replacement setup. Revalidate credentials at launch. | Adapted | O/src/onboarding-core.ts buildFinishPatch |
| SET-077 | Root keybindsResetVersion | Startup binding reset. | Retire marker. Use schema migration once. | Adapted | O/main.js KEYBIND_RESET_VERSION |
| SET-078 | Shell keybindsResetVersion | Restores blank bindings. | Preserve explicit unbinding on later loads. | Adapted | O/src/shell.ts loadShellSettings |
| SET-079 | Tab version | Validates layout. | Use file schema version. | Adapted | C/subtabPreferences.ts parseTabPreferences |
| SET-080 | Legacy tab owner | First account inherits tabs. | No cross-backend inheritance. | Dropped | C/useSubtabPreferences.ts migrationKey |
| SET-081 | mutedPartyIds | Discarded party mutes. | No legacy party IDs. | Dropped | O/src/shell-core.ts migrateGuildShellSettings |
| SET-082 | blockedUsers | Unused block list. | Do not migrate stale names. | Dropped | O/src/shell.ts DEFAULT_SHELL_SETTINGS |
| SET-083 | backgroundOpacity | Disabled dim layer. | Use windowOpacity only. | Dropped | O/src/shell.ts applyVisualLayers |
| SET-084 | installToken | Generated installation ID. | No installation credential. | Dropped | O/main.js loadState |
| SET-085 | username | Generated registration name. | Use selected account ID. | Dropped | O/main.js loadState |
| SET-086 | userRole | Controls tray eligibility. | No role contract. | Dropped | O/main.js startRelay |
| SET-087 | avatarUrl | Profile fallback. | No avatar contract. | Dropped | O/main.js startRelay |
| SET-088 | External key editor | External edits reload automatically. | Single settings.json. Support offline edits on next start. No second writable source. | Adapted | O/main.js parseKeybindsCfg |
| SET-089 | Escape | M fixed local key. Clears capture, dismisses popup or exits focused composer. | Handle innermost first. Without an open panel, any focused control blurs and focus returns to the game. Never grab globally. | Parity | O/src/main.tsx shouldExitTextEntryOnEscape |
| SET-090 | Collapse shortcut | No dedicated accelerator. Idle delay controls collapse. | Keep distinct from Delete and full manual hide. | Parity | O/src/shell.ts setCollapsed |
| SET-099 | Recent emoji · fcm-recent-emojis | L JSON string list, initially empty. Keeps 16 distinct tokens across launches. | Persist native selections and the emoji of sent messages per account. Apply [picker rules](../chat/chat-functionality.md#emoji-and-media) on load and change. | Adapted | C/EmojiPicker.tsx RECENT_EMOJI_STORAGE_KEY, saveRecentEmojiTokens |

## Onboarding

| ID | Feature | Existing behavior | New behavior | Disposition | Source |
| --- | --- | --- | --- | --- | --- |
| SET-091 | Provider step | Discord and Steam linking. | See [sign-in](#setup-gates). | Adapted | O/src/onboarding.ts buildStepDiscord |
| SET-092 | Theme step | Four live theme cards. | Optional bridge setup. Keep themes in Appearance. | Adapted | O/src/onboarding.ts buildStepTheme |
| SET-093 | Identity step | Optional player name. | Choose shortcuts and finish. | Adapted | O/src/onboarding.ts buildStepIdentity |
| SET-094 | Finish handoff | Saves setup before rename. | See [setup gates](#setup-gates). | Adapted | O/src/onboarding-core.ts runFinish |

## Account and keyboard state

| ID | Feature | Existing behavior | New behavior | Disposition | Source |
| --- | --- | --- | --- | --- | --- |
| SET-095 | Sign out · signedOut | FCM unlink returns to provider login. | Rust bool false. Save true immediately on sign-out. Suppress automatic sign-in until explicit sign-in. | Adapted | O/src/shell.ts buildSettingsPanel |
| SET-096 | Shortcut availability | Registration failures counted in logs. | Expose per-action active, suspended, unavailable or conflicting status in memory. | Adapted | O/main.js refreshShortcuts |
| SET-097 | Channel menu | Shift+F10 or ContextMenu on focused tab, Escape cancels. | Keep local. Drop commits reordering. | Parity | C/ChatOverlay.tsx F10 |
| SET-098 | Menu navigation | Arrow keys, Home and End in header actions and font picker. Escape closes. | Give focused controls priority over global commands. | Parity | C/OverlayHeaderControls.tsx onKeyDown and O/src/font-picker.ts createFontPicker |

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

## Electron import after the first release

The first release has no import. Later import must be explicit and must work even after setup. Read the selected Electron user-data directory without modifying it. Installed profiles use `Fallout Chat Mod` or legacy `Fallout ChatMod` under the Electron app-data root. Portable uses adjacent `FCMData`. Never migrate an entire profile or inspect browser databases.

| Electron source | Destination and transform |
| --- | --- |
| Root bounds, autoLaunch | window.bounds after monitor validation and desktop.autoLaunch where supported |
| settings.themeId, fontId, fontSize, windowOpacity, textOpacity, scanlineIntensity, showHints, showUnreadDots, showTimestamps, timestampFormat | Same keys in appearance. Use shell values because the React mirror normalizes scale and opacity. |
| settings.fadeWhenIdle, autoHideMode, idleCollapseSeconds | Same keys in window |
| settings.notifyKeywords, notifySoundEnabled, notifySoundVolume | Same keys in notifications |
| settings.keybinds or nonempty sibling keybinds.cfg | Prefer the file map. Map focus, toggle, clickThrough, prevChannel, nextChannel and settings directly. Offer guildChat to clanChat and goFo76 to goGlobal only after reviewing changed targets. Validate collisions and warnings. |
| settings.presets | Preserve slot index and binding. Convert x, y, w, h to preset bounds. Ignore incomplete geometry. |
| settings.kdePanelHideInGame, debugLogging | Same keys in desktop on applicable platforms |
| Everything else | Discard. In particular skip IDs, names, credentials, old flags, setup completion, migration markers, filters, unsupported features, mutes and renderer-only records. |

Use an allowlist, run the normal validators and show skipped fields by name only. Finish in one atomic write. Never run a legacy reset on imported shortcuts.

## Open questions

[OQ-SET-01 and default](../plan/open-questions.md).

## References

- [Protocol specification](../api/backend-api-spec.md) and reference notes on [keybinds](https://github.com/UNN-Devotek/FCM-Fallout-Chat-Mod/blob/22b24032333aa7d5d247210d861126e7c6f0f6a6/docs/overlay/keybinds.md), [header controls](https://github.com/UNN-Devotek/FCM-Fallout-Chat-Mod/blob/22b24032333aa7d5d247210d861126e7c6f0f6a6/docs/overlay/header-controls.md) and [subtabs](https://github.com/UNN-Devotek/FCM-Fallout-Chat-Mod/blob/22b24032333aa7d5d247210d861126e7c6f0f6a6/docs/overlay/subtab-customization-and-bridge-review.md).
- [Tauri 2.13.1 PathResolver](https://docs.rs/tauri/2.13.1/tauri/path/struct.PathResolver.html#method.app_config_dir).
- global-hotkey 0.8.0 [key parser](https://docs.rs/global-hotkey/0.8.0/src/global_hotkey/hotkey.rs.html) and [Windows registration](https://docs.rs/crate/global-hotkey/0.8.0/source/src/platform_impl/windows/mod.rs).
- [RegisterHotKey](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-registerhotkey), [XGrabKey](https://www.x.org/releases/current/doc/man/man3/XGrabKey.3.xhtml), [XWayland architecture](https://wayland.freedesktop.org/docs/html/ch05.html) and [Electron application paths](https://www.electronjs.org/docs/latest/api/app#appgetpathname).

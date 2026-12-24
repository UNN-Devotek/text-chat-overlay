# Feature parity

[Feature inventory](feature-inventory.md) defines each feature ID against [Fallout Chat Mod 1.4.5](https://github.com/UNN-Devotek/FCM-Fallout-Chat-Mod/tree/22b24032333aa7d5d247210d861126e7c6f0f6a6). This document groups the IDs and lists what follows later or is dropped. Where the old overlay and the [Text Chat protocol](../api/backend-api-spec.md) differ, the protocol applies. The HUD chat widget, the web dashboard and macOS are out of scope.

## Summary

| Domain | Parity | Adapted | Follow-up | Dropped | Total |
| --- | --- | --- | --- | --- | --- |
| [API](../api/backend-api-spec.md) | 0 | 3 | 0 | 0 | 3 |
| [AUTH](../auth/auth-and-token-storage.md) | 0 | 7 | 1 | 8 | 16 |
| [CHAT](../chat/chat-functionality.md) | 17 | 66 | 20 | 29 | 132 |
| [WIN](../overlay/window-and-rendering.md) | 32 | 21 | 0 | 0 | 53 |
| [LIFE](../overlay/game-lifecycle.md) | 20 | 26 | 2 | 8 | 56 |
| [SET](../settings/settings-reference.md) | 36 | 33 | 2 | 28 | 99 |
| [BRG](../bridge/server-bridge.md) | 3 | 17 | 0 | 3 | 23 |
| [BLD](../build/build-and-packaging.md), [publishing](../build/publishing.md) | 2 | 21 | 1 | 1 | 25 |
| **Total** | 110 | 194 | 26 | 77 | 407 |

**Parity** works as before. **Adapted** does the same job another way. **Follow-up** needs a backend change. **Dropped** is not built. [Performance](performance-comparison.md) uses workloads, not IDs.

## Status

Seen in the game on both [test systems](implementation-plan.md#test-systems): the overlay over the running game, typing and sending, Global messages and whispers in both directions, playback after a reconnect, and the bridge mod on Windows and Linux. Not yet seen: Party and Local between both systems, installed packages, the performance sessions, and signing and publishing. The open trials are in the [task list](task-list.md), and [parity acceptance](acceptance.md#parity) defines the checks.

## Features in the first release

### Startup and accounts

- Sign-in through the in-game mod: AUTH-001
- Account and game folder: SET-011, SET-012, SET-091, SET-092
- First-run shortcuts and completion: SET-093, SET-094, SET-076, LIFE-027, LIFE-028
- Returning player, switch account, sign out: AUTH-013, AUTH-012, AUTH-010, SET-095
- Sign-in status and recovery: AUTH-011, AUTH-015, AUTH-016

### Launch and visibility

- Login launch, Windows portable startup, login controls: LIFE-001, LIFE-002, LIFE-003, SET-061, LIFE-034
- Initial visibility, second launch: LIFE-004, LIFE-007, LIFE-008
- Game detection (Windows, Flatpak Steam, Proton): LIFE-009, LIFE-010, LIFE-012, LIFE-011
- Game start and exit: LIFE-013, LIFE-017, LIFE-018
- Foreground checks, Alt+Tab: LIFE-014, WIN-008, LIFE-015, LIFE-016
- Passive and active show, notice when the game is absent: WIN-005, WIN-006, LIFE-020
- Hide to tray and /hide, restore and toggle: WIN-007, LIFE-019, SET-072, WIN-009, LIFE-021, SET-014
- Reveal for mentions: LIFE-023

### Window and input

- Startup controls, transparent surface, task switching: WIN-053, WIN-001, WIN-002
- Restacking, stacking level, Linux workspaces, repaint: WIN-017, WIN-018, WIN-003, WIN-004, WIN-019
- Composer focus, Insert and Escape: WIN-015, LIFE-022, SET-013, SET-089
- Native focus transfer and cursor recovery: WIN-014, WIN-016
- Shortcut activation, channel cycling, direct shortcuts, registration and conflicts: LIFE-024, SET-015, SET-016, SET-017, SET-018, SET-019, SET-096
- Focus and modal mouse capture, native hover regions: WIN-010, WIN-013, WIN-012
- Manual click-through and feedback, hover controls: WIN-011, SET-020, SET-062, LIFE-032, SET-063, LIFE-033
- Input context menu: WIN-040
- Drag, lock, resize handles, size limits: WIN-020, WIN-021, WIN-022, WIN-023
- Placement, saved bounds, monitor changes: WIN-024, WIN-025, SET-070, WIN-029
- Numeric dimensions, position presets, modal sizing: WIN-027, SET-027, SET-028, SET-026, WIN-026, SET-025, WIN-028
- Windowed and validated borderless play: WIN-041

### Linux desktop

- Display backend, X11, Hyprland: WIN-042, WIN-047, WIN-046
- KDE rule and stacking: WIN-044, WIN-043
- Other Wayland compositors, limited to best-effort XWayland stacking: WIN-048
- Gamescope warnings, input-grab guidance: WIN-049, LIFE-055
- Panel controls, hiding and crash recovery: SET-065, LIFE-036, WIN-045, SET-066, LIFE-056
- Cursor prompt, repair, notice and manual action: WIN-050, WIN-051, SET-067, SET-068, LIFE-029

### Appearance and preferences

- Idle timing, collapse and full hide, hide animation and wake: WIN-030, SET-039, SET-042, WIN-031, WIN-032, SET-040, SET-071, SET-090, WIN-033, WIN-034
- Theme, font, chat scale: SET-032, SET-033, WIN-052, SET-037
- Background and text opacity, scanlines and effects: WIN-035, SET-034, WIN-036, SET-035, WIN-037, WIN-038, WIN-039, SET-036
- Reset defaults, keyboard menu navigation: SET-052, SET-098
- Key migration and offline editing: LIFE-006, SET-077, SET-078, SET-088

### Connection and channels

- Connection demand, status and header actions: LIFE-041, CHAT-020
- Reconnect, missed-message notice, playback, session continuity, four-field playback check: API-001, CHAT-049, API-002, CHAT-051, CHAT-053, API-003
- Tabs, channel selection, reorder, reset layout, stored order and layout version: SET-073, CHAT-001, CHAT-002, SET-074, CHAT-005, CHAT-008, SET-056, SET-097, SET-053, SET-079
- Hide and restore tabs, visibility settings and filters: CHAT-006, SET-054, SET-058
- Default destination, channel navigation, combined feed: CHAT-007, SET-055, CHAT-009, CHAT-010, CHAT-003
- Channel labels and colors, clan chat: CHAT-004, CHAT-011, SET-057, CHAT-096
- Delivered Discord rows, with Discord content limited to body text and links: CHAT-018, CHAT-019

### Feed and notifications

- Scroll following, render window, wrapping: CHAT-055, CHAT-054, CHAT-057
- Timestamps: SET-043, SET-044, CHAT-056
- Safe text, breaks and links, names and tags: CHAT-134, CHAT-058
- Unread dots: CHAT-026, SET-031
- Mentions and keywords: CHAT-027, CHAT-032, CHAT-033, SET-075, CHAT-028, SET-022
- Sound and volume: CHAT-029, SET-023, SET-024
- Activity and automatic reveal, system messages and notices: CHAT-030, CHAT-031, CHAT-050

### Composer and commands

- Text editing, drafts, character counter: CHAT-039, CHAT-041, CHAT-040
- Return to game except after whispers: CHAT-042
- Plain-text reply, message menu, copy body or sender: CHAT-036, CHAT-037, CHAT-038
- Recent sender completion, player search limited to recent senders and exact typed names: CHAT-034, CHAT-035
- Suggestions, command help, public shortcuts, command submission: CHAT-043, CHAT-127, CHAT-128, CHAT-129
- Command catalog, limited to local list and pass-through for other commands: CHAT-044
- Offline queue for Global, Trade and Event, header count (`<n> queued`): CHAT-045, CHAT-135
- Draft retention and delivery warning, rate feedback: CHAT-046, CHAT-047
- Echo matching, limited to temporary hint only: CHAT-132
- Binding hints and local version: CHAT-063, SET-038

### Whispers

- Inbox, local read state, conversations: CHAT-064, CHAT-067, CHAT-065, CHAT-066
- Shortcuts, quick reply, peer by name: CHAT-069, CHAT-070, CHAT-133

### Media and information

- Emoji picker, recent emoji by account, custom emoji limited to text tokens: CHAT-071, CHAT-072, SET-099, CHAT-073
- External links, embeds and sharing limited to body text and ordinary links: CHAT-075, CHAT-080, CHAT-088
- Browser pages (wiki, CAMP database, Bethesda status, NukaCrypt, Minerva): CHAT-081, CHAT-082, CHAT-083, CHAT-084, CHAT-085, CHAT-086, CHAT-087
- Event calls without player counts: CHAT-091

### Safety and moderation

- Local ignore, account blocking limited to per-account local ignore by sender name: CHAT-113, CHAT-114, SET-021

### Game bridge

- Bridge mod and distribution: BRG-001, BLD-020
- Export discovery (Proton, Windows): BRG-003, BRG-002
- ZFE and xScal, loading and HUD replacement: BRG-004, BRG-005, BRG-008
- Reader recovery, order of files and expiry, local bridge status: BRG-006, BRG-007, BRG-009, BRG-010, BRG-015
- Server shortcut `/s`, room and sending: CHAT-130, BRG-011, BRG-012, CHAT-015
- Party and Local sending: BRG-013, CHAT-017, BRG-014, CHAT-016
- Session transcript, game channel rows and playback: BRG-018, CHAT-014, BRG-016, BRG-017
- Send errors and draft retention: BRG-023
- Locally observed player count and names: CHAT-022, SET-030, BRG-019, CHAT-023

### Tray, maintenance and diagnostics

- Tray fallback and identity: LIFE-031, LIFE-030
- Linux fixes menu: LIFE-035
- Quit and shutdown: LIFE-039, LIFE-040
- Logging (verbose mode, folder, rotation, output, levels): LIFE-037, LIFE-038, SET-069, LIFE-047, LIFE-046, LIFE-048
- Redaction and crash diagnostics: LIFE-049, LIFE-050
- Local profiling in perf-probes builds: LIFE-051

### Distribution

- Windows installation and coexistence, portable: BLD-001, BLD-019, BLD-002
- Linux AppImage, Debian package: BLD-003, BLD-004
- Website and Nexus archives: BLD-005, BLD-006, BLD-007, BLD-008, BLD-009, BLD-010, BLD-011
- Install scripts (Windows, Linux Prod) need a published index, Linux removal script: BLD-012, BLD-013, BLD-014
- Dev and test packages: BLD-015, BLD-017, BLD-018
- Signed releases, Nexus publishing, Discord announcement, release configuration: BLD-022, BLD-023, BLD-024, BLD-025

## What changes with the new backend

- Players register once in the in-game Text Chat mod. The overlay uses that account.
- Local, Party and Server show what the relay delivers. Sending there needs the [bridge mod](../bridge/server-bridge.md#overlay-state-and-send-rule). Names and count come from the player's own game. There are no online totals.
- Shortcuts, help and lookups run in the overlay. Other [slash commands](../chat/chat-functionality.md#command-routing) go to the relay unchanged.
- Only Global, Trade and Event queue while offline. Silence never confirms [delivery](../chat/chat-functionality.md#send-lifecycle).
- Playback resumes after the last [message](../chat/chat-functionality.md#receive-lifecycle). There is no older history. Whisper threads and read counts stay on this device.
- Ignoring works locally by sender name. Names and tags give no authority.

## Follow-up features by change

Each request needs the backend author to adopt a contract.

| Request | Features | IDs | Needed from the relay | Until then |
| --- | --- | --- | --- | --- |
| BR-01 | Clan membership, creation, joining, applications, invitations, roster, ranks, profile, recruitment, message of the day, leaving and disbanding | CHAT-098, CHAT-099, CHAT-100, CHAT-101, CHAT-102, CHAT-103, CHAT-104, CHAT-105, CHAT-106, CHAT-107, CHAT-108 | Documented commands and responses | Typed commands are forwarded. No help or management views |
| BR-02 | Kick, mute and player reports | CHAT-117, CHAT-118, CHAT-123 | Documented commands and response formats | As BR-01 |
| BR-03 | Message editing and deletion | CHAT-115, CHAT-116 | Stable message and author IDs, authorization of edits and moderator deletions, results, and broadcast revisions or removals | The delivered text stays |
| BR-04 | Enforcement notices | CHAT-120 | Sanction details through Alert or a dedicated event | A sanction is never inferred |
| BR-05 | Release alert and version dot | LIFE-043, LIFE-044, BLD-021 | Approved release metadata on the existing socket. The project owner must approve a download listing | No notice or dot |
| BR-06 | Public name changes | AUTH-009, SET-002 | Authenticated rename and conflict response | The account ID shows |
| BR-07 | Profile changes on earlier rows | CHAT-059 | Authorized identity changes with stable sender ID and replacement display fields | The delivered name stays |
| BR-08 | Dynamic limits | CHAT-131 | Versioned `config` keys for each channel's limit, counting unit and reset | Fixed limits |
| BR-09 | Typing indicator | CHAT-025, SET-041 | Scoped typing updates to peers with sender, stop and expiry | No indicator |

Stable message IDs (BR-03) would also make playback matching and mention dismissal exact (API-003, CHAT-053, SET-075).

### Moderation in the reference overlay

Base for BR-02 and BR-04.

- Owners, admins and moderators can moderate. Only owners and admins control profiles and global HUD suppression.
- Mutes last 1-43,200 minutes. Presets are 1, 6 and 24 hours and 3, 7 and 30 days.
- Categories are Harassment, HateSpeech, Spam, Cheating, NSFW, Threats, Doxxing and Other.
- The reason is public, at most 500 characters.

The client must never derive roles from tags or publish a moderation reason as ordinary chat. No open moderation directory or searchable archive is specified.

### Settings import from the Electron overlay

Not built. A later import must be explicit and work after setup. It reads the chosen Electron user-data directory and never changes it: `Fallout Chat Mod` or legacy `Fallout ChatMod` under the app-data root (installed), or the adjacent `FCMData` (portable). It never migrates a whole profile or reads browser databases.

| Electron source | Destination and transform |
| --- | --- |
| Root bounds, autoLaunch | window.bounds after monitor validation, and desktop.autoLaunch where supported |
| settings.themeId, fontId, fontSize, windowOpacity, textOpacity, scanlineIntensity, showHints, showUnreadDots, showTimestamps, timestampFormat | Same keys in appearance. Use shell values: the React mirror normalizes scale and opacity. |
| settings.fadeWhenIdle, autoHideMode, idleCollapseSeconds | Same keys in window |
| settings.notifyKeywords, notifySoundEnabled, notifySoundVolume | Same keys in notifications |
| settings.keybinds or a nonempty sibling keybinds.cfg | Prefer the file map. Map focus, toggle, clickThrough, prevChannel, nextChannel and settings directly. Offer guildChat to clanChat and goFo76 to goGlobal only after the player reviews the changed targets. Validate collisions and warnings. |
| settings.presets | Keep slot index and binding. Convert x, y, w, h to preset bounds. Ignore incomplete geometry. |
| settings.kdePanelHideInGame, debugLogging | Same keys in desktop on applicable platforms |
| Everything else | Discard: IDs, names, credentials, old flags, setup completion, migration markers, filters, unsupported features, mutes and renderer-only records. |

Use an allowlist and the normal validators. Show skipped fields by name only. Finish in one atomic write. Never run a legacy reset on imported shortcuts.

## Dropped features by reason

| Dropped | Why | IDs |
| --- | --- | --- |
| Raid and Infest channels, online totals, public clan directory | The protocol excludes them | CHAT-012, CHAT-013, CHAT-021, CHAT-097, SET-029 |
| Older remote history, cross-device whisper inbox and receipts, slow-mode countdown | The author excludes long-term history and advises against local rate tracking | CHAT-052, CHAT-068, CHAT-048 |
| Steam sign-in, provider linking, installation credentials, membership gate | The Text Chat service supplies identity | AUTH-002, AUTH-003, AUTH-004, AUTH-005, AUTH-006, AUTH-014, SET-001, SET-004, SET-005, SET-006, SET-007, SET-008, SET-009, SET-010, SET-084 |
| Profile fields, avatar, privileged and force-visible modes | The account ID replaces them. The relay confirms no roles | SET-003, SET-085, SET-086, SET-087, LIFE-025, LIFE-026, SET-064 |
| QA login, test identities, version lock, service selector | Dev and Prod builds replace them | AUTH-007, AUTH-008, LIFE-045, LIFE-054, BLD-016 |
| Supporter stars, name animation, appearance editor, cosmetic settings | Text Chat sends only a tag and colors | CHAT-060, CHAT-061, CHAT-062, SET-045, SET-046, SET-047, SET-048, SET-049, SET-050, SET-051 |
| GIF search, HUD browser requests, game presence message | No search provider. The protocol has no message for the others | CHAT-074, CHAT-076, LIFE-042 |
| Scheduled events, Discord attendance, giveaways, clan leadership claim, admin and staff feeds, room mutes, staff tools (ban form, event suppression, moderator profiles, bug and report alerts, staff applications) | They depend on FCM services, presence or staff | CHAT-089, CHAT-090, CHAT-092, CHAT-093, CHAT-094, CHAT-095, CHAT-109, CHAT-024, CHAT-110, CHAT-111, CHAT-112, SET-059, SET-060, CHAT-119, CHAT-121, CHAT-122, CHAT-124, CHAT-125, CHAT-126 |
| Native pairing, nameplates, device leases | They depend on FCM transport | BRG-020, BRG-021, BRG-022 |
| Old profile import, tab ownership, party IDs, stale block names, duplicate background setting | The new overlay has its own profile. Window opacity replaces the background setting | LIFE-005, SET-080, SET-081, SET-082, SET-083 |
| Electron capture harness and Chromium switches | They do not apply to the system webview | LIFE-052, LIFE-053 |

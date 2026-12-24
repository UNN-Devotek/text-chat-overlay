# Feature parity

This is the list of everything the new overlay must do, compared with [Fallout Chat Mod 1.4.5](https://github.com/UNN-Devotek/FCM-Fallout-Chat-Mod/tree/22b24032333aa7d5d247210d861126e7c6f0f6a6) on Windows and Linux x64. The linked documents define each ID, except the BRG IDs, which this document defines. Where the old overlay and the [Text Chat protocol](../api/backend-api-spec.md) conflict, the protocol applies.

Out of scope are the standalone HUD chat widget, the web dashboard and macOS.

## Summary

| Domain | Parity | Adapted | Follow-up | Dropped | Total |
| --- | --- | --- | --- | --- | --- |
| [API](../api/backend-api-spec.md) | 0 | 3 | 0 | 0 | 3 |
| [AUTH](../auth/auth-and-token-storage.md) | 0 | 7 | 1 | 8 | 16 |
| [CHAT](../chat/chat-functionality.md) | 17 | 66 | 20 | 29 | 132 |
| [WIN](../overlay/window-and-rendering.md) | 32 | 21 | 0 | 0 | 53 |
| [LIFE](../overlay/game-lifecycle.md) | 20 | 26 | 2 | 8 | 56 |
| [SET](../settings/settings-reference.md) | 36 | 33 | 2 | 28 | 99 |
| [BRG](../bridge/server-bridge.md) | 4 | 16 | 0 | 3 | 23 |
| [BLD](../build/build-and-packaging.md), [publishing](../build/publishing.md) | 2 | 21 | 1 | 1 | 25 |
| **Total** | 111 | 193 | 26 | 77 | 407 |

- **Parity** works as before. **Adapted** does the same job in a different way.
- **Follow-up** needs a backend change and ships after the first release. **Dropped** is not built.
- One feature can span several IDs. [Performance](performance-comparison.md) has workloads instead of IDs.

## Features in the first release

Nothing has been verified at runtime yet. Only the [test systems](implementation-plan.md#test-systems) provide that evidence.

### Startup and accounts

| Feature | IDs |
| --- | --- |
| Sign-in through the in-game mod | AUTH-001 |
| Account selection and game folder | SET-011, SET-012, SET-091, SET-092 |
| First-run shortcuts and completion | SET-093, SET-094, SET-076, LIFE-027, LIFE-028 |
| Returning player | AUTH-013 |
| Sign-in status and recovery | AUTH-011, AUTH-015, AUTH-016 |
| Switch account | AUTH-012 |
| Sign out | AUTH-010, SET-095 |

### Launch and visibility

| Feature | IDs |
| --- | --- |
| Windows login launch | LIFE-001 |
| Linux login, Windows portable startup and login controls | LIFE-002, LIFE-003, SET-061, LIFE-034 |
| Initial visibility | LIFE-004 |
| Second launch | LIFE-007, LIFE-008 |
| Windows game detection | LIFE-009, LIFE-010 |
| Flatpak Steam detection | LIFE-012 |
| Proton process detection | LIFE-011 |
| Game start and exit | LIFE-013, LIFE-017, LIFE-018 |
| Linux foreground and Alt+Tab | LIFE-015, LIFE-016 |
| Windows foreground and visibility checks | LIFE-014, WIN-008 |
| Passive and active show | WIN-005, WIN-006 |
| Notice when the game is absent | LIFE-020 |
| Hide to tray and /hide | WIN-007, LIFE-019, SET-072 |
| Restore and toggle | WIN-009, LIFE-021, SET-014 |
| Reveal for mentions | LIFE-023 |

### Window and input

| Feature | IDs |
| --- | --- |
| Startup controls | WIN-053 |
| Transparent surface and task switching | WIN-001, WIN-002 |
| Restacking | WIN-017, WIN-018 |
| Stacking level and Linux workspaces | WIN-003, WIN-004 |
| Repaint | WIN-019 |
| Composer focus, Insert and Escape | WIN-015, LIFE-022, SET-013, SET-089 |
| Native focus transfer and cursor recovery | WIN-014, WIN-016 |
| Shortcut activation and settings | LIFE-024, SET-015 |
| Channel cycling and direct shortcuts | SET-016, SET-017, SET-018, SET-019 |
| Shortcut registration and conflicts | SET-096 |
| Focus and modal mouse capture | WIN-010, WIN-013 |
| Manual click-through and feedback | WIN-011, SET-020, SET-062, LIFE-032 |
| Hover controls | SET-063, LIFE-033 |
| Native hover regions | WIN-012 |
| Input context menu | WIN-040 |
| Drag and lock size | WIN-020, WIN-021 |
| Resize handles | WIN-022 |
| Size limits | WIN-023 |
| Placement and saved bounds | WIN-024, WIN-025, SET-070 |
| Monitor changes | WIN-029 |
| Numeric dimensions | WIN-027, SET-027, SET-028 |
| Save position presets | SET-026 |
| Recall presets and clear shortcuts | WIN-026, SET-025 |
| Modal sizing | WIN-028 |
| Windowed and validated borderless play | WIN-041 |

### Linux desktop

| Feature | IDs |
| --- | --- |
| Display backend | WIN-042 |
| Manual KDE rule | WIN-044 |
| KDE stacking | WIN-043 |
| Panel controls | SET-065, LIFE-036 |
| Panel hiding and crash recovery | WIN-045, SET-066, LIFE-056 |
| Hyprland | WIN-046 |
| X11 | WIN-047 |
| Other Wayland compositors, limited to best-effort XWayland stacking | WIN-048 |
| Gamescope warnings | WIN-049 |
| Desktop guidance for input grabs | LIFE-055 |
| Cursor prompt and repair | WIN-050, WIN-051, SET-067, SET-068 |
| Cursor notice and manual action | LIFE-029 |

### Appearance and preferences

| Feature | IDs |
| --- | --- |
| Idle timing | WIN-030, SET-039, SET-042 |
| Collapse and full hide | WIN-031, WIN-032, SET-040, SET-071, SET-090 |
| Hide animation and wake | WIN-033, WIN-034 |
| Theme and font | SET-032, SET-033 |
| Chat scale | WIN-052, SET-037 |
| Background opacity | WIN-035, SET-034 |
| Text opacity | WIN-036, SET-035 |
| Scanlines and effects | WIN-037, WIN-038, WIN-039, SET-036 |
| Reset defaults | SET-052 |
| Keyboard menu navigation | SET-098 |
| Key migration and offline editing | LIFE-006, SET-077, SET-078, SET-088 |

### Connection and channels

| Feature | IDs |
| --- | --- |
| Connection demand | LIFE-041 |
| Connection status and header actions | CHAT-020 |
| Reconnect and missed-message notice | API-001, CHAT-049 |
| Playback and session continuity | API-002, CHAT-051, CHAT-053 |
| Four-field playback check | API-003 |
| Main tab selection | SET-073 |
| Tabs and session channel selection | CHAT-001, CHAT-002, SET-074 |
| Reorder and reset layout | CHAT-005, CHAT-008, SET-056, SET-097 |
| Stored channel order and layout version | SET-053, SET-079 |
| Hide and restore tabs | CHAT-006 |
| Visibility settings and filters | SET-054, SET-058 |
| Default destination | CHAT-007, SET-055 |
| Channel navigation | CHAT-009, CHAT-010 |
| Combined feed | CHAT-003 |
| Channel labels and colors | CHAT-004, CHAT-011, SET-057 |
| Clan chat | CHAT-096 |
| Delivered Discord rows | CHAT-018 |
| Discord content, limited to body text and links | CHAT-019 |

### Feed and notifications

| Feature | IDs |
| --- | --- |
| Scroll following | CHAT-055 |
| Render window | CHAT-054 |
| Timestamp controls | SET-043, SET-044 |
| Local timestamps | CHAT-056 |
| Wrapping | CHAT-057 |
| Safe text, breaks and links | CHAT-134 |
| Names and tags | CHAT-058 |
| Unread dots | CHAT-026, SET-031 |
| Mention detection and navigation | CHAT-027, CHAT-032, CHAT-033, SET-075 |
| Keyword matching | CHAT-028 |
| Keyword settings | SET-022 |
| Sound and volume | CHAT-029, SET-023, SET-024 |
| Activity and automatic reveal | CHAT-030, CHAT-031 |
| System messages and notices | CHAT-050 |

### Composer and commands

| Feature | IDs |
| --- | --- |
| Text editing and drafts | CHAT-039, CHAT-041 |
| Character counter | CHAT-040 |
| Return to game except after whispers | CHAT-042 |
| Plain-text reply | CHAT-036 |
| Recent sender completion | CHAT-034 |
| Player search, limited to recent senders and exact typed names | CHAT-035 |
| Message menu | CHAT-037 |
| Copy body or sender | CHAT-038 |
| Suggestions and command help | CHAT-043, CHAT-127 |
| Public shortcuts and command submission | CHAT-128, CHAT-129 |
| Command catalog, limited to local list and pass-through for other commands | CHAT-044 |
| Offline queue for Global, Trade and Event | CHAT-045 |
| Offline header count (`<n> queued`) | CHAT-135 |
| Draft retention and delivery warning | CHAT-046 |
| Echo matching, limited to temporary hint only | CHAT-132 |
| Rate feedback | CHAT-047 |
| Binding hints and local version | CHAT-063, SET-038 |

### Whispers

| Feature | IDs |
| --- | --- |
| Inbox and local read state | CHAT-064, CHAT-067 |
| Start and view conversations | CHAT-065, CHAT-066 |
| Whisper shortcuts and quick reply | CHAT-069, CHAT-070 |
| Whisper peer by name | CHAT-133 |

### Media and information

| Feature | IDs |
| --- | --- |
| Emoji picker | CHAT-071 |
| Recent emoji by account | CHAT-072, SET-099 |
| Custom emoji, limited to text tokens | CHAT-073 |
| External links | CHAT-075 |
| Embeds and sharing, limited to body text and ordinary links | CHAT-080, CHAT-088 |
| Wiki in browser and article links | CHAT-081, CHAT-082, CHAT-083 |
| CAMP database in browser | CHAT-084 |
| Bethesda status page | CHAT-085 |
| NukaCrypt in browser | CHAT-086 |
| Minerva page in browser | CHAT-087 |
| Event calls without player counts | CHAT-091 |

### Safety and moderation

| Feature | IDs |
| --- | --- |
| Local ignore | CHAT-113 |
| Account blocking, limited to per-account local ignore by sender name | CHAT-114, SET-021 |

### Game bridge

| Feature | IDs |
| --- | --- |
| Bridge mod and distribution | BRG-001, BLD-020 |
| Proton export discovery | BRG-003 |
| Windows export discovery | BRG-002 |
| ZFE and xScal | BRG-004, BRG-005 |
| Loading and HUD handoff | BRG-008 |
| Reader recovery, conflicts and expiry | BRG-006, BRG-007, BRG-009, BRG-010 |
| Local bridge status | BRG-015 |
| Server shortcut `/s` | CHAT-130 |
| Server room and sending | BRG-011, BRG-012, CHAT-015 |
| Party sending | BRG-013, CHAT-017 |
| Local sending | BRG-014, CHAT-016 |
| Session transcript | BRG-018 |
| Game channel rows and playback | CHAT-014, BRG-016, BRG-017 |
| Send errors and draft retention | BRG-023 |
| Pin locally observed player count | CHAT-022, SET-030 |
| Local player count | BRG-019 |
| Locally observed names | CHAT-023 |

### Tray, maintenance and diagnostics

| Feature | IDs |
| --- | --- |
| Tray fallback | LIFE-031 |
| Tray identity | LIFE-030 |
| Linux fixes menu | LIFE-035 |
| Verbose logging and log folder | LIFE-037, LIFE-038, SET-069 |
| Quit and shutdown | LIFE-039, LIFE-040 |
| Log rotation | LIFE-047 |
| Log output and levels | LIFE-046, LIFE-048 |
| Redaction and crash diagnostics | LIFE-049, LIFE-050 |
| Local profiling in perf-probes builds | LIFE-051 |

### Distribution

| Feature | IDs |
| --- | --- |
| Windows installation and coexistence | BLD-001, BLD-019 |
| Windows portable | BLD-002 |
| Linux AppImage | BLD-003 |
| Debian package | BLD-004 |
| Website archives | BLD-005, BLD-006, BLD-007 |
| Nexus archives | BLD-008, BLD-009, BLD-010, BLD-011 |
| Windows install script, installation requires a published index | BLD-012 |
| Linux removal script | BLD-014 |
| Linux Prod install script, installation requires a published index | BLD-013 |
| Dev and test packages | BLD-015, BLD-017, BLD-018 |
| Signed releases | BLD-022 |
| Publishing to Nexus Mods | BLD-023 |
| Discord release announcement | BLD-024 |
| Release configuration by environment variables | BLD-025 |

## What changes with the new backend

| Area | Change | Rules |
| --- | --- | --- |
| Identity | Players register once through the in-game Text Chat mod instead of FCM. The overlay uses that account | [Authentication](../auth/auth-and-token-storage.md) |
| Game channels | Local, Party and Server always show what the relay delivers. Sending there needs the bridge mod | [Bridge](../bridge/server-bridge.md#overlay-state-and-send-rule) |
| Players | Names and count come from the player's own game. No online totals | [Bridge](../bridge/server-bridge.md#overlay-state-and-send-rule) |
| Commands | Shortcuts, help and lookups run in the overlay. Every other slash command goes to the relay unchanged | [Chat](../chat/chat-functionality.md#command-routing) |
| Sending | Only Global, Trade and Event queue while offline. Silence never confirms delivery | [Chat](../chat/chat-functionality.md#send-lifecycle) |
| Receiving | Playback resumes after the last message. No older history | [Chat](../chat/chat-functionality.md#receive-lifecycle) |
| Whispers | Threads and read counts exist only on this device | [Chat](../chat/chat-functionality.md#whispers) |
| Safety | Ignoring works locally by sender name. Names and tags give no authority | [Chat](../chat/chat-functionality.md#attention-and-ignore-rules) |

## Follow-up features by change

Add these after the first release, in this order, once the backend author adopts the contract.

| Request | Features | IDs | Needed from the relay | Until then |
| --- | --- | --- | --- | --- |
| BR-01 | Clan membership, creation, joining, applications, invitations, roster, ranks, profile, recruitment, message of the day, leaving and disbanding | CHAT-098, CHAT-099, CHAT-100, CHAT-101, CHAT-102, CHAT-103, CHAT-104, CHAT-105, CHAT-106, CHAT-107, CHAT-108 | Documented commands and responses for each | Forward typed commands. No help or management views |
| BR-02 | Kick, mute and player reports | CHAT-117, CHAT-118, CHAT-123 | Documented commands and response formats | As BR-01 |
| BR-03 | Message editing and deletion | CHAT-115, CHAT-116 | Stable message and author IDs, authorization of edits and moderator deletions, results, and broadcast revisions or removals | Keep the delivered text |
| BR-04 | Enforcement notices | CHAT-120 | Sanction details through Alert or a dedicated event | Never infer a sanction |
| BR-05 | Release alert and version dot | LIFE-043, LIFE-044, BLD-021 | Approved release metadata on the existing socket. The project owner must approve a download listing | No notice or dot |
| BR-06 | Public name changes | AUTH-009, SET-002 | Authenticated rename and conflict response | Show the account ID |
| BR-07 | Profile changes on earlier rows | CHAT-059 | Authorized identity changes with stable sender ID and replacement display fields | Keep the delivered name |
| BR-08 | Dynamic limits | CHAT-131 | Versioned `config` keys for each channel's limit, counting unit and reset | Fixed limits |
| BR-09 | Typing indicator | CHAT-025, SET-041 | Scoped typing updates to peers with sender, stop and expiry | No indicator |

The stable message IDs of BR-03 would also make playback matching and mention dismissal exact (API-003, CHAT-053, SET-075).

### Moderation in the reference overlay

Base for BR-02 and BR-04.

In `ChatOverlay.tsx` (`MUTE_PRESETS` and `MuteModal`)

- Owners, admins and moderators can moderate. Only owners and admins control profiles and global HUD suppression.
- Mutes last 1–43,200 minutes with presets of 1, 6 or 24 hours and 3, 7 or 30 days.
- Categories are Harassment, HateSpeech, Spam, Cheating, NSFW, Threats, Doxxing and Other.
- The reason is public and limited to 500 characters.

The new client must never derive roles from tags or publish a moderation reason as ordinary chat. No open moderation directory or long-term searchable archive is specified.

### Settings import from the Electron overlay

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

## Dropped features by reason

| Dropped | Why | IDs |
| --- | --- | --- |
| Raid and Infest channels, online totals, public clan directory | The protocol excludes them | CHAT-012, CHAT-013, CHAT-021, CHAT-097, SET-029 |
| Older remote history, cross-device whisper inbox and receipts, slow-mode countdown | The author excludes long-term history and advises against local rate tracking | CHAT-052, CHAT-068, CHAT-048 |
| Steam sign-in, provider linking, installation credentials, membership gate | The Text Chat service supplies identity | AUTH-002, AUTH-003, AUTH-004, AUTH-005, AUTH-006, AUTH-014, SET-001, SET-004, SET-005, SET-006, SET-007, SET-008, SET-009, SET-010, SET-084 |
| Profile fields, avatar, privileged and force-visible modes | The account ID replaces them, and the relay confirms no roles | SET-003, SET-085, SET-086, SET-087, LIFE-025, LIFE-026, SET-064 |
| QA login, test identities, version lock, service selector | FCM only. Dev and Prod builds replace them | AUTH-007, AUTH-008, LIFE-045, LIFE-054, BLD-016 |
| Supporter stars, name animation, appearance editor, cosmetic settings | FCM supplies them. Text Chat sends only a tag and colors | CHAT-060, CHAT-061, CHAT-062, SET-045, SET-046, SET-047, SET-048, SET-049, SET-050, SET-051 |
| GIF search | No search provider is available | CHAT-074 |
| HUD browser requests, game presence message | The protocol has no message for them | CHAT-076, LIFE-042 |
| Scheduled events, Discord attendance, giveaways, clan leadership claim | Depend on FCM services | CHAT-089, CHAT-090, CHAT-092, CHAT-093, CHAT-094, CHAT-095, CHAT-109 |
| Admin feed, cross-clan and cross-room staff feeds, room mutes | Depend on FCM presence and multi-room moderation | CHAT-024, CHAT-110, CHAT-111, CHAT-112, SET-059, SET-060 |
| Ban form, event suppression, moderator profiles, bug reports, report alerts, staff applications | Belong to FCM staff | CHAT-119, CHAT-121, CHAT-122, CHAT-124, CHAT-125, CHAT-126 |
| Native pairing, nameplates, device leases | Depend on FCM transport | BRG-020, BRG-021, BRG-022 |
| Old profile import, tab ownership, party IDs, stale block names | The new overlay has its own profile | LIFE-005, SET-080, SET-081, SET-082 |
| Duplicate background setting | Window opacity replaces it | SET-083 |
| Electron capture harness and Chromium switches | Do not apply to the system webview | LIFE-052, LIFE-053 |

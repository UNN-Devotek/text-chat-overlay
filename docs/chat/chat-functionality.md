# Chat functionality

The [backend contract](../api/backend-api-spec.md) owns the wire format. Rust owns the authenticated socket. The webview receives display state and submits typed intents. The dashboard LiveFeed, public polling, website settings and standalone HUD controls are out of scope.

## Feature inventory

`O/` means `cross-platform-overlay/`, `C/` means `admin-dashboard/src/features/chat/`. Rows describe the shell unless marked HUD. Omit unsupported controls. Explain unavailable routes locally.

### Channels and status

| ID | Feature | Existing behavior | New behavior | Disposition | Source |
| --- | --- | --- | --- | --- | --- |
| CHAT-001 | Main tabs | Two-row cutout, Fallout 76, Guild and PM. Selection survives remount. | Keep geometry, rename Guild to Clan, restore within account. | Adapted | `C/ChatOverlay.tsx` · `renderMainTab` |
| CHAT-002 | Sub-tabs | Public tabs include Raids, Infests and conditional Server. | Use [channel model](#channel-model). No hierarchy request. | Adapted | `C/ChatOverlay.tsx` · `mainChannels` |
| CHAT-003 | Combined feed | General combines channels. Parent opens separately. | Use Global and a read-only parent. | Adapted | `C/ChatOverlay.tsx` · `visibleMessages` |
| CHAT-004 | Channel labels | Click a chip to filter. | Open its visible destination, including Clan. | Adapted | `C/ChatOverlay.tsx` · `channelTag` |
| CHAT-005 | Ordering | Drag tabs after 5 px or use Move left/right from context menu. | Persist stable channel order per account and device. | Parity | `C/subtabPreferences.ts` · `moveTab` |
| CHAT-006 | Hide and restore | Menu hides, layout checkboxes restore, hidden channels leave aggregate. | Keep controls and exclude hidden ids from cycling and badges. | Parity | `C/subtabPreferences.ts` · `hideTab` |
| CHAT-007 | Startup default | Selectable default, repaired when hidden. | Use saved eligible id, then Global, first available or parent. Select a Server default again [when Server becomes available](#default-channel). | Adapted | `C/subtabPreferences.ts` · `defaultTabTransition` |
| CHAT-008 | Layout menu | Gear opens default, visibility, combined view and reset. Arrows, Home and End navigate context menu. | Reset order, hidden ids and default together. Escape closes. | Parity | `C/ChatOverlay.tsx` · `subtabSettings` |
| CHAT-009 | Keyboard navigation | Next/previous wrap through visible views. | Cycle configured available children, Clan chat and PM. Keep last public selection separate. | Adapted | `C/channelNavigation.ts` · `nextConversation` |
| CHAT-010 | Direct navigation | Shortcuts open Fallout or Guild. | Select Global or fallback and Clan respectively. | Adapted | `C/ChatOverlay.tsx` · `openGuildChat` |
| CHAT-011 | Channel colors | Colored labels and shortcut drafts. | Use local channel colors for row labels, the theme accent for sub-tabs and the theme foreground for messages. | Adapted | `C/ChatOverlay.tsx` · `inputRelayColor` |
| CHAT-012 | Raids | Dedicated Raids with /r and /raid. | Relay excludes Raids. | Dropped | `C/ChatOverlay.tsx` · `BUILTIN_RELAYS` |
| CHAT-013 | Infests | Dedicated Infests with /i. | Relay excludes Infests. | Dropped | `C/ChatOverlay.tsx` · `BUILTIN_RELAYS` |
| CHAT-014 | Server transcript | Session rooms. General limits replay to the loaded non-server span. | Keep transcript and replay rule on 7. Never invent room labels. Clear at game session end. | Adapted | `C/bridgeFeed.ts` · `bridgeReplayRowsInMainFeed` |
| CHAT-015 | Server sending | /s requires live binding. | Send on 7 under the [bridge send rule](../bridge/server-bridge.md#overlay-state-and-send-rule). Keep the draft while unavailable. | Adapted | `C/bridgeFeed.ts` · `bridgeSendPayload` |
| CHAT-016 | Local proximity | No proximity tab. | Send on 0 to nearby players under the bridge send rule. | Adapted | `C/bridgeFeed.ts` · `readBridgeState` |
| CHAT-017 | Party | Guild replaced Party. | Send on 4 to the current game team under the bridge send rule. | Adapted | `C/guilds/guildHelpers.ts` · `migrateLegacyPartySettings` |
| CHAT-018 | Discord relay | Bridged posts with entity links. | Display delivered content in declared channel only. No source inference or second relay. | Adapted | `C/ChatOverlay.tsx` · `splitParts` |
| CHAT-019 | Discord identity links | Linked users and channels. | Show plain text and links in the message body. | Adapted | `C/ChatOverlay.tsx` · `chatEntities` |
| CHAT-020 | Header status | Live or Offline with action menu. | Live only after connected. Preserve Refresh, Settings and Minimize where available. | Adapted | `C/OverlayHeaderControls.tsx` · `OverlayHeaderControls` |
| CHAT-021 | Online totals | Live popup, pinned count and /online. | Author excludes online and total counts. | Dropped | `C/OverlayHeaderControls.tsx` · `readOnlineStats` |
| CHAT-022 | Server occupancy | Server statistics and count commands. | Show the [local observed count](../bridge/server-bridge.md#overlay-state-and-send-rule). | Adapted | `C/OverlayHeaderControls.tsx` · `readOnlineStats` |
| CHAT-023 | Server members | Roster shows chat participation. | Show locally observed names without chat participation flags. | Adapted | `C/ChatOverlay.tsx` · `legacyServerRosterActive` |
| CHAT-024 | Legacy admin feed | Staff can read server history. | Legacy presence service and rooms retired. | Dropped | `C/ChatOverlay.tsx` · `adminFeedActive` |

### Presence and notifications

| ID | Feature | Existing behavior | New behavior | Disposition | Source |
| --- | --- | --- | --- | --- | --- |
| CHAT-025 | Typing | Scope signals every 2 s, peers expire after 4100 ms. Collapsed display off. | Requires scoped typing send and peer notifications with sender, expiry and stop semantics. | Follow-up | `C/ChatOverlay.tsx` · `sendTyping` |
| CHAT-026 | Unread dots | Optional 6 px pulse on unselected sub-tabs, on by default. General leaves sibling dots intact. | Keep selection rules. Clear all on disable. Draw static dots. | Parity | `C/serverModeration.ts` · `shouldMarkChannelUnread` |
| CHAT-027 | Mention recognition | Aliases and Discord mentions highlight rows. | Use hasMention for personal matches. Ordinary @tokens remain visual only. | Adapted | `C/ChatOverlay.tsx` · `messageTriggersNotify` |
| CHAT-028 | Keywords | Removable chips, empty by default. Case-insensitive prefix at word start. | Match decoded visible text using rules below. | Parity | `C/ChatOverlay.tsx` · `contentMatchesKeyword` |
| CHAT-029 | Notification sound | Bundled notify.wav, opt-in, volume 0.5, 3000 ms minimum gap. | Copy the file. Reuse one player, clamp 0–1 and restart on eligible ping. Chat must survive audio errors. | Parity | `C/ChatOverlay.tsx` · `playNotifySound` |
| CHAT-030 | Auto-appear | Even an active-channel match expands and restores a hidden overlay if allowed. | Mark activity, clear manual hide when lifecycle permits and show without focus or channel change. | Parity | `O/main.js` · `overlay:show-for-mention` |
| CHAT-031 | Activity | New visible conversation messages reset collapse timer. | Signal activity for live in-view arrivals. Preserve interaction while menus or dialogs are open. | Parity | `O/src/shell.ts` · `markActivity` |
| CHAT-032 | Mention counts | Accent pills on other channels, main tab totals children. Opening feed clears covered mentions. | Count unseen eligible matches separately from dots and PM counts. | Adapted | `C/ChatOverlay.tsx` · `mainUnread` |
| CHAT-033 | Jump to mention | Central control only for cross-channel matches. Badge switches channel, centers and dismisses match by id. | Use local row keys, reveal target window and dismiss for session only. | Adapted | `C/ChatOverlay.tsx` · `jumpToMention` |
| CHAT-034 | Name completion | Remote suggestions after @ and a nonempty query. | Suggest up to four recent matching senders locally. Insert plain @name and space. | Adapted | `C/ChatOverlay.tsx` · `fetchMentionSuggestions` |
| CHAT-035 | Full player search | Remote mention, block and PM lookup. | Use recent senders and exact names per CHAT-034 and CHAT-065. | Adapted | `C/ChatOverlay.tsx` · `BlockManagerBody` |
| CHAT-036 | Reply | Click name to insert mention. Reply prepends it once to draft. | Keep plain-text mention editing. No reply metadata. | Parity | `C/ChatOverlay.tsx` · `insertMentionFromClick` |
| CHAT-037 | Context menu | Right-click opens role-sensitive menu, constrained to viewport with 6 px gap and scrolling. | Keep outside dismissal and only expose available actions. | Parity | `C/ChatOverlay.tsx` · `ctxMenu` |
| CHAT-038 | Copy | Copy Message and Copy Username with 1200 ms confirmation. | Copy decoded plain body or sender as text. Report clipboard failure. | Adapted | `C/ChatOverlay.tsx` · `copyToClipboard` |

### Composition and feed

| ID | Feature | Existing behavior | New behavior | Disposition | Source |
| --- | --- | --- | --- | --- | --- |
| CHAT-039 | Composer | Rich caret insertion, selection replacement, plain paste, Shift+Enter newline, Enter submits. | Keep editing semantics with canonical text and safe spans. Preserve caret after rapid inserts. | Adapted | `C/ChatOverlay.tsx` · `richInsertAtCaret` |
| CHAT-040 | Character counter | Fixed counter with color warnings. | Always show the counter with the [resolved limits](#send-lifecycle). | Adapted | `C/ChatOverlay.tsx` · `composerMaxLength` |
| CHAT-041 | Draft and input history | Draft survives composer remount. Arrow keys select suggestions. No sent-line recall. | Preserve unsent drafts by destination in memory. No persistent input log or arrow recall. | Adapted | `C/ChatOverlay.tsx` · `inputText` |
| CHAT-042 | Send focus | Successful ordinary and relay submissions return focus to game. PM keeps input focused. | Return focus to the game after a write or queue insertion. A whisper keeps the input focused. | Parity | `C/ChatOverlay.tsx` · `handleSend` |
| CHAT-043 | Command suggestions | Case-insensitive prefix, description, bottom choice selected, arrows wrap, Enter or Tab completes with space. | List supported local shortcuts and help only. Escape dismisses. Selection moves caret to end. | Adapted | `C/ChatOverlay.tsx` · `selectAcSuggestion` |
| CHAT-044 | Dynamic commands | Relay updates built-ins. | Use static [command routing](#command-routing). | Adapted | `C/ChatOverlay.tsx` · `allCommands` |
| CHAT-045 | Offline outbox | Public chat FIFO holds 50, evicts oldest, expires over 5 min, stops flush on throw. Guild and PM bypass it. | Queue offline plain text for Global, Trade and Event only. | Parity | `C/outboxQueue.ts` · `OutboxQueue` |
| CHAT-046 | Retry and delivery | Public sends can resume on reconnect. | Use the brief echo check below. Never retry a written message. | Adapted | `C/ChatOverlay.tsx` · `sendOrQueueChat` |
| CHAT-047 | Rate limits | Relay feedback without countdown. | Enforce no guessed cooldown. Surface delivered notices safely. | Adapted | `C/ChatOverlay.tsx` · `handleSend` |
| CHAT-048 | Slow-mode timer | No desktop countdown. | Author advises against local tracking. | Dropped | `C/ChatOverlay.tsx` · `handleSend` |
| CHAT-049 | Connection recovery | Reconnect warning and terminal auth notice. | Resume quietly except for prolonged outages or authentication failure. | Adapted | `C/ChatOverlay.tsx` · `showMissedMsgNotice` |
| CHAT-050 | System messages | System messages, private replies and toasts. | Use receive-only Alert and separate local status. Do not infer system authority from a name. | Adapted | `C/ChatOverlay.tsx` · `showActionToast` |
| CHAT-051 | History | Older pages load near the top. | Use connected.oldMsgs and cached pages only. Show beginning of available playback. | Adapted | `C/ChatOverlay.tsx` · `HISTORY_PAGE` |
| CHAT-052 | Older remote pages | Older pages merge without moving the viewport. | The author excludes long-term history. | Dropped | `C/historyPagination.ts` · `isOlderHistoryBatch` |
| CHAT-053 | Duplicate suppression | History merges by ID. | Deduplicate playback only against stored rows. | Adapted | `C/ChatOverlay.tsx` · `mergeHistoryMessages` |
| CHAT-054 | Render window | Feed expands in pages. | See [feed bounds](#feed-bounds). | Adapted | `C/messageRenderWindow.ts` · `messageWindowStart` |
| CHAT-055 | Scroll following | Instant bottom pin on load and switch, 80 px proximity, reader intent survives resize, images and reveal. | Keep follow intent, anchor prepends, cancel pending pins on explicit upward movement or jump. | Parity | `C/observeScrollIntent.ts` · `observeScrollIntent` |
| CHAT-056 | Timestamps | Off, local 12h default or 24h, hours and minutes, omit invalid. | Show local time at 0.82 em between channel chip and identity, using epoch milliseconds. | Adapted | `C/ChatOverlay.tsx` · `formatMessageTimestamp` |
| CHAT-057 | Wrapping | Identity stays together, body wraps to left edge of row. | Keep inline flow, break long tokens and preserve line breaks. | Parity | `C/ChatOverlay.tsx` · `normalFeedRows` |
| CHAT-058 | Name and tag | Resolved name, guild chip and cosmetic tag precede body. | Use sender, tag, tagColor and color only. Flair grants no permissions. | Adapted | `C/ChatOverlay.tsx` · `normalFeedRows` |
| CHAT-059 | Identity updates | Name and cosmetic updates repaint prior messages. | Requires stable sender ids and authorized identity-change events with replacement display fields. | Follow-up | `C/ChatOverlay.tsx` · `knownDisplayNames` |
| CHAT-060 | Supporter stars | Colored Overseer and supporter stars. | FCM-only supporter cosmetics. | Dropped | `C/supporterBadge.ts` · `supporterStarColor` |
| CHAT-061 | Name motion | Optional name effects pause offscreen. | FCM-only supporter cosmetics. | Dropped | `C/observeNameMotion.ts` · `observeNameMotion` |
| CHAT-062 | Appearance editor | Tiered color, tag and effect editor. | FCM-only supporter cosmetics. | Dropped | `O/src/supporterAppearance.ts` · `mountSupporterAppearance` |
| CHAT-063 | Footer hints | Focus, hide, cycle, settings, /help, running version, update and development indicators. Enabled by default. | Reflect current bindings and the local version. Use [lifecycle](../overlay/game-lifecycle.md) for update state. | Parity | `C/ChatOverlay.tsx` · `showHints` |
| CHAT-135 | Queued messages | Header shows the offline outbox count. | Show `<n> queued` while the queue is not empty. | Parity | `C/ChatOverlay.tsx` · `outboxCount` |

### Private conversations

| ID | Feature | Existing behavior | New behavior | Disposition | Source |
| --- | --- | --- | --- | --- | --- |
| CHAT-064 | Whisper inbox | PM has no second row. Text rows show recent peer, last sender and preview, time and unread count. | Build the session inbox from channel 8, newest first. Filter peer, body and prefixed preview. | Adapted | `C/ChatOverlay.tsx` · `renderPrivateInboxContent` |
| CHAT-065 | New whisper | Message action or account search. | Use exact typed peer or selected sender, show target before send and keep private drafts isolated. | Adapted | `C/ChatOverlay.tsx` · `openPrivateConversation` |
| CHAT-066 | Whisper conversation | Back to inbox, peer header, shared renderer, PM-only send. | Send only on 8 with a nonempty target. Group by the [whisper rule](#whispers). Name own rows `to {recipient}`. | Adapted | `C/ChatOverlay.tsx` · `sendPrivateMessageFrame` |
| CHAT-067 | PM read state | Thread read receipts and inbox totals. | Maintain local counts only. Opening thread clears that peer. | Adapted | `C/ChatOverlay.tsx` · `pmMainUnread` |
| CHAT-068 | PM synchronization | Remote threads and read state. | Author excludes long-term history. Keep reads local. | Dropped | `C/ChatOverlay.tsx` · `retryPrivateConversationList` |
| CHAT-069 | Whisper aliases | HUD handles /w, /pm, /msg and /whisper. Desktop uses PM UI. | Translate locally to targeted channel 8. Never forward malformed private syntax. | Adapted | `backend/src/services/relay/hudPrivateMessages.ts` · `parseHudPrivateMessageCommand` |
| CHAT-070 | Quick reply | HUD /re and /reply use last partner. | Use the last live whisper peer. Keep the draft if absent. | Adapted | `backend/src/services/relay/hudPrivateMessages.ts` · `lastPrivateMessagePartner` |

### Emoji and media

| ID | Feature | Existing behavior | New behavior | Disposition | Source |
| --- | --- | --- | --- | --- | --- |
| CHAT-071 | Emoji picker | Search, categories, autofocus, outside or Escape dismissal and caret insertion. | Keep bundled native emoji. Close on selection and constrain the 340 by 360 picker to the viewport. | Parity | `C/EmojiPicker.tsx` · `EmojiPicker` |
| CHAT-072 | Recent emoji | 16 distinct most recent selections and sent tokens persisted. | Keep 16 native tokens, newest first, de-duplicate and filter search. | Adapted | `C/EmojiPicker.tsx` · `recordRecentEmoji` |
| CHAT-073 | Custom emoji | Static and animated Discord emoji. | Display Discord tokens as `:name:` without a custom picker catalog. | Adapted | `C/ChatOverlay.tsx` · `discordEmojiAssetUrls` |
| CHAT-074 | GIF picker | Guild GIF search and instant send. | No GIF search provider is available. | Dropped | `C/GifPicker.tsx` · `GifPicker` |
| CHAT-075 | Link handling | Underlined HTTP(S) label, full tooltip, shortened host up to 32 characters. | Validate decoded destinations and open externally only on activation. | Adapted | `C/ChatOverlay.tsx` · `truncateUrl` |
| CHAT-076 | HUD link requests | HUD opens URLs. | Protocol has no HUD controls. | Dropped | `C/ChatOverlay.tsx` · `hudOpenUrlFromFrame` |

### Cards and events

| ID | Feature | Existing behavior | New behavior | Disposition | Source |
| --- | --- | --- | --- | --- | --- |
| CHAT-080 | Embeds | Interactive cards and broadcast links. | Display plain text and links from the body. | Adapted | `C/components/ChatEmbedCard.tsx` · `ChatEmbedCard` |
| CHAT-081 | Wiki search | /wiki suggests articles. | Open the [Fallout wiki](https://fallout.wiki) in the browser. With a term, open `https://fallout.wiki/wiki/Special:Search/<term>` (**Unverified**). | Adapted | `C/ChatOverlay.tsx` · `selectWikiAcItem` |
| CHAT-082 | Wiki reader | Articles open inside the overlay. | Read articles on the wiki. | Adapted | `C/ChatOverlay.tsx` · `WikiPanel` |
| CHAT-083 | Wiki sharing | Share articles with a channel. | Send the article link as an ordinary message. | Adapted | `C/ChatOverlay.tsx` · `handleWikiShareToChat` |
| CHAT-084 | CAMP lookup | /camp suggests items and shows costs. | Open the [CAMP database](https://mrsblobby.github.io/76-CAMPDatabase/Live/). | Adapted | `C/ChatOverlay.tsx` · `selectCampAcItem` |
| CHAT-085 | Game status | Private Bethesda status card. | Open the [Bethesda status page](https://bethesda.net/en/status). | Adapted | `backend/src/services/commandService.ts` · `tryHandleCommand` |
| CHAT-086 | Silo codes | Private silo code card. | Open [NukaCrypt](https://nukacrypt.com). | Adapted | `backend/src/services/commandService.ts` · `tryHandleCommand` |
| CHAT-087 | Minerva | Sale countdown, location and inventory. | Open the [Minerva page](https://www.falloutbuilds.com/fo76/minerva). | Adapted | `C/components/MinervaCard.tsx` · `MinervaCard` |
| CHAT-088 | Card sharing | Shared links reopen lookups. | Share the public page link as an ordinary message. | Adapted | `C/ChatOverlay.tsx` · `shareCardToChat` |
| CHAT-089 | Scheduled events | Event cards with status and minute countdown. | FCM-only scheduled event service. | Dropped | `C/scheduledEventPresentation.ts` · `scheduledEventCountdown` |
| CHAT-090 | Discord attendance | Interest and Discord links. | FCM-only Discord attendance. Keep ordinary links. | Dropped | `C/scheduledEventPresentation.ts` · `scheduledEventActionState` |
| CHAT-091 | Event calls | Announcements include server population. | Expand locally into an Event message without a player count. | Adapted | `backend/src/services/commandService.ts` · `tryHandleCommand` |
| CHAT-092 | Giveaway creation | Timed giveaways in Events. | FCM-only giveaway service. | Dropped | `backend/src/services/commandService.ts` · `parseGiveawayStart` |
| CHAT-093 | Giveaway participation | Joining and leaving giveaways. | FCM-only giveaway service. | Dropped | `C/ChatOverlay.tsx` · `giveawayLiveStateRef` |
| CHAT-094 | Giveaway cancellation | Creator or moderator cancellation. | FCM-only giveaway service. | Dropped | `C/ChatOverlay.tsx` · `normalFeedRows` |
| CHAT-095 | Giveaway lists | Active giveaways, results and winners. | FCM-only giveaway service. | Dropped | `C/ChatOverlay.tsx` · `BUILTIN_FORMS` |

### Clan and guild functions

| ID | Feature | Existing behavior | New behavior | Disposition | Source |
| --- | --- | --- | --- | --- | --- |
| CHAT-096 | Guild chat | Member-only guild channel and /c. | Route to Clan 5, membership enforced by relay. Never assume Party membership. | Adapted | `C/ChatOverlay.tsx` · `sendGuildMessage` |
| CHAT-097 | Guild directory | Searchable recruitment rankings. | Author excludes open clan lists. | Dropped | `C/guilds/GuildPanel.tsx` · `DirectoryView` |
| CHAT-098 | Guild state | Chat, roster, settings and directory for members. Directory alone otherwise. Errors isolated from chat. | Clan management help and views require the relay’s Clan command list and response formats. | Follow-up | `C/guilds/guildHelpers.ts` · `guildSubTabs` |
| CHAT-099 | Guild creation | Name 3–24, uppercase alphanumeric tag 2–5, color and recruitment. | Same requirements as CHAT-098. | Follow-up | `C/guilds/GuildPanel.tsx` · `CreateGuildDialog` |
| CHAT-100 | Joining | Open join, apply with optional 200-character note, withdraw, full or invite-only state. | Same requirements as CHAT-098. | Follow-up | `C/guilds/GuildPanel.tsx` · `DirectoryRow` |
| CHAT-101 | Invitations | Roster search or row invite, up to five live invite toasts, accept or decline. | Same requirements as CHAT-098. | Follow-up | `C/ChatOverlay.tsx` · `inviteToGuild` |
| CHAT-102 | Application review | Officers see pending applicants and approve or deny. | Same requirements as CHAT-098. | Follow-up | `C/guilds/GuildPanel.tsx` · `RosterView` |
| CHAT-103 | Roster | Rank, online status and name ordering, member counts. | Same requirements as CHAT-098. | Follow-up | `C/guilds/guildHelpers.ts` · `sortGuildRoster` |
| CHAT-104 | Member management | Promote, demote, transfer and kick according to rank. | Same requirements as CHAT-098. | Follow-up | `C/guilds/guildHelpers.ts` · `guildMemberActions` |
| CHAT-105 | Clan identity | Edit name, tag up to three changes per 30 days, color, description up to 300, emblem upload. | Same requirements as CHAT-098. | Follow-up | `C/guilds/GuildPanel.tsx` · `SettingsView` |
| CHAT-106 | Recruitment | Open, application or invite-only, member cap 2–50. | Same requirements as CHAT-098. | Follow-up | `C/guilds/GuildPanel.tsx` · `RecruitmentSelect` |
| CHAT-107 | Message of the day | Banner, set or clear up to 200 characters. | Same requirements as CHAT-098. | Follow-up | `C/guilds/GuildPanel.tsx` · `GuildMotdBanner` |
| CHAT-108 | Leave and disband | Confirmation, master transfers or disbands. Name and tag held for 30 days. | Same requirements as CHAT-098. | Follow-up | `C/guilds/GuildPanel.tsx` · `SettingsView` |
| CHAT-109 | Leadership claim | Officers claim inactive guilds. | FCM-only leadership claim service. | Dropped | `backend/src/services/relay/hudGuildCommands.ts` · `runHudGuildCommand` |
| CHAT-110 | Moderator guild feed | Staff view and mute other guilds. | FCM-only room moderation service. | Dropped | `C/ChatOverlay.tsx` · `toggleGuildFeedMute` |

### Safety and moderation

| ID | Feature | Existing behavior | New behavior | Disposition | Source |
| --- | --- | --- | --- | --- | --- |
| CHAT-111 | Server moderation | Live and paged staff feed across rooms. | FCM-only room moderation service. | Dropped | `C/serverModeration.ts` · `mergeModeratorRows` |
| CHAT-112 | Room mutes | Hide rooms from aggregate and dots. | FCM-only room moderation service. | Dropped | `C/serverModeration.ts` · `normalizeMutedRooms` |
| CHAT-113 | Local ignore | Searchable account block list. | List and remove ignores. See [ignore rules](#attention-and-ignore-rules). Apply before previews and notifications. | Adapted | `C/ChatOverlay.tsx` · `BlockManagerModal` |
| CHAT-114 | Account blocking | Server enforces block relationships beyond renderer. | Use CHAT-113. No server enforcement. | Adapted | `C/ChatOverlay.tsx` · `blockUser` |
| CHAT-115 | Editing | Own persisted public, guild or PM row prefill, cancel, submit, acknowledgement and edited label. | Requires stable message and author ids, authorized edit, result and revision broadcast. | Follow-up | `C/ChatOverlay.tsx` · `canEditOwnMessage` |
| CHAT-116 | Deletion | Moderator confirmation removes message across viewers. | Requires moderator capability, stable message id, authorized delete and removal event. | Follow-up | `C/ChatOverlay.tsx` · `executeModAction` |
| CHAT-117 | Kick | Five minutes with required reason up to 300 characters. | Moderation and report help and views require the relay’s command list and response formats. | Follow-up | `C/ChatOverlay.tsx` · `KickModal` |
| CHAT-118 | Mute | Duration, category and required reason. Defaults 60 minutes and Spam. See presets below. | Same requirements as CHAT-117. | Follow-up | `C/ChatOverlay.tsx` · `MuteModal` |
| CHAT-119 | Ban | Opens prefilled external FCM staff form. | FCM-only staff tooling. | Dropped | `C/ChatOverlay.tsx` · `banFormUrl` |
| CHAT-120 | Sanction feedback | Mute and unmute updates, sticky kick or ban notice until reload. | Requires sanction events unless Alert supplies the details. | Follow-up | `C/ChatOverlay.tsx` · `lastNotice` |
| CHAT-121 | HUD auto-event mutes | Per-account and global HUD mutes. | FCM-only staff tooling. | Dropped | `C/ChatOverlay.tsx` · `hudMuteMenuItem` |
| CHAT-122 | Admin profile | View identity and prior names. | FCM-only staff tooling. | Dropped | `C/ChatOverlay.tsx` · `UserProfileModal` |
| CHAT-123 | Player reports | Report menu prefills /report player with name and accepts reason. | Same requirements as CHAT-117. | Follow-up | `C/ChatOverlay.tsx` · `ctxMenu` |
| CHAT-124 | Bug reports | /report bug accepts problem details. | Not offered. The command is forwarded like any other. | Dropped | `C/ChatOverlay.tsx` · `BUILTIN_FORMS` |
| CHAT-125 | Report alerts | Incoming staff report alerts. | FCM-only staff tooling. | Dropped | `C/ChatOverlay.tsx` · `reportAlerts` |
| CHAT-126 | Staff applications | /apply directs users to FCM staffing. | FCM recruitment only. | Dropped | `C/ChatOverlay.tsx` · `BUILTIN_FORMS` |
| CHAT-127 | Command help | /help lists commands and /keybinds. | Show local supported commands and current bindings. Label local results clearly. | Adapted | `backend/src/services/commandService.ts` · `buildHelpResponse` |

### Routing and protocol dependencies

| ID | Feature | Existing behavior | New behavior | Disposition | Source |
| --- | --- | --- | --- | --- | --- |
| CHAT-128 | Public shortcuts | Shortcuts override selected channel. | See [command routing](#command-routing). | Adapted | `C/ChatOverlay.tsx` · `BUILTIN_RELAYS` |
| CHAT-129 | Command submission | Private replies or actions. | Forward unchanged. Show notice after writing. | Adapted | `C/ChatOverlay.tsx` · `handleSend` |
| CHAT-130 | Game shortcut | /s requires a confirmed room. | Send on 7 under the bridge send rule. Never redirect. | Adapted | `C/ChatOverlay.tsx` · `handleSend` |
| CHAT-131 | Limit updates | Fixed composer size in shell. | Requires a versioned config definition of per-channel character limits, units and reset semantics. | Follow-up | `C/ChatOverlay.tsx` · `composerMaxLength` |
| CHAT-132 | Exact echo attribution | FCM rows have author and message ids. | Use a text match to clear the delivery hint and to [learn the own name](#whispers) (OQ-CHAT-02). | Adapted | `C/ChatOverlay.tsx` · `seenMessageIdQueueRef` |
| CHAT-133 | Reliable whisper grouping | FCM threads have conversation ids and participants. | Group by name under the [whisper rule](#whispers). | Adapted | `C/ChatOverlay.tsx` · `toPrivateChatMessage` |
| CHAT-134 | Safe formatting | Tokenized text, entities and styled mentions. | Extract typed spans in Rust under the allowlist below. | Adapted | `C/ChatOverlay.tsx` · `splitParts` |

## Channel model

Default tabs are Fallout 76, Clan and PM. Fallout 76 opens Global and shows Global, Trade and Event in order.

- Place 0, 4 and 7 after Event. Render every delivered row in its channel.
- The [bridge send rule](../bridge/server-bridge.md#overlay-state-and-send-rule) controls visibility and sending. Receiving never enables Send.
- Keep tabs readable on route loss.

| Id | Destination | Limit | Initial presentation and mapping |
| --- | --- | --- | --- |
| 0 | Local | 500 | Initially hidden. No former equivalent |
| 1 | Global | 300 | General, combined view and default send destination |
| 2 | Alert | 1000 | Read-only system rows in combined feed and transient notice in other views. No composer or tab |
| 3 | Trade | 300 | Trading |
| 4 | Party | 500 | Initially hidden. Current game team only |
| 5 | Clan | 1000 | Guild chat, subject to relay access. No membership inference from an empty feed |
| 6 | Event | 300 | Events |
| 7 | Server | 500 | Initially hidden. Current world only |
| 8 | DM | 1000 | PM inbox and individual whisper threads |

- Global combines visible 1, 3, 6, delivered Clan chat, Alert and eligible visible game channels in order. Exclude ignored senders and DMs.
- The read-only parent shows the same rows. Keep original channel chips.
- Never infer Discord, Raid or Infest channels from text. Guild means Clan, never Party.

### Default channel

Server becomes available with its first row or bridge route after the overlay starts, and again after each game exit. A default of Server is then selected from any view, unless Server is hidden or the current view holds a draft.

Persist channel colors by relay, account and integer id through [settings](../settings/settings-reference.md). Seed Global with `#C8A840`, Trade with `#4A9FE0`, Event with `#50C878` and remaining channels with the theme accent. Changes and reset must repaint existing rows.

Enter or Space selects a focused tab. Shift+F10 or the context-menu key opens its menu. Drag must preserve the draft selection and suppress the following click. Cancel on pointer loss or scope change.

## Command routing

- Remove outer whitespace from every message. Match the first token of a command case-insensitively.
- Forward other slash commands with unchanged arguments on the active route.
- Require a nonempty body. Reject nested commands. Keep malformed shortcuts with usage help.
- Never change a PM draft’s audience.

| Trigger | Local action |
| --- | --- |
| `/help` | Show local commands |
| `/keybinds` | Show current bindings |
| `/hide` | Hide the overlay under the [window rules](../overlay/window-and-rendering.md) |
| `/g`, `/t`, `/e`, `/c`, `/s`, `/p`, `/l` | Strip the shortcut and send to Global, Trade, Event, Clan, Server, Party or Local. Show the destination and preserve selection |
| `/w`, `/pm`, `/msg`, `/whisper` | Require a single name or double-quoted name, a separating space and a body. Show the peer before sending |
| `/re`, `/reply` | Whisper to the last live peer |
| `/wiki`, `/camp`, `/serverstatus`, `/server-status`, `/nukecodes`, `/codes`, `/minerva` | Open the corresponding compiled public page from CHAT-081–087 in the browser. Omit in-overlay cards |

Expand these shortcuts to `<event> event on this server.` on channel 6. Forward relay-owned triggers unchanged.

| Trigger | Event | Trigger | Event |
| --- | --- | --- | --- |
| /acp | A Colossal Problem | /bob | Beasts of Burden |
| /ct | Campfire Tales | /dc | Dropped Connections |
| /dg | Distinguished Guests | /dpt | Dangerous Pastimes |
| /en | Eviction Notice | /enc | Encryptid |
| /fr | Free Range | /ftp | Feed the People |
| /gm | Guided Meditation | /gu | Gearing Up |
| /hots | Heart of the Swamp | /jb | Jailbreak |
| /lb | Lode Baring | /lits | Line in the Sand |
| /mj | Moonshine Jamboree | /mw | Most Wanted |
| /nw | Neurological Warfare | /ovn | One Violent Night |
| /pp | Project Paradise | /pte | The Path to Enlightenment |
| /rr | Radiation Rumble | /rs | Riding Shotgun |
| /sa | Seismic Activity | /sas | Safe and Sound |
| /sbq | Scorched Earth | /sos | Swarm of Suitors |
| /ss | Sinkhole Solutions | /sts | Surface to Air |
| /tol | Tunnel of Love | /tt | Tea Time |
| /tym | Test Your Metal | /uf | Uranium Fever |

## Send lifecycle

1. Resolve the account, route, peer and final body. Ignore empty input.
2. Count Unicode scalar values without normalization. Show used and allowed counts, amber from `ceil(limit × 200 / 255)`, red from `ceil(limit × 241 / 255)`. Allow correction of overlong text. Disable submission above the limit and show the excess. Do not truncate pasted text or split a token.
3. Rust must check the account, connection, destination, recipient and final length before writing. Use the table above for both counter and validation. Ignore `config` until CHAT-131 is defined.
4. Write one `message` with `whisperTarget` set to the peer for channel 8 and null otherwise. Never insert a local echo. Clear only the submitted draft after writing or queueing. Otherwise keep it and show “Not sent”. For a forwarded command show “Sent command to server” and the verb only after writing.
5. Remember the last written chat message for 10 seconds. Clear it silently on a row with the same channel and decoded text or on timeout. If the socket closes first, show “Delivery unconfirmed. Check chat before sending again.” Restore the text only to its original empty composer. A match does not prove delivery.

### Offline queue

- While disconnected accept only ordinary plain text for channels 1, 3 and 6. Keep commands, shortcuts and all other channels as drafts.
- Hold at most 50 entries in memory. Drop the oldest first and discard entries older than five minutes, including time asleep.
- Clear the queue on sign-out or account switch.

After `connected`, drain in order at one message per second. Until the queue is empty, append new queueable messages to it. Remove each entry when its write returns. Stop on a failed write and retain only definitely unwritten entries. Restore an entry of uncertain delivery to its original empty composer. Never requeue written messages.

## Receive lifecycle

Process `connected.oldMsgs` in supplied order before live arrivals. Drop a playback row when a stored row matches `timestamp`, `channel`, `sender` and `message`.

Append every live occurrence in socket order. Reject stale sockets. Use one increasing local sequence per account and one stored row across views. Resume with the greatest accepted timestamp under the [cursor contract](../api/backend-api-spec.md#playback-cursor). Playback must never ping, restore the window, increment badges or advance quick reply.

Display Alert as a system row even when `sender` is empty. Disable ignore and reply for it. Keep local notices outside history. Use one replaceable toast for 3.5 seconds, drawn above open popups and hidden while the overlay is collapsed. Only authentication failure persists. Warn about missed messages on recovery only after a sleep of the computer or more than 30 seconds offline.

### Whispers

`sender` wrote the whisper and `whisperTarget` receives it. If the sender is this player, the peer is the target and the row starts with “to {peer}:”. Otherwise the peer is the sender and the row starts with “{peer}:”.

The relay does not tell players their own name (OQ-CHAT-02). Take it from the bridge or from the sender of an echo: a live row that repeats the channel, text and target of the last sent message. Another player can send the same public text, so a public echo gives the name only if the previous public echo has the same sender. The name in the game can differ from the name on the relay. Keep both. If sender and target are two own names, the sender of the last proven echo is the name of this account. Without one treat the whisper as received. Compare names trimmed and ignoring case. Ignore an own name that is neither sender nor target of a whisper. Without an own name treat a whisper as received. Correct the stored whispers when the name becomes known.

Keep peers with different spelling separate. Never expose whisper text in public suggestions, notices or combined history. Clear account state on sign-out or identity change.

### Attention and ignore rules

- Apply the local ignore list before feed projection, search, badges, sound and auto-appear. Match the trimmed sender name as the feed shows it, without directional controls. Explain that a rename bypasses this filter and namesakes can be hidden. Preserve system notices. A name cannot prove ownership or authority.
- For eligible live chat, skip known self, ignored, hidden and stale rows. Distinguish sender identity from matching a pending body. With unknown identity, trust the viewer-specific mention flag and allow keyword matches with possible self matches. DMs use their own unread counts. Alert does not trigger keyword notifications.
- Accent visible `@[A-Za-z0-9_.-]{2,32}` tokens. Use a 2 px accent left border and 7% accent fill once when `hasMention` is true or a keyword matches. Trim and lowercase each keyword and lowercase decoded text. Require at least two characters and start of text or a preceding character outside ASCII letters and digits. No trailing boundary is required. A keyword of `fix` matches `fixer` and fails on `prefix`.
- A selected sub-tab never gains a dot even when hidden in the tray. Clear its dot on selection. The combined view covers its projected rows for mention counts only. An eligible in-view match can still sound and restore the window. Apply the sound cooldown globally across views.
- A badge opens its channel. The central action chooses the main tab with most unseen mentions, then its highest-count child, breaking ties by display order. Capture the target before clearing counts. Center the oldest undismissed match, then cycle chronologically. Stop bottom following and discard dismissal keys on eviction.

## Safe text and media

Rust must tokenize only the incoming message body as an inert HTML fragment without executing code, building a browser document or fetching resources. Emit a flat `Vec<ChatSpan>` and derive plain text from those same spans. This is an internal display type.

```rust
enum ChatSpan {
    Text { value: String },
    Break,
    Link { label: String, url: String },
}
```

| Input | Output |
| --- | --- |
| Text nodes | Decode HTML named and numeric character references once during tokenization. Normalize CRLF and CR to LF. Emit Break for each LF |
| `br` | One Break |
| `script`, `style`, `template`, `iframe`, `object`, `svg`, `math` | Discard entire subtree, including text |
| Other elements, including anchors, fonts, images and mention wrappers | Strip tags and every attribute. Keep ordinary descendant text. Ignore comments and declarations |
| Plain HTTP(S) URL in decoded text | Emit Link after validation. Ignore supplied anchor destinations. Keep trailing punctuation as text |

Use case-insensitive HTML tag names. Never parse decoded text again. Preserve literal angle-bracket text and apply CHAT-073 to Discord tokens. Render only trusted components and text nodes, including in the composer. Never inject HTML, styles, event handlers, class names or resource addresses from markup.

For example, `<b>A &amp; B</b><br>&lt;i&gt;` yields “A & B”, a break and literal `<i>`. All sender and status fields are literal text.

The relay sends `tag` with a `font` element in live messages and as plain text in `oldMsgs`. Remove the markup with the same parser and ignore its color. Show `¬` as “★”, because the font of the Text Chat mod draws it as a star.

Copy joins text and full link destinations with LF for breaks.

Links must parse as absolute HTTP or HTTPS with a host, without credentials or control characters. Display hostname without leading `www.`, append a path indicator for path, query or fragment, cap the label at 32 characters including ellipsis and show the full destination on hover. Revalidate in Rust before opening externally. Never navigate the chat window.

Use six hexadecimal RGB digits with optional leading `#` for `color` and `tagColor`. Apply independently to sender and optional nonempty tag. Omit missing flair. Reject arbitrary CSS.

All foregrounds, including channel preferences, require relative luminance contrast of at least 4.5 to 1 against the nominal opaque chat background. Try the configured color, theme foreground, then the higher-contrast black or white. Keep the dark text outline on transparent backgrounds. Contrast over arbitrary game pixels cannot be guaranteed.

## Feed bounds

| Resource | Required bound and behavior |
| --- | --- |
| History | Keep at most 2,000 accepted rows combined per active account, including private and playback rows, and at most 16 MiB of their message text. Evict oldest arrival first. Remove dependent indexes, badge targets and empty threads. Do not persist transcripts |
| Rendering | Start with newest 100 matching rows. Shift by 100 with at most 300 mounted. Use measured spacers and preserve first visible row and pixel offset across reflow and prepends. If evicted, anchor nearest survivor |
| Scrolling | Within 60 px of top reveal older cached page. Resume follow when the user scrolls down to within 80 px of bottom. An upward scroll in that range keeps the reader's place. Treat every scroll that neither the overlay nor a layout change caused as the user's, also from middle-click scrolling, text selection and keyboard focus. Re-pin after layout only while following. Restore the reader's anchor after hide and reveal |
| Formatting | Parse once per accepted row. Reuse spans across views. Composer keystrokes must not rebuild feed rows |
| Jumps | Move at once. An eviction would stop a smooth scroll before its target |

## Reference moderation controls

In `ChatOverlay.tsx` (`MUTE_PRESETS` and `MuteModal`)

- Owners, admins and moderators can moderate. Only owners and admins control profiles and global HUD suppression.
- Mutes last 1–43,200 minutes with presets of 1, 6 or 24 hours and 3, 7 or 30 days.
- Categories are Harassment, HateSpeech, Spam, Cheating, NSFW, Threats, Doxxing and Other.
- The reason is public and limited to 500 characters.

The new client must never derive roles from tags or publish a moderation reason as ordinary chat. No open moderation directory or long-term searchable archive is specified.

## Open questions

[Open questions](../plan/open-questions.md) lists defaults for OQ-CHAT-02, 03, 04.

## References

- [Backend specification](../api/backend-api-spec.md) and [server bridge](../bridge/server-bridge.md).
- [Reference desktop chat and helper modules](https://github.com/UNN-Devotek/FCM-Fallout-Chat-Mod/tree/22b24032333aa7d5d247210d861126e7c6f0f6a6/admin-dashboard/src/features/chat) and [shell](https://github.com/UNN-Devotek/FCM-Fallout-Chat-Mod/tree/22b24032333aa7d5d247210d861126e7c6f0f6a6/cross-platform-overlay/src).
- [Reference overlay behavior](https://github.com/UNN-Devotek/FCM-Fallout-Chat-Mod/blob/22b24032333aa7d5d247210d861126e7c6f0f6a6/docs/frontend/chat-overlay.md) and [reference WebSocket protocol](https://github.com/UNN-Devotek/FCM-Fallout-Chat-Mod/blob/22b24032333aa7d5d247210d861126e7c6f0f6a6/docs/realtime/websocket-protocol.md).
- [Reference command routing](https://github.com/UNN-Devotek/FCM-Fallout-Chat-Mod/blob/22b24032333aa7d5d247210d861126e7c6f0f6a6/backend/src/services/commandService.ts) and [guild verbs](https://github.com/UNN-Devotek/FCM-Fallout-Chat-Mod/blob/22b24032333aa7d5d247210d861126e7c6f0f6a6/backend/src/services/relay/hudGuildCommands.ts).

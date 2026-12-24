# Feature inventory

Comparison with [Fallout Chat Mod 1.4.5](https://github.com/UNN-Devotek/FCM-Fallout-Chat-Mod/tree/22b24032333aa7d5d247210d861126e7c6f0f6a6), written before the build, with one row per feature ID. The linked document owns the current behavior and wins over a row. [Feature parity](feature-parity.md) groups the IDs. [Parity results](../../tests/parity/results.md) name the code and the check for each ID.

## API

Owner: [backend-api-spec.md](../api/backend-api-spec.md).

| ID | Feature | Existing behavior | New behavior | Disposition | Source |
| --- | --- | --- | --- | --- | --- |
| API-001 | Automatic reconnection | Retries with random exponential delays | Keep the delay schedule and authenticate each replacement socket with the current token | Adapted | admin-dashboard/src/features/chat/ChatOverlay.tsx · backoffDelay |
| API-002 | Conversation continuity | Requests history | Supply one account timestamp and accept limited playback | Adapted | admin-dashboard/src/features/chat/ChatOverlay.tsx · reconnectHistoryChannelIds |
| API-003 | Replay suppression | Merges history by message ID | Compare four fields during [playback](../api/backend-api-spec.md#playback-cursor) | Adapted | admin-dashboard/src/features/chat/ChatOverlay.tsx · mergeHistoryMessages |

## Authentication

Owner: [auth-and-token-storage.md](../auth/auth-and-token-storage.md).

Source paths in this table are relative to `cross-platform-overlay/` in the [reference repository](https://github.com/UNN-Devotek/FCM-Fallout-Chat-Mod/tree/22b24032333aa7d5d247210d861126e7c6f0f6a6/cross-platform-overlay).

| ID | Feature | Existing behavior | New behavior | Disposition | Source |
| --- | --- | --- | --- | --- | --- |
| AUTH-001 | Browser sign-in | Browser sign-in requires community membership. | Use the account that the in-game mod registered. No community membership is required. The [browser sign-in](../auth/auth-and-token-storage.md#sign-in-with-the-service) works only with the mock relay. | Adapted | `main.js` `discord:link`, `refreshDiscordStatus`, `src/onboarding.ts` `buildStepDiscord` |
| AUTH-002 | Steam sign-in | Steam OpenID unlocks chat. | Registration is in the in-game mod. | Dropped | `main.js` `steam:link`, `refreshSteamStatus` |
| AUTH-003 | Link Discord | Links Discord to installation. | No install-token binding. | Dropped | `main.js` `discord:link` |
| AUTH-004 | Link Steam | Adds Steam to the same installation. | Remove the old OpenID binding. | Dropped | `main.js` `steam:link` |
| AUTH-005 | Unlink Discord | Unlink ends session. | No Discord binding. | Dropped | `main.js` `requestDiscordUnlink`, `finishProviderUnlink` |
| AUTH-006 | Unlink Steam | Unlink ends session. | No Steam binding. | Dropped | `main.js` `requestSteamUnlink`, `finishProviderUnlink` |
| AUTH-007 | QA login | Browser authorization and relay polling for Discord QA. | Remove the old relay gate. | Dropped | `main.js` `startQaLogin`, `pollQaStatus` |
| AUTH-008 | Development personas | Local or hosted personas in unpackaged builds. | Remove the old development endpoint and secret. | Dropped | `main.js` `overlay:dev-login-as` |
| AUTH-009 | Change display name | Onboarding and Save Name re-register the installation and handle name conflicts. | Enter the [name for the sign-in](../auth/auth-and-token-storage.md#name-for-the-sign-in) only while it is missing or rejected. Omit renaming until the backend defines an authenticated operation and conflict response. | Follow-up | `src/onboarding-core.ts` `runFinish`, `main.js` `identity:set-name` |
| AUTH-010 | Sign out | Unlink returns to login. | Local Sign out deletes only the overlay credential. | Adapted | `main.js` `finishProviderUnlink` |
| AUTH-011 | Refresh status | Manual provider checks. | Retry must rediscover and reread the credential. | Adapted | `src/onboarding.ts` `buildStepDiscord` |
| AUTH-012 | Identity change | Changing users resets chat. | Reset on account change. Show the selected ID without inferring roles or linked profiles. | Adapted | `src/auth-identity.ts` `reconcileIdentity` |
| AUTH-013 | Returning player | Re-registers with the saved installation identity. | Resume the selected account unless signed out. | Adapted | `main.js` `registerForToken` |
| AUTH-014 | Join Discord | Community invitation. | No membership gate. | Dropped | `src/onboarding.ts` `buildStepDiscord` |
| AUTH-015 | Slow sign-in notice | Delay warning and Retry during background attempts. | Warn after 25 s across startup retries. Retry through existing backoff. Clear on success or terminal state. | Adapted | `src/main.tsx` `Shell` authStuck |
| AUTH-016 | Startup error recovery | Retry and cooldown advice. | Show a sanitized connection failure or handshake rate-limit notice. Retry through Rust subject to Retry-After. Ask for a new sign-in after rejected credentials. | Adapted | `src/main.tsx` `Shell` is429, `main.js` `startRelay` |

## Chat

Owner: [chat-functionality.md](../chat/chat-functionality.md).

`O/` means `cross-platform-overlay/`, `C/` means `admin-dashboard/src/features/chat/`. Rows describe the shell unless marked HUD. Omit unsupported controls. Explain unavailable routes locally.

### Channels and status

| ID | Feature | Existing behavior | New behavior | Disposition | Source |
| --- | --- | --- | --- | --- | --- |
| CHAT-001 | Main tabs | Two-row cutout, Fallout 76, Guild and PM. Selection survives remount. | One row: All, the channels, PM. No main tabs. Restore the selection within the account. | Adapted | `C/ChatOverlay.tsx` · `renderMainTab` |
| CHAT-002 | Sub-tabs | Public tabs include Raids, Infests and conditional Server. | Use the [channel model](../chat/chat-functionality.md#channel-model) in one row. Tabs that do not fit go to a `⋯` menu. | Adapted | `C/ChatOverlay.tsx` · `mainChannels` |
| CHAT-003 | Combined feed | General combines channels. Parent opens separately. | All combines the channels and sends to Global. Global has its own tab. | Adapted | `C/ChatOverlay.tsx` · `visibleMessages` |
| CHAT-004 | Channel labels | Click a chip to filter. | Open its visible destination, including Clan. | Adapted | `C/ChatOverlay.tsx` · `channelTag` |
| CHAT-005 | Ordering | Drag tabs after 5 px or use Move left/right from context menu. | Drag tabs or move them in the settings. Persist stable channel order per account and device. | Parity | `C/subtabPreferences.ts` · `moveTab` |
| CHAT-006 | Hide and restore | Menu hides, layout checkboxes restore, hidden channels leave aggregate. | Hide and restore in the settings. Exclude hidden ids from All, cycling and badges. | Parity | `C/subtabPreferences.ts` · `hideTab` |
| CHAT-007 | Startup default | Selectable default, repaired when hidden. | Use the saved visible id, else All. Select a Server default again [when Server becomes available](../chat/chat-functionality.md#default-channel). | Adapted | `C/subtabPreferences.ts` · `defaultTabTransition` |
| CHAT-008 | Layout menu | Gear opens default, visibility, combined view and reset. Arrows, Home and End navigate context menu. | Settings only: default, visibility, order, color and reset of order, hidden ids and default together. No menu on the tabs. | Adapted | `C/ChatOverlay.tsx` · `subtabSettings` |
| CHAT-009 | Keyboard navigation | Next/previous wrap through visible views. | Cycle All, the visible channels and PM. Keep last public selection separate. | Adapted | `C/channelNavigation.ts` · `nextConversation` |
| CHAT-010 | Direct navigation | Shortcuts open Fallout or Guild. | Select Global or All, and Clan. | Adapted | `C/ChatOverlay.tsx` · `openGuildChat` |
| CHAT-011 | Channel colors | Colored labels and shortcut drafts. | Use local channel colors for row labels, the theme accent for tabs and the theme foreground for messages without `msgColor`. | Adapted | `C/ChatOverlay.tsx` · `inputRelayColor` |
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
| CHAT-028 | Keywords | Removable chips, empty by default. Case-insensitive prefix at word start. | Match decoded visible text under the [keyword rule](../chat/chat-functionality.md#attention-and-ignore-rules). | Parity | `C/ChatOverlay.tsx` · `contentMatchesKeyword` |
| CHAT-029 | Notification sound | Bundled notify.wav, opt-in, volume 0.5, 3000 ms minimum gap. | Copy the file. Reuse one player, clamp 0–1 and restart on eligible ping. Chat must survive audio errors. | Parity | `C/ChatOverlay.tsx` · `playNotifySound` |
| CHAT-030 | Auto-appear | Even an active-channel match expands and restores a hidden overlay if allowed. | Mark activity, clear manual hide when lifecycle permits and show without focus or channel change. | Parity | `O/main.js` · `overlay:show-for-mention` |
| CHAT-031 | Activity | New visible conversation messages reset collapse timer. | Signal activity for live in-view arrivals. Preserve interaction while menus or dialogs are open. | Parity | `O/src/shell.ts` · `markActivity` |
| CHAT-032 | Mention counts | Accent pills on other channels, main tab totals children. Opening feed clears covered mentions. | Count unseen eligible matches separately from dots and PM counts. The `⋯` button adds up the collapsed tabs. | Adapted | `C/ChatOverlay.tsx` · `mainUnread` |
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
| CHAT-040 | Character counter | Fixed counter with color warnings. | Always show the counter with the [resolved limits](../chat/chat-functionality.md#send-lifecycle). | Adapted | `C/ChatOverlay.tsx` · `composerMaxLength` |
| CHAT-041 | Draft and input history | Draft survives composer remount. Arrow keys select suggestions. No sent-line recall. | Preserve unsent drafts by destination in memory. No persistent input log or arrow recall. | Adapted | `C/ChatOverlay.tsx` · `inputText` |
| CHAT-042 | Send focus | Successful ordinary and relay submissions return focus to game. PM keeps input focused. | Return focus to the game after a write or queue insertion. A whisper keeps the input focused. | Parity | `C/ChatOverlay.tsx` · `handleSend` |
| CHAT-043 | Command suggestions | Case-insensitive prefix, description, bottom choice selected, arrows wrap, Enter or Tab completes with space. | List supported local shortcuts and help only. Escape dismisses. Selection moves caret to end. | Adapted | `C/ChatOverlay.tsx` · `selectAcSuggestion` |
| CHAT-044 | Dynamic commands | Relay updates built-ins. | Use static [command routing](../chat/chat-functionality.md#command-routing). | Adapted | `C/ChatOverlay.tsx` · `allCommands` |
| CHAT-045 | Offline outbox | Public chat FIFO holds 50, evicts oldest, expires over 5 min, stops flush on throw. Guild and PM bypass it. | Queue offline plain text for Global, Trade and Event only. | Parity | `C/outboxQueue.ts` · `OutboxQueue` |
| CHAT-046 | Retry and delivery | Public sends can resume on reconnect. | Follow the [send lifecycle](../chat/chat-functionality.md#send-lifecycle). Never retry a written message. | Adapted | `C/ChatOverlay.tsx` · `sendOrQueueChat` |
| CHAT-047 | Rate limits | Relay feedback without countdown. | Enforce no guessed cooldown. Surface delivered notices safely. | Adapted | `C/ChatOverlay.tsx` · `handleSend` |
| CHAT-048 | Slow-mode timer | No desktop countdown. | Author advises against local tracking. | Dropped | `C/ChatOverlay.tsx` · `handleSend` |
| CHAT-049 | Connection recovery | Reconnect warning and terminal auth notice. | Resume quietly except for prolonged outages or authentication failure. | Adapted | `C/ChatOverlay.tsx` · `showMissedMsgNotice` |
| CHAT-050 | System messages | System messages, private replies and toasts. | Use receive-only Alert and separate local status. Do not infer system authority from a name. | Adapted | `C/ChatOverlay.tsx` · `showActionToast` |
| CHAT-051 | History | Older pages load near the top. | Use connected.oldMsgs and cached pages only. Show beginning of available playback. | Adapted | `C/ChatOverlay.tsx` · `HISTORY_PAGE` |
| CHAT-052 | Older remote pages | Older pages merge without moving the viewport. | The author excludes long-term history. | Dropped | `C/historyPagination.ts` · `isOlderHistoryBatch` |
| CHAT-053 | Duplicate suppression | History merges by ID. | Deduplicate playback only against stored rows. | Adapted | `C/ChatOverlay.tsx` · `mergeHistoryMessages` |
| CHAT-054 | Render window | Feed expands in pages. | See [feed bounds](../chat/chat-functionality.md#feed-bounds). | Adapted | `C/messageRenderWindow.ts` · `messageWindowStart` |
| CHAT-055 | Scroll following | Instant bottom pin on load and switch, 80 px proximity, reader intent survives resize, images and reveal. | Keep follow intent, anchor prepends, cancel pending pins on explicit upward movement or jump. | Parity | `C/observeScrollIntent.ts` · `observeScrollIntent` |
| CHAT-056 | Timestamps | Off, local 12h default or 24h, hours and minutes, omit invalid. | On by default. Show local time at 0.82 em between channel chip and identity, using epoch milliseconds. | Adapted | `C/ChatOverlay.tsx` · `formatMessageTimestamp` |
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
| CHAT-066 | Whisper conversation | Back to inbox, peer header, shared renderer, PM-only send. | Send only on 8 with a nonempty target. Group by the [whisper rule](../chat/chat-functionality.md#whispers). Name own rows `to {recipient}`. | Adapted | `C/ChatOverlay.tsx` · `sendPrivateMessageFrame` |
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
| CHAT-113 | Local ignore | Searchable account block list. | List and remove ignores. See [ignore rules](../chat/chat-functionality.md#attention-and-ignore-rules). Apply before previews and notifications. | Adapted | `C/ChatOverlay.tsx` · `BlockManagerModal` |
| CHAT-114 | Account blocking | Server enforces block relationships beyond renderer. | Use CHAT-113. No server enforcement. | Adapted | `C/ChatOverlay.tsx` · `blockUser` |
| CHAT-115 | Editing | Own persisted public, guild or PM row prefill, cancel, submit, acknowledgement and edited label. | Requires stable message and author ids, authorized edit, result and revision broadcast. | Follow-up | `C/ChatOverlay.tsx` · `canEditOwnMessage` |
| CHAT-116 | Deletion | Moderator confirmation removes message across viewers. | Requires moderator capability, stable message id, authorized delete and removal event. | Follow-up | `C/ChatOverlay.tsx` · `executeModAction` |
| CHAT-117 | Kick | Five minutes with required reason up to 300 characters. | Moderation and report help and views require the relay’s command list and response formats. | Follow-up | `C/ChatOverlay.tsx` · `KickModal` |
| CHAT-118 | Mute | Duration, category and required reason. Defaults 60 minutes and Spam. See the [presets](feature-parity.md#moderation-in-the-reference-overlay). | Same requirements as CHAT-117. | Follow-up | `C/ChatOverlay.tsx` · `MuteModal` |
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
| CHAT-128 | Public shortcuts | Shortcuts override selected channel. | See [command routing](../chat/chat-functionality.md#command-routing). | Adapted | `C/ChatOverlay.tsx` · `BUILTIN_RELAYS` |
| CHAT-129 | Command submission | Private replies or actions. | Forward unchanged. Show notice after writing. | Adapted | `C/ChatOverlay.tsx` · `handleSend` |
| CHAT-130 | Game shortcut | /s requires a confirmed room. | Send on 7 under the bridge send rule. Never redirect. | Adapted | `C/ChatOverlay.tsx` · `handleSend` |
| CHAT-131 | Limit updates | Fixed composer size in shell. | Requires a versioned config definition of per-channel character limits, units and reset semantics. | Follow-up | `C/ChatOverlay.tsx` · `composerMaxLength` |
| CHAT-132 | Exact echo attribution | FCM rows have author and message ids. | Use a text match to clear the delivery hint and to [learn the own name](../chat/chat-functionality.md#whispers) (OQ-CHAT-02). | Adapted | `C/ChatOverlay.tsx` · `seenMessageIdQueueRef` |
| CHAT-133 | Reliable whisper grouping | FCM threads have conversation ids and participants. | Group by name under the [whisper rule](../chat/chat-functionality.md#whispers). | Adapted | `C/ChatOverlay.tsx` · `toPrivateChatMessage` |
| CHAT-134 | Safe formatting | Tokenized text, entities and styled mentions. | Extract typed spans in Rust under the [allowlist](../chat/chat-functionality.md#safe-text-and-media). | Adapted | `C/ChatOverlay.tsx` · `splitParts` |

## Window

Owner: [window-and-rendering.md](../overlay/window-and-rendering.md).

Source paths are relative to the [reference repository](https://github.com/UNN-Devotek/FCM-Fallout-Chat-Mod/tree/22b24032333aa7d5d247210d861126e7c6f0f6a6). `O/` denotes `cross-platform-overlay/`.

| ID | Feature | Existing behavior | New behavior | Disposition | Source |
| --- | --- | --- | --- | --- | --- |
| WIN-001 | Surface | Hidden until ready, frameless, transparent, shadowless, resizable, minimizable and maximizable. | Rust must use WebviewWindowBuilder with visible(false), decorations(false), transparent(true), shadow(false) and those three controls enabled. Start unfocused and below topmost. A header double click toggles maximize. | Parity | O/main.js createWindow |
| WIN-002 | Task switching | Normal window with icon, taskbar entry and Alt+Tab access. | Set skip_taskbar(false). Keep the product title and icon. Never set WS_EX_TOOLWINDOW. | Parity | O/main.js createWindow |
| WIN-003 | Stacking level | Always requests topmost while visible, even outside the game. | Use HWND_TOPMOST on Windows and compositor policy on Linux. | Adapted | O/main.js applyZOrder |
| WIN-004 | Workspaces | Requests all workspaces including fullscreen where available. | Use set_visible_on_all_workspaces(true) on Linux subject to compositor policy. Windows virtual desktop replication is unsupported. | Adapted | O/main.js createWindow |
| WIN-005 | Passive show | Automatic show, eligible mentions, in-game Delete restore and direct guild or Fallout tab jumps keep gameplay focus. | Restore minimized windows and show without activation via ShowWindow or GTK focus-on-map control. Do not focus DOM input. | Parity | O/main.js showWindowInactive, toggleWindow, guildChat, goFo76, overlay:show-for-mention |
| WIN-006 | Active show | Tray Show, standalone Delete restore, Home and channel navigation activate. Home clears manual pass-through. | Cancel pending return, restore, raise and activate. Channel navigation selects the composer, or the search field of the whisper inbox. Home closes Settings that are already on screen. | Parity | O/main.js _doShow, openSettings, nextChannel, prevChannel |
| WIN-007 | Explicit hide | Delete, close, tray Hide and /hide hide to tray. A focused overlay hands back to a running game. | Prevent CloseRequested unless quitting. Set userHidden and follow the platform return sequence. Automatic hide preserves the latch. | Parity | O/main.js hideWindowUserExplicit, createWindow, window:hide-via-slash |
| WIN-008 | Visibility gate | Setup and privileged users can bypass game presence. | Apply [lifecycle](../overlay/game-lifecycle.md) eligibility and same-output rules. Never infer privileges. | Adapted | O/overlay-core.js canShowOverlay, visibilityDecision |
| WIN-009 | Wake from explicit hide | Game launch clears userHidden and expands. Eligible mention clears it and shows inactive. Tray Show checks eligibility. | Reevaluate on lifecycle events. Cancel stale collapse on launch. Preserve mention gating before clearing the latch. | Parity | O/main.js onGamePresenceChanged, showWindow, overlay:show-for-mention |
| WIN-010 | Focus-driven pass-through | Game foreground plus blurred overlay ignores mouse even with both tray switches off. Other applications leave chat clickable. | Rust must recompute on foreground and focus changes with an 800 ms user-focus guard. | Parity | O/main.js applyFocusClickThrough |
| WIN-011 | Manual pass-through | End or tray always mode disables hover and toggles whole-window ignore. Default off. Linux shows state for 1500 ms with 200 ms fade. | Use Windows ignore styles or an empty GDK input region after Linux realization. Keep timed notice and keyboard recovery on both. Follow [input routing](../overlay/window-and-rendering.md#input-routing). | Adapted | O/main.js setClickThrough, registerHotkeys, rebuildTrayMenu, O/src/shell.ts showClickThroughToast |
| WIN-012 | Automatic hover | Tray opt-in, default off. Detects UI under pointer. Turning off clears manual ignore. | Use native hit regions. Automatic mode clears manual mode. | Adapted | O/main.js overlay:set-interactive, rebuildTrayMenu, O/src/shell.ts lastInteractive |
| WIN-013 | Modal capture | Open settings or onboarding forces the entire surface interactive, including backdrop during slider drags. | Override every ignore request until the last modal closes. Recompute current policy on close. | Parity | O/main.js overlay:set-modal, O/src/shell.ts syncModalPin |
| WIN-014 | Chat key | Insert restores hidden, minimized or collapsed chat, clears manual ignore, raises and requests foreground even if already shown. | Verify foreground ownership or report refusal. The cursor must become visible and reach every control. The game must regain its cursor lock on return without a click. | Adapted | O/main.js focusToChat, _stealForegroundWin32 |
| WIN-015 | Composer focus | Focus rich editor, textarea or text input, caret at end. Blocking UI stops attempts. Scroll to latest. | Use scoped DOM focus with cancellable retries and post-expansion focus. | Parity | O/src/focus-chat.ts focusChatInput, O/src/main.tsx wireShellInputBehaviour |
| WIN-016 | Return to game | Submit, Escape or focused hide can restore game focus. | After a send that returns focus under [CHAT-042](../chat/chat-functionality.md#composition-and-feed), local Escape or focused hide, request game activation without synthetic input. Handle denial. | Adapted | O/main.js returnFocusToGame, O/windows-focus-worker.js buildFocusScript |
| WIN-017 | Windows restacking | Focus, blur, show and completed moves reconcile topmost. In-game 1500 ms check skips unchanged state and drags. | Raise with SetWindowPos and SWP_NOACTIVATE 50 ms after a foreground change, restore, completed move, page load or webview GPU process exit. Coalesce bursts. Do not poll. | Parity | O/main.js startForegroundZOrder, applyZOrder |
| WIN-018 | Linux restacking | Show raises. Hide releases ordinary topmost. Visible non-KDE-Wayland windows reassert every 3000 ms outside drags. | Apply GTK keep-above and raise on map and on restore. Keep the heartbeat outside KDE Wayland and stop it when hidden. Keep special compositor policy independent. | Parity | O/main.js _startLinuxZOrderHeartbeat, applyZOrder |
| WIN-019 | Surface refresh | Windows repaints periodically. | Repaint on events. Invalidate every 250 ms only while visible and only if it fixes a failing stale-frame test. | Adapted | O/main.js repaintNow, startRepaintTimer |
| WIN-020 | Header drag | Windows uses native drag regions and thick frame for Snap. Linux captures primary pointer and accumulates movement. | Use start_dragging on Windows and a captured pointer on Linux. Keep interactive exclusions. | Parity | O/src/shell-core.ts isDragTarget, O/main.js overlay:move-start |
| WIN-021 | Size lock | Linux move snapshots dimensions, cancels collapse and expands before anchoring. | Rust must lock logical dimensions throughout a move, convert at destination DPI and suppress idle collapse until release. | Parity | O/main.js overlay:move-tick, O/overlay-core.js resolveMoveDeltaPosition |
| WIN-022 | Resize | Windows native edges. Linux four 6 px edges and four 14 px corners, disabled while collapsed or modal. | Capture the pointer from page handles on both systems, also with an open panel. Rust reads the pointer and places the window. Remove the resize borders of Tauri, which hide the pointer from the page. | Adapted | O/src/shell.ts ZONE_THICKNESS, CORNER_SIZE, O/src/shell-core.ts computeResizeBounds |
| WIN-023 | Size limits | Default 520 × 500, minimum 320 × 280. Expansion releases maximum. | Use set_min_size and set_max_size with temporary collapse limits. Cap to available space even on undersized desktops. | Adapted | O/main.js createWindow, expandFromHeader, O/overlay-core.js clampToWorkArea |
| WIN-024 | Placement | Nearest display to requested origin, primary fallback. Missing coordinates default to work-area origin plus 60 per axis. | Use available_monitors and Monitor::work_area. Preserve negative desktop origins and clamp the entire rectangle. | Parity | O/main.js clampToWorkArea, setWindowBoundsGuarded |
| WIN-025 | Bounds drift | Move and resize saves debounce 400 ms. Ignore minimized geometry. Both dimensions within 2 rounded logical pixels retain previous size. | Persist live position with canonical expanded size. Apply tolerance to incidental readback only. Never save minimized, maximized or snapped geometry. | Parity | O/main.js persistBounds, O/overlay-core.js resolvePersistedSize |
| WIN-026 | Position presets | Eight SET POS slots, Shift+F1 through Shift+F8. Capture live position and underlying chat size. Only bound saved slots snap. | Clamp restored x, y, w, h. Global presets also invalidate modal restore. | Adapted | O/main.js window:get-bounds, registerHotkeys, window:set-bounds |
| WIN-027 | Numeric size | Appearance accepts positive safe integers. Apply retains origin where possible, waits 250 ms, persists and displays actual size or failure. | Validate on both sides. Await matching resize or 250 ms readback. Never report an unobserved request as applied. | Parity | O/main.js window:apply-size |
| WIN-028 | Temporary modal growth | Settings and onboarding grow deficient axes to 560 × 720 within the work area. Closing restores size at current position. | Snapshot once only when growth occurs outside collapse or animation. Exclude temporary dimensions from saves and presets. Explicit resize or preset supersedes restore. | Parity | O/main.js growWindowForModal, restoreWindowAfterModal, O/overlay-core.js modalFitBounds |
| WIN-029 | Monitor changes | Game display probed at launch, detector readiness and Linux move completion. Unknown disables special stacking. | Also invalidate on topology, scale, game move and preset changes. Re-clamp displaced windows and reconcile output identity. | Adapted | O/main.js probeGameDisplay, isOverlaySameOutputAsGame, overlay:move-end |
| WIN-030 | Idle timer | fadeWhenIdle off, idleCollapseSeconds 25, rounded and clamped 5–120, 1 s tick. | Keep activity and exclusion rules in the renderer. Rust owns geometry. | Parity | O/src/shell.ts tickIdle, startIdleLoop, O/src/shell-core.ts clampIdleCollapseSeconds |
| WIN-031 | Header collapse | Default subtabs leaves both tab rows at normal scale, hides following content and clips the body. | Keep the channel row. Hide residual surface below it and constrain native height. | Parity | O/src/shell.ts headerStripHeight, applyCollapsedHidden |
| WIN-032 | Full auto-hide | full fades all content and requests a transparent 1 px wake strip. | Preserve a single logical pixel wake region even if the native minimum is larger. | Parity | O/main.js FULL_AUTO_HIDE_HEIGHT, O/src/shell.ts setCollapsed |
| WIN-033 | Hide animation | Body opacity or clip-path transitions before native shrink. Reversal revokes pending completion. | Await matching CSS transition settlement then animate native bounds with cancellation. | Parity | O/src/hide-transition.ts afterHideTransition, O/main.js animateHeightTo |
| WIN-034 | Wake and recovery | Interaction, active message, mention, show and explicit focus restore chat. Reassert collapsed layout on unexpected resize. | Cancel stale work, restore expanded dimensions and reveal all hidden siblings. | Parity | O/src/shell.ts markActivity, reassertCollapsed, onForceExpand |
| WIN-035 | Window opacity | Native opacity stays 1. windowOpacity changes chrome backgrounds only, default 0.9. | Use --tco-chrome-alpha from 0 to 1 in 0.01 steps. Keep settings readable. | Parity | O/src/shell.ts applyWindowVisual, O/main.js window:set-opacity |
| WIN-036 | Text opacity | Default 1, slider 0.3–1 step 0.01. | Apply slider limits to stored textOpacity. Use --tco-text-alpha independently. | Adapted | O/src/shell-core.ts textOpacityValue, O/src/shell.ts applyWindowVisual |
| WIN-037 | Effect layers | Black dim layer pinned to zero. Fixed pointer-transparent scanlines behind content. | Draw the scanlines above the page, because its background would hide them. Hide them in both collapse modes. No dim layer. | Adapted | O/index.html #shell-bg-dim, #shell-scanline, O/src/shell.ts applyVisualLayers |
| WIN-038 | Scanlines | Behind content, one black pixel at 30% alpha per three CSS pixels. Intensity 0–1, step 0.01, default 0.08. Over chat, vault-tec-green and amber add one black pixel at 6% alpha per two CSS pixels, fixed. | One black pixel at 60% alpha per three CSS pixels above the page, scaled by the [intensity setting](../settings/settings-reference.md). Keep the fixed layer of the green and amber themes over the chat. At 0 remove both layers. | Adapted | O/index.html #shell-scanline, O/src/shell-core.ts scanlineOpacityValue, admin-dashboard/src/features/chat/ChatOverlay.tsx scanlinesEnabled |
| WIN-039 | Decorative motion | Decorative animations pause. | No repeating decorative animation. Draw the unread dot static. Interaction transitions follow the reduced-motion preference. | Adapted | O/src/ambient-motion.ts observeAmbientMotion, scheduleGlitch |
| WIN-040 | Input context menu | Undo, Redo, separator, Cut, Copy, Paste, separator, Select All at pointer. | Use WebView2 and WebKitGTK editing menus filtered to these commands. Tauri predefined Undo and Redo lack Windows and Linux support. | Adapted | O/main.js input:context-menu |
| WIN-041 | Fullscreen limits | Desktop overlay relies on composition and recommends borderless. | Support windowed and validated borderless play. Exclusive fullscreen and exclusive input grabs are unsupported. | Parity | O/main.js LINUX_README_TEXT |
| WIN-042 | Linux backend | KDE defaults to XWayland. | Use GDK X11 before GTK startup. No native Wayland. | Adapted | O/overlay-core.js planOzoneRelaunch |
| WIN-043 | KDE stacking | KWin raises overlay above game. | Use a temporary [script](../overlay/window-and-rendering.md#kwin-fullscreen-script) without changing user settings. Before KWin 6.5 use the [rule](../overlay/window-and-rendering.md#kwin-window-rule) only on confirmed shared output. | Adapted | O/overlay-core.js buildKwinKeepAboveScript, shouldInstallKeepAboveRule |
| WIN-044 | Manual KDE fallback | Importable rule always applies after import, independent of the game. | Ship equivalent .kwinrule for the new class, for KWin before 6.5, and explain manual removal. | Parity | O/assets/fallout-chatmod-keepabove.kwinrule wmclass |
| WIN-045 | Plasma panel hiding | kdePanelHideInGame defaults off. While enabled, game running and overlay visible and unminimized, all panels auto-hide. | Save modes by panel ID before Plasma scripting. Restore on hide, disable, exit, quit or stale startup. Retain failed restore state for retry. | Adapted | O/main.js syncPanelHideInGame, restorePanelHiding |
| WIN-046 | Hyprland | Conditional pin by class, PID and client address with readback. | Require floating XWayland client. Verify version-specific hyprctl support and resulting state. | Adapted | O/main.js syncHyprlandPin |
| WIN-047 | Plain X11 | Ordinary keep-above and foreground helpers, no special rule. | Use GTK and X11 input shapes on a composited desktop. | Parity | O/overlay-core.js preferredForegroundTools, O/main.js applyZOrder |
| WIN-048 | GNOME and other Wayland | Conditional visibility above game, no managed compositor rule. | XWayland best effort with ordinary stacking. Provide windowed or second-display fallback. | Adapted | O/main.js LINUX_README_TEXT |
| WIN-049 | Gamescope | Warn once for force-grab-cursor or possible fullscreen grab with -f. | Keep the warning and direct users to the [supported desktop mode](../overlay/window-and-rendering.md#linux-desktops). | Parity | O/overlay-core.js classifyInputGrab |
| WIN-050 | Cursor-lock prompt | Wayland game exit checks Proton registry once when prefix exists. | Offer opt-in fix if either grab value is absent or disabled. Persist cursorLockPrompted after inspection. | Parity | O/main.js maybePromptCursorLockFix, O/overlay-core.js shouldPromptCursorLock |
| WIN-051 | Proton cursor repair | Linux tray or notification action invokes protontricks for Fallout 76 only while stopped. | Run fixed arguments off the UI thread and report result. Never change game files. | Parity | O/main.js fixFo76CursorLock, applyFo76Grab |
| WIN-052 | Chat scale | Chat zoom follows font size, separate from settings. | Set CSS zoom on the chat root to fontSize / 14 clamped to 0.5–2.5. Unset when within 0.005 of unity. Keep settings at native scale. | Parity | O/src/shell-core.ts scaleZoomValue, O/src/shell.ts applyScale |
| WIN-053 | Startup window controls | Draggable Settings, Minimize and Close strip before chat mounts. | Keep on startup and error screens until chat mounts. Rename Close to Quit. Native close hides. | Adapted | O/src/main.tsx mountShellBar, O/main.js window:close, O/index.html #shell-bar.mounted |

## Lifecycle

Owner: [game-lifecycle.md](../overlay/game-lifecycle.md).

Sources refer to Fallout Chat Mod 1.4.5. In the Source column `O/` is `cross-platform-overlay/` and `C/` is `admin-dashboard/src/features/chat/`. The first release has no Steam launch wrapper. Ignore FCM_* switches and --fcm-debug.

| ID | Feature | Existing behavior | New behavior | Disposition | Source |
| --- | --- | --- | --- | --- | --- |
| LIFE-001 | Windows login | Packaged installed app applies openAtLogin on startup. autoLaunch defaults true. Development and portable skip registration. | Apply the same setting for the current user only, also when the app runs elevated. | Parity | O/main.js isAutoLaunchEnabled, applyAutoLaunch |
| LIFE-002 | Linux login | Installer enables XDG autostart. | On first launch enable Start at login for .deb and managed AppImage only. Preserve later choices. Use `bundle_type()` and identify managed AppImages by adjacent `.tco-version`. | Adapted | Packaging/linux/install.sh AUTOSTART_DIR |
| LIFE-003 | Portable startup | Invalid layout reports failure via stderr and dialog. | Windows only. Validate the [portable layout](../build/build-and-packaging.md) before persistence. Exit 1 on failure. TCO_PORTABLE_NO_DIALOG=1 suppresses only the dialog. Never fall back to installed data. | Adapted | O/overlay-core.js resolvePortableLayout, O/main.js PORTABLE_LAYOUT |
| LIFE-004 | Startup visibility | Returning users may see a flash. | Resolve local setup first. Start ready users hidden without a flash until game confirmation or explicit recovery. | Adapted | O/main.js createWindow, overlay:chat-active |
| LIFE-005 | Profile migration | Migrates installed profiles. | Separate product profile. Never copy old accounts, tokens or state wholesale. | Dropped | O/main.js migrateLegacyUserData, O/overlay-core.js stateHasRealData |
| LIFE-006 | Key migration | Imports legacy bindings. | Use SET-088 only. No `keybinds.cfg`, file watch or legacy reset. | Adapted | O/main.js KEYBIND_RESET_VERSION, startKeybindFileWatch |
| LIFE-007 | Second launch | Restores and focuses outside the game. | Single instance must route recovery through the reducer, clear explicit hide and update connection demand. | Adapted | O/main.js requestSingleInstanceLock, second-instance |
| LIFE-008 | KDE Wayland relaunch | Relaunches itself under X11. | Select the [window backend](../overlay/window-and-rendering.md) before window creation. No Chromium respawn. | Adapted | O/overlay-core.js planOzoneRelaunch, O/main.js _ozoneRelaunch |
| LIFE-009 | Windows game scan | Case-insensitive Fallout76.exe and Project76_GamePass.exe detection. | Use Tool Help directly in Rust. | Adapted | O/windows-foreground-script.js HasGameProcess |
| LIFE-010 | Windows fallback | Falls back to `tasklist` when the helper fails. | No helper. Treat failure as unknown and retry next tick. | Adapted | O/main.js scanForGame, O/windows-foreground-script.js isGamePresenceFresh |
| LIFE-011 | Linux Proton | Launcher arguments can match. | Match argument basenames directly in bounded procfs reads. | Adapted | O/main.js scanForGame, startGameScan |
| LIFE-012 | Flatpak Steam | Same host ps scan. No sandbox-specific probe or separate interval. | Same host procfs loop. No sandbox escape or new package requirement. | Parity | O/main.js scanForGame |
| LIFE-013 | Presence stability | Two consecutive positives to enter, three negatives to exit. Error or current value clears pending streak. | Keep committed value on error. | Parity | O/overlay-core.js nextPresenceState |
| LIFE-014 | Windows foreground | Stale focus releases keys. | Poll the foreground natively and keep the fail-safe. On Windows focus drives input and stacking, never visibility. | Adapted | O/windows-foreground-script.js buildForegroundScript, O/main.js FG_STALE_MS, O/overlay-core.js nextPollerBackoffMs |
| LIFE-015 | Linux foreground | Every 300 ms, 500 ms kill timeout. Hyprland uses hyprctl, KDE Wayland kdotool then xdotool, X11 reverse order. Three consecutive signal deaths switch tool or disable detection. | Preserve sample and fallback behavior through window adapter. | Parity | O/main.js _runForegroundPoll, O/overlay-core.js preferredForegroundTools |
| LIFE-016 | Alt-tab | Only supported Linux sessions with detection and confirmed same display gate visibility by focus. Enter after one sample, leave after two. | Keep visible on other or unknown display. Unfocused same-display hides must preserve intent. | Parity | O/main.js canShowOverlay, applyGameFocus, O/overlay-core.js nextGameFocusState |
| LIFE-017 | Game launch | Clears userHidden, expands even idle-hidden window, probes output, updates bridge and shortcuts, shows inactive when eligible. | Apply on confirmed launch, including games running at startup. | Parity | O/main.js onGamePresenceChanged |
| LIFE-018 | Game exit | Clears output, updates KWin or Hyprland, restores panel, checks cursor prompt, refreshes bridge and shortcuts, hides ordinary ready chat. Process stays resident. | On confirmed exit return to the tray and wait. | Parity | O/main.js onGamePresenceChanged |
| LIFE-019 | Explicit hide | Delete while visible, /hide, tray Hide and window close set userHidden. Return focus if focused in game. Closing all windows does not quit. | Preserve until explicit recovery, accepted mention or next launch edge. | Parity | O/main.js hideWindowUserExplicit, createWindow, window-all-closed |
| LIFE-020 | Show without game | Tray Show requires eligibility. Denial shows “Launch Fallout 76 to open the overlay.” at most once per 8000 ms. | Preserve gate and throttle. Use available OS notification. | Adapted | O/main.js showWindow, notifyGameRequired |
| LIFE-021 | Toggle recovery | Delete or tray click when hidden clears userHidden and bypasses gate. Inactive in game, active outside. | Preserve where input is delivered. | Parity | O/main.js toggleWindow |
| LIFE-022 | Focus to chat (Insert) | Tray or shortcut can summon outside gate, expand and focus input. | Preserve explicit recovery even without tray. | Parity | O/main.js focusToChat |
| LIFE-023 | Mention recovery | Any eligible live mention, in view or not, requires gate then clears explicit hide and shows. | Preserve for supported [chat events](../chat/chat-functionality.md). | Parity | O/main.js overlay:show-for-mention |
| LIFE-024 | Channel and settings actions | Direct shows bypass gate. nextChannel, prevChannel and openSettings activate. Inactive navigation retains game focus. | Preserve action-specific activation and shortcut eligibility. | Parity | O/main.js nextChannel, prevChannel, openSettings, showWindowInactive |
| LIFE-025 | Privilege | Some roles bypass the game requirement. | No verified roles. Never infer privilege from chat. | Dropped | O/overlay-core.js PRIVILEGED_ROLES, canShowOverlay |
| LIFE-026 | Force visible | Staff can force visibility without a game. | Remove role-only menu and override. | Dropped | O/main.js rebuildTrayMenu, forceVisible |
| LIFE-027 | Onboarding handoff | Setup works without a game. Completion immediately reevaluates without setting explicit hide. | Rust commits setup independently of socket state. | Adapted | O/main.js overlay:onboarding-complete |
| LIFE-028 | Setup notice | Setup complete reports active in game or asks user to launch Fallout 76 for automatic appearance. Click focuses chat. | Keep both messages. Provide tray action if OS activation unavailable. | Adapted | O/main.js showSystemNotification, overlay:onboarding-complete |
| LIFE-029 | Cursor notice | Eligible Wayland exit marks cursorLockPrompted and offers one-time mouse-lock fix on click. | Preserve eligibility and expose manual action when clicks unavailable. | Adapted | O/main.js maybePromptCursorLockFix |
| LIFE-030 | Tray identity | Static 16×16 product icon, fallback gold #C8A840 radius 6 dot then empty. Version tooltip and disabled product/version heading. No online, unread or update icon state. | Preserve identity and heading. Use the small [product icon](../build/build-and-packaging.md#icon). Tooltip and click depend on host. | Adapted | O/main.js createTray, rebuildTrayMenu |
| LIFE-031 | Tray unavailable | Creation failure logs and keeps focus and toggle registered even in inactive contexts. | Keep summon shortcuts where supported and allow second launch. | Parity | O/main.js createTray |
| LIFE-032 | Click-through (always) | Checkbox disables automatic mode and applies checked state. | Preserve. | Parity | O/main.js rebuildTrayMenu |
| LIFE-033 | Auto click-through (interactive on hover) | Checkbox disables click-through when turned off. | Preserve. | Parity | O/main.js rebuildTrayMenu |
| LIFE-034 | Start with Windows | Windows-only checkbox. | Show Start at login on Windows and Linux. Disable for Windows portable. Reflect successful registration only. | Adapted | O/main.js setAutoLaunch, rebuildTrayMenu |
| LIFE-035 | Linux fixes | Disabled heading and Fix FO76 cursor lock (Wayland) invoke manual fix through action item. | Retain Linux-only action per window contract. | Parity | O/main.js fixFo76CursorLock, rebuildTrayMenu |
| LIFE-036 | Hide taskbar while in-game (KDE) | Checkbox persists kdePanelHideInGame, defaults off, synchronizes immediately while visible and running. | Preserve and restore saved modes on release. | Parity | O/main.js syncPanelHideInGame, rebuildTrayMenu |
| LIFE-037 | Debug logging (verbose) | Checkbox persists debugLogging, recalculates effective level and refreshes menu. | Preserve live changes and external overrides. | Parity | O/main.js refreshLogLevel, rebuildTrayMenu |
| LIFE-038 | Open log folder | Opens main log parent in file manager. | Rust opens only resolved log directory. | Parity | O/main.js rebuildTrayMenu |
| LIFE-039 | Quit | Tray Quit saves bounds and exits. | Allow in-app Quit without a tray. | Adapted | O/main.js quitApp |
| LIFE-040 | Shutdown | Saves bounds and restores desktop. | Await bounded cleanup. Cancel focus return and stop profiling, pollers and owned hooks. On Linux, SIGTERM, SIGINT and SIGHUP quit the same way. | Adapted | O/main.js before-quit, will-quit |
| LIFE-041 | Connection demand | Visibility or gameplay keeps chat connected. | Rust owns one socket and grace deadline. | Adapted | O/main.js emitVisibility, C/ChatOverlay.tsx wsGameActive |
| LIFE-042 | In-game status | Reports gameplay to relay. | No matching message. Keep state local. | Dropped | C/ChatOverlay.tsx onGameState |
| LIFE-043 | Update alert | Existing socket receives app:update-available with string payload.latestVersion. Strictly newer triggers once per process. “Update!  v…” notice opens Nexus Mods item 4082. No update request. | Requires backend-authorized overlay release metadata on existing socket and a target listing. | Follow-up | O/main.js updateNotifiedThisSession, showUpdateNotification |
| LIFE-044 | Update indicator | Caches pending version for late shell. Red #e74c3c 7 px dot beside version with Update available tooltip. | Suppress until backend provides release metadata. | Follow-up | O/src/shell.ts applyUpdateDot, getPendingUpdate |
| LIFE-045 | Retired QA build | Inactive QA builds prompt updates. | No old QA service or reserved close interpretation. | Dropped | O/main.js OUTDATED_BUILD |
| LIFE-046 | Log output | ISO timestamps in console and main.log. | Use product logs directory and sanitized console. Portable stays isolated. | Adapted | O/main.js diagPath, diag |
| LIFE-047 | Rotation | At first use and every 50 writes, strictly over 2097152 bytes renames to main.log.1, truncates current on rename failure. | Preserve threshold, interval and one backup. | Parity | O/main.js rotateLogIfNeeded, O/overlay-core.js shouldRotateLog |
| LIFE-048 | Levels | info default, verbose enables per-tick diagnostics. | Check TCO_DEBUG or TCO_VERBOSE, then --tco-debug, --debug or --verbose, then settings.debugLogging. Accept trimmed case-insensitive 1, true, yes, on, verbose, debug. | Adapted | O/overlay-core.js resolveLogLevel |
| LIFE-049 | Redaction | Logs include sensitive data. | Allowlist structured fields before every sink. No partial credentials. | Adapted | O/main.js migrateLegacyUserData, scanForGame, showSystemNotification |
| LIFE-050 | Crash diagnostics | Error and console logs. | Sanitized panic and webview failure records only. No raw console capture or restart loop. | Adapted | O/main.js uncaughtException, unhandledRejection, createWindow |
| LIFE-051 | Local profiling | Local metrics until quit. | Enable local [performance probes](performance-comparison.md) with TCO_PROFILE_LOCAL=1 in perf-probes builds only. | Adapted | O/main.js startLocalPerformance |
| LIFE-052 | Capture harness | Scripted screenshots. | No runtime script injection or capture switches. | Dropped | O/main.js OVERLAY_SHOT |
| LIFE-053 | Chromium switches | Chromium startup and debugging flags. | No Electron flags or arbitrary renderer URL. | Dropped | O/main.js app.commandLine, O/overlay-core.js configureDevelopmentDevtools |
| LIFE-054 | Legacy service selection | Service and persona overrides. | Remove old service, persona and prototype controls. | Dropped | O/main.js BUILD_CHANNEL, BridgeRelayClass, O/overlay-core.js resolveRelayUrls, resolveAppClientKey |
| LIFE-055 | Input grab warning | Linux warns once per detected run for gamescope --force-grab-cursor or fullscreen -f. | Warn once per run and name borderless windowed mode as the fix, per [desktop support](../overlay/window-and-rendering.md#linux-desktops). Record the warning category only. Reset on game exit. | Adapted | O/overlay-core.js classifyInputGrab, O/main.js scanForGame |
| LIFE-056 | Desktop crash recovery | Restores panels and desktop rules. | Restore panel modes from panel-recovery.json beside settings.json before detection. Delete it only after successful restoration. Reconcile owned desktop rules. | Adapted | O/main.js readSavedPanelHiding, restorePanelHiding, writeLinuxHelperFiles |

## Settings

Owner: [settings-reference.md](../settings/settings-reference.md).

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

### Identity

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

### Keybinds

| ID | Feature | Existing behavior | New behavior | Disposition | Source |
| --- | --- | --- | --- | --- | --- |
| SET-013 | Open chat input · focus | K Insert. Summon, expand and focus composer. | Clear manual hide and focus input. | Parity | O/main.js focusToChat |
| SET-014 | Show / hide overlay · toggle | K Delete. Hide to tray or restore. | Return keyboard focus to game on hide. Restore for reading during gameplay. | Parity | O/main.js toggleWindow |
| SET-015 | Open settings · settings | K Home. Opens panel. | Open Identity. | Parity | O/main.js registerHotkeys |
| SET-016 | Cycle channel (next) · nextChannel | K PageDown. Cycles forward. | Cycle All, the visible channels and PM, wrapping. | Adapted | O/main.js nextChannel |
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

### Appearance

| ID | Feature | Existing behavior | New behavior | Disposition | Source |
| --- | --- | --- | --- | --- | --- |
| SET-027 | Width (px) · bounds.width | R integer 520. Positive step 1. Apply size. | Clamp to work area and 320 minimum. Show actual width. | Parity | O/src/shell.ts buildSettingsPanel |
| SET-028 | Height (px) · bounds.height | R integer 500. Positive step 1. Apply size. | Clamp to work area and 280 minimum. Show actual expanded height. | Parity | O/src/shell.ts buildSettingsPanel |
| SET-029 | Always show FCM online count · alwaysShowOnlineStats | Pinned online count. | Protocol excludes counts. Keep only connection status. | Dropped | C/OverlayHeaderControls.tsx alwaysOnline |
| SET-030 | Always show observed server players · alwaysShowServerStats | S W bool true. Pins observed count when bound. | Pin the observed count from the [bridge file](../bridge/server-bridge.md#bridge-file) while available. Show observed names on demand. | Adapted | C/OverlayHeaderControls.tsx alwaysServer |
| SET-031 | Show unread channel dots · showUnreadDots | S W bool true. Live unread badges. | Toggle dots on visible channels. | Parity | O/src/shell.ts buildSettingsPanel |
| SET-032 | Theme · themeId | S W ID fo76-wasteland (Fallout 76 amber), vault-tec-green, amber or white. First is default. | Retint chat and shell on selection. | Parity | O/src/shell.ts THEMES |
| SET-033 | Font · fontId | S W ID theme (default), system, arial, verdana or mono. Live picker. | Preview local fonts. Invalid IDs use theme. | Parity | C/overlayFonts.ts FONT_OPTIONS |
| SET-034 | Background Opacity · windowOpacity | S number 0.9, 0–1 step 0.01. Live chrome alpha. W fixed 1. | Change backgrounds independently of text. Keep popovers opaque. | Parity | O/src/shell.ts applyWindowVisual |
| SET-035 | Text Opacity · textOpacity | S W number 1, 0.3–1 step 0.01. Live preview, commit on release. | Enforce slider limits in storage. | Adapted | O/src/shell.ts buildSettingsPanel |
| SET-036 | Scanline Intensity · scanlineIntensity | S number 0.08, 0–1 step 0.01. Live CRT layer. | Update the [scanlines](../overlay/window-and-rendering.md) live. 0 turns them off. | Parity | O/src/shell.ts buildSettingsPanel |
| SET-037 | Scale (font size) · fontSize | S integer 14, 9–22 step 1, displayed in pt. W fixed 14. Live. | Zoom only the chat root by fontSize / 14, clamped to 0.5–2.5. Clear zoom within 0.005 of 1. Keep settings and onboarding at native scale. | Parity | O/src/shell-core.ts BASE_FONT |
| SET-038 | Show footer hints (keybind bar at the bottom) · showHints | S W bool true. Toggle hints. | Omit unbound actions. | Parity | O/src/shell.ts buildSettingsPanel |
| SET-039 | Auto-hide chat when idle · fadeWhenIdle | S bool false. Switch idle timer. | Expand immediately when disabled. | Parity | O/src/shell.ts buildSettingsPanel |
| SET-040 | Auto-hide mode · autoHideMode | S enum subtabs (default, retain navigation) or full (hide all). | Values `tabs` (default) and `full`. Apply at idle. Restore on activity or incoming message without overriding manual hide. | Parity | O/src/shell.ts buildSettingsPanel |
| SET-041 | Show typing indicator while collapsed · showTypingWhenCollapsed | S W bool false. Retain typing in tab strip. | Requires typing events from backend. | Follow-up | O/src/shell.ts buildSettingsPanel |
| SET-042 | Auto-hide delay · idleCollapseSeconds | S integer 25 seconds, 5–120 step 1. Live, commit on release. | Update idle threshold. | Parity | O/src/shell.ts buildSettingsPanel |
| SET-043 | Show message timestamps · showTimestamps | S W bool false. Toggle message times and format selector. | Default true. Render local times from message timestamps. | Adapted | O/src/shell.ts buildSettingsPanel |
| SET-044 | Time format · timestampFormat | S W enum 12h default or 24h. Live. | Remember while timestamps are off. | Parity | O/src/shell.ts buildSettingsPanel |
| SET-045 | Disable animated name effects · disableNameMotion | Freezes supporter effects. | Static colors only. | Dropped | O/src/shell.ts buildSettingsPanel |
| SET-046 | Name colour · colorPresetId | Swatch selection and reset. | No supporter catalog or write API. | Dropped | O/src/supporterAppearance.ts mountSupporterAppearance |
| SET-047 | Custom colour · customColorHex | Hidden custom color. | No custom profile editor. | Dropped | O/src/supporterAppearance.ts applyOptimisticCosmetics |
| SET-048 | Supporter star colour · starColorPresetId | Star swatch selection. | No supporter stars. | Dropped | O/src/supporterAppearance.ts mountSupporterAppearance |
| SET-049 | Effects · effectId | Effect selection. | No animation metadata. | Dropped | O/src/supporterAppearance.ts mountSupporterAppearance |
| SET-050 | Overseer tag · customTag | Save or clear tag. | No tag editor. Render incoming tag as text. | Dropped | O/src/supporterAppearance.ts mountSupporterAppearance |
| SET-051 | cosmeticsEnabled | Enables stored effects. | No entitlement service. | Dropped | O/src/supporterAppearance.ts applyOptimisticCosmetics |
| SET-052 | RESET DEFAULTS | Resets most settings and onboarding. | Reset appearance, auto-hide, notifications, actions and presets. Preserve account setup, tray, bounds and separate layout. CLOSE must flush. | Adapted | O/src/shell.ts buildSettingsPanel |

### Appearance · Channel layout and hidden channels

| ID | Feature | Existing behavior | New behavior | Disposition | Source |
| --- | --- | --- | --- | --- | --- |
| SET-053 | Move left/right · orders | T map from parent to ID list, initially empty. Drag or menu commits. | One list `order` of channel IDs per account, Clan included. Retain unavailable slots and append new channels. | Adapted | C/subtabPreferences.ts orderedTabs |
| SET-054 | New · Channel visibility · hidden | Hide channels or toggle checkboxes. | Per-account numeric IDs, all available visible initially. Skip hidden tabs in navigation and All. Keep receiving messages. | Adapted | C/subtabPreferences.ts hideTab |
| SET-055 | Set as default · defaultKey | T nullable ID null. Hidden defaults become visible. | See [control rules](../settings/settings-reference.md#control-rules). | Adapted | C/subtabPreferences.ts defaultTabTransition |
| SET-056 | Reset layout | T immediate. Clears order, hidden and default. | Restore all three independently of appearance. | Parity | C/subtabPreferences.ts emptyTabPreferences |
| SET-057 | New · Channel color · colors | — | Account map, initially empty. Live #RRGGBB override for channel labels and shortcut drafts. Reset removes override and restores theme. Preserve sender and tag colors. | Adapted | docs/api/backend-api-spec.md channels and limits |
| SET-058 | channelFilters | Hidden names. | Replace with hidden IDs. No second filter. | Adapted | C/useSubtabPreferences.ts useSubtabPreferences |
| SET-059 | mutedGuildIds | Moderator exclusions. | No cross-guild feed. | Dropped | C/ChatOverlay.tsx DEFAULT_SETTINGS |
| SET-060 | Server mutes | Locally muted rooms. | FCM-only multi-room feed. | Dropped | C/ChatOverlay.tsx roomMutes |

### Tray and hidden state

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
| SET-073 | Selected main tab · lastSelectedMainId | M string empty. Kept across React remounts. | No main tabs. Reset the selection on account change or restart. | Adapted | C/ChatOverlay.tsx lastSelectedMainId |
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

### Onboarding

| ID | Feature | Existing behavior | New behavior | Disposition | Source |
| --- | --- | --- | --- | --- | --- |
| SET-091 | Provider step | Discord and Steam linking. | See [sign-in](../settings/settings-reference.md#setup-gates). | Adapted | O/src/onboarding.ts buildStepDiscord |
| SET-092 | Theme step | Four live theme cards. | Optional bridge setup. Keep themes in Appearance. | Adapted | O/src/onboarding.ts buildStepTheme |
| SET-093 | Identity step | Optional player name. | Choose shortcuts and finish. | Adapted | O/src/onboarding.ts buildStepIdentity |
| SET-094 | Finish handoff | Saves setup before rename. | See [setup gates](../settings/settings-reference.md#setup-gates). | Adapted | O/src/onboarding-core.ts runFinish |

### Account and keyboard state

| ID | Feature | Existing behavior | New behavior | Disposition | Source |
| --- | --- | --- | --- | --- | --- |
| SET-095 | Sign out · signedOut | FCM unlink returns to provider login. | Rust bool false. Save true immediately on sign-out. Suppress automatic sign-in until explicit sign-in. | Adapted | O/src/shell.ts buildSettingsPanel |
| SET-096 | Shortcut availability | Registration failures counted in logs. | Expose per-action active, suspended, unavailable or conflicting status in memory. | Adapted | O/main.js refreshShortcuts |
| SET-097 | Channel menu | Shift+F10 or ContextMenu on focused tab, Escape cancels. | No menu on the tabs. The `⋯` menu opens the tabs that do not fit. Arrow keys, Home and End move in it, Escape closes it. | Adapted | C/ChatOverlay.tsx F10 |
| SET-098 | Menu navigation | Arrow keys, Home and End in header actions and font picker. Escape closes. | Give focused controls priority over global commands. | Parity | C/OverlayHeaderControls.tsx onKeyDown and O/src/font-picker.ts createFontPicker |

## Bridge

Owner: [server-bridge.md](../bridge/server-bridge.md).

Paths in this table refer to the [reference repository](https://github.com/UNN-Devotek/FCM-Fallout-Chat-Mod/tree/22b24032333aa7d5d247210d861126e7c6f0f6a6) unless prefixed with `docs/api/`.

| ID | Feature | Existing behavior | New behavior | Disposition | Source |
| --- | --- | --- | --- | --- | --- |
| BRG-001 | Optional HUD bridge | Separate credential-free HUDModLoader archive | Extend the [mod](../bridge/server-bridge.md#bridge-mod) for party and nearby names | Adapted | game-mods/FCMBridge/hudmodloader-bridge/package.py build |
| BRG-002 | Windows discovery | Running install, Steam libraries and ZFE fallbacks | Check the same roots in Rust | Adapted | cross-platform-overlay/local-bridge-paths.js discoverBridgePaths |
| BRG-003 | Proton discovery | Process metadata, Steam manifests and matching prefixes | Preserve discovery bounds and precedence | Parity | cross-platform-overlay/local-bridge-paths.js steamLibraries |
| BRG-004 | ZFE support | Scoped storage and fallback locations | Read the same locations under the new mod name | Parity | game-mods/FCMBridge/hudmodloader-bridge/FcmBridgeStorage.hx save |
| BRG-005 | xScal support | Named or registered mod storage | Use named storage with xScal 0.2.17 or later | Adapted | game-mods/FCMBridge/hudmodloader-bridge/FcmBridgeStorage.hx xscal |
| BRG-006 | Startup and recovery | Waits for advancing files | Require liveness. Retry discovery without live data | Adapted | cross-platform-overlay/local-bridge-files.js watchExports |
| BRG-007 | Multiple providers | Selection clears | Use the first live file, xScal before ZFE | Adapted | cross-platform-overlay/local-bridge-files.js watchExports |
| BRG-008 | Loading and HUD rebuild | Briefly retain prior evidence | [Hold the values](../bridge/server-bridge.md#held-values) for 300 seconds | Adapted | cross-platform-overlay/local-bridge-files.js ExportCursor |
| BRG-009 | Expiry and damaged files | Evidence expires | Ignore damaged files. End held values after 300 seconds | Adapted | cross-platform-overlay/local-bridge-files.js readBoundedFile |
| BRG-010 | Game exit and account changes | Leave and clear ownership | Clear local state and discard pending reads | Adapted | cross-platform-overlay/local-bridge-relay.js LocalBridgeRelay.clear |
| BRG-011 | Shared Server room | Reciprocal sightings | Send the server ID and the [player list](../bridge/server-bridge.md#overlay-state-and-send-rule). The relay groups the players | Adapted | backend/src/services/relay/worldRosterService.ts computeRooms |
| BRG-012 | Server composer | Requires exact live binding | Enable channel 7 under the [send rule](../bridge/server-bridge.md#overlay-state-and-send-rule) | Adapted | admin-dashboard/src/features/chat/bridgeFeed.ts bridgeSendPayload |
| BRG-013 | Party composer | Independent of roster | Enable channel 4 under the send rule | Adapted | docs/api/backend-api-spec.md channels and limits |
| BRG-014 | Local composer | No export route | Enable channel 0 under the send rule | Adapted | docs/api/backend-api-spec.md channels and limits |
| BRG-015 | Server tab and connection feedback | Appears after first confirmation, reports disconnected sends | Show local status independently of relay availability | Adapted | admin-dashboard/src/features/chat/ChatOverlay.tsx lastBridgeChannelId |
| BRG-016 | Live and self messages | Server and General merge | Display relay rows under the chat rules | Adapted | admin-dashboard/src/features/chat/bridgeFeed.ts mergeBridgeRows |
| BRG-017 | Reconnect and room replay | Room replay | Use connected playback and lastMsgGot. No room history request | Adapted | backend/src/websocket/bridgeConnection.ts watch |
| BRG-018 | Session transcript | Survives hops and reconnects, cleared at game-session end | Keep accepted rows separate from send authority | Parity | admin-dashboard/src/features/chat/bridgeFeed.ts clearBridgeSessionRows |
| BRG-019 | Observed player count | Bound count | Show local names and count without participation flags | Adapted | backend/src/websocket/bridgeConnection.ts observedPlayerStats |
| BRG-020 | Native prototype | Development pairing | Requires FCM relay | Dropped | cross-platform-overlay/native-bridge-prototype.js NativeBridgePrototypeRelay |
| BRG-021 | Cosmetic nameplates | Optional native FCM receiver | Omit the separate FCM transport | Dropped | game-mods/FCMBridge/hudmodloader-bridge/FCMServerBridge.hx updateNameplates |
| BRG-022 | Account-wide legacy lookup | Device lease lookup | No legacy lookup or fallback | Dropped | backend/src/services/relay/overlayServerBridge.ts resolveOverlayBridge |
| BRG-023 | Delivery failures | Send errors | Follow Text Chat errors. Keep drafts. Never retry automatically | Adapted | backend/src/websocket/bridgeConnection.ts send |

## Build and publishing

Owner: [build-and-packaging.md](../build/build-and-packaging.md).

`P` means `Fallout Chat Mod` in source names and `Text Chat Overlay` in output names. `V` is the packaged version without a leading v. Distribution must normalize filenames after bundling. Website means the GitHub Releases of the source repository, including raw files for scripts.

Each ZIP inherits the enclosed artifact's installation, replacement and removal rules. Extract before running. Each source overlay ZIP also contains the optional bridge described in BLD-020.

| ID | Feature | Existing behavior | New behavior | Disposition | Source |
| --- | --- | --- | --- | --- | --- |
| BLD-001 | Windows setup | `P Setup V.exe` installer. | Build `nsis` with app, embedded UI, icon, guide and WebView2 bootstrapper. Rerun to upgrade. Remove through Installed apps. | Adapted | `cross-platform-overlay/package.json` build.win, build.nsis |
| BLD-002 | Windows portable | `P Portable V.exe` with adjacent data. | Sign standalone EXE. Close and replace to update. Delete folder to remove local data. | Adapted | `.github/workflows/build-windows.yml` build-windows, fcmPortable |
| BLD-003 | Linux AppImage | Website and CI `P-V.AppImage` for direct launch includes the guide and KWin rule. | Build `appimage`. Save anywhere executable, set execute permission, replace or delete the file. Normal builds retain installed profile data. | Parity | `cross-platform-overlay/package.json` build.linux |
| BLD-004 | Debian package | `P-V.deb` system install with desktop entry, icon, guide and rule. | Build amd64 `deb`. Install or upgrade local file with apt. Remove `text-chat-overlay` via apt. Package manager owns `/usr` files. Retain settings. | Adapted | `cross-platform-overlay/package.json` build.deb, build.linux |
| BLD-005 | Website setup ZIP | `P Setup V (Windows).zip` with INSTALL-WINDOWS.txt. | Stage BLD-001 and the updated guide at root. | Adapted | `Packaging/package-downloads.ps1` $winStaging |
| BLD-006 | Standard portable ZIP | `P Portable V.zip` with one folder. | Stage BLD-002, versioned README.txt, TCOData/prod/KEEP-TCOData-WITH-THE-EXE.txt and SHA256SUMS.txt inside one `P Portable V` folder. Hash all payload files. Exclude live profiles. | Adapted | `Packaging/package-portable.ps1` $folder, $stage |
| BLD-007 | Website Linux ZIP | `P-V.AppImage (Linux).zip` with INSTALL-LINUX.txt and fallout-chatmod-keepabove.kwinrule. | Stage BLD-003 and BLD-004, guide and retargeted rule at root. Users choose one format. | Adapted | `Packaging/package-downloads.ps1` $linuxStaging |
| BLD-008 | Nexus Windows setup | `P Setup V (Windows)-Nexus.zip` with INSTALL-WINDOWS-NEXUS.txt. | Package BLD-001 with Nexus instructions for manual review. | Adapted | `Packaging/package-nexus-downloads.ps1` Build-Zip Windows |
| BLD-009 | Configured Nexus portable | `P Portable V (Windows)-Nexus.zip`. | Stage the BLD-006 files at archive root for [Windows review](../build/publishing.md#nexus-mods). | Adapted | `Packaging/publish-nexus-release.ps1` $portableGroup, `Packaging/package-nexus-downloads.ps1` $artifacts.Portable |
| BLD-010 | Nexus AppImage | `P V (Linux AppImage)-Nexus.zip` with INSTALL-LINUX-APPIMAGE-NEXUS.txt. | Stage BLD-003, guide and matching rule. | Adapted | `Packaging/package-nexus-downloads.ps1` $artifacts.AppImage |
| BLD-011 | Nexus Debian | `P V (Linux .deb)-Nexus.zip` with INSTALL-LINUX-DEB-NEXUS.txt. | Stage BLD-004 and guide. | Adapted | `Packaging/package-nexus-downloads.ps1` $artifacts.Deb |
| BLD-012 | Windows CLI | `install.ps1` installs latest setup. | Publish for BLD-001. Use registered install directory, compiled per-user mode and `/S`. Require exit 0. | Adapted | `Packaging/windows/install.ps1` $isCurrent, $proc |
| BLD-013 | Linux CLI | `install.sh` offers AppImage or deb. | Manage Prod only. Leave login registration for both formats to the [app](../overlay/game-lifecycle.md). | Adapted | `Packaging/linux/install.sh` INSTALL_FORMAT, APP_PATH |
| BLD-014 | Linux CLI removal | `uninstall.sh` removes managed AppImage integration and accepts `--purge`. | Publish alongside install.sh. Remove only managed Prod files and rules. Purge local profile only on request. Direct deb users to apt. | Parity | `Packaging/linux/uninstall.sh` DATA_HOME |
| BLD-015 | QA | Unsigned QA builds. | Merged into Dev CI artifacts. | Adapted | `cross-platform-overlay/scripts/build-qa.mjs` qaBuildOverrides, `.github/workflows/build-windows-qa.yml` build-windows-qa |
| BLD-016 | QA version lock | QA version lock. | No lock, blessing or obsolete header. | Dropped | `cross-platform-overlay/scripts/build-qa.mjs` computeQaVersion, `docs/deployment/qa-builds.md` QA_ACTIVE_VERSION |
| BLD-017 | Packaged dev | Local builds use production profiles. | Produce setup, portable, AppImage and deb with `P Dev` and V, locally or as CI artifacts. Apply normal format lifecycle in separate roots. | Adapted | `cross-platform-overlay/scripts/build-dev.mjs` passthrough, BUILD_CHANNEL |
| BLD-018 | Experimental portable | Experimental portable EXE or AppImage. | Use Dev portable EXE. No adjacent AppImage data. | Adapted | `cross-platform-overlay/scripts/build-portable-experimental.mjs` common, fcmExperimental |
| BLD-019 | Installer coexistence | Assisted per-user setup with directory choice, desktop and Start menu shortcuts. | Keep wizard and shortcuts. Limit upgrades and shutdown to selected Tauri product. Preserve Electron installs. | Adapted | `cross-platform-overlay/assets/install/installer.nsh` customInit, `cross-platform-overlay/package.json` build.nsis |
| BLD-020 | Optional bridge payload | Optional bundled bridge. | Carry the mod in every overlay for the [installation on request](../bridge/server-bridge.md#installation). Also include the [mod archive](../bridge/server-bridge.md#bridge-mod) under `Optional Server Bridge` for a manual installation. List the required mods in the guide. | Adapted | `Packaging/package-downloads.ps1` Expand-OptionalBridge, `Packaging/qc2-package-contract.py` validate_overlay |
| BLD-021 | Update notice | Electron receives app:update-available over chat and offers manual download. | Needs release metadata from the backend. See LIFE-043 in [game lifecycle](../overlay/game-lifecycle.md). Until then omit the notice and keep manual replacement and CLI upgrades. | Follow-up | `docs/overlay/auto-update.md` app:update-available |
| BLD-022 | Signed releases | Both Windows outputs signed. | Require signature, hash, launch and scan evidence for the exact distributed files. | Adapted | `.github/workflows/build-windows.yml` build-windows, `Packaging/release.ps1` $portableVtExit |

Every Nexus ZIP includes a root `SHA256SUMS.txt` covering all staged files with relative paths, as in `Packaging/package-nexus-downloads.ps1` Write-Checksums. Preserve this manifest.

Portable variants differ in archive layout and upload eligibility. Both ZIPs must contain identical signed EXE bytes. Exact source filenames for nonproduction EXEs are **Unverified**.

The separate `FCM HUD Mod-V (TARGET).zip` is a game widget with its own version. It is outside desktop builds. CI tests and builds the bridge mod from `bridge-mod/` with a pinned Haxe 4.3 compiler. The archive contains only the BA2 with `Interface/TextChatServerBridge.swf` and the guide. Packaging takes the BA2 from this archive. An installer must never write to the game. Only the running overlay does.

Source paths refer to the [reference repository](https://github.com/UNN-Devotek/FCM-Fallout-Chat-Mod/tree/22b24032333aa7d5d247210d861126e7c6f0f6a6).

| ID | Feature | Existing behavior | New behavior | Disposition | Source |
| --- | --- | --- | --- | --- | --- |
| BLD-023 | Nexus Mods publishing | Linux replaces previous files. Windows adds files for review. | CI follows [Nexus rules](../build/publishing.md#nexus-mods) for four overlay archives. No HUD archive. | Adapted | `Packaging/publish-nexus-release.ps1` $platforms, `Packaging/publish-nexus.ps1` Invoke-Nexus, `Packaging/nexus-file-metadata.ps1` Get-NexusExistingDescription |
| BLD-024 | Discord announcement | Bot posts an embed and notifies an opt-in role. | CI sends equivalent [webhook content](../build/publishing.md#discord) without backend or bot. | Adapted | `backend/src/services/discordService.ts` postReleaseAnnouncement, `backend/src/utils/releaseAnnouncement.ts` releaseAnnouncementMessage |
| BLD-025 | Release configuration | Mixed configuration sources. | Validate environment variables before uploading. | Adapted | `Packaging/release.ps1` Import-DotEnv, `backend/src/utils/releaseAnnouncement.ts` nexusModUrl |

# Chat functionality

The [backend contract](../api/backend-api-spec.md) owns the wire format. Rust owns the socket, all chat state and every send decision (`src-tauri/src/chat/`, `src-tauri/src/format.rs`). The page (`src/chat/`, `src/shell/`) shows a projection and submits typed intents. `src/shared/commands.json` lists the commands, event calls and lookup pages for both sides.

## Channel model

One row holds every destination: All, the channels, then PM. The default channel order is Global, Server, Event, Trade, Local, Party, Clan. All is the feed of every channel.

- The [bridge](../bridge/server-bridge.md#overlay-state-and-send-rule) reveals Local and Party when it supplies a send route. The first row that is not ignored reveals them too. They stay revealed until the account changes.
- Server and Local show only while the player is [in a world](../bridge/server-bridge.md#overlay-state-and-send-rule), so not in the main menu. If the selected one leaves, the startup view takes its place and it returns with the next world, unless the player selected another view or has a draft in the present one. A selected channel with a draft stays until the player selects another view, so the text cannot go to another channel.
- The bridge send rule controls sending on game channels. Receiving never enables Send.
- Every delivered row appears in its own channel. Never infer Discord, Raid or Infest channels from text. Guild means Clan, never Party. The [API spec](../api/backend-api-spec.md#channels-and-limits) owns IDs and limits.

| Id | Name | Presentation |
| --- | --- | --- |
| 0 | Local | Hidden until revealed. Only in a world |
| 1 | Global | Tab. All sends to it |
| 2 | Alert | Read-only system rows in All and in every channel. A toast in PM. No composer, no tab |
| 3 | Trade | Tab |
| 4 | Party | Hidden until revealed. Current game team only |
| 5 | Clan | Tab. The relay enforces membership. An empty feed does not show membership |
| 6 | Event | Tab |
| 7 | Server | Only in a world. Current world only |
| 8 | PM | Inbox and threads. See [whispers](#whispers) |

- All shows the rows of every visible channel and Alert in arrival order. It excludes ignored senders and whispers.
- A message typed in All goes to Global. While All holds text, the composer shows the destination.
- Played-back Server rows older than the oldest row of the other shown channels stay out of All. Server rows go when the game exits.

### Default channel

Server becomes available with the first world after the overlay starts, and again after each game exit. A default of Server is then selected from any view, unless Server is hidden or the current view holds a draft.

Until the player selects a view or types, the selected view follows the default as channels appear. The startup view is the saved default if its tab is visible, else All. [Settings](../settings/settings-reference.md) owns the saved default and its repair.

## Tabs and layout

- Tabs that do not fit leave the row from the end. The selected tab always stays. A `⋯` button then follows the tabs. It opens a menu with the collapsed tabs and shows the sum of their badges, or a dot if one of them has a dot. Without collapsed tabs the button is absent.
- A badge shows unseen mentions, `9+` above nine. PM shows unread whispers. All has no badge. A click opens the channel at its oldest match, or the inbox for PM, also in the ⋯ menu.
- Channels follow the saved account order. A channel without a tab keeps its slot. Enter or Space selects a focused tab.
- A grip icon left of All and the space between the tabs move the window. A tab itself never does.
- A drag of a tab starts after 5 px. The dragged tab takes the place of the drop target. It does not select a view and suppresses the click that ends it. Escape, pointer loss or a change of the tab set cancels it.
- Hiding a channel removes it from the row, All, cycling and badges. Hiding the selected channel selects the startup view. [Settings](../settings/settings-reference.md#channel-layout) hold the default channel, visibility, order and colors.
- Next and previous channel keys cycle All, the visible channels and PM in the order of the row. A thread counts as PM. The Global key selects Global, or All when Global is hidden. The Clan key selects Clan.
- Colors persist per account and channel through [settings](../settings/settings-reference.md). The defaults are those of the Text Chat mod: Local `#DB5E5E`, Global `#77E57C`, Alert `#B384E0`, Trade `#C7CEB1`, Party `#85A1C4`, Clan `#CEB1E2`, Event `#FFC0CB`, Server `#F27F5C`, PM `#FFC7A5`. Row chips use the channel color, tabs the accent, message text the theme foreground, unless the player [changes them](../settings/settings-reference.md#colors). Changes repaint existing rows. All foregrounds follow the [contrast rule](#safe-text-and-media).

## Command routing

A message is a command when it starts with `/` after Rust trims it. The first token matches case-insensitively. Rust resolves the route of each draft while the player types.

- An unknown command goes to the relay unchanged on the route of the selected view, with its whisper target.
- A channel shortcut needs a body that does not start with `/`. A malformed shortcut fails with “Not sent. Check the command. /help lists them.”
- In a whisper view, a shortcut or `/w` naming another peer fails with “Not sent. The destination changed. Check it and send again.” A PM draft never changes its audience.

| Trigger | Action |
| --- | --- |
| `/help`, `/keybinds` | Popup with the commands or the current bindings, headed “Only you can see this.” `/help` with a group, such as `/help style`, goes to the relay |
| `/hide` | Hide under the [window rules](../overlay/window-and-rendering.md). No argument |
| `/g`, `/t`, `/e`, `/c`, `/s`, `/p`, `/l` | Send the body to Global, Trade, Event, Clan, Server, Party or Local. The composer shows the destination and the selected view stays. `/s`, `/p` and `/l` follow the [bridge send rule](../bridge/server-bridge.md#overlay-state-and-send-rule) and never redirect |
| `/w`, `/pm`, `/msg`, `/whisper` | One name or a double-quoted name, a space, a body. The composer shows the peer. A malformed command is never forwarded |
| `/re`, `/reply` | Whisper to the last live whisper peer. Without one: “Not sent. No one has whispered to you yet.” The draft stays |
| `/wiki [term]`, `/camp`, `/serverstatus` (`/server-status`), `/nukecodes` | Open a public page in the browser. No cards, no share action. Send a link as an ordinary message |

| Page | Address |
| --- | --- |
| Wiki | `https://fallout.wiki` |
| Wiki search | `https://fallout.wiki/wiki/Special:Search/<term>`. Rust encodes every byte of the term except ASCII letters, digits and `-._~` as `%XX`. A term of `.` or `..`, or with a control character, is refused |
| CAMP database | `https://mrsblobby.github.io/76-CAMPDatabase/Live/` |
| Server status | `https://bethesda.net/en/status` |
| Silo codes | `https://nukacrypt.com` |

Only `/wiki` takes an argument. An event call expands to `<event> event on this server.` and goes to Event (6). It takes no argument and never adds a player count. Other triggers go out unchanged.

The list `relay` of `src/shared/commands.json` names the commands of the relay with their arguments, as its `/help` shows them. It serves only the suggestions and the help popup. Its entries with `moderator` show only while the [account is a moderator](../api/backend-api-spec.md#connected). The relay decides who may run a command.

The 34 event shortcuts (`/acp` A Colossal Problem, `/bob` Beasts of Burden and so on) are the `events` map of `src/shared/commands.json`, which owns the names.

## Send lifecycle

1. Rust trims the text and resolves account, route, peer and final body. It ignores empty input. Only the selected view submits.
2. The count is the number of Unicode scalar values of the final body, without normalization. The counter shows used and allowed counts for every route that sends a message. It turns amber from `ceil(limit × 200 / 255)` and red from `ceil(limit × 241 / 255)`. Overlong text stays editable and the counter shows the excess. Rust refuses to send it, with “Not sent. The message is too long.”, and keeps the draft. It never truncates or splits a token.
3. Before writing, Rust checks account, connection, destination, recipient and final length. The limits are fixed. Rust ignores per-channel limits in `config`.
4. Rust writes one `message` with `whisperTarget` set to the peer for channel 8 and null otherwise. There is no local echo. After the write or queue insertion only the submitted draft clears. On failure the draft stays and the player sees the reason, or “Not sent” for an unwritten message. After a forwarded command is written the player sees “Sent command to server: {verb}”.
5. Rust remembers each written chat message for 10 seconds. A live row with the same channel, text and, for a whisper, target clears the oldest match silently, and so does the timeout. The decoded text of the row must equal the sent text or its decoded form, because the relay can return markup with or without escaping. A match does not prove delivery. If the socket closes first, the player sees “Delivery unconfirmed. Check chat before sending again.” and the newest text of each composer returns to it, but only if that composer is empty. Commands are not remembered.
6. After a write or queue insertion on any channel except PM, Rust asks the window to return focus to the game under the [window rules](../overlay/window-and-rendering.md). A whisper keeps the input focused.

Other refusals: “Still working on the last request. Try again.” (another send in flight), “Not sent. Start Fallout 76 first.”, “Not sent. No live data from the game. Check that bridge mode is on.”, “Not sent. No other player found.” and “Not sent. This channel needs a connection.” (game channels), “Not sent. Only plain Global, Trade and Event messages wait for a connection.” (offline, not queueable), “Not sent. Chat is disconnected.” (not connected at write time).

While a game channel cannot send, the composer also shows the [bridge messages](../bridge/server-bridge.md#overlay-state-and-send-rule). The draft stays and sending resumes without reselection.

### Offline queue

- While disconnected, only ordinary plain text for Global, Trade and Event is queued. Commands, shortcuts and other channels stay drafts.
- The queue holds 50 entries in memory. The oldest goes first when full. An entry older than five minutes is dropped, time asleep included. The header shows `<n> queued` while the queue is not empty. Sign-out and account switch clear it.
- After `connected`, the queue drains in order at one message per second. New queueable messages join its end until it is empty. A failed write stops the drain. Only entries that were definitely not written stay. An entry of uncertain delivery returns to its composer if that is empty. A written message is never queued again.

## Receive lifecycle

Rust processes `connected.oldMsgs` in the supplied order before live arrivals. It drops a playback row that a stored row matches under the [playback cursor rule](../api/backend-api-spec.md#playback-cursor), which also governs the resume point. No older history exists than playback and the rows in memory.

Live rows append in socket order. Rows from a stale socket are rejected. One increasing sequence per account numbers the rows, and one stored row serves every view. Playback never pings, restores the window, raises badges or sets the quick-reply peer.

Alert rows show as system rows even when `sender` is empty. The sender `SYSTEM` shows as “System”. They have no ignore and no reply.

After a sleep of the computer or more than 30 seconds offline, a reconnect shows “Reconnected. Some messages may be missing.”

## Whispers

`sender` wrote the whisper and `whisperTarget` receives it. If the sender is this player, the peer is the target and the row starts with “to {peer}:”. Otherwise the peer is the sender and the row starts with “{peer}:”.

The relay can send a whisper without a target. A live row of this player then belongs to the peer of the oldest whisper with the same text that still waits for its echo. Another own whisper without a target, for example in playback, is left out, because its peer is unknown. Until an echo proves the own name, a sender that differs from the peer of the sent whisper counts as this player.

The relay does not tell players their own name ([open question](../plan/open-questions.md#questions-with-working-defaults)). The overlay takes it from the sign-in, from the bridge or from the sender of an echo: a live row that repeats channel, text and target of a [remembered message](#send-lifecycle). Another player can send the same public text, so a public echo gives the name only if the previous public echo has the same sender. The name in the game can differ from the name on the relay, and the overlay keeps both. If sender and target are two own names, the sender of the last proven echo is the name of this account. Without one the whisper counts as received. Names compare trimmed and ignoring case. An own name that is neither sender nor target has no effect. Without an own name a whisper counts as received. Stored whispers are corrected when the name becomes known.

Peers with different spelling stay separate. Whisper text never appears in suggestions, notices or All.

- The inbox lists one thread per exact peer, newest first, with the peer, an unread badge, the time of the last row and a preview “{speaker}: {text on one line}”. The search field (“Type to search...”) matches peer, preview and every message of the thread.
- A typed name offers “New whisper to {name}” for the name as typed and for up to four recent matching public senders that have no thread. An empty inbox says “No Private Messages Yet...”.
- A thread opens with a “< BACK TO INBOX” button and the peer name above the shared feed. It sends only on channel 8 to that peer. The row menu item Message opens it and focuses the composer. The peer keeps its directional controls so that a reply reaches the right player. The display strips them.
- Threads and unread counts live in memory on this device. Opening a thread clears its count.
- A live whisper, sent or received, sets the `/re` peer. A draft that starts with `/re` follows it. The peer clears when its sender becomes ignored.

## Attention and ignore rules

- The ignore list applies before feed projection, search, badges, sound and auto-appear. It matches the trimmed sender as the feed shows it, without directional controls. A rename bypasses it and namesakes can be hidden. Alert rows are exempt. A name proves neither ownership nor authority. The row menu adds a name. [Settings](../settings/settings-reference.md) lists and removes names.
- For eligible live chat, skip known self, ignored, hidden and stale rows. Sender identity differs from matching a pending body. With unknown identity, trust the viewer-specific mention flag and allow keyword matches with possible self matches. Whisper rows use their own unread counts and trigger no auto-appear. Alert triggers no keyword notification.
- `hasMention` marks a personal mention. So does `@` with an [own name](#whispers) in a message of another player, also in playback. It ignores case. A letter, digit, underscore or hyphen after the name, also after periods, or a letter or digit before the `@` prevents the match. Any other `@name` token matching `@[A-Za-z0-9_.-]{2,32}` is only bold and in the mention color.
- A row gets a 2 px left border and a 7% fill in the [mention color](../settings/settings-reference.md#appearance) when `hasMention` is true or a keyword matches. Keywords are trimmed, lowercased and at least two characters. A keyword matches the lowercased decoded text at its start or after a character outside ASCII letters and digits. No trailing boundary is needed: `fix` matches `fixer` and fails on `prefix`. [Settings](../settings/settings-reference.md) owns keywords, sounds and volumes.
- Every eligible match asks the [lifecycle](../overlay/game-lifecycle.md) to show the overlay without focus or channel change. A match in a view that does not show it also raises its channel's mention count.
- A mention, a keyword match and a whisper that counts as unread play the notification sound. Every other eligible message plays the new message sound. `none` is silent. A channel or conversation that is not on screen plays each of the two sounds once, until the player opens it. For 3 s after a sound no message sound plays, and for 3 s after a notification sound no other notification sound. Volumes are clamped to 0 to 1. An audio error does not stop chat.
- The unread dot is 6 px and static. It marks a channel tab when a live row arrives there, the current view does not show it and the setting is on. All shows every channel, so no tab gets a dot meanwhile. Selecting a channel clears its dot, and selecting All clears all. Switching the setting off clears all dots.
- A badge opens its channel. The Jump to mention button chooses the channel with the most unseen mentions, ties by display order. Rust takes the target before it clears counts. The jump centers the oldest match and stops bottom following. Further jumps cycle through that channel's matches in time order. Opening a channel clears its mention counts.

## Composition and feed

### Composer

- Enter sends. Shift+Enter adds a line. Enter during IME composition is ignored. The box grows to five lines, then scrolls. Pasted text is plain.
- The placeholder is “Type a message...”. Without an account the box is disabled and says “Sign in to chat.” or “No account linked yet.”.
- When the route leads elsewhere than the selected view, a line “To {channel or peer}” or “Command to {channel or peer}” shows the destination, and the input takes its color.
- The page keeps one draft per channel and per whisper peer, in memory. Edits reach Rust one at a time, newest only, and Rust returns route and count. A change from Rust never replaces text that Rust has not seen. A send clears only the submitted text. There is no input log and no arrow recall.
- After `@` and 1 to 32 name characters, the box suggests up to four recent public senders whose name starts with them. A `/` at the start suggests commands and event calls by case-insensitive prefix. A space may follow, so that `/style ` lists its subcommands. The list opens upward, with the last entry or the exact match selected. Arrows wrap. Enter or Tab inserts the choice and a space. Escape dismisses.
- A click on a sender name inserts `@name ` at the caret. Reply in the row menu puts `@name ` once at the start of the draft.

### Feed rows

- A row shows in line: channel chip `[Name]`, time, tag `[tag]`, sender and colon, body. Whisper rows have no chip. The Alert chip is plain text. Another chip opens its channel.
- The time is local, 12-hour or 24-hour, hours and minutes, at 0.82 em. An invalid timestamp shows nothing. [Settings](../settings/settings-reference.md) owns the switches.
- Flair grants no permission.
- All text outside of buttons and drag areas can be selected and copied with the keys of the system. A right click outside of fields and rows offers Copy for the selection, Copy {name} on a name of the player list, and Select all for the popup, panel or feed. Fields keep the menu of the system. The player list stays open while part of it is selected. The click that ends a selection on a sender inserts no mention.
- The row menu (right click) offers what applies: Copy for a selection, Reply, Message, Copy Message, Copy Username, Ignore. Message and Ignore are for other players. For them a [moderator](../api/backend-api-spec.md#connected) also gets, unless the name contains `"`, Mute, Unmute, Ban, Unban, Add note, Send mod notice and Bonk, here and on a name of the player list. Each writes its command with the name into the composer, where the moderator completes and sends it. A text that was there returns when the command is sent or cleared. Alert has Copy Message only. A click outside or Escape closes it. A copy shows “✓ COPIED” for 1,200 ms. A clipboard failure shows “Could not copy to the clipboard.”
- An empty feed says “No Radio Signals Detected...”, or “No Private Messages Yet...” in a thread.

### Feed bounds

| Resource | Bound and behavior |
| --- | --- |
| History | At most 2,000 accepted rows per active account, whisper and playback rows included, and at most 16 MiB of their message text. The oldest arrival goes first, with its dependent indexes, badge targets and empty threads. Transcripts are not persisted |
| Rendering | Start with the newest 100 matching rows. Shift by 100, at most 300 mounted. Measured spacers stand in for unmounted rows. The first visible row and its pixel offset stay fixed across reflow and prepends. If that row is evicted, the nearest survivor anchors |
| Scrolling | Within 60 px of the top, reveal the older cached page. Following resumes within 80 px of the bottom. An upward scroll in that range keeps the reader's place. Every scroll that neither the overlay nor a layout change caused is the reader's, also from middle-click scrolling, text selection and keyboard focus. A scroll by the overlay never ends following, also while a mouse button is down or after its release was lost. After a layout change the feed re-pins only while following. A focus request for the composer always returns to the newest rows. While the reader is away from them and a newer row arrived, the button “New messages” over the end of the feed returns there. A feed that fits into the window after a resize follows the newest rows again. The reader's anchor is restored after hide and reveal |
| Formatting | Rust parses each row once. Composer keystrokes do not rebuild rows |
| Jumps | Move at once. An eviction would stop a smooth scroll before its target |

## Safe text and media

Rust tokenizes the message body and tag as inert HTML fragments. It runs no code, builds no browser document and fetches nothing. It emits a flat `Vec<ChatSpan>` for the body and derives plain text from the same spans.

```rust
enum ChatSpan {
    Text { value: String, style: Option<TextStyle> },
    Break,
    Link { label: String, url: String },
}
struct TextStyle { bold: bool, italic: bool, underline: bool, color: Option<TextColor> }
enum TextColor { Mention, Rgb(Rgb) }
```

| Input | Output |
| --- | --- |
| Text nodes | Decode HTML named and numeric references once. Normalize CRLF and CR to LF. Emit Break for each LF. Drop control characters except tab |
| `br` | One Break |
| `b`, `i`, `u` | Bold, italic and underlined text. They nest and can close in any order. Bold text without a color of the relay takes the accent color |
| `font` with `color` | Text color. The innermost valid color counts. `[[MENTION_COLOR]]`, with or without a leading `#`, is the [mention color](../settings/settings-reference.md#appearance) of the player. Other attributes and invalid colors have no effect |
| `script`, `style`, `template`, `iframe`, `object`, `svg`, `math` | Discard the whole subtree, text included |
| Other elements, including anchors and images | Strip tags and every attribute. Keep descendant text. Ignore comments and declarations |
| Plain HTTP(S) URL in decoded text | Emit Link after validation. Ignore supplied anchor destinations. Trailing `.,!?:;)]}` stay text. A link keeps its own style |

Tag names match case-insensitively. Decoded text is never parsed again. Literal angle-bracket text stays literal. The page renders only trusted components and text nodes, in the composer too, and never injects HTML, handlers, class names, resource addresses or styles from markup. The fixed styles and validated colors above are the only exception. The directional controls U+202A to U+202E, U+2066 to U+2069, U+200E, U+200F and U+061C are removed from text, sender and tag, and control characters from sender and tag. All sender and status fields are literal text. The sender is the key for whispers, ignored players and own messages, so markup in a name would show and break these matches.

The relay may wrap `tag` in a `font` element in live messages. It sends plain text in `oldMsgs`. Rust strips markup and control characters. It ignores the font color and omits blank tags.

The row shows the tag before the sender in `tagColor`. If the entire tag is one character from this table, the row shows the corresponding donor icon. Otherwise it shows the text or emoji as sent. In the text of an Alert these characters show the icons too, because the relay writes its lists for the font of the mod. `[MOD]` keeps its brackets. Own messages without a tag, except whispers, show `[MOD]` in `#2973d4` while the relay names the account a [moderator](../api/backend-api-spec.md#connected). Only this overlay adds it, so it does not show what other players see.

| Donor level | Character |
| --- | --- |
| 1 | `¬` (U+00AC) |
| 2 | `»` (U+00BB) |
| 3 | `¹` (U+00B9) |
| 4 | `´` (U+00B4) |
| 5 | `«` (U+00AB) |
| 6 | `µ` (U+00B5) |
| 7 | `·` (U+00B7) |
| 8 | `¸` (U+00B8) |
| 9 | `º` (U+00BA) |

A link must be an absolute HTTP or HTTPS URL with a host and no credentials, whitespace, backslash, control or directional character. The label is the host without a leading `www.`, plus `/…` for a path, query or fragment, capped at 32 characters. A longer host loses its start, so that the end that names the site always shows. The full address shows on hover. A click, Enter or Space opens it in the browser after Rust revalidates it against a retained row that is not ignored. The chat window never navigates.

`color`, `tagColor`, `msgColor` and font colors take six hexadecimal digits with an optional leading `#`. `color` applies to the sender, `tagColor` to a nonempty tag and `msgColor` to the message text, where a font color wins. Each falls back to the local default. Arbitrary CSS is never accepted.

Styles of the relay always win over the [colors of the player](../settings/settings-reference.md#colors), so that a donor looks the same for everyone:

- The own name takes `color`, then the color for the own name, then the accent. A row counts as own when its sender equals the account name, ignoring case.
- Any other name takes `color`, then the color for other names, then the accent. An own whisper shows “to {peer}”, which names the other player.
- `tagColor`, `msgColor` and font colors apply before the color for message text. The player cannot change icons, tags and their colors.

Every foreground, channel colors included, needs a contrast of at least 4.5 to 1 against the nominal opaque chat background, also when the player chose it. The page blends a color below that with white, or with black on a light background, in steps of 5 % until it reaches the contrast. Text keeps a dark outline on transparent backgrounds, or a white one if the player chose a light background. Contrast over arbitrary game pixels cannot be guaranteed.

## Emoji and media

- The picker is a 340 by 360 popup inside the viewport. It focuses its search field, which matches emoji keywords. Escape or a click outside closes it. A selection inserts the emoji at the caret and closes it.
- Recent holds 16 distinct native emoji per account, newest first. A pick and the emoji of a written or queued message move to the front. [Settings](../settings/settings-reference.md) stores them and rejects non-emoji values.
- A Discord token `<:name:id>` or `<a:name:id>` (name of letters, digits and `_`, numeric id) shows as `:name:`. There is no custom emoji catalog and no GIF search.
- There are no embed cards.

## Status and notices

- The header shows a dot, green after `connected` and red otherwise. Hover, focus or click opens the connection text and, in a world, “{n} observed on Server” with the names. The popup stays while the pointer is on it and scrolls when the names do not fit. It closes 250 ms after the pointer leaves. The [bridge](../bridge/server-bridge.md#overlay-state-and-send-rule) supplies them. With pinned server statistics on, the header also shows in a world `{n} Server`.
- The actions menu offers Refresh, Settings, Minimize and Quit. Refresh reads the account again and replaces the connection, so the relay sends the present role of the account and the chat since the last row. The feed and the drafts stay. The close button hides the overlay.
- A local notice is one replaceable toast of 3.5 seconds, drawn above open popups and hidden while the overlay is collapsed. It never enters the feed. Below the toast these states stay as a line with their action until they end: no usable account, an unsaved renewal, a connection problem and an expiry within 5 minutes.
- The footer shows the bound keys, `/help` and `v{version}`, plus ` [DEV]` in a Dev build. [Settings](../settings/settings-reference.md) can turn it off.

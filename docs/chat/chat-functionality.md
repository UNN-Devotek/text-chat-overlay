# Chat functionality

The [backend contract](../api/backend-api-spec.md) owns the wire format. Rust owns the authenticated socket. The webview receives display state and submits typed intents. The dashboard LiveFeed, public polling, website settings and standalone HUD controls are out of scope.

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

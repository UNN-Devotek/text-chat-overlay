# Open questions

The backend author and the game mod author answer these questions. The project owner has no open decisions and supports every recommendation.

- Reply once per row. "As recommended" is enough. Source IDs name the document area.
- The default applies until a reply arrives. Each blocker affects only the named work.
- After the respondent accepts a recommendation, move the answer to the owning document and remove the row.

## Backend author

### Blocking

| Question | Source IDs | Default and impact | Recommendation |
| --- | --- | --- | --- |
| May one account keep two connections? On Dev a second sign-in closes both, also the new one. | OQ-API-31 | One connection per overlay, reconnect with backoff. The overlay and the in-game mod then disconnect each other. | Keep both open and deliver each message to both. Players run the overlay beside the in-game mod. |
| Is `whipserTarget` on incoming rows a typing error, and why is it empty on every whisper, also on the copy of the sender? The in-game mod reads and sends `whisperTarget`. Does `newAuthToken` carry `expiresAt` or `expires_at`? | OQ-API-27 | Send `whisperTarget`. Read both spellings of both fields. Without a target use the peer of the oldest unconfirmed whisper with the same text. | Correct the row field to `whisperTarget` and set it to the recipient on both copies, or no client can show whom an earlier whisper went to. Use `expiresAt`, as in the token file. |
| Can the in-game mod write the registered name into the token file? | OQ-API-29 | Take the name from the [bridge mod or the player](../auth/auth-and-token-storage.md#name-for-the-sign-in). | The mod writes `name` beside `token` and `expiresAt`. Then ID, name and token come from one source and nobody types a name. |
| Which slash commands and event shortcuts does the relay own? Which arguments and success or failure responses apply, especially for Clan management, moderation and player reports? | OQ-API-20, OQ-CHAT-04 | Expand events locally unless the relay owns the trigger. Forward other unhandled commands unchanged. Show only observed results. Command help and management views need documented formats. | The relay owns every command the mod supports and answers each with an Alert to the sender only. Publish names and arguments. Start with Clan invite, kick and leave, then mute and `/report <player> <reason>`. Keep event shortcuts in the overlay unless the relay lists them. |
| Which Unicode unit and normalization rules set the message length? Which versioned `config` keys override the per-channel limits, and when do they reset? | OQ-API-18, OQ-CHAT-03 | Count Unicode scalar values, no normalization. Keep the fixed limits. | Count code points, no normalization. Send overrides in [`limits`](#proposed-relay-additions). They last until the connection closes, then the fixed limits return. |
| Will the existing WebSocket carry approved overlay release metadata? How will it name the channel and version? | OQ-LIFE-01 | No automatic notices, no version indicator. | Yes, as [`overlay_version`](#proposed-relay-additions). One relay serves one channel, so the version is enough. Never send a download URL. The overlay opens only its compiled listing. |

### Questions with working defaults

| Question | Source IDs | Default | Recommendation |
| --- | --- | --- | --- |
| Does `x-textchat-mod-version` identify the overlay or the game mod? Does the upgrade need more than that header, a consistent User-Agent and the standard WebSocket headers? | OQ-API-02 | Send the overlay version and the listed headers. | The header is the version of the connecting client. Tell clients apart by User-Agent. Require nothing else. Allow the overlay User-Agent in the Cloudflare bot rules. |
| Which Ping interval, Pong timeout, authentication deadline and retryable close codes apply? | OQ-API-04 | Answer Pings, never send one. Treat [120 seconds without a frame](../api/backend-api-spec.md#connection-lifecycle) as a dead connection, so a message can be lost unnoticed for that long. Allow 15 seconds each for connecting and authentication. Retry transient failures with jitter up to 16 seconds. Honor a longer Retry-After. | Ping every 30 seconds, answer client Pings, allow 15 seconds for authentication. Use close code 1008 only for clients that must not retry. With a published interval the overlay can reconnect after 90 seconds without a frame. |
| Which decimal key spellings and integer ranges in `tokens` map to `auth.id`? | OQ-API-08 | Require canonical decimal IDs of up to 20 digits. Reject ambiguous aliases. | The key is `auth.id` in plain decimal: no sign, spaces or leading zeros. Confirm that the service stores IDs above the 64-bit range. |
| Is wire `expires_at` against file `expiresAt` intended? Can the file hold fractional milliseconds? | OQ-API-09, OQ-API-10 | Translate the key on write. Require a nonnegative integer on the wire. Accept finite nonnegative numbers in the file. | Keep both spellings, because the mod depends on them. Write whole milliseconds in the file. Keep accepting fractions. |
| Does a renewal invalidate the old token at once, also for a concurrent mod connection? | OQ-API-11 | Use the replacement for reconnects, with no fallback to the old token. | No. Keep the old token valid until its original expiry. Send the replacement to every open connection of the account, so the mod and the overlay cannot sign each other out. |
| How long is a token valid, when does the relay renew it, and what happens when it expires in a session? | OQ-API-12 | Request no refresh. Keep the connection until the relay ends it. | Keep a token valid at least 90 days after its last renewal. Renew when a quarter of the lifetime remains, and right after authentication if that point has passed. An open connection continues past expiry until its normal limit. |
| Why does the Dev relay answer accepted `joinServer` and `serverList` messages with `error` and code `unsupportedMessage`? | OQ-API-30 | Ignore the code. A message the relay really does not support then goes unnoticed. | Send no answer to them. |
| Why is `hasMention` true on every live message, for the sender and all receivers? | OQ-API-32 | Follow the field. Every live row then counts as a mention. | Set it only for a player whose name the message mentions, as in playback. |
| How do the accounts, Clans and bans of Fallout Chat Mod move to the new service? | OQ-AUTH-07 | Players register again. Nothing else moves. | Decide it with the planned Steam and Game Pass sign-in. A Steam account linked in Fallout Chat Mod can then identify the player. |
| Does a null `lastMsgGot` request the same playback as omitting it? | OQ-API-05 | Omit an absent cursor. | Yes. Treat null and omitted the same. |
| Is `lastMsgGot` inclusive, shared across channels and valid across restarts? | OQ-API-06 | Resend the greatest timestamp of the account session unchanged, on reconnect only. | Make it inclusive, shared across channels and valid across restarts. An exclusive cursor can lose rows with equal timestamps. The overlay playback rule skips repeats. |
| How is `connected.oldMsgs` ordered and bounded? | OQ-API-07 | Keep array order. Skip a playback row that matches a stored timestamp, channel, sender and message. Keep every live occurrence. | Send the oldest row first. Limit playback to 50 rows per channel, so a busy Global does not push out Clan and DM rows. |
| Can live chat arrive before `connected`? | OQ-API-14 | Accept live messages only after `connected`. | No. Hold live rows until `connected` is sent. |
| Which nullable message fields may be omitted? Must clients send `whisperTarget: null` outside DMs? | OQ-API-17 | Send null. On receipt require only `type`, `timestamp`, `sender`, `channel` and `message`. | Send every field in both directions, null where there is no value. |
| How can the overlay identify its own rows and tie an echo or a rejection to one send? | OQ-CHAT-02 | Take the own name from the bridge or from the [echo of a sent message](../chat/chat-functionality.md#whispers). Until then an own whisper from another client counts as received. Keep both names if they differ. A 10-second delivery hint covers the send. A matching echo clears it without proving delivery. | Add the registered [`name`](#proposed-relay-additions) to `connected`. Return an optional `client_ref` on the echo to the sender and on `error`. The name identifies own rows. The `client_ref` confirms one send. |
| Which rate windows apply, and how does the relay signal drops, truncation or throttling? | OQ-API-19 | Show the returned text. Silence leaves delivery unknown. | Reject instead of truncating or dropping. Return `error` with code `rateLimited` and [`retry_after_ms`](#proposed-relay-additions), or code `tooLong`. |
| Does the relay escape `<` and `>` in the text of players? | OQ-API-23 | Show [the fixed set of styles](../chat/chat-functionality.md#safe-text-and-media) wherever it arrives. A player who types markup then styles the own message. | Escape all player text. Only the relay adds markup. |
| Will the relay keep `sender` free of markup? | OQ-API-33 | Treat `sender` as literal text. | Yes. Send player styles in own fields beside `sender`, as with `tagColor`, because `sender` is the key for whispers, ignored players and own messages. |
| How does the relay decide Clan access and other send permissions? | OQ-API-25 | Assume no permission discovery. Treat eligible submissions as unconfirmed until feedback arrives. | Return `error` for a message to a channel the player may not use, such as Clan without a Clan. The overlay can then show the reason. |

### Proposed relay additions

The [sign-in](../auth/auth-and-token-storage.md#sign-in-with-the-service) messages are specified there. These optional fields and values are also not in the [backend contract](../api/backend-api-spec.md). The overlay must not use them until the backend author adopts them. Older clients ignore unknown fields.

| Field | Message | Value | Answers |
| --- | --- | --- | --- |
| `name` | `connected` | Registered name of the account | OQ-CHAT-02 |
| `limits` | `config` | Character limit by channel ID, such as `{"1": 300}` | OQ-API-18, OQ-CHAT-03 |
| `overlay_version` | `config` | Latest overlay release for the channel of this relay | OQ-LIFE-01 |
| `client_ref` | `message` in both directions, `error` | String of up to 36 characters chosen by the sender. Returned only to the sender | OQ-CHAT-02 |
| `code` | `error` | New values `rateLimited` and `tooLong` | OQ-API-19 |
| `retry_after_ms` | `error` | Delay before the next send on that channel | OQ-API-19 |

## Game mod author

Every question has a working default.

| Question | Source IDs | Default | Recommendation |
| --- | --- | --- | --- |
| Does the mod run on the Game Pass edition, and where does it write the token file there? | OQ-AUTH-06 | Search the game folder only. A Game Pass player whose token file is elsewhere cannot use the overlay. | Confirm the path. Game Pass folders can be read-only, so the ZFE script extender then writes below `Documents/My Games/Fallout 76`. |
| Does the mod provide a shared writer lock or completion signal for `textchat.json` updates? | OQ-AUTH-01 | Compare again before replacing the file. A race remains. | Add no lock. The mod rereads the file before each write, changes only its own entry and replaces the file by rename. The race lasts milliseconds and costs one renewal if the old token stays valid (OQ-API-11). |
| Which key opens the in-game chat by default, and can the player change it? | OQ-SET-01 | Assume Insert, which also opens the input of plugin 0.2.9. | Publish the default key and where to change it. Setup can then warn when the overlay uses the same key. |

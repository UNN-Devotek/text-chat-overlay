# Open questions

The backend author and the game mod author answer these questions. The project owner has no open decisions and supports every recommendation.

- Reply once per row. “As recommended” is enough. Source IDs name the document area.
- The default applies until a reply arrives. Each blocker affects only the named work.
- A recommendation takes effect after the respondent accepts it. Then move the answer to the owning document and remove the row.

## Backend author

### Blocking

| Question | Source IDs | Default and impact | Recommendation |
| --- | --- | --- | --- |
| Is `whipserTarget` on incoming rows a typing error? The in-game mod reads and sends `whisperTarget`. Does `newAuthToken` carry `expiresAt` or `expires_at`? | OQ-API-27 | Send `whisperTarget`. Read both spellings of both fields. | Correct the row field to `whisperTarget`, because the mod shows no recipient otherwise. Use `expiresAt` as in the token file. |
| Why does the Dev relay close the connection directly after `connected`? | OQ-API-28 | Reconnect with the usual delays. No chat works on the Dev relay. | Keep the connection open. Answer a rejected `auth` with `authError` instead of an Alert. |
| Where does the overlay get `auth.name`? The token file has no name, and the bridge knows it only while the game runs with the bridge mod. | OQ-API-29 | Read `name` beside `token` in the token file. Without it the relay rejects `auth`. | The in-game mod writes `name` beside `token` and `expiresAt`. The overlay then has the ID, name and token of each account from one source and nobody types a name. |
| May the overlay send the player lists as the in-game mod does? The mod adds `nearbyPlayers`, `partyMembers`, `serverPlayerCount`, `isWanted` and `isOnPrivateWorld` to every `message`. It sends the server in `joinServer`, whose fields are unknown. | OQ-BRG-03 | Show delivered rows. Send nothing on Local (0), Party (4) and Server (7). Blocks sending on these channels. | Yes. Share the fields of `joinServer` and the required fields of `message`. They replace the proposed [`gameContext`](../bridge/server-bridge.md#proposed-relay-frame) if they can carry the same lists. Connect only players who list each other, as in the [relay requirements](../bridge/server-bridge.md#relay-requirements). The overlay needs no answer to them. |
| What does the in-game Text Chat mod report about its server, party and nearby players? | OQ-BRG-05 | Mod and overlay players have separate conversations. | Report the same three name lists for one shared relay rule. |
| Which slash commands and event shortcuts does the relay own? What arguments and success or failure responses apply, particularly for Clan management, moderation and player reports? | OQ-API-20, OQ-CHAT-04 | Expand events locally unless the relay owns the trigger. Forward other unhandled commands unchanged. Show only observed results. Command help and management views need documented formats. | The relay owns every command the mod already supports and answers each one with an Alert to the sender only. Publish the names and arguments. Start with Clan invite, kick and leave, then mute and `/report <player> <reason>`. Keep event shortcuts in the overlay unless the relay lists them. |
| Which Unicode unit and normalization rules determine message length? Which versioned `config` keys override per-channel limits and when do they reset? | OQ-API-18, OQ-CHAT-03 | Count Unicode scalar values without normalization. Keep fixed limits until overrides are defined. | Count Unicode code points without normalization. Send overrides in [`limits`](#proposed-relay-additions). They apply until the connection closes, then the fixed limits return. |
| Will the existing WebSocket carry approved overlay release metadata? How will it identify the channel and version? | OQ-LIFE-01 | Omit automatic notices and the version indicator. | Yes, as [`overlay_version`](#proposed-relay-additions). Each relay serves one channel, so the version is enough. Never send a download URL. The overlay opens only its compiled listing. |

### Questions with working defaults

| Question | Source IDs | Default | Recommendation |
| --- | --- | --- | --- |
| Does `x-textchat-mod-version` identify the overlay or game mod? Does the WebSocket upgrade need anything beyond that header, a consistent User-Agent and standard WebSocket headers? | OQ-API-02 | Use the overlay version and listed headers. | Treat the header as the connecting client’s own version and tell clients apart by User-Agent. Require nothing else. Allow the overlay’s User-Agent in the Cloudflare bot rules. |
| What Ping interval, Pong timeout, authentication deadline and retryable close codes apply? | OQ-API-04 | Answer Pings and never send one. Treat [120 seconds without a frame](../api/backend-api-spec.md#connection-lifecycle) as a dead connection, so a message can be lost without notice for that long. Allow 15 seconds each for connection and authentication. Retry transient failures with jitter up to 16 seconds, respecting longer Retry-After values. | Ping every 30 seconds, answer Pings of the client and allow 15 seconds for authentication. Use close code 1008 only for clients that must not retry. With a published interval the overlay can reconnect after 90 seconds without a frame. |
| Which decimal key spellings and integer ranges in the `tokens` object map to `auth.id`? | OQ-API-08 | Require canonical signed 64-bit decimal IDs. Reject ambiguous aliases and overflow. | Use positive 64-bit integers. The key is `auth.id` in plain decimal, without a sign, spaces or leading zeros. |
| Is the difference between wire `expires_at` and file `expiresAt` intentional? Can the file contain fractional milliseconds? | OQ-API-09, OQ-API-10 | Translate the key on write. Require nonnegative integer milliseconds on the wire and accept finite nonnegative numbers in the file. | Keep both spellings, because the mod already depends on them. Write whole milliseconds in the file and keep accepting fractions. |
| Does renewal immediately invalidate the old token, including for a concurrent mod connection? | OQ-API-11 | Use the replacement for reconnects without fallback. | No. Keep the old token valid until its original expiry and send the replacement to every open connection of the account. The mod and the overlay then cannot sign each other out. |
| How long is a token valid, when does the relay attempt renewal and what happens if a token expires during a session? | OQ-API-12 | Request no refresh. Keep the connection until the relay ends it. | Keep a token valid for at least 90 days after its last renewal. Renew when a quarter of the lifetime remains, and directly after authentication if that point has passed. Let an open connection continue past expiry until its normal limit. |
| How do the accounts, Clans and bans of Fallout Chat Mod move to the new service? | OQ-AUTH-07 | Players register again. Nothing else moves. | Decide it together with the later sign-in through Steam and Game Pass. A Steam account that is linked in Fallout Chat Mod can then identify the player. |
| Does a null `lastMsgGot` in authentication request the same playback as omitting it? | OQ-API-05 | Omit an absent cursor. | Yes. Treat null and an omitted field the same. |
| Is `lastMsgGot` inclusive, shared across channels and valid across restarts? | OQ-API-06 | Reuse the account session’s greatest timestamp unchanged on reconnect only. | Make it inclusive, shared across channels and valid across restarts. An exclusive cursor can lose rows with equal timestamps. The overlay’s playback rule skips the repeats. |
| How is `connected.oldMsgs` ordered and bounded? | OQ-API-07 | Preserve array order. Skip playback matching a stored timestamp, channel, sender and message. Keep every live occurrence. | Send the oldest row first and limit playback to 50 rows per channel, so that a busy Global does not push out Clan and DM rows. |
| Can live chat arrive before `connected`? | OQ-API-14 | Accept live messages only after confirmation. | No. Hold live rows until `connected` is sent. |
| Which nullable message fields may be omitted? Must clients send `whisperTarget: null` outside DMs? | OQ-API-17 | Send null. Require only `type`, `timestamp`, `sender`, `channel` and `message` on receipt. | Send every field in both directions, with null where there is no value. |
| How can the overlay identify its own rows and associate an echo or rejection with one send? | OQ-CHAT-02 | Take the own name from the bridge or from the [echo of a sent message](../chat/chat-functionality.md#whispers). Until then an own whisper from another client counts as received. Keep both names if they differ. A 10-second delivery hint covers the send. A matching echo clears it without proving delivery. | Add the registered [`name`](#proposed-relay-additions) to `connected` and return an optional `client_ref` on the sender’s echo and on `error`. The first identifies own rows. The second confirms one send. |
| What rate windows apply and how does the relay signal drops, truncation or throttling? | OQ-API-19 | Display returned text. Silence leaves delivery unknown. | Reject instead of truncating or dropping. Return `error` with code `rateLimited` and [`retry_after_ms`](#proposed-relay-additions), or code `tooLong`. |
| Which color formats, HTML elements and mention conventions can arrive? | OQ-API-23 | Validate six-digit RGB with optional leading `#`. Render safe text, breaks and links. Use `hasMention` for personal matches. | Use `#RRGGBB` colors and keep `hasMention` as the only mention signal. Escape all player text and publish the list of tags the relay itself adds. |
| How does the relay determine Clan access and other send permissions? | OQ-API-25 | Assume no permission discovery. Treat eligible submissions as unconfirmed until feedback arrives. | Return `error` for a message to a channel that the player may not use, such as Clan without a Clan. The overlay can then show the reason instead of losing the message. |

### Proposed relay additions

The messages for [sign-in](../auth/auth-and-token-storage.md#sign-in-with-the-service) and [game context](../bridge/server-bridge.md#proposed-relay-frame) are specified in their documents. These optional fields and values are not part of the [backend contract](../api/backend-api-spec.md) either. The overlay must not use them until the backend author adopts them. Older clients ignore unknown fields.

| Field | Message | Value | Answers |
| --- | --- | --- | --- |
| `name` | `connected` | Registered name of the account | OQ-CHAT-02 |
| `limits` | `config` | Character limit by channel ID, such as `{"1": 300}` | OQ-API-18, OQ-CHAT-03 |
| `overlay_version` | `config` | Latest overlay release for this relay’s channel | OQ-LIFE-01 |
| `client_ref` | `message` in both directions, `error` | String of up to 36 characters chosen by the sender. Returned only to the sender | OQ-CHAT-02 |
| `code` | `error` | New values `rateLimited` and `tooLong` | OQ-API-19 |
| `retry_after_ms` | `error` | Delay before the next send on that channel | OQ-API-19 |

## Game mod author

Every question has a working default.

| Question | Source IDs | Default | Recommendation |
| --- | --- | --- | --- |
| Can the in-game Text Chat mod run alongside HUDModLoader, which loads the bridge mod? | OQ-BRG-08 | A player uses either the in-game mod or the overlay with the bridge mod. | Ship the mod as a HUDModLoader child widget. HUDModLoader and the older Text Chat version inspected in the reference repository both replace `interface/HUDMenu.swf`, so only one of them can load. Check whether the current version still does. |
| Does the mod run on the Game Pass edition, and where does it write the token file there? | OQ-AUTH-06 | Search the game folder only. A Game Pass player whose token file is elsewhere cannot use the overlay. | Confirm the path. Game Pass folders can be read-only, and the ZFE script extender then writes below `Documents/My Games/Fallout 76`. |
| Does the mod provide a shared writer lock or completion signal for `textchat.json` updates? | OQ-AUTH-01 | Compare again before replacement. A race remains. | Do not add a lock. Ask the mod to reread the file before each write, change only its own entry and replace the file by rename. The remaining race lasts milliseconds and costs one renewal if the old token stays valid (OQ-API-11). |
| Which key opens the in-game chat by default, and can the player change it? | OQ-SET-01 | Assume Insert, as in an older version of the mod. | Publish the default key and where to change it. Setup can then warn when the overlay uses the same key. |

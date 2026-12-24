# Text Chat relay protocol

**Protocol** marks the overlay subset of the [backend author's contract](source/README.md). **Client** marks Rust overlay requirements, including defaults pending replies to the [open questions](#open-questions). Examples use synthetic values.

## Feature mapping

| ID | Feature | Existing behavior | New behavior | Disposition | Source |
| --- | --- | --- | --- | --- | --- |
| API-001 | Automatic reconnection | Retries with random exponential delays | Keep the delay schedule and authenticate each replacement socket with the current token | Adapted | admin-dashboard/src/features/chat/ChatOverlay.tsx · backoffDelay |
| API-002 | Conversation continuity | Requests history | Supply one account timestamp and accept limited playback | Adapted | admin-dashboard/src/features/chat/ChatOverlay.tsx · reconnectHistoryChannelIds |
| API-003 | Replay suppression | Merges history by message ID | Compare four fields during [playback](#playback-cursor) | Adapted | admin-dashboard/src/features/chat/ChatOverlay.tsx · mergeHistoryMessages |

## Transport

Each build targets one relay, fixed at compile time.

| Channel | Relay URL |
| --- | --- |
| Prod | `wss://relay.fo76.chat` |
| Dev | Build variable `TCO_DEV_RELAY_URL` |

**Protocol.** The Dev relay is a separate instance with its own token store. It can be unavailable at any time.

**Client.** A Dev build without a relay URL must start, must not open a connection, and must show "Dev backend not configured". A Dev build must never use the Prod URL.

**Protocol.** Start with HTTPS and the standard WebSocket upgrade. Include both application headers in addition to the standard handshake headers.

| Header | Protocol value | Client default |
| --- | --- | --- |
| `x-textchat-mod-version` | Version string | Overlay release version |
| `user-agent` | Consistent overlay identifier | `Fallout 76 Overlay v<version>` with the release version substituted |

**Client.** Rust must open one secure WebSocket at a time. Use `wss`, port 443 and the path `/connect`. A Dev address may name another port. Validate the certificate chain and hostname. Stop on verification failure or an unexpected redirect. Never downgrade to plaintext.

Use the standard HTTP/1.1 WebSocket handshake with Host, Upgrade, Connection, Sec-WebSocket-Key and Sec-WebSocket-Version. Verify the switching-protocols response and accept key before sending credentials.

The token belongs only in the authenticated transport's `auth` payload. The webview must never open this socket or receive tokens. Logs, diagnostics and errors must exclude raw frames and credentials.

**Protocol.** Application messages use WebSocket text and JSON. The relay periodically sends WebSocket Ping frames. Reply with a Pong control frame carrying identical payload bytes.

**Client.** Send one UTF-8 JSON object per text message. Decode after fragment reassembly. Service control frames during authentication, playback and normal traffic. Ensure automatic Pong replies are flushed without duplicating them. Do not encode control frames as JSON or require a particular Ping interval.

## Connection lifecycle

**Protocol.** Authentication precedes chat. The platform limits each connection to one hour. Cloudflare may terminate it earlier despite Ping/Pong. The client may reconnect in either case. A valid session may receive a replacement token before expiry. A user connecting with an expired token must authenticate again through the game mod. One account may hold several connections at the same time, such as the game mod and the overlay. Each of them receives every message.

**Client.** Apply the following transitions. Only events from the current socket and account may change state. On every exit from an active socket, finish or abort that socket before opening another.

| State | Event | Action and next state |
| --- | --- | --- |
| Stopped | Connection requested | Resolve the selected account. Enter Connecting with usable credentials, otherwise Reauthentication required |
| Connecting | Upgrade succeeds | Send exactly one `auth` as the first application message. Enter Authenticating |
| Authenticating | Valid `connected` | Process playback before subsequent live events. Enter Connected and reset retry count |
| Authenticating | Missing or malformed handshake response | Keep waiting until the authentication deadline, then enter Backoff |
| Authenticating or Connected | `newAuthToken`, `config` or `error` | Apply the message rules without changing state or timers |
| Connected | Live chat | Process the row and remain Connected |
| Connecting, Authenticating or Connected | Retryable failure | Preserve the account cursor and feed. Enter Backoff |
| Backoff | Delay expires and connection still requested | Recheck credentials and enter Connecting or Reauthentication required |
| Any active state | `authError` | Cancel retries, close the socket and enter Reauthentication required |
| Reauthentication required | User signs in again and usable credentials are available | Start a fresh attempt if still requested. Never retry the rejected credential automatically |
| Any | Local disconnect, shutdown or permanent failure | Cancel timers and close. Enter Stopped. A permanent failure requires correction before restart |

The relay decides whether a credential is valid. The client must not close a session or skip an attempt because the local clock is past the file expiry.

**Client retry policy.** The relay specifies no backoff, timeout or close-code mapping.

- Use separate 15 s deadlines for connection establishment and for receipt of valid `connected` after upgrade. Unrelated frames must not extend either deadline.
- Keep full jitter. For consecutive failure index `n` starting at zero, wait `U × min(16000, 1000 × 2^n)` ms with independent uniform `0 ≤ U < 1`. Saturate the exponent at 4. Reset `n` only when a connection stayed up for 60 s, so that a relay that accepts and then closes is not contacted twice per second.
- Start a connection attempt to the next resolved address every 250 ms and use the first that succeeds. Treat a failed name lookup as retryable.
- Never send a WebSocket Ping. The Dev relay takes it for a message and closes the connection. Treat 120 s without any frame as an I/O failure. Cloudflare ends a WebSocket after 100 s without a frame, so a live relay sends one earlier.
- After system sleep, replace the connection at once and keep the cursor.
- Keep one retry timer. Retry quietly while requested. Never automatically resend a write whose delivery is uncertain.

| Outcome | Client action |
| --- | --- |
| Timeout, temporary DNS or I/O failure, EOF, reset, missing close frame, HTTP 404, 408, 429 or 5xx | Backoff. Respect a longer HTTP Retry-After delay given in whole seconds, up to one hour. Ignore other forms |
| Unexpected remote close including 1000, 1001, 1011, 1012 or 1013 | Backoff if still requested, including at the one-hour cap |
| Protocol violation, invalid frame encoding, remote 1002, 1003, 1007, 1008, 1009 or 1010 | Stop with a sanitized diagnostic |
| Other remote close, including undocumented application codes | Backoff unless a previous terminal event applies. Never infer token expiry from close text |
| Other HTTP rejection including 401 or 403, invalid upgrade, certificate or local configuration failure | Stop and report the connection problem. No automatic credential invalidation |
| Explicit `authError` followed by any close | Reauthentication required takes precedence over retry |
| `error` or malformed application JSON | Apply message rules. Neither alone triggers a reconnect |

### Playback cursor

**Protocol.** An optional `lastMsgGot` in the first `auth` indicates a resumed session. The relay may reduce or eliminate playback. No complete recovery, ordering or exact delivery guarantee is specified.

**Client.** Keep an in-memory cursor per account across socket changes. Keep the greatest `timestamp` from accepted live and playback rows. Update only after accepting a valid, supported row. Never derive it from local time, send time or token expiry.

Omit the field without a cursor, including on cold start. On reconnect send the integer unchanged. Clear the cursor on account switch or sign-out. An empty playback leaves it unchanged.

Treat playback as history without live notifications. Preserve array order and accept equal or older timestamps. Drop a playback row only if a stored row for this account matches its `timestamp`, `channel`, `sender` and `message`. Never apply this check to live rows. Distinct messages can share all four values.

## Credential file

**Protocol.** The provisional first-use flow requires registration and authentication through the in-game Text Chat mod. The game-relative file `data/modsdata/textchat.json` can contain several accounts. A warning line that starts with `//` precedes the JSON. Expiry is milliseconds since the Unix epoch.

```json
{"tokens":{"42":{"token":"example-only","expiresAt":1900000000000.0}}}
```

| Field | JSON type | Required | Nullable | Constraints | Notes |
| --- | --- | --- | --- | --- | --- |
| `tokens` | object | Yes | No | Keyed by player ID | Preserve other accounts |
| `tokens.<id>` | object | Yes per entry | No | String key | Maps to `auth.id` |
| `name` | string | No | No | In-game name | Maps to `auth.name`. The mod does not write it yet (OQ-API-29) |
| `token` | string | Yes | No | Opaque | Use the selected entry |
| `expiresAt` | number | Yes | No | Epoch ms | Example uses a decimal point |

**Client.** Retain the original key for updates. Parse a canonical signed decimal key with checked integer conversion. Reject ambiguous numeric aliases, invalid keys for the selected account and overflow. Require a nonempty token and finite nonnegative file expiry. Accept decimal values including `.0` and truncate fractional milliseconds toward zero for display and the five-minute warning.

Follow [authentication and token storage](../auth/auth-and-token-storage.md) for selection, validation, reauthentication, concurrent writes and storage errors. Only this file may be updated in the game directory, solely to persist `newAuthToken`.

## Message contracts

**Protocol.** The case-sensitive string `type` selects the schema. Direction distinguishes the two `message` shapes. Integer means an integral JSON number. All timestamps are Unix milliseconds.

**Client.** Tables give the implementation contract. Unqualified fields follow the supplied schemas. Where presence is ambiguous, the Notes column labels the client rule. Use checked signed 64-bit integers for wire timestamps. [Account IDs](../auth/auth-and-token-storage.md#read-and-observe) can exceed 64 bits. Never coerce quoted numbers or booleans. Ignore extra fields. Never forward an unfiltered object to the webview.

### auth

**Protocol.** Client → relay. Authenticate the selected player and optionally limit replay.

```json
{"type":"auth","id":"42","name":"PlayerA","token":"example-only","lastMsgGot":1800000000000}
```

| Field | JSON type | Required | Nullable | Constraints | Notes |
| --- | --- | --- | --- | --- | --- |
| `type` | string | Yes | No | `auth` | Discriminator |
| `id` | string | Yes | No | Player ID | Exact file key |
| `name` | string | Yes | No | In-game name of the registration | The relay compares it. [Sources](../auth/auth-and-token-storage.md#name-for-the-sign-in) |
| `token` | string | Yes | No | Same account | Preserve exact value |
| `lastMsgGot` | integer | No | Yes | Epoch ms | Resume hint |

**Client.** Use the [playback cursor](#playback-cursor) rule. Never send chat before `connected`. Do not send file expiry on the wire. The proposed [`signIn`](../auth/auth-and-token-storage.md#sign-in-with-the-service) message replaces `auth` once after a browser sign-in.

### authError

**Protocol.** Relay → client. Reject the credential and direct the user to authenticate through the mod.

```json
{"type":"authError","code":"expired"}
```

| Field | JSON type | Required | Nullable | Constraints | Notes |
| --- | --- | --- | --- | --- | --- |
| `type` | string | Yes | No | `authError` | Distinct from `error` |
| `code` | string | Yes | No | `invalid` or `expired` | Invalid token or elapsed validity |

**Client.** Stop automatic attempts for either code. Show the appropriate recovery instruction. Treat an unknown string code as a terminal authentication rejection with a generic explanation. Do not delete the account entry.

### error

**Protocol.** Relay → client. Report a message the relay considers unavailable to this client.

```json
{"type":"error","code":"unsupportedMessage"}
```

| Field | JSON type | Required | Nullable | Constraints | Notes |
| --- | --- | --- | --- | --- | --- |
| `type` | string | Yes | No | `error` | General error |
| `code` | string | Yes | No | `unsupportedMessage` | Prose also says `unsupported` |

**Client.** Ignore `unsupportedMessage` and `unsupported`, because the Dev relay also answers accepted `joinServer` and `serverList` messages with it (OQ-API-30). Use a generic notice for other strings. Continue the current state and timers. No request ID identifies the failed action. Never retry it automatically or interpret a general error as an authentication result.

### connected

**Protocol.** Relay → client. Confirm successful authentication and supply limited playback.

```json
{"type":"connected","oldMsgs":[{"type":"message","timestamp":1800000000001,"tag":null,"tagColor":null,"color":null,"sender":"PlayerA","channel":1,"message":"Hello","whisperTarget":null,"hasMention":false}]}
```

| Field | JSON type | Required | Nullable | Constraints | Notes |
| --- | --- | --- | --- | --- | --- |
| `type` | string | Yes | No | `connected` | Authentication success |
| `oldMsgs` | array | Yes | No | Received `message` objects | May be empty |

**Client.** Accept once while Authenticating. Require an array. Validate each item independently against [message receive](#message-receive). Skip invalid entries without losing valid siblings. Ignore repeated confirmations.

### config

**Protocol.** Relay → client. Supply optional configuration.

```json
{"type":"config","playerListPeriodMs":null,"playerListJitterMs":null}
```

| Field | JSON type | Required | Nullable | Constraints | Notes |
| --- | --- | --- | --- | --- | --- |
| `type` | string | Yes | No | `config` | Discriminator |
| `playerListPeriodMs` | integer | No | Yes | Milliseconds | Time between two [`serverList`](#serverlist) messages |
| `playerListJitterMs` | integer | No | Yes | Milliseconds | Largest random deviation from the period |
| Other keys | any JSON value | No | Yes | Arbitrary | No defined semantics |

**Client.** Accept before or after `connected`. Use the defaults of the [bridge](../bridge/server-bridge.md#overlay-state-and-send-rule) for null, negative and missing values. Ignore other keys. Do not wait for configuration.

### newAuthToken

**Protocol.** Relay → client. Attempt proactive renewal for the authenticated account. Timing and delivery are not guaranteed.

```json
{"type":"newAuthToken","token":"replacement-example","expires_at":1900003600000}
```

| Field | JSON type | Required | Nullable | Constraints | Notes |
| --- | --- | --- | --- | --- | --- |
| `type` | string | Yes | No | `newAuthToken` | Replacement credential |
| `token` | string | Yes | No | Opaque | Account implicit in connection |
| `expires_at` | integer | Yes | No | Epoch ms | Maps to file `expiresAt` |

**Client.** Accept `newAuthToken` any time after sending `auth` on the current socket, including before `connected`. Require a nonempty token and a nonnegative integer `expires_at` regardless of the local clock. Accept `expiresAt` for `expires_at` (OQ-API-27). Ignore malformed or unsolicited renewals. Rust must immediately adopt the pair and [save the replacement](../auth/auth-and-token-storage.md#refresh-transaction). Renewal neither confirms authentication nor requires a reconnect.

### message send

**Protocol.** Client → relay. Submit chat or a slash command. The relay routes chat back to eligible recipients including its sender.

```json
{"type":"message","channel":8,"message":"Ready?","whisperTarget":"PlayerB"}
```

| Field | JSON type | Required | Nullable | Constraints | Notes |
| --- | --- | --- | --- | --- | --- |
| `type` | string | Yes | No | `message` | Outgoing shape |
| `channel` | integer | Yes | No | 0–8 | Subject to channel rules |
| `message` | string | Yes | No | Channel limit | Includes command text |
| `whisperTarget` | string | Yes | Yes | DM only | Client sends a nonempty recipient name for 8 and null otherwise |
| `nearbyPlayers` | array of strings | Local only | No | Names of players near the sender | The relay delivers to those who use the chat |
| `partyMembers` | array of strings | Party only | No | Names of the team, including the sender | Without the sender the relay delivers to nobody |

On Server the relay uses the last [`joinServer`](#joinserver) and [`serverList`](#serverlist) of the connection. If nobody can receive a message on Local, Party or Server, it sends an Alert and does not return the message.

**Client.** Validate state, channel, length and recipient before writing. The [bridge](../bridge/server-bridge.md#overlay-state-and-send-rule) supplies the names. Never insert a sent chat row locally. Display the relay's received version, including any truncation. A completed write establishes no delivery guarantee.

### joinServer

**Protocol.** Client → relay. Tell which game server the player is on. Send it only when the player joins another server and after a reconnect. The relay has no message for leaving a server.

```json
{"type":"joinServer","serverId":48225308207947530}
```

| Field | JSON type | Required | Nullable | Constraints | Notes |
| --- | --- | --- | --- | --- | --- |
| `type` | string | Yes | No | `joinServer` | Discriminator |
| `serverId` | integer | Yes | No | Unsigned 64-bit | Decoded [world ID](../bridge/server-bridge.md#world-id). Any other spelling of the key closes the connection |

### serverList

**Protocol.** Client → relay. List the players that the player sees on the server. Send it periodically with a random deviation. The relay also groups players by these lists, but not reliably.

```json
{"type":"serverList","isWanted":false,"players":["PlayerB","PlayerC"]}
```

| Field | JSON type | Required | Nullable | Constraints | Notes |
| --- | --- | --- | --- | --- | --- |
| `type` | string | Yes | No | `serverList` | Discriminator |
| `isWanted` | boolean | Yes | No | — | The sender is wanted in the game |
| `players` | array of strings | Yes | No | In-game names | Other players on the server |

### message receive

**Protocol.** Relay → client. Deliver live chat, sender echoes and entries in `connected.oldMsgs`.

```json
{"type":"message","timestamp":1800000000100,"tag":null,"tagColor":null,"color":null,"sender":"PlayerA","channel":8,"message":"Ready?","whisperTarget":"PlayerB","hasMention":false}
```

| Field | JSON type | Required | Nullable | Constraints | Notes |
| --- | --- | --- | --- | --- | --- |
| `type` | string | Yes | No | `message` | Incoming shape |
| `timestamp` | integer | Yes | No | Epoch ms | No uniqueness guarantee |
| `tag` | string | No | Yes | Flair, with HTML markup in live messages | Client treats omission as null and [removes the markup](../chat/chat-functionality.md#safe-text-and-media) |
| `tagColor` | string | No | Yes | Hex color | Client treats omission as null |
| `color` | string | No | Yes | Hex color | Client treats omission as null |
| `sender` | string | Yes | No | Sender name | No player ID supplied |
| `channel` | integer | Yes | No | 0–8 | See channel table |
| `message` | string | Yes | No | May contain HTML | May include mention markup |
| `whisperTarget` | string | No | Yes | DM only | Recipient, both on the sender’s echo and on the recipient’s copy. Client treats omission as null |
| `hasMention` | boolean | No | No | Mentions receiving user | Independent of markup. Client treats omission as false |

**Client.** Accept `whipserTarget` for `whisperTarget` (OQ-API-27). Treat empty optional text as null. Accept playback rows without `type`. Accept live rows only when Connected. Treat all text as untrusted. Render literal text or safely extracted plain text. Never render raw HTML. Accept only six hex digits with an optional leading `#` for colors, otherwise use local defaults. Drop a row whose texts together exceed 65,536 bytes. Ignore target outside DMs. For DMs apply the [whisper rule](../chat/chat-functionality.md#whispers).

## Channels and limits

**Protocol.** IDs and character limits below come from the author. Limits and message rates may change. Overlong messages may be truncated or dropped. Alert carries system messages. Local, party and server routing depend on the names and the server ID that the sender supplies.

**Client.** Send and receive columns describe overlay policy under the documented subset. They do not establish account permissions. Render every delivered local, party or server row. Receipt alone never enables sending on these channels. The [bridge send rule](../bridge/server-bridge.md#overlay-state-and-send-rule) does.

| ID | Name | Sendable | Receivable | Character limit | Send without the bridge |
| --- | --- | --- | --- | --- | --- |
| 0 | local | Conditional | Yes | 500 | No |
| 1 | global | Yes | Yes | 300 | Yes |
| 2 | alert | No | Yes, system only | 1000 | — |
| 3 | trade | Yes | Yes | 300 | Yes |
| 4 | party | Conditional | Yes | 500 | No |
| 5 | clan | Subject to access | Subject to access | 1000 | Yes |
| 6 | event | Yes | Yes | 300 | Yes |
| 7 | server | Conditional | Yes | 500 | No |
| 8 | dm | With recipient | Yes | 1000 | Yes |

**Client.** Count Unicode scalar values in the final outgoing message string. Reject above the listed limit without silent truncation. Do not discard longer received text solely because of the outgoing limit. Do not claim a send is within a server rate quota. Channel colors are a local preference in the mod.

## Commands and failure reporting

**Protocol.** A message starting with `/` invokes a command. Commands may fail. The game mod may display a local submission notice. No command catalog, result schema or correlation field is supplied.

**Client.** After [local command handling](../chat/chat-functionality.md), send each remaining command unchanged in `message` using the normal channel and target rules. After writing, a local notice separate from chat may indicate submission. Report local validation and write errors directly. Display relay errors and system feedback when received. Neither a missing echo nor silence identifies rejection, rate limiting, command success or delivery. Never retry a command automatically.

## Forward compatibility

**Client.** Decode the discriminator before the payload. Unknown types, missing or non-string types, malformed JSON, non-object roots, unexpected binary data and invalid required fields must not mutate state. Discard the affected message and continue reading if the transport remains valid.

Ignore unknown configuration keys and unknown fields, even on known messages. Skip unknown channel IDs without routing them to a default channel. Reject them on send. Record only sanitized diagnostic categories. Never use an unknown message to authenticate, advance the cursor or replace credentials.

## Unavailable capabilities

**Protocol.** The author supplies user messages and commands as the application interface. The following limits apply to this subset.

| Capability | Consequence for the overlay |
| --- | --- |
| Additional application APIs | No separate lookup or management API is defined |
| Online and total counts | Neither count is available |
| Public clan directory | No open clan list |
| Public moderation list | No open list of moderation actions |
| Infest channel | No channel ID |
| Raid channel | No channel ID. General coordination can use global or event. Moving into game-dependent chat requires additional support |
| Long-term searchable history | Only limited playback is defined. The Discord bridge also removes old content |

**Client.** Do not substitute the old backend or invent commands, endpoints or fields for missing capabilities.

## Client conformance checklist

- [ ] Verify TLS, both application headers and upgrade validation. Reject plaintext, bad certificates and redirects before sending credentials.
- [ ] Reassemble fragmented JSON and return byte-identical Pong payloads, including empty and non-text bytes.
- [ ] Verify one socket, one initial auth, no early sends and no credential exposure in UI, errors or logs.
- [ ] Exercise multiple file keys, integral decimal expiry, invalid IDs, both auth rejections and a subsequent close. Verify no automatic retry after rejection.
- [ ] Simulate the one-hour close, early proxy loss, failed handshakes and shutdown. Check deadlines, jitter bounds, saturation, reset and timer cancellation.
- [ ] Test absent cursor, empty playback, malformed siblings, repeated confirmations, four-field playback matches, identical live rows, out-of-order and equal timestamps, account isolation and reconnect.
- [ ] Verify rotation writes only the selected entry with the correct spelling. Test renewal before and after `connected`, clock skew, concurrent mod writes, stale socket events, write failure and absent renewal.
- [ ] Exercise every channel at and above its limit, including multi-byte and combining characters. Receive on 0, 4 and 7 without the bridge and refuse sends there. Reject unsupported sends and missing DM recipients.
- [ ] Verify echo-only display, DM peer fallback, server truncation, failed commands and silent drops without automatic resend.
- [ ] Test HTML, invalid colors, omitted flair, null fields, unknown channels, extra keys, malformed JSON and arbitrary configuration on either side of authentication.

## Open questions

[Open questions](../plan/open-questions.md) holds OQ-API-02, 04, 05, 06, 07, 08, 09, 10, 11, 12, 14, 17, 18, 19, 20, 23, 25, 27, 29, 30 with the default that applies until the author answers.

## References

- [Backend author's protocol notes](source/README.md) define relay behavior.
- [RFC 6455](https://www.rfc-editor.org/rfc/rfc6455.html) defines the WebSocket handshake, framing, control frames and close codes. Retry decisions belong to the overlay.
- [Reference overlay connection and history logic](https://github.com/UNN-Devotek/FCM-Fallout-Chat-Mod/blob/22b24032333aa7d5d247210d861126e7c6f0f6a6/admin-dashboard/src/features/chat/ChatOverlay.tsx) defines the existing backoff and history merge behavior.

# Text Chat relay protocol

**Protocol** marks the overlay subset of the [backend author's contract](source/README.md). **Client** marks what the Rust overlay does. Examples use synthetic values.

Where the relay differs from the contract, the [open questions](../plan/open-questions.md) hold the question and the default. The differences are the spelling `whipserTarget`, the spelling of `expires_at`, the `error` reply to accepted `joinServer` and `serverList` messages, and the missing `name` in the token file.

## Transport

Each build targets one relay, fixed at compile time.

| Channel | Relay URL |
| --- | --- |
| Prod | `wss://relay.fo76.chat` |
| Dev | Build variable `TCO_DEV_RELAY_URL` |

**Protocol.** The Dev relay is a separate instance with its own token store and can be unavailable at any time.

**Client.** A Dev build without a relay URL starts, opens no connection and shows "Dev backend not configured." A Dev build never uses the Prod URL.

**Protocol.** Start with HTTPS and the standard WebSocket upgrade. Add both application headers to the standard handshake headers.

| Header | Protocol value | Client value |
| --- | --- | --- |
| `x-textchat-mod-version` | Version string | Overlay release version |
| `user-agent` | Consistent overlay identifier | `Fallout 76 Overlay v<version>` with the release version substituted |

**Client.** Rust opens one WebSocket at a time, over `wss`, port 443, path `/connect`, no query. A Dev address may name another port. Rust validates the certificate chain and hostname. It stops on a verification failure or an unexpected redirect and never downgrades to plaintext.

Rust verifies the switching-protocols response and the accept key before it sends credentials.

The token goes only in the `auth` payload. The webview never opens this socket and never receives tokens. Logs, diagnostics and errors exclude raw frames and credentials.

**Protocol.** Application messages use WebSocket text and JSON. The relay periodically sends WebSocket Ping frames. Reply with a Pong control frame that carries identical payload bytes.

**Client.** Send one UTF-8 JSON object per text message. Decode after fragment reassembly. Answer Ping frames at every stage, once each. The client needs no particular Ping interval. Binary frames are ignored.

## Connection lifecycle

**Protocol.** Authentication precedes chat. One account can hold several connections, for example the overlay and the in-game mod. The platform limits each connection to one hour, and Cloudflare may end it earlier despite Ping/Pong. The client may reconnect in either case. A valid session may receive a replacement token before expiry. A user who connects with an expired token must authenticate again through the game mod. One account may hold several connections, such as the game mod and the overlay. Each receives every message.

**Client.** Only events from the current socket and account change state. Finish or abort a socket before opening another.

| State | Event | Action and next state |
| --- | --- | --- |
| Stopped | Connection requested | Resolve the selected account. Enter Connecting with usable credentials, otherwise Reauthentication required |
| Connecting | Upgrade succeeds | Send exactly one `auth` as the first application message. Enter Authenticating |
| Authenticating | Valid `connected` | Process playback before later live events. Enter Connected |
| Authenticating | Missing or malformed `connected` | Wait for the authentication deadline, then enter Backoff |
| Authenticating | `message` and no `connected` within 3 seconds, or by the deadline if that is earlier | The relay does not know the account. Close the socket and enter Reauthentication required with the state [unregistered](../auth/auth-and-token-storage.md#account-and-session-states) |
| Authenticating or Connected | `newAuthToken`, `config` or `error` | Apply the message rules. State and timers stay unchanged |
| Connecting, Authenticating or Connected | Retryable failure | Keep the account cursor and feed. Enter Backoff |
| Backoff | Delay expires, connection still requested | Recheck credentials. Enter Connecting, authenticating the new socket with the current token, or Reauthentication required |
| Any active state | `authError` | Cancel retries, close the socket, enter Reauthentication required |
| Reauthentication required | User signs in again | Start a fresh attempt if still requested. Never retry the rejected credential |
| Any | Local disconnect, shutdown or permanent failure | Cancel timers, close, enter Stopped. A permanent failure needs correction before restart |

The relay decides whether a credential is valid. The client never closes a session or skips an attempt because the local clock is past the file expiry.

**Client retry policy.** The relay specifies no backoff, timeout or close-code mapping. The client uses these rules.

- Allow 15 s to establish the connection and 15 s after the upgrade for a valid `connected`. Unrelated frames do not extend either deadline.
- For the consecutive failure index `n`, starting at zero, wait `U × min(16000, 1000 × 2^n)` ms with an independent uniform `0 ≤ U < 1`. The exponent saturates at 4. Reset `n` only when a connection stayed connected for 60 s, so that a relay that accepts and then closes is not contacted twice per second.
- Try the next resolved address every 250 ms and use the first that connects. A failed name lookup is retryable.
- Never send a WebSocket Ping. The Dev relay takes it for a message and closes the connection. Treat 120 s without any frame as an I/O failure. Cloudflare ends a WebSocket after 100 s without a frame, so a live relay sends one earlier.
- After system sleep and on a manual refresh, replace the connection at once and keep the cursor.
- Retry quietly while requested. Never resend a write whose delivery is uncertain.

| Outcome | Client action |
| --- | --- |
| Timeout, temporary DNS or I/O failure, EOF, reset, missing close frame, HTTP 404, 408, 429 or 5xx | Backoff. Respect a longer HTTP Retry-After delay given in whole seconds, up to one hour. Ignore other forms |
| Unexpected remote close including 1000, 1001, 1011, 1012 or 1013 | Backoff if still requested, including at the one-hour cap |
| Protocol violation, invalid frame encoding, remote 1002, 1003, 1007, 1008, 1009 or 1010 | Stop with a sanitized diagnostic |
| Other remote close, including undocumented application codes | Backoff unless a previous terminal event applies. Never infer token expiry from close text |
| Other HTTP rejection including 401 or 403, invalid upgrade, certificate or local configuration failure | Stop and report the connection problem. No automatic credential invalidation |
| `authError` followed by any close | Reauthentication required wins over retry |
| `error` or malformed application JSON | Neither alone triggers a reconnect |

### Playback cursor

**Protocol.** An optional `lastMsgGot` in the first `auth` indicates a resumed session. The relay may reduce or eliminate playback. No complete recovery, ordering or exact delivery guarantee is specified.

**Client.** Keep an in-memory cursor per account: the greatest `timestamp` of the accepted live and playback rows. Update it only after a valid, supported row is accepted. Never derive it from local time, send time or token expiry.

Omit the field without a cursor, including on cold start. On reconnect send the integer unchanged. Clear the cursor on account switch or sign-out. An empty playback leaves it unchanged.

Playback is history without live notifications. Keep the array order. Accept equal or older timestamps. Drop a playback row only if a stored row for this account matches its `timestamp`, `channel`, `sender` and `message`. Never apply this check to live rows, because distinct messages can share all four values.

## Credential file

**Protocol.** First use requires registration through the in-game Text Chat mod. The game-relative file `data/modsdata/textchat.json` can hold several accounts. A warning line that starts with `//` precedes the JSON.

```json
{"tokens":{"42":{"token":"example-only","expiresAt":1900000000000.0}},"registration":{"43":{"code":"example-code","expiresAt":1900000000}}}
```

| Field | JSON type | Required | Constraints | Notes |
| --- | --- | --- | --- | --- |
| `tokens` | object | Yes | Keyed by player ID | Preserve other accounts |
| `tokens.<id>` | object | Yes per entry | String key | Maps to `auth.id` |
| `name` | string | No | In-game name | Maps to `auth.name`. The mod does not write it |
| `token` | string | Yes | Opaque | Use the selected entry |
| `expiresAt` | number | Yes | Epoch ms | Example uses a decimal point |
| `registration` | object | No | Keyed by the same player IDs as `tokens` | Pending registration in bridge mode |
| `registration.<id>.code` | string | Yes per registration | Verification code | Enter on the registration page |
| `registration.<id>.expiresAt` | integer | Yes per registration | Unix epoch seconds | The mod removes expired entries |

**Client.** Keep the original key for updates. Parse a canonical unsigned decimal key with checked integer conversion. Reject ambiguous numeric aliases, invalid keys and overflow. Require a nonempty token and a finite nonnegative expiry. Accept decimals such as `.0` and truncate fractional milliseconds toward zero.

The mod removes a completed registration and writes the token under the same ID in `tokens`. The overlay reads the code and waits for that token on disk. The mod owns registration and its connection. No new relay message is needed by the overlay.

[Authentication and token storage](../auth/auth-and-token-storage.md) owns selection, validation, reauthentication, concurrent writes and storage errors. The overlay writes this file solely to persist `newAuthToken`. Its only other writes in the game directory [switch bridge mode](../bridge/server-bridge.md#bridge-mode).

## Message contracts

**Protocol.** The case-sensitive string `type` selects the schema. Direction distinguishes the two `message` shapes. Integer means an integral JSON number. Timestamps are Unix milliseconds.

**Client.** Where presence is ambiguous, the Notes column gives the client rule. "Null allowed" means the value may be `null`. Wire timestamps are checked signed 64-bit integers. [Account IDs](../auth/auth-and-token-storage.md#read-and-observe) can exceed 64 bits. Never coerce quoted numbers or booleans. Ignore extra fields. Never forward an unfiltered object to the webview.

### auth

**Protocol.** Client → relay. Authenticate the selected player and optionally limit replay.

```json
{"type":"auth","id":"42","name":"PlayerA","token":"example-only","lastMsgGot":1800000000000}
```

| Field | JSON type | Required | Constraints | Notes |
| --- | --- | --- | --- | --- |
| `type` | string | Yes | `auth` | Discriminator |
| `id` | string | Yes | Player ID | Exact file key |
| `name` | string | Yes | In-game name of the registration | The relay compares it. [Sources](../auth/auth-and-token-storage.md#name-for-the-sign-in). Client omits it only for a service account |
| `token` | string | Yes | Same account | Preserve exact value |
| `lastMsgGot` | integer | No (null allowed) | Epoch ms | Resume hint |

**Client.** Use the [playback cursor](#playback-cursor). Send no chat before `connected`. Never send the file expiry. Only the mock relay defines `signIn`, which replaces `auth` once after a [browser sign-in](../auth/auth-and-token-storage.md#sign-in-with-the-service).

### authError

**Protocol.** Relay → client. Reject the credential. The user authenticates through the mod.

```json
{"type":"authError","code":"expired"}
```

| Field | JSON type | Required | Constraints | Notes |
| --- | --- | --- | --- | --- |
| `type` | string | Yes | `authError` | Distinct from `error` |
| `code` | string | Yes | `invalid` or `expired` | Invalid token or elapsed validity |

**Client.** Stop automatic attempts for either code and show the matching recovery instruction. Treat an unknown string code as a terminal rejection with a generic explanation. Do not delete the account entry.

### error

**Protocol.** Relay → client. Report a message that the relay considers unavailable to this client.

```json
{"type":"error","code":"unsupportedMessage"}
```

| Field | JSON type | Required | Constraints | Notes |
| --- | --- | --- | --- | --- |
| `type` | string | Yes | `error` | General error |
| `code` | string | Yes | `unsupportedMessage` | Prose also says `unsupported` |

**Client.** Ignore `unsupportedMessage` and `unsupported`, because the Dev relay also sends it for accepted `joinServer` and `serverList` messages. Show a generic notice for other strings. State and timers stay unchanged. No request ID names the failed action. Never retry it and never read it as an authentication result.

### connected

**Protocol.** Relay → client. Confirm successful authentication and supply limited playback. The in-game mod and the overlay can be connected with one account at the same time. The client that is already connected then receives `connected` again. A second overlay with the same account ends both overlay connections.

```json
{"type":"connected","oldMsgs":[{"type":"message","timestamp":1800000000001,"tag":null,"tagColor":null,"color":null,"sender":"PlayerA","channel":1,"message":"Hello","whisperTarget":null,"hasMention":false}]}
```

| Field | JSON type | Required | Constraints | Notes |
| --- | --- | --- | --- | --- |
| `type` | string | Yes | `connected` | Authentication success |
| `oldMsgs` | array | Yes | Received `message` objects | May be empty |
| `isMod` | boolean | No | `true` | Sent only to a moderator |

**Client.** Accept the playback once, while Authenticating. A repeated `connected` on the same socket updates only the moderator flag. The account is a moderator only if `isMod` is `true`. Any other value counts as absent. The last answer holds until the next `connected` or another account. It opens the [moderator option](../overlay/game-lifecycle.md#staying-open-without-the-game) and grants nothing on the relay. Require an array. Validate each item against [message receive](#message-receive) and skip invalid entries without losing valid siblings.

### config

**Protocol.** Relay → client. Supply optional configuration.

```json
{"type":"config","playerListPeriodMs":null,"playerListJitterMs":null}
```

| Field | JSON type | Required | Constraints | Notes |
| --- | --- | --- | --- | --- |
| `type` | string | Yes | `config` | Discriminator |
| `playerListPeriodMs` | integer | No (null allowed) | Milliseconds | Time between two [`serverList`](#serverlist) messages |
| `playerListJitterMs` | integer | No (null allowed) | Milliseconds | Largest random deviation from the period |
| Other keys | any JSON value | No (null allowed) | Arbitrary | No defined semantics |

**Client.** Accept before or after `connected`. For null, negative and missing values use the [bridge](../bridge/server-bridge.md#overlay-state-and-send-rule) defaults. Ignore other keys. Never wait for configuration.

### newAuthToken

**Protocol.** Relay → client. Renew the token of the authenticated account. Timing and delivery are not guaranteed.

```json
{"type":"newAuthToken","token":"replacement-example","expires_at":1900003600000}
```

| Field | JSON type | Required | Constraints | Notes |
| --- | --- | --- | --- | --- |
| `type` | string | Yes | `newAuthToken` | Replacement credential |
| `token` | string | Yes | Opaque | Account implicit in connection |
| `expires_at` | integer | Yes | Epoch ms | Maps to file `expiresAt` |

**Client.** Accept it at any time after `auth` was sent on the current socket, including before `connected` and after the decision to close. Require a nonempty token and a nonnegative integer `expires_at`, whatever the local clock says. Accept `expiresAt` for `expires_at`. Ignore malformed or unsolicited renewals. Rust adopts the pair at once and [saves it](../auth/auth-and-token-storage.md#refresh-transaction). A renewal neither confirms authentication nor requires a reconnect.

### message send

**Protocol.** Client → relay. Submit chat or a slash command. The relay routes chat to eligible recipients, including the sender.

```json
{"type":"message","channel":8,"message":"Ready?","whisperTarget":"PlayerB"}
```

| Field | JSON type | Required | Constraints | Notes |
| --- | --- | --- | --- | --- |
| `type` | string | Yes | `message` | Outgoing shape |
| `channel` | integer | Yes | 0–8 | Subject to channel rules |
| `message` | string | Yes | Channel limit | Includes command text |
| `whisperTarget` | string | Yes (null allowed) | DM only | Client sends a nonempty recipient name for 8 and null otherwise |
| `nearbyPlayers` | array of strings | Local only | Names of players near the sender | The relay delivers to those who use the chat |
| `partyMembers` | array of strings | Party only | Names of the team, including the sender | Without the sender the relay delivers to nobody |

On Server the relay uses the last [`joinServer`](#joinserver) and [`serverList`](#serverlist) of the connection. If nobody can receive a message on Local, Party or Server, it sends an Alert and does not return the message.

**Client.** Validate state, channel, length and recipient before writing. Reject locally a blank message, the Alert channel, a missing or misplaced recipient, and a game channel without names. The [bridge](../bridge/server-bridge.md#overlay-state-and-send-rule) supplies the names. Never insert a sent chat row locally. Display the relay's received version, including any truncation. A completed write does not prove delivery.

### joinServer

**Protocol.** Client → relay. Tell which game server the player is on. Send once per connection when the server ID is known and again when the ID or any world detail changes. The relay has no message for leaving a server.

```json
{"type":"joinServer","serverId":48225308207947530,"worldType":1,"worldRegion":2,"isOwner":false}
```

| Field | JSON type | Required | Constraints | Notes |
| --- | --- | --- | --- | --- |
| `type` | string | Yes | `joinServer` | Discriminator |
| `serverId` | integer | Yes | Unsigned 64-bit | Decoded [world ID](../bridge/server-bridge.md#world-id). Any other spelling of the key closes the connection |
| `worldType` | integer | No | Unsigned 32-bit | World type code |
| `worldRegion` | integer | No | Unsigned 32-bit | World region code |
| `isOwner` | boolean | No | — | Whether the player owns the world |

The three world details must appear together. Omit all three when unknown. Never send null.

**Client.** Forward both codes as received. A change to the details alone does not trigger [`serverList`](#serverlist).

### serverList

**Protocol.** Client → relay. List the players that the player sees on the server. Send it periodically with a random deviation. The relay also groups players by these lists, unreliably.

```json
{"type":"serverList","isWanted":false,"players":["PlayerB","PlayerC"]}
```

| Field | JSON type | Required | Constraints | Notes |
| --- | --- | --- | --- | --- |
| `type` | string | Yes | `serverList` | Discriminator |
| `isWanted` | boolean | Yes | — | The sender is wanted in the game |
| `players` | array of strings | Yes | In-game names | Other players on the server |

### message receive

**Protocol.** Relay → client. Deliver live chat, sender echoes and `connected.oldMsgs`.

```json
{"type":"message","timestamp":1800000000100,"tag":null,"tagColor":null,"color":null,"sender":"PlayerA","channel":8,"message":"Ready?","whisperTarget":"PlayerB","hasMention":false}
```

| Field | JSON type | Required | Constraints | Notes |
| --- | --- | --- | --- | --- |
| `type` | string | Yes | `message` | Incoming shape |
| `timestamp` | integer | Yes | Epoch ms | No uniqueness guarantee |
| `tag` | string | No (null allowed) | Flair text or a donor character. Live messages may wrap it in `font` | Client treats omission as null and [renders the flair](../chat/chat-functionality.md#safe-text-and-media) without markup |
| `tagColor` | string | No (null allowed) | Hex color of the tag | Client treats omission as null |
| `color` | string | No (null allowed) | Hex color of the sender | Client treats omission as null |
| `msgColor` | string | No (null allowed) | Hex color with a leading `#` | Replaces the channel color for the whole message text. Client treats omission as null |
| `sender` | string | Yes | Sender name without markup | No player ID supplied |
| `channel` | integer | Yes | 0–8 | See channel table |
| `message` | string | Yes | May contain `b`, `i`, `u` and `font` with `color` | Color `[[MENTION_COLOR]]` stands for the mention color of the player. The relay marks mentions with it only for the game mod. Overlay connections get plain `@name` |
| `whisperTarget` | string | No (null allowed) | DM only | Recipient, both on the sender's echo and on the recipient's copy. Client treats omission as null and [finds the peer](../chat/chat-functionality.md#whispers) itself |
| `hasMention` | boolean | No | Mentions receiving user. The Dev relay sends false in playback | Independent of markup. Client treats omission as false and [matches the own name](../chat/chat-functionality.md#attention-and-ignore-rules) itself |

**Client.** Accept `whipserTarget` for `whisperTarget`. Treat empty optional text as null. Accept playback rows without `type`. Accept live rows only when Connected. All text is untrusted. Render literal text or [the fixed set of styles](../chat/chat-functionality.md#safe-text-and-media), never raw HTML. Accept colors only as six hex digits with an optional leading `#`, otherwise use local defaults. Drop a row whose texts together exceed 65,536 bytes. Ignore the target outside DMs. For DMs apply the [whisper rule](../chat/chat-functionality.md#whispers).

## Channels and limits

**Protocol.** The author supplies the IDs and limits. Limits and rates may change. Overlong messages may be truncated or dropped. Alert carries system messages. Local, party and server routing depend on the names and server ID that the sender supplies.

**Client.** The send and receive columns are overlay policy, not account permissions. Render every delivered local, party or server row. Only the [bridge send rule](../bridge/server-bridge.md#overlay-state-and-send-rule) enables sending on these channels, never receipt alone.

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

**Client.** Count Unicode scalar values in the final outgoing message string. Reject above the listed limit without silent truncation. Never discard longer received text because of the outgoing limit. Never claim that a send is within a rate quota.

## Commands and failure reporting

**Protocol.** A message that starts with `/` is a command. Commands may fail. The relay supplies no command catalog, result schema or correlation field.

**Client.** After [local command handling](../chat/chat-functionality.md), send each remaining command unchanged in `message` under the normal channel and target rules. A local notice outside chat may show the submission. Report local validation and write errors. Display relay errors and system feedback when they arrive. A missing echo or silence identifies neither rejection, rate limiting, success nor delivery. Never retry a command.

## Forward compatibility

**Client.** Unknown types, missing or non-string types, malformed JSON, non-object roots, binary data and invalid required fields do not change state. Discard the message and keep reading while the transport is valid. Ignore unknown fields, even on known messages. Skip unknown channel IDs without routing them to a default channel, and reject them on send. An unknown message never authenticates, advances the cursor or replaces credentials.

## Unavailable capabilities

The relay has no lookup or management API, online or total counts, public clan or moderation list, Infest or Raid channel ID, or searchable history beyond playback. **Client.** Never invent commands, endpoints or fields for them.

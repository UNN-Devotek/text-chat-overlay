# Mock relay

The standalone Rust crate in `tests/relay` serves the [chat protocol](backend-api-spec.md),
the proposed [sign-in exchange](../auth/auth-and-token-storage.md#sign-in-with-the-service)
and [game context](../bridge/server-bridge.md#proposed-relay-frame).
It never connects to an upstream service. Use synthetic accounts and messages only.
Anyone with the shared access code can sign in under a chosen name.

## Run

Set both required variables in the process environment. From the repository root run
`cargo run --locked --manifest-path tests/relay/Cargo.toml` with Rust 1.100.1.
The WebSocket path is `/connect`. Both `x-textchat-mod-version` and `user-agent` must be nonempty. A healthy server answers `GET /healthz` with HTTP 200 and `ok`.

For integration tests, pass a `Config` with port zero to `MockRelay::start` and use
`addr` for the assigned endpoint. Subscribe with `observe` before connecting.
Frames include credentials and must stay out of logs. Use the connection ID from
the subscription with `push` after authentication. Call `early_config_and_renewal` to send
`config` and `newAuthToken` before the next successful `connected`. Drop the handle to stop or
await `shutdown` to wait for the listener to close.

Build with `docker build -t mock-relay tests/relay`. The non-root container listens on
`0.0.0.0:8080`. Supply secrets at runtime through a protected environment file.
Terminate TLS at the reverse proxy and forward WebSocket upgrades. Keep the plaintext
port private. The proxy must set the final `X-Forwarded-For` entry to the client IP
and should limit requests per client. Without a valid final address the relay uses
the socket peer. HTTP headers have a five-second deadline and the full request
has a 15-second deadline. The built-in `mock-relay healthcheck` probes HTTP on the container.
SIGTERM stops acceptance and drains connections for up to three seconds.

For local TLS, set both TLS variables. The files `ca.pem`, `localhost.pem` and
`localhost.key` in `tests/relay/tls` are public test fixtures. No real build trusts
this CA. Trust it only in a test client. The certificate covers `localhost` and
`127.0.0.1`. The signing key has been discarded.

## Environment

| Variable | Default | Meaning |
| --- | --- | --- |
| TCO_MOCK_BIND | 127.0.0.1:18443 | Listener IP and port |
| TCO_MOCK_TLS_CERT | unset | PEM certificate chain |
| TCO_MOCK_TLS_KEY | unset | Matching PEM private key |
| TCO_MOCK_ACCESS_CODE | required | Shared test code, at least 12 characters |
| TCO_MOCK_TOKEN_KEY | required | HMAC-SHA-256 key, at least 32 characters |
| TCO_MOCK_TOKEN_TTL_S | 3600 | Token lifetime in seconds |
| TCO_MOCK_RENEW_BEFORE_S | 300 | Seconds before expiry to renew, less than the lifetime |
| TCO_MOCK_SESSION_S | 3600 | Connection lifetime in seconds |
| TCO_MOCK_PING_S | 30 | WebSocket Ping interval in seconds |
| TCO_MOCK_HISTORY | 50 | Playback rows per shared channel, 0–1000 |
| TCO_MOCK_MAX_CONNECTIONS | 50 | Authenticated WebSockets, 1–256 |
| TCO_MOCK_RATE_PER_10S | 20 | Text messages per connection per ten seconds, 1–10000 |
| TCO_MOCK_BOT_INTERVAL_S | 0 | Seconds between synthetic posts, zero disables posts and whisper replies |
| TCO_MOCK_SIMULATE_PEERS | false | Simulate the first name on each list unless already online |

## Test behavior and limits

- Submit the player name and access code on `/signin`. Only S256 and the exact
  `http://127.0.0.1:<port>/callback` return address are accepted. Each IP gets
  30 attempts per ten seconds across up to 1024 tracked IPs. Each code permits one exchange within 60 seconds.
  Cancel returns `error=access_denied` and the original state.
- Pending WebSockets have a separate pool of one quarter of the authenticated limit,
  rounded up and capped at 16.
- The first application frame must authenticate within 15 seconds. IDs derive from
  trimmed, lowercased names. Unexpired signed tokens survive restarts with the same
  key. Sign-in uses the current registered name and preserves the account ID.
  A retired name returns HTTP 409. Displaced sessions receive an Alert and
  `authError invalid` before closure. Tokens issued after a bridge claim restore
  game-name priority. Older tokens carry only the state at issuance.
  History and pending codes live in memory. The server holds up
  to 4096 accounts and 256 pending codes.
- Incoming frames and reassembled messages are limited to 16 KiB. The relay drops
  excess traffic and overlong chat. A full 128-item output queue or a write taking
  over two seconds disconnects the client.
- All accounts share one clan. Playback includes Global, Trade, Clan and Event
  rows strictly newer than `lastMsgGot`, or all retained rows without a cursor.
  Mentions require a boundary after the name. Letters, digits, underscores, periods
  and hyphens continue the name. The echo and the delivered whisper both carry the sender
  and the recipient. Every connection of the sender receives the echo.
  Whisper `RelayBot` for a reply when bots are enabled.
- World IDs belong to individual connections. Server and Party use transitive
  mutual matches. Local requires direct mutual proximity. Missing list entries
  retain Server and Party matches for at most ten seconds. Null lists, world
  changes and observation expiry clear matches immediately. Chat needs a live context whose list for
  the channel is not null. The sender always receives it back. Without that context
  an Alert reports the unsent message. Simulated peers echo the tester's message
  back on the matching channel.

## Differences from a real relay

The mock is more forgiving than the production relay may be. A passing test does not settle these points.

- A replaced token stays valid until it expires.
- A missing Pong has no consequence. A Ping from the client ends the connection, as on the Dev relay.
- An overlong message is dropped, not shortened or rejected with an error.

## Commands

Send commands as chat on a permitted channel. Only the caller receives the Alert
and the simulated result. Other slash commands return an unsupported command Alert.

| Command | Result |
| --- | --- |
| `/mock help` | List test commands |
| `/mock close <code>` | Send a WebSocket close code |
| `/mock drop` | Disconnect without a close frame |
| `/mock ping` | Send a Ping |
| `/mock renew` | Issue a replacement token |
| `/mock renew-bad` | Send an empty token and negative expiry |
| `/mock expire`, `/mock invalid` | Reject authentication and close |
| `/mock error` | Send `unsupportedMessage` |
| `/mock malformed` | Send invalid JSON |
| `/mock flood <n>` | Send up to 100 synthetic rows |
| `/mock alert <text>` | Send a system Alert |
| `/mock whisper <text>` | Send a synthetic whisper |
| `/mock silent <seconds>` | Suppress outgoing application messages and periodic Pings for up to 3600 seconds |

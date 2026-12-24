# Mock relay

The Rust crate in `tests/relay` serves the [chat protocol](backend-api-spec.md)
and the [sign-in exchange](../auth/auth-and-token-storage.md#sign-in-with-the-service).
It never connects to an upstream service. Use synthetic accounts and messages only.
Anyone with the shared access code can sign in under a chosen name.

## Run

Set both required variables in the environment. `.env.example` lists them. From the repository root run
`cargo run --locked --manifest-path tests/relay/Cargo.toml` with Rust 1.100.1.
The WebSocket path is `/connect`. Both `x-textchat-mod-version` and `user-agent` must be nonempty, or the relay answers 400. `GET /healthz` answers 200 and `ok`.

Integration tests pass a `Config` with port zero to `MockRelay::start` and read the assigned endpoint from `addr`. The app's own tests link the crate as a dev dependency. Frames from `observe` include credentials and must stay out of logs.

Build the container with `docker build -t mock-relay tests/relay`. It runs as a non-root user and listens on
`0.0.0.0:8080`. Supply secrets at runtime through a protected environment file.
Terminate TLS at the reverse proxy and forward WebSocket upgrades. Keep the plaintext
port private. The proxy must set the final `X-Forwarded-For` entry to the client IP
and should limit requests per client. Without a valid final address the relay uses
the socket peer. HTTP headers have a five-second deadline and the full request
a 15-second deadline. The container health check runs `mock-relay healthcheck`. It sends plaintext HTTP to the bind address and does not work with the TLS variables set.
SIGTERM stops acceptance and drains connections for up to three seconds.

For local TLS, set both TLS variables. The files `ca.pem`, `localhost.pem` and
`localhost.key` in `tests/relay/tls` are public test fixtures. No real build trusts
this CA. Trust it only in a test client. The certificate covers `localhost` and
`127.0.0.1`. The signing key has been discarded.

## Environment

The relay refuses to start when a value is missing or out of range, or when only one TLS variable is set.

| Variable | Default | Meaning |
| --- | --- | --- |
| TCO_MOCK_BIND | 127.0.0.1:18443 | Listener IP and port |
| TCO_MOCK_TLS_CERT | unset | PEM certificate chain |
| TCO_MOCK_TLS_KEY | unset | Matching PEM private key |
| TCO_MOCK_ACCESS_CODE | required | Shared test code, at least 12 characters |
| TCO_MOCK_TOKEN_KEY | required | HMAC-SHA-256 key, at least 32 characters |
| TCO_MOCK_TOKEN_TTL_S | 3600 | Token lifetime in seconds, 1–31536000 |
| TCO_MOCK_RENEW_BEFORE_S | 300 | Seconds before expiry to renew, less than the lifetime |
| TCO_MOCK_SESSION_S | 3600 | Connection lifetime in seconds, 1–31536000 |
| TCO_MOCK_PING_S | 30 | WebSocket Ping interval in seconds, 1–31536000 |
| TCO_MOCK_HISTORY | 50 | Playback rows per shared channel, 0–1000 |
| TCO_MOCK_MAX_CONNECTIONS | 50 | Authenticated WebSockets, 1–256 |
| TCO_MOCK_RATE_PER_10S | 20 | Text messages per connection per ten seconds, 1–10000 |
| TCO_MOCK_BOT_INTERVAL_S | 0 | Seconds between synthetic posts, 0–31536000. Zero disables posts and whisper replies |
| TCO_MOCK_SIMULATE_PEERS | false | Simulate the first listed player who is not online |

## Test behavior and limits

- `/signin` takes a player name and the access code. It accepts only S256 and the exact
  `http://127.0.0.1:<port>/callback` return address. A name has 1–64 UTF-16 units, is not blank and has no control characters. A wrong code gets 403 and an invalid name 400. Each IP gets
  30 attempts per ten seconds, across up to 1024 tracked IPs. A code works for one exchange within 60 seconds. At most 256 codes are pending.
  Cancel returns `error=access_denied` and the original state.
- Pending WebSockets have their own pool: one quarter of the authenticated limit,
  rounded up, at most 16. A full pool gets 503. A full authenticated limit closes the connection without `authError`.
- The first application frame must authenticate within 15 seconds. A rejected `auth` or `signIn` gets `authError` with code `invalid` or `expired`. IDs derive from
  trimmed, lowercased names. Unexpired tokens survive a restart with the same
  key. History and pending codes live in memory.
- Incoming frames and messages are limited to 16 KiB. The relay drops
  excess traffic and messages over the [channel limit](backend-api-spec.md#channels-and-limits). A full 128-item output queue or a write over
  two seconds disconnects the client.
- The relay closes a connection when its lifetime ends and renews the token within the renewal margin of its expiry.
- All accounts share one clan. Global, Trade, Clan and Event rows reach every connection and the playback. Playback holds rows
  strictly newer than `lastMsgGot`, or all retained rows without a cursor.
  If the `connected` frame exceeds 4 MiB, playback keeps the newest rows that fit.
  A mention needs a boundary after the name: letters, digits, underscores, periods
  and hyphens continue the name. The echo and the delivered whisper both carry the sender
  and the recipient. Every connection of the sender receives the echo.
  Whisper `RelayBot` for a reply when bots are enabled.
- Server reaches every connection with the same `serverId` and every player on the last
  `serverList` of the sender. Local reaches the players in `nearbyPlayers`, Party those in
  `partyMembers`. A Party list without the sender reaches nobody. With recipients or a `serverId` the sender gets the message back,
  otherwise the Alert `No one is around to hear you.` Simulated peers echo the tester's
  message back on the same channel.

## Differences from a real relay

The mock is more forgiving than the production relay may be. A passing test does not settle these points.

- A replaced token stays valid until it expires.
- A missing Pong has no consequence. A Ping from the client ends the connection, as on the Dev relay.
- An overlong message is dropped, not shortened or rejected with an error.
- An unknown message type gets `unsupportedMessage`. The Dev relay closes the connection.
- `joinServer` and `serverList` get no answer. The Dev relay answers with `unsupportedMessage`.

## Commands

Send commands as chat on a permitted channel. Only the caller gets the Alert
and the simulated result. Every `/mock` command first sends the Alert `Mock: <command>`.
Other slash commands return the Alert `Commands are not implemented`. An unknown `/mock` command returns `Unknown mock command`.

| Command | Result |
| --- | --- |
| `/mock help` | List test commands |
| `/mock close <code>` | Send a WebSocket close code of 1000–1003, 1007–1014 or 3000–4999. Any other code returns the Alert `Invalid close code` |
| `/mock drop` | Disconnect without a close frame |
| `/mock ping` | Send a Ping |
| `/mock renew` | Issue a replacement token |
| `/mock renew-bad` | Send an empty token and negative expiry |
| `/mock expire`, `/mock invalid` | Send `authError` with code `expired` or `invalid`, then close with 1008 |
| `/mock error` | Send an `error` with the unknown code `mock` |
| `/mock malformed` | Send invalid JSON |
| `/mock flood <n>` | Send up to 100 synthetic Global rows |
| `/mock alert <text>` | Send a system Alert |
| `/mock whisper <text>` | Send a synthetic whisper |
| `/mock silent <seconds>` | Suppress outgoing application messages and periodic Pings for up to 3600 seconds |

## Tests

The job `Mock relay` of `ci.yml` runs these in `tests/relay`:

```
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

The tests are in `tests/relay/tests/relay.rs`. Run one with `cargo test --locked --manifest-path tests/relay/Cargo.toml <name>`.

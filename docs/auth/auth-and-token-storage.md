# Authentication and token storage

A player registers once through the in-game Text Chat mod. The overlay uses the account in the token file of the mod. Rust holds the credential, authenticates one account on the [chat connection](../api/backend-api-spec.md) and saves server-issued replacements.

[Open questions](../plan/open-questions.md) cover the Game Pass game folder (OQ-AUTH-06), a writer lock on the token file (OQ-AUTH-01) and the move of Fallout Chat Mod accounts (OQ-AUTH-07). Those accounts do not move. Players register again.

## Credential sources

| Source | Created by | File | Overlay access |
| --- | --- | --- | --- |
| Service | [Sign in](#sign-in-with-the-service) | `credential.dat` beside the [settings file](../settings/settings-reference.md#persistence-contract) | Create, replace, delete |
| Mod | The in-game Text Chat mod | [Token file](#locate-the-file) in the game folder | Replace the token of the selected account after a renewal |

- `credential.dat` holds one account as JSON with `id`, `token` and `expiresAt`. A new sign-in replaces it. On Windows the JSON is encrypted with `CryptProtectData` for the current user, with no prompt. On Linux the file has mode `0600`. The file may not exceed 65,536 bytes.
- A `credential.dat` that cannot be read or decrypted counts as no account. The file stays until the next sign-in.
- A symbolic link at `credential.dat` is refused for read and replacement.
- No credential goes into an OS keyring or Stronghold.
- Settings may store the game root, the source and ID of the selected account, the signed-out flag and the in-game name of each mod account. They must not hold credentials, fingerprints or file contents.

## Sign in with the service

The browser sign-in is built, but it works only in builds for the mock relay. The public relay has no sign-in page and does not define the `signIn` and `signedIn` messages. Prod never offers it.

| Channel | Sign-in page |
| --- | --- |
| Prod | None |
| Dev | Build variable `TCO_DEV_SIGN_IN_URL`. Set it only for the mock relay. A `loopback-relay` build uses `https://localhost:18443/signin`. |

The address is fixed at compile time. The build refuses a value that does not start with `https://`, names `relay.fo76.chat`, or contains whitespace, `@`, `?`, `#` or `\`. A build without an address has no **Sign in** button, ignores `credential.dat` and a saved service account, and offers only accounts of the mod.

1. **Sign in** creates a random `state` and a PKCE verifier from 32 random bytes each, base64url without padding. It listens on `127.0.0.1` on a port chosen by the system and opens the page in the system browser with `redirect_uri` (`http://127.0.0.1:<port>/callback`), `state`, `code_challenge` (SHA-256 of the verifier) and `code_challenge_method=S256`. If the browser does not open, the sign-in fails.
2. The browser returns to `http://127.0.0.1:<port>/callback` with `code` and `state`. The listener accepts one GET request with the matching `state` and a nonempty `code`, answers with a bundled static page and closes. The same request with `error` instead of `code` ends the sign-in as failed. Every other request, including a repeated or malformed parameter, gets status 404. The listener serves at most 16 connections and drops one with no complete request head of at most 8,192 bytes within 10 seconds.
3. The listener closes after 5 minutes, on Cancel, on a second **Sign in** and on Quit. After 5 minutes the sign-in fails.
4. The overlay closes the connection of the current account, opens a new one and sends `signIn` as the first message instead of `auth`. The 15-second authentication deadline applies. It adopts and saves a late renewal of the previous account. If the exchange fails, it reconnects with the previous account.
5. On `signedIn` the overlay waits for a running save of the previous account and holds further messages of the new connection. Then it saves `credential.dat`, selects the account and clears the signed-out flag. It continues as after `auth` and waits for `connected`. If saving fails, it shows **Refresh unsaved**.

Sign-in needs neither the game nor its folder. `state`, the verifier, the code and the page address never reach a log or the webview.

`signIn` has the fields `type` (`signIn`), `code` (code from the browser) and `code_verifier` (PKCE verifier). `signedIn` has `type` (`signedIn`), `id` (integer player ID), `token` (for later `auth` messages) and `expires_at` (integer Unix milliseconds, `expiresAt` is accepted too).

The relay answers a rejected code with `authError` and code `invalid`.

## Locate the file

Only the [bridge](../bridge/server-bridge.md) and mod accounts need the game folder. A missing folder never blocks sign-in or chat.

1. A chosen installation comes first. Otherwise Rust inspects up to eight matching [game processes](../overlay/game-lifecycle.md) and uses the parent of the executable. Discovery and the folder picker accept `Fallout76.exe` and `Project76_GamePass.exe` (case-insensitive on Windows). On Linux the working directory of the process counts too, because Proton may report a loader.
2. Steam libraries count only while no running game is located. Windows checks `HKCU\Software\Valve\Steam` value `SteamPath`, then `Steam` under `ProgramFiles(x86)` and `ProgramFiles`. Linux checks `.local/share/Steam`, `.steam/steam`, `.steam/root` and `.var/app/com.valvesoftware.Steam/.local/share/Steam` under the home folder.
3. Rust canonicalizes and deduplicates local directories and reads each root's `steamapps/libraryfolders.vdf` once. It decodes escaped quotes and backslashes once and accepts only absolute local library paths.
   - It checks at most 16 distinct libraries for `steamapps/appmanifest_1151340.acf`. Each metadata read is limited to 65,536 bytes.
   - The manifest needs app ID `1151340` and a single nonempty `installdir` component without separators, colon, controls, `.` or `..` as path segments. The folder is resolved under `steamapps/common` and must contain the game executable. Proton uses this installation directory.
4. Without a choice the overlay uses the only running installation, else the only one found, else the one used last. It remembers the last one, because some launchers reveal the folder only while the game runs. It counts only while it contains the game executable. An accepted credential keeps its folder, a rejected one does not. Otherwise the player must choose. If discovery fails, the overlay shows “Choose your Fallout 76 installation.” and offers **Choose game folder** through a Rust-owned native directory picker, also for Xbox/Microsoft Store or other layouts. The picker accepts an accessible local game root with the game executable or the existing token file. The overlay never elevates, changes storefront permissions, scans drives or accepts a webview-supplied path. It revalidates saved roots before use. After a token error it searches again by the same rules.
5. The token filename is fixed at compile time: `textchat.json` in Prod, `textchat-dev.json` in Dev. A Dev build never opens `textchat.json`, not even through a link, because a Dev renewal would overwrite the Prod token. For the Dev relay, register on Prod, ask the backend author to copy the token to the Dev token store and copy `textchat.json` to `textchat-dev.json` once.
   - The file is in `data/modsdata` under the selected root. On Linux `Data/modsdata` and `data/modsdata` are checked first. Only if neither exists, the components are searched case-insensitively.
   - Several distinct files are ambiguous. Links are followed and the resolved target is kept for replacement.

If the Game Pass edition stores the file elsewhere, the overlay cannot find it (OQ-AUTH-06).

## Read and observe

These rules apply to the token file of the mod. The [file schema](../api/backend-api-spec.md#credential-file) is in the API specification.

- The file must be a regular file. Rust reads at most 65,537 bytes and rejects input or output above 65,536 bytes.
- The mod writes one warning line that starts with `//` above the JSON. Reading skips it and writing keeps it.
- The JSON and `tokens` must be objects. Missing or empty `tokens` means no token.
- The key is the account ID: two unsigned 32-bit numbers of the game, joined as decimal text without padding. It has up to 20 digits and can exceed 64 bits. Each selectable key must be a canonical decimal integer. The original key is kept and IDs reach the webview as strings, to avoid JavaScript rounding.
- An entry must be an object with a nonempty opaque string `token` and a finite nonnegative numeric `expiresAt` in Unix milliseconds. Decimal timestamps such as `123.0` are accepted. The secret is never trimmed. A malformed account is unavailable and its siblings stay.
- Rust reads the file at the start of every connection attempt, on manual Retry and on resume. With a game folder selected, it polls every 2 seconds while waiting for a usable account or a registration token, or while the running game reports a different mod account. It retries unstable, incomplete or temporarily inaccessible reads after 100, 300 and 900 ms and never repairs a partial file. Overlapping reads coalesce and unchanged results are ignored.
- A file change or file error never closes a healthy socket. Unrelated edits and unchanged credentials are ignored. A different token for the selected account becomes the next connection's credential. If the file is missing or invalid, the overlay reconnects with the token in memory and shows `unreadable` only when no token is held. When disconnected or awaiting reauthentication, a changed token starts a fresh attempt if sign-in is requested and retry limits allow.

## Name for the sign-in

The relay requires the in-game name of the registration in [`auth.name`](../api/backend-api-spec.md#auth). A mod account takes the first available source:

1. `name` of the account in the token file. The in-game mod does not write it yet.
2. The last name in settings for the account ID. The [server bridge](../bridge/server-bridge.md#overlay-state-and-send-rule) sets it when the file has the account ID and replaces an entered name.
3. The player, once. The account panel offers the field while no name is known, and after `authError` code `invalid` unless the token file has the name.

Names are trimmed and have 1 to 64 UTF-16 units without control characters. Without a name the overlay does not connect. A new name counts as a changed credential: it ends a rejection and never closes a healthy socket. Service accounts need no name.

## Account and session states

The overlay uses the saved selection and resumes that account unless signed out. Without a saved selection, or if the token file no longer has the selected account, it selects an account itself unless signed out: the service account first, else the mod account whose sign-in expires last.

There is no account list. If the [bridge](../bridge/server-bridge.md#overlay-state-and-send-rule) shows that the game runs with another account of the token file, the overlay switches to that account. Malformed entries are never selected. The panel shows the selected player ID and its source.

Rust binds each socket, pending write and callback to the installation, selected ID and session generation. On switch or sign-out it invalidates the generation, cancels retries, closes the socket and clears secrets, chat, drafts, outgoing queues and the replay cursor before another account can connect. This transition is serialized with the refresh commit. Late events are discarded.

`account` holds exactly one of these states.

| State | Message | Behavior |
| --- | --- | --- |
| none | “Sign in to chat.” Without a sign-in page “Link your Fallout 76 account to start chatting.” | Wait for a sign-in or a selected account. |
| signingIn | “Finish signing in in your browser.” | Offer Cancel. |
| registering | “Verification code” | Show the code and registration link in chat and the account panel. Wait for the matching token on disk. |
| unreadable | “Can’t read the Text Chat file. Check the game folder and permissions, then retry.” | Only for a selected mod account. Blocks authentication and writes. |
| ready | None. `session` supplies the status. | Allow connection attempts. |
| expired | “Sign-in expired. Sign in again.” | On `authError` code `expired`, stop using the token and offer Retry. The local clock alone never ends a session or blocks an attempt. |
| invalid | “Sign-in rejected. Sign in again.” | On `authError` code `invalid` or any other code, stop using the token and offer Retry. |
| unregistered | “The chat service does not know this account. Register it with the Text Chat mod in the game first.” | On [chat instead of `connected`](../api/backend-api-spec.md#connection-lifecycle), stop using the token and offer Retry. |
| nameNeeded | “Enter your in-game name to connect.” | Only for a selected mod account. No connection until a [source supplies the name](#name-for-the-sign-in). |
| signedOut | “Signed out of the overlay. Sign in to reconnect.” Without a sign-in page only the first sentence. | No account is selected automatically, also after a restart, until the player signs in. Without a sign-in page **Sign in again** and the chat notice resume the mod account. |

A cancelled sign-in returns to the previous state. A failed or expired one also shows “Sign-in failed. Try again.” in a notice, and in the account panel until the next attempt. For an expired, rejected or unregistered mod account, a renewal by the in-game mod also restores the session.

In the states none, expired, invalid and unregistered a build without a sign-in page shows these steps in the account panel, with a button for the [page of the Text Chat mod](https://www.nexusmods.com/fallout76/mods/151). The notice in the chat opens them with **Show steps**.

1. Install Text Chat 7.0 or later and xScal 0.7.45 or later.
2. Enter a world and look for a code in the overlay or in-game chat. Enter the code on the [registration page](https://www.fo76.chat/#reg) and link a Discord account. Stay in the game until registration finishes. The relay sends the token to the mod.
3. Start the overlay if it is closed. It finds the account by itself. Retry reads the file again.

### Registration in bridge mode

The Text Chat mod writes an optional `registration` object to the token file. The overlay prefers the account reported by the bridge. Without that ID it can follow a single pending registration. It shows the active verification code as soon as it is available and opens the existing registration page on request.

Compatible mod builds keep the in-game registration UI visible while linking. With bridge mode on, fully close and reopen Fallout 76 after sign-in to hide the in-game chat. The overlay can sign in as soon as the token is written.

The overlay follows registrations that have a valid code when first observed. It waits for the registration entry to disappear and a valid token for the same account to appear. Tokens for other IDs do not complete registration. If the code disappears or expires first, the overlay shows the sign-in instructions again and continues looking for that account's token. Signing out or changing the game folder ends the wait.

The mod handles its own resume after a reconnect or reload. The overlay informs the player and continues to use its own connection. An `authError` on that connection still requires reauthentication, including after a successful sign-in. If an older mod hides the in-game chat and no code appears, turn bridge mode off, quit the overlay and restart Fallout 76 before linking in-game.

`session` owns connection states. It shows “Signing in as {name}…” while authenticating and “Connected as {name}.” after `connected`, with the account ID until the name is known. Chat is enabled only then.

These notices accompany a state and never block chat.

| Notice | Message | Behavior |
| --- | --- | --- |
| Expiring | “Your sign-in expires at {time}. Keep chat connected for automatic renewal.” | Shown while connected during the last 5 minutes. |
| Renewed | “Sign-in renewed.” | Shown once after the renewal is saved. |
| Refresh unsaved | “Sign-in renewed for this session only. Check file permissions and retry saving.” | Shown until saved. The new credential stays in Rust for later attempts in this session. |
| Slow sign-in | “Sign-in is taking longer than usual.” | Shown 25 seconds after the first attempt, counted across the retries of one start, until the first `connected`. Cleared on `connected` or a terminal state. |
| Connection failure | “Could not reach the relay.” or “The relay is limiting connections. Trying again later.” | Fixed categories without details. Retries follow the [API reconnect policy](../api/backend-api-spec.md#connection-lifecycle), including `Retry-After`. |

On rejection the overlay closes the socket and makes no automatic attempt with the same credential. Retry clears the rejection, rediscovers the installation, rereads the credential sources and makes one more attempt, because the service can accept a token later. The rejected token stays in Rust memory only to detect a changed one. File timestamps alone never clear a rejection. Sign out deletes `credential.dat`. It neither erases the mod record nor implies server revocation.

## Refresh transaction

For a service account Rust adopts a valid renewal immediately, replaces `credential.dat` with steps 4 to 6 and retries from step 4. For a mod account all steps apply. The mod has no known lock, so a race remains (OQ-AUTH-01).

1. On a [valid renewal](../api/backend-api-spec.md#newauthtoken) Rust adopts the pair immediately, even before `connected`. Saves run one at a time per installation and only the latest renewal is kept. Rust reads the selected account's disk pair as the baseline. If that read fails, it uses the pair last read from or written to this file. If the game runs, it waits 250 ms for the mod to save.
2. Rust resolves and [rereads](#read-and-observe) the file. If the selected pair equals the renewal, it records the save and finishes. If the pair differs from the baseline, it cancels the save and adopts the disk state. A missing file or account fails the save.
3. Only `tokens[originalKey]["token"]` and `tokens[originalKey]["expiresAt"]` change. The nonnegative integer `expires_at` is copied unchanged. Other accounts and unknown keys stay, and the warning line stays above the JSON.
4. A read-only target is refused. Rust creates a unique `<file name>.tco.<pid>.<nonce>.tmp` beside the resolved file with `create_new(true)` and, on Linux, `mode(0o600)`. It writes, flushes and syncs the file, then closes it.
5. Rust checks that the installation, account generation and pending renewal are still current. A socket change does not cancel the save. It calls `std::fs::rename(temp, resolved_target)` without unlinking the target.
   - On Windows it retries only sharing violations or access denial, after 50, 150 and 300 ms, rechecking the same three values before each attempt.
   - For the token file it checks the resolved path and compares the file bytes with those of step 2 before each attempt. If either differs, it restarts from step 2, at most twice. A write between this check and the rename can still be lost, because the game takes no lock.
   - An account switch, sign-out or Quit waits for the save worker before it changes the account generation. The main thread blocks on it only when Windows ends the session.
   - After the rename the saved pair becomes the baseline. On Linux Rust syncs the containing directory. If that fails, it logs a warning without the path and keeps the save.
6. Rust removes the temporary file on cancellation or failure. At startup it removes stale temporary files of other processes beside `credential.dat` and the settings file, and after each discovery beside the token file. On failure it shows **Refresh unsaved**, keeps the renewal in Rust and retries from step 2 on request. Unchanged disk data never rolls back an unsaved renewal.

On Linux `rename` is atomic and keeps the permissions of the temporary file. On Windows Rust 1.100.1 uses `MoveFileExW(MOVEFILE_REPLACE_EXISTING)` with a `SetFileInformationByHandle` fallback on access denial that can bypass the read-only attribute, which is why step 4 refuses a read-only target. The new file keeps its creation ACL. Neither platform copies custom permissions of the replaced file. A symbolic link stays intact. A link without a target is refused.

## Tauri 2 trust boundary

Capabilities are listed in `app.security.capabilities`. Every application command is registered with `tauri_build::AppManifest::commands`, because registered application commands otherwise default to all windows.

Allow permissions are granted per exact local window and webview label. There are no wildcards, remote origins, blanket plugin defaults or arbitrary event emission. Rust enforces the caller label, allowed state, argument shape, bounds and ownership again.

The single [overlay window](../overlay/window-and-rendering.md) and its webview have the label `overlay` and the capability `overlay`. All other labels get no grants. The panels below share one capability, so Rust enforces the permitted operations for the active state. A build with `perf-probes` adds the command `probe` and the capability `local-performance`.

| Surface | Allowed operations |
| --- | --- |
| Chat overlay | Read sanitized chat and status, send typed chat actions, control its own interaction state, open settings and request approved links. |
| Account and onboarding | Read status and the selected account, launch the native picker, start or cancel sign-in, retry, sign out and complete onboarding. |
| Settings | Read and change validated preferences, manage hotkeys, open account controls and request approved help links. |
| Tray | Rust only. No webview permission to supply an endpoint, download, install, launch a process or restart. The application contains no updater. See [game lifecycle](../overlay/game-lifecycle.md). |

- `app.security.freezePrototype` is enabled. Tauri's isolation pattern runs a minimal bundled script that checks only the command name against the allowed list. Rust validates all arguments. The window configuration disables devtools and the release build omits the `devtools` feature.
- Only bundled assets ship. The production CSP is `default-src 'none'`, `script-src 'self'`, `style-src 'self'`, `img-src 'self'`, `font-src 'self'`, `media-src 'self'`, `connect-src 'self' ipc: http://ipc.localhost`, `object-src 'none'`, `base-uri 'none'` and `form-action 'none'`. Frames are permitted only from the generated local isolation origin. Tauri's CSP injection stays enabled. There are no remote scripts, images, fonts or sockets, no inline script exceptions and no eval.
- `on_navigation` denies navigation outside bundled entry points. Popups, downloads and remote frames are rejected. No generic opener, shell, filesystem, HTTP or credential plugin permission is granted.
- Only deliberate clicks invoke the Rust opener. App and help links must match the compiled list of exact HTTPS origins and paths without credentials, query or fragment. The only variable parts are the wiki search term, percent-encoded as one path segment, and the query of the sign-in page, which Rust builds. Chat links may use any absolute HTTP or HTTPS URL with a host. Credentials, control characters, whitespace and backslashes are rejected before opening.
- Rust converts chat messages to the [chat spans](../chat/chat-functionality.md). React renders escaped text and known components only. Raw HTML and arbitrary CSS are never inserted.
- Authentication tokens and renewal values stay in Rust. The current bridge verification code reaches the account panel so the player can enter it on the registration page. Tokens, verification codes, file contents, raw frames and parser excerpts never go to logs, telemetry, panic reports or errors. Payload tracing is disabled. Logs hold only operations, states and fixed error categories.

## Threats

| Threat | Control and remaining risk |
| --- | --- |
| Malicious chat or compromised webview | Escaped rendering and CSP limit script execution. Rust checks each request. A compromised webview can still invoke permitted actions. |
| Credential disclosure through diagnostics | Fixed error categories and redacted secret formatting exclude token values. |
| Late renewal after account switch | Account generation checks prevent stale callbacks from writing another account's token. |
| Interrupted or concurrent save | Staging avoids truncating the live file. A mod edit between the last comparison and the rename can still be lost. |
| Forged or intercepted browser return | Loopback address only, one accepted request, random `state` and PKCE. A code without the verifier is useless. |
| Sign-in address in process arguments | Accepted risk. The browser starts with the address, and other users of the same Linux computer can read process arguments. It holds the `state` and the PKCE challenge, but no code, verifier or token. |
| Credential theft | Accepted risk for programs of the same user, which can read `credential.dat` and the plaintext mod file. File permissions protect against other users. On Windows a copied `credential.dat` is useless for another user or computer. |

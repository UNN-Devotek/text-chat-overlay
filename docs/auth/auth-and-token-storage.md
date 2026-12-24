# Authentication and token storage

A player registers once through the in-game Text Chat mod. The overlay uses the account in the token file of the mod. Rust holds the credential, authenticates one account on the [chat connection](../api/backend-api-spec.md) and saves server-issued replacements.

## Feature mapping

Source paths in this table are relative to `cross-platform-overlay/` in the [reference repository](https://github.com/UNN-Devotek/FCM-Fallout-Chat-Mod/tree/22b24032333aa7d5d247210d861126e7c6f0f6a6/cross-platform-overlay).

| ID | Feature | Existing behavior | New behavior | Disposition | Source |
| --- | --- | --- | --- | --- | --- |
| AUTH-001 | Browser sign-in | Browser sign-in requires community membership. | Use the account that the in-game mod registered. No community membership is required. The [browser sign-in](#sign-in-with-the-service) works only with the mock relay. | Adapted | `main.js` `discord:link`, `refreshDiscordStatus`, `src/onboarding.ts` `buildStepDiscord` |
| AUTH-002 | Steam sign-in | Steam OpenID unlocks chat. | Registration is in the in-game mod. | Dropped | `main.js` `steam:link`, `refreshSteamStatus` |
| AUTH-003 | Link Discord | Links Discord to installation. | No install-token binding. | Dropped | `main.js` `discord:link` |
| AUTH-004 | Link Steam | Adds Steam to the same installation. | Remove the old OpenID binding. | Dropped | `main.js` `steam:link` |
| AUTH-005 | Unlink Discord | Unlink ends session. | No Discord binding. | Dropped | `main.js` `requestDiscordUnlink`, `finishProviderUnlink` |
| AUTH-006 | Unlink Steam | Unlink ends session. | No Steam binding. | Dropped | `main.js` `requestSteamUnlink`, `finishProviderUnlink` |
| AUTH-007 | QA login | Browser authorization and relay polling for Discord QA. | Remove the old relay gate. | Dropped | `main.js` `startQaLogin`, `pollQaStatus` |
| AUTH-008 | Development personas | Local or hosted personas in unpackaged builds. | Remove the old development endpoint and secret. | Dropped | `main.js` `overlay:dev-login-as` |
| AUTH-009 | Change display name | Onboarding and Save Name re-register the installation and handle name conflicts. | Enter the [name for the sign-in](#name-for-the-sign-in) only while it is missing or rejected. Omit renaming until the backend defines an authenticated operation and conflict response. | Follow-up | `src/onboarding-core.ts` `runFinish`, `main.js` `identity:set-name` |
| AUTH-010 | Sign out | Unlink returns to login. | Local Sign out deletes only the overlay credential. | Adapted | `main.js` `finishProviderUnlink` |
| AUTH-011 | Refresh status | Manual provider checks. | Retry must rediscover and reread the credential. | Adapted | `src/onboarding.ts` `buildStepDiscord` |
| AUTH-012 | Identity change | Changing users resets chat. | Reset on account change. Show the selected ID without inferring roles or linked profiles. | Adapted | `src/auth-identity.ts` `reconcileIdentity` |
| AUTH-013 | Returning player | Re-registers with the saved installation identity. | Resume the selected account unless signed out. | Adapted | `main.js` `registerForToken` |
| AUTH-014 | Join Discord | Community invitation. | No membership gate. | Dropped | `src/onboarding.ts` `buildStepDiscord` |
| AUTH-015 | Slow sign-in notice | Delay warning and Retry during background attempts. | Warn after 25 s across startup retries. Retry through existing backoff. Clear on success or terminal state. | Adapted | `src/main.tsx` `Shell` authStuck |
| AUTH-016 | Startup error recovery | Retry and cooldown advice. | Show a sanitized connection failure or handshake rate-limit notice. Retry through Rust subject to Retry-After. Ask for a new sign-in after rejected credentials. | Adapted | `src/main.tsx` `Shell` is429, `main.js` `startRelay` |

## Credential sources

| Source | Created by | File | Overlay access |
| --- | --- | --- | --- |
| Service | [Sign in](#sign-in-with-the-service) | `credential.dat` beside the [settings file](../settings/settings-reference.md#persistence-contract) | Create, replace and delete |
| Mod | The in-game Text Chat mod | [Token file](#locate-the-file) in the game folder | Replace the token of the selected account after a renewal |

- `credential.dat` holds one account as JSON with `id`, `token` and `expiresAt`. A new sign-in replaces it. On Windows encrypt the JSON with `CryptProtectData` for the current user and without a prompt. On Linux create the file with mode `0600`.
- A `credential.dat` that cannot be read or decrypted counts as no account. Keep the file until the next sign-in.
- Do not use an OS keyring. On Linux it can be missing or locked, and after unlocking it does not protect against programs of the same user. Do not use Stronghold, because the overlay would have to store its key.
- Settings may store the game root, the source and ID of the selected account, the signed-out flag and the in-game name of each mod account. They must exclude credentials, fingerprints and file contents.

## Sign in with the service

The service registers players only through the in-game mod, because it needs data from the game to establish an account. The first release has no other sign-in. The backend author plans registration through Steam and Game Pass sign-in for later.

The sign-in page and both frames below are proposals for that time. Only the mock relay implements them. The overlay must not use them with another relay.

| Channel | Sign-in page |
| --- | --- |
| Prod | Not set |
| Dev | Build variable `TCO_DEV_SIGN_IN_URL`. Set it only for the mock relay. |

The address is fixed at compile time. A build without an address has no **Sign in** button and offers only accounts of the mod.

1. **Sign in** creates a random `state` and a PKCE verifier from 32 random bytes each. It listens on `127.0.0.1` with a port chosen by the system and opens the page in the system browser with `redirect_uri`, `state`, `code_challenge` and `code_challenge_method=S256`.
2. The player signs in on the page. The page of the mock relay asks for a name and the access code. The in-game name from the bridge later [replaces the name](../bridge/server-bridge.md#relay-requirements).
3. The browser returns to `http://127.0.0.1:<port>/callback` with `code` and `state`. Accept one GET request with the matching `state`, answer with a bundled static page and close the listener. The same request with `error` instead of `code` ends the sign-in as failed. Answer every other request with status 404.
4. Close the listener after 5 minutes, on Cancel, on a second **Sign in** and on Quit.
5. Close the connection of the current account, if any. Open a new one and send `signIn` as the first message instead of `auth`. The 15-second authentication deadline applies. Adopt and save a late renewal of the previous account. If the exchange fails, reconnect with the previous account.
6. On `signedIn` wait for a running save of the previous account and hold further messages of the new connection. Then save `credential.dat`, select the account and clear the signed-out flag. Continue as after `auth` and wait for `connected`. If saving fails, show **Refresh unsaved**.

Sign-in needs neither the game nor its folder. It must never block the main thread.

| Proposed `signIn` field | Value |
| --- | --- |
| type | Literal `signIn` |
| code | Code from the browser |
| code_verifier | PKCE verifier |

| Proposed `signedIn` field | Value |
| --- | --- |
| type | Literal `signedIn` |
| id | Integer player ID |
| token | Token for later `auth` messages |
| expires_at | Integer Unix milliseconds |

The relay answers a rejected code with `authError` and code `invalid`.

## Locate the file

Only the [bridge](../bridge/server-bridge.md) and accounts of the mod need the game folder. A missing folder must never block sign-in or chat.

Rust must reuse the discovery rules in `cross-platform-overlay/local-bridge-paths.js` (`discoverBridgePaths`, `steamLibraries`, `installDirectory`).

1. Prefer an explicitly chosen installation. Otherwise inspect up to eight matching [game processes](../overlay/game-lifecycle.md) directly in Rust. Both discovery and the folder picker must accept `Fallout76.exe` and `Project76_GamePass.exe` (case-insensitive on Windows). Use the executable's parent. On Linux also check the working directory for either executable because Proton may report a loader.
2. Without an active root, check Windows `HKCU\Software\Valve\Steam` value `SteamPath`, then `Steam` under `ProgramFiles(x86)` and `ProgramFiles`. On Linux use home-relative `.local/share/Steam`, `.steam/steam`, `.steam/root` and Flatpak Steam's `.var/app/com.valvesoftware.Steam/.local/share/Steam`.
3. Canonicalize and deduplicate local directories. Read each initial root's `steamapps/libraryfolders.vdf` once. Decode escaped quotes and backslashes once. Accept only absolute local library paths.
   - Check at most 16 distinct libraries for `steamapps/appmanifest_1151340.acf`. Each metadata read has a 65,536-byte limit.
   - Require app ID `1151340` and a single nonempty `installdir` component without separators, colon, controls, `.` or `..` as path segments. Resolve under `steamapps/common`. Proton uses this installation directory. Prefix Documents and AppData are bridge fallbacks only.
4. Without an explicit choice use the only running installation, else the only one found, else the one used last. Remember the last one, because some launchers reveal the folder only while the game runs. It counts only while it contains the game executable. An accepted credential keeps its folder, a rejected one does not. In all other cases require a choice. If discovery fails, show “Choose your Fallout 76 installation.” Offer **Choose game folder** through a Rust-owned native directory picker, including for Xbox/Microsoft Store or other layouts. Accept an accessible local game root with the game executable or existing fixed mod file. Never elevate, change storefront permissions, scan drives or accept a webview-supplied path. Revalidate saved roots before use. After a token error search again by the same rules.
5. Fix the token filename at compile time. Use `textchat.json` in Prod and `textchat-dev.json` in Dev. A Dev build must never open `textchat.json`, because a Dev renewal would overwrite the Prod token.
   - For the Dev relay, register on Prod, ask the backend author to copy the token to the Dev token store and copy `textchat.json` to `textchat-dev.json` once.
   - Look for the file in `data/modsdata` under the selected root. On Linux check both `Data/modsdata` and `data/modsdata` first. Only if neither exists, search those components case-insensitively.
   - Report ambiguity only for multiple distinct files. Use `std::fs::canonicalize` to follow links and keep the resolved target for replacement.

## Read and observe

These rules apply to the token file of the mod.

- Require a regular file. Read at most 65,537 bytes and reject input or serialized output above 65,536 bytes. Parse with `serde_json::from_slice` into `serde_json::Value`.
- The mod writes one warning line that starts with `//` above the JSON. Skip it on reading and keep it on writing.
- Require a JSON object. If present, `tokens` must be an object. Treat missing or empty `tokens` as no token.
- The key is the account ID: two unsigned 32-bit numbers of the game, joined as decimal text without padding. It has up to 20 digits and can exceed 64 bits. Each selectable key must be a canonical decimal integer. Keep the original key and expose IDs as strings to avoid JavaScript rounding.
- Require an object with a nonempty opaque string `token` and finite nonnegative numeric `expiresAt` in Unix milliseconds. Accept decimal timestamps such as `123.0`. Never trim the secret. Mark malformed accounts unavailable without discarding siblings. Never silently choose a different account.
- Read the file at the start of every connection attempt, on manual Retry and on resume. While no account is usable, read it every 2 seconds. Retry unstable, incomplete or temporarily inaccessible reads after 100, 300 and 900 ms. Never repair a partial file. Coalesce overlapping reads and ignore unchanged results.
- A file change or file error must never close a healthy socket. Ignore unrelated edits and unchanged credentials. A different token for the selected account becomes the next connection's credential. If the file is missing or invalid, reconnect with the token in memory and show `unreadable` only when no token is held. When disconnected or awaiting reauthentication, a changed token starts a fresh attempt if sign-in is requested and retry limits allow.

## Name for the sign-in

The relay requires the in-game name of the registration in [`auth.name`](../api/backend-api-spec.md#auth). Use the first available source for a mod account.

1. `name` of the account in the token file. The in-game mod does not write it yet.
2. The last name in settings for the account ID. The [server bridge](../bridge/server-bridge.md#overlay-state-and-send-rule) sets it when `ownId` is known and replaces an entered name.
3. The player, once. Offer the field in the account panel while no name is known, and after `authError` code `invalid` unless the token file has the name.

Trim names. Accept 1 to 64 UTF-16 units without control characters. Without a name do not connect. A new name counts as a changed credential: it ends a rejection and never closes a healthy socket. Service accounts need no name.

## Account and session states

Use the saved selection. Auto-select only when there is no saved selection and the overlay is not signed out. Choose the service account first, then a sole mod account if no service account exists.

For multiple mod accounts, show **Choose account** in the [onboarding panel](../settings/settings-reference.md#setup-gates) beside **Sign in**. List player IDs in numeric order, source, expiry in local time and availability. Disable malformed entries. Allow selection regardless of the displayed expiry. Save the source and player ID. If the selected account disappears, require a new choice. Offer **Switch account** from the profile.

Rust must bind each socket, pending write and callback to the installation, selected ID and session generation. On switch or sign-out invalidate the generation, cancel retries, close the socket and clear secrets, chat, drafts, outgoing queues and replay cursor before another account can connect. Serialize this transition with the refresh commit. Discard late events.

`account` holds exactly one of these states.

| State | User-facing message | Required action |
| --- | --- | --- |
| none | “Sign in to chat.” Without a sign-in page “No account selected.” | Wait for a sign-in or a selected account. |
| signingIn | “Finish signing in in your browser.” | Offer Cancel. |
| unreadable | “Can’t read the Text Chat file. Check the game folder and permissions, then retry.” | Only for a selected mod account. Block authentication and writes. |
| ready | None. `session` supplies the status. | Allow connection attempts. |
| expired | “Sign-in expired. Sign in again.” | On `authError` code `expired`, stop using the token and offer Retry. The local clock alone must not end a session or block an attempt. |
| invalid | “Sign-in rejected. Sign in again.” | On `authError` code `invalid`, stop using the token and offer Retry. |
| nameNeeded | “Enter your in-game name to connect.” | Only for a selected mod account. Do not connect until a [source supplies the name](#name-for-the-sign-in). |
| signedOut | “Signed out of the overlay. Sign in to reconnect.” Without a sign-in page only the first sentence. | Select no account automatically, also after a restart, until the player signs in or chooses an account. |

A cancelled sign-in returns to the previous state. A failed or expired one also shows “Sign-in failed. Try again.” in a notice, and in the account panel until the next attempt. For an expired or rejected account of the mod, a renewal by the in-game mod also restores the session. A build without a sign-in page tells the player to sign in with the in-game mod.

`session` owns connection states. Show “Signing in as {id}…” while authenticating and “Connected as {id}.” after `connected`. Enable chat only after `connected`.

These notices accompany a state and never block chat.

| Notice | User-facing message | Behavior |
| --- | --- | --- |
| Expiring | “Your sign-in expires at {time}. Keep chat connected for automatic renewal.” | Show while connected during the last 5 minutes. |
| Renewed | “Sign-in renewed.” | Show once after the renewal is saved. |
| Refresh unsaved | “Sign-in renewed for this session only. Check file permissions and retry saving.” | Show until saved. Keep the new credential in Rust for subsequent attempts in this session. |

On rejection, close the socket and suppress automatic attempts with the same credential. Retry makes one more attempt, because the service can accept a token later. Keep the rejected token in Rust memory only to detect a changed one. File timestamps alone must never clear rejection. Transport failures follow the API reconnect policy. Sign out deletes `credential.dat`. It must neither erase the mod record nor imply server revocation.

## Refresh transaction

For a service account adopt a valid renewal in Rust immediately, then replace `credential.dat` with steps 4 to 6 and retry from step 4. For an account of the mod use all steps.

1. On a [valid renewal](../api/backend-api-spec.md#newauthtoken), adopt the pair in Rust immediately, even before `connected`. Serialize saves per installation. Keep only the latest pending renewal. Read the selected account’s disk pair as the baseline before waiting. If that read fails, use the pair last read from or written to this file for the account. If the game runs, wait 250 ms for the mod to save.
2. Resolve and [reread](#read-and-observe) the existing file. If the selected pair equals the renewal, record it as saved and finish. If it differs from the baseline, cancel the save and adopt the disk state. Stop if the file or account is missing.
3. Update only `tokens[originalKey]["token"]` and `tokens[originalKey]["expiresAt"]` in the parsed object. Copy the nonnegative integer `expires_at` unchanged. Serialize the entire object with `serde_json::to_vec`, preserving other accounts and unknown keys.
4. Refuse a read-only target. Create a unique `<file name>.tco.<pid>.<nonce>.tmp` beside the resolved file with `OpenOptions::new().write(true)` and `create_new(true)`. On Linux set `mode(0o600)`. Call `write_all`, `flush` and `sync_all`, then close the temporary file.
5. Check that the installation, account generation and pending renewal are still current. A socket change must not cancel the save. Call `std::fs::rename(temp, resolved_target)` without unlinking the target.
   - On Windows retry only sharing violations or access denial, after 50, 150 and 300 ms, rechecking the same three values before each attempt.
   - For the token file also compare its bytes with those of step 2 before each attempt. If they differ, restart from step 2, at most twice. A write between this check and the rename can still be lost, because the game takes no lock.
   - An account switch, sign-out or Quit must wait for the save worker to post its result before it changes the account generation. The main thread must not block on it.
   - After rename, record the saved pair as the new baseline. On Linux sync the containing directory. If that fails, log a warning without the path and keep the save.
6. Remove the temporary file on cancellation or failure. At startup, and in the game folder after each discovery, remove stale siblings of other processes that match the overlay's temporary naming pattern. On failure show **Refresh unsaved**, retain the renewal in Rust and retry from step 2 on request. Unchanged disk data must not roll back an unsaved renewal.

Rust 1.100.1 uses `rename` on Linux. Replacement is atomic and keeps the temporary file's permissions (owner read/write subject to the creation mask). On Windows Rust uses `MoveFileExW(MOVEFILE_REPLACE_EXISTING)` with a `SetFileInformationByHandle` fallback on access denial that can bypass the read-only attribute. The sibling retains its creation ACL, normally inherited from the directory. Neither platform copies the replaced file's custom permissions. Replacing the resolved target keeps a symbolic link intact. Refuse a link without a target.

## Tauri 2 trust boundary

List capabilities in `app.security.capabilities`. Register **every** application command with `tauri_build::AppManifest::commands` because registered application commands otherwise default to all windows.

Grant individual allow permissions by exact local window and webview label. No wildcards, remote origins, blanket plugin defaults or arbitrary event emission.

Enforce the caller label, allowed state, argument shape, bounds and ownership again in Rust. Use targeted responses or channels.

Grant the single [overlay window](../overlay/window-and-rendering.md) and its webview the exact label `overlay`. All other labels receive no grants. The panels below share one capability. Rust must enforce the permitted operations for the active state because panel boundaries provide no isolation.

| Surface | Allowed operations |
| --- | --- |
| Chat overlay | Read sanitized chat and status, send typed chat actions, control its own interaction state, open settings and request approved links. |
| Account and onboarding | Read status and account summaries, launch the native picker, start or cancel sign-in, choose an offered account, retry, sign out and complete onboarding. |
| Settings | Read and change validated preferences, manage hotkeys, open account controls and request approved help links. |
| Tray | Rust only. No webview permission to supply an endpoint, download, install, launch a process or restart. The application contains no updater. See [game lifecycle](../overlay/game-lifecycle.md). |

- Enable `app.security.freezePrototype` to freeze `Object.prototype` against mutation. Test all bundled dependencies with it enabled. Use Tauri's isolation pattern with a minimal bundled isolation script that checks only the command name against the allowed list. Rust must validate all arguments. Disable release devtools in window configuration and omit the release `devtools` feature.
- Ship only bundled assets. Set production CSP to `default-src 'none'`, `script-src 'self'`, `style-src 'self'`, `img-src 'self'`, `font-src 'self'`, `media-src 'self'`, `connect-src 'self' ipc: http://ipc.localhost`, `object-src 'none'`, `base-uri 'none'` and `form-action 'none'`. Permit frames only from the generated local isolation origin. Keep Tauri's CSP injection enabled for required hashes, nonces and isolation resources. No remote scripts, images, fonts, sockets, inline script exceptions or eval.
- Deny navigation outside bundled entry points with `on_navigation`. Reject popups, downloads and remote frames. Grant no generic opener, shell, filesystem, HTTP or credential plugin permission. Load images and media only from bundled assets.
- Only deliberate clicks may invoke the Rust opener. App and help links must match the compiled list of exact HTTPS origins and paths without credentials, query or fragment. The only variable parts are the wiki search term, percent-encoded as one path segment, and the query of the sign-in page, which Rust builds. Chat links may use any absolute HTTP or HTTPS URL with a host. Reject credentials and control characters before opening.
- Rust must convert chat messages to the [chat spans](../chat/chat-functionality.md). React must render escaped text and known components only. Never insert raw HTML or arbitrary CSS.
- Keep authentication, renewal and `secrecy` 0.10.3 `SecretString` values in Rust. Never send tokens, file contents, raw frames or parser excerpts to the webview, logs, telemetry, panic reports or errors. Disable payload tracing. Log only operations, states and fixed error categories.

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

## Open questions

[Open questions](../plan/open-questions.md) holds OQ-AUTH-01, 06, 07 with the default that applies until the author answers.

## References

- [Protocol specification](../api/backend-api-spec.md) and [reference discovery implementation](https://github.com/UNN-Devotek/FCM-Fallout-Chat-Mod/blob/22b24032333aa7d5d247210d861126e7c6f0f6a6/cross-platform-overlay/local-bridge-paths.js)
- Tauri 2 [capabilities](https://v2.tauri.app/security/capabilities/), [permissions](https://v2.tauri.app/security/permissions/), [security configuration](https://docs.rs/tauri-utils/latest/tauri_utils/config/struct.SecurityConfig.html), [isolation](https://v2.tauri.app/concept/inter-process-communication/isolation/) and [CSP](https://v2.tauri.app/security/csp/)
- Tauri [window builder](https://docs.rs/tauri/latest/tauri/webview/struct.WebviewWindowBuilder.html)
- [OAuth for native apps](https://www.rfc-editor.org/rfc/rfc8252.html), [PKCE](https://www.rfc-editor.org/rfc/rfc7636.html) and [CryptProtectData](https://learn.microsoft.com/en-us/windows/win32/api/dpapi/nf-dpapi-cryptprotectdata)
- [OS keyring](https://docs.rs/keyring/latest/keyring/) and [Tauri Stronghold](https://v2.tauri.app/plugin/stronghold/)
- [secrecy 0.10.3](https://docs.rs/secrecy/0.10.3/secrecy/), [serde_json](https://docs.rs/serde_json/latest/serde_json/), [Rust filesystem operations](https://doc.rust-lang.org/std/fs/) and [rename](https://doc.rust-lang.org/std/fs/fn.rename.html)
- Linux [creation mode](https://doc.rust-lang.org/std/os/unix/fs/trait.OpenOptionsExt.html), [rename](https://man7.org/linux/man-pages/man2/rename.2.html) and [fsync](https://man7.org/linux/man-pages/man2/fsync.2.html)
- [Rust 1.100.1 Windows implementation](https://github.com/rust-lang/rust/blob/1.100.1/library/std/src/sys/fs/windows.rs) and [Windows file security](https://learn.microsoft.com/en-us/windows/win32/fileio/file-security-and-access-rights)

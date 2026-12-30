# AGENTS.md

## Project

Text Chat Overlay runs over Fallout 76 on Windows and Linux. It uses Tauri 2,
a Rust backend and a React and TypeScript frontend.

It replaces the reference Electron overlay and keeps its features. It uses the Text Chat
backend (`relay.fo76.chat`) instead of the Fallout Chat Mod backend. The bridge
mode of the Text Chat mod enables sending on Local, Party and Server.

## Reference repository

https://github.com/UNN-Devotek/FCM-Fallout-Chat-Mod

Use this repository’s overlay code as the source for existing
behavior, appearance, settings, and builds.

| Source area | Path in the reference repository |
| --- | --- |
| Electron main process, window, tray, hotkeys | `cross-platform-overlay/` |
| Chat interface | `admin-dashboard/src/features/chat/` |
| Server bridge, overlay side | `cross-platform-overlay/local-bridge-*.js` |
| Server bridge, game side | `game-mods/FCMBridge/hudmodloader-bridge/` |
| Installers and release packaging | `Packaging/` |
| Overlay documentation | `docs/overlay/` |

Port behavior, not structure. Do not copy the Electron module layout or its oversized files. Only the
bridge mod starts as a copy of its [reference source](docs/bridge/server-bridge.md#bridge-mod).

## Documentation

Use [docs/README.md](docs/README.md) to find the owning document. Read it before editing a feature.
Update it in the same change if behavior changes.

[docs/build/installation.md](docs/build/installation.md) is the canonical installation document. A change to packages,
installers, requirements, update, removal or first start must update it in the same change. The guides in
`packaging/guides/` ship offline. They must agree with it and stay usable on their own.

The backend contract is [docs/api/backend-api-spec.md](docs/api/backend-api-spec.md). Do not add
message types, fields or endpoints it does not define. The Text Chat protocol takes
precedence over the reference overlay.

## Channels

| Channel | Relay URL | Use |
| --- | --- | --- |
| Prod | `wss://relay.fo76.chat` | Public releases |
| Dev | `TCO_DEV_RELAY_URL` | Development and testing |

Fix the channel at compile time. Dev must never connect to Prod. The [build variables](docs/build/build-and-packaging.md#build-variables)
set the Dev addresses. Dev uses the relay of the backend author or the [mock relay](docs/api/mock-relay.md). Never commit a Dev address.

## Branches

`dev` is the default branch. Work on a branch from `dev` and merge it through a pull request. `main` holds
the released state and receives only pull requests from `dev`. Both are [protected](docs/build/build-and-packaging.md#branches).

## Code rules

### SOLID

- Single responsibility: one reason to change per module, struct, component, and hook.
- Open/closed: add a platform or message type by adding an implementation, not by editing callers.
- Liskov substitution: all implementations honor the trait contract, including errors.
- Interface segregation: keep traits small. Callers depend only on the methods they use.
- Dependency inversion: domain code depends on traits. Operating system, network, and file access
  are implemented at the edge.

### KISS

- Write the simplest code that meets the documented requirement.
- Do not add options, layers or abstractions for undocumented features.
- Add a trait only when there are two implementations or a test needs a substitute.
- Prefer the standard library, then a Tauri plugin, then a maintained crate.

### Clean code

- Name things by intent. Rename instead of adding an explanatory comment.
- Keep functions short and at one level of abstraction. Return early.
- Do not duplicate logic. Do not leave dead code, commented-out code, or unused dependencies.
- Handle every error or return it. Do not use `unwrap` or `expect` outside tests and startup.
- Keep platform code in platform modules, not scattered conditionals in shared code.

### Comments

- Comment only what the code cannot show: an external constraint, a platform defect, or a safety
  requirement for `unsafe`.
- Do not restate code, narrate changes, or add banner comments.
- State each fact once. The name, signature, and types are already documentation. A doc comment must
  not repeat them, and most functions need no doc comment.
- Write a doc comment only for what the signature cannot show: units, side effects, error conditions,
  or a safety contract. Do not use `@param`, `@type`, or `@returns` tags, or `# Arguments` sections.

  ```rust
  // Wrong: the same fact four times.
  /// Get user by ID.
  ///
  /// Gets a user based on the user ID.
  ///
  /// # Arguments
  /// * `user_id` - ID of the user
  fn get_user_by_id(user_id: UserId) -> Option<User>

  // Right.
  fn get_user_by_id(user_id: UserId) -> Option<User>
  ```

### Checks

- Rust: `cargo fmt --check`, `cargo clippy -- -D warnings`, and tests for changed behavior.
- TypeScript: `npm run typecheck`, `npm run lint`, no `any`, and tests for changed behavior.
- Haxe: a build of the bridge mod, and tests for changed behavior.
- Test files go to `tests/` in the layout of the source: `app`, `overlay`, `bridge` or `packaging`. Small Rust `mod tests` blocks stay inline.
- Previews, trials and measurement scripts go to `experiments/`. The overlay and its packages must not depend on them.

## Security rules

- Keep the auth token in the Rust process. Never send it to the webview, logs or error messages.
- Store the overlay credential only in its own profile. Encrypt it for the user on Windows and
  allow only that user to read it on Linux.
- Treat all backend text as untrusted. Never render it as raw HTML.
- Grant each window only the Tauri capabilities it uses.
- Do not read game memory, inject code, modify game code or assets, or scan networks.
- The overlay may write only these files of the game or its mods. All other game files are read-only.
  - The token file of its channel, and only to store a token received in `newAuthToken`. The file is
    `data/modsdata/textchat.json` in Prod and `data/modsdata/textchat-dev.json` in Dev. A Dev build must
    never open `textchat.json`.
  - The line `bridgeMode` in `Data/configuration/chatmod.ini`, and only when the player
    [switches bridge mode](docs/bridge/server-bridge.md#bridge-mode). Turning it on also removes the line of the
    project's own bridge mod from `Data/hudmodloader.ini`.
- The project's own bridge mod in `bridge-mod/` is not part of any package. It reads only data that the game gives its HUD and the world ID with its details that xScal reports. It
  writes only the [bridge file](docs/bridge/server-bridge.md#bridge-file). It uses no network, credentials or input.

## Documentation rules

- Write technical specifications: requirements, contracts, values, and states.
- Use short, direct sentences and present tense. Use `must`, `should`, and `may` for requirements.
- Omit marketing language, filler, history and repetition. Link to the owning document. Only the texts for players in
  `docs/nexus/` may advertise, and every claim in them must be true for the released version.
- Do not restate a heading, table row or field name in the next sentence.
- Mark unknowns as open questions. Do not present an assumption as a fact.
- Do not include local paths, machine names, user names, or credentials.
- Do not use emojis.

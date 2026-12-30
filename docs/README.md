# Documentation index

| Document | Contents |
| --- | --- |
| [Backend API specification](api/backend-api-spec.md) | Wire protocol, connection lifecycle, errors, limits |
| [Mock relay](api/mock-relay.md) | Local and container tests, configuration, commands and limits |
| [Protocol notes](api/source/README.md) | Status of the backend author’s notes |
| [Authentication and token storage](auth/auth-and-token-storage.md) | Accounts, sign-in, credential storage, renewal, account states, Tauri security model |
| [Chat functionality](chat/chat-functionality.md) | Channels, feed, composer, commands, mentions, direct messages, notifications |
| [Window and rendering](overlay/window-and-rendering.md) | Display over the game, stacking, click-through, focus, geometry |
| [Game lifecycle](overlay/game-lifecycle.md) | Game detection and visibility, startup, tray, shutdown, logs |
| [Settings reference](settings/settings-reference.md) | Settings, keybinds, persistence, onboarding |
| [Server bridge](bridge/server-bridge.md) | Bridge mode, bridge mod, file format and reads, Local, Party and Server sends |
| [Installation](build/installation.md) | Guide for players: requirements, packages, installation, first start, update, removal, troubleshooting |
| [Build and packaging](build/build-and-packaging.md) | Package types, signing, installers, channels, branches, release gates |
| [Nexus Mods page](nexus/README.md) | Texts of the page: description, installation, usage, questions |
| [Publishing](build/publishing.md) | Release to Nexus Mods, GitHub and Discord, environment variables |
| [Architecture](architecture/architecture.md) | Modules, crates, IPC contract |

## Plan

These documents hold open work and evidence. They do not define behavior.

| Document | Contents |
| --- | --- |
| [Implementation plan](plan/implementation-plan.md) | Phases, exit criteria, test systems, external dependencies |
| [Task list](plan/task-list.md) | Open tasks, known gaps, follow-up tasks |
| [Acceptance cases](plan/acceptance.md) | Trials, required results and the tests that cover them |
| [Performance comparison](plan/performance-comparison.md) | Electron and Tauri measurements and targets |
| [Feature parity](plan/feature-parity.md) | Features by group, follow-up and dropped features |
| [Feature inventory](plan/feature-inventory.md) | Every feature ID of the reference overlay and its disposition |
| [Open questions](plan/open-questions.md) | Questions to the backend and game mod authors, with defaults and recommendations |

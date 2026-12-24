# Implementation task list

The [implementation plan](implementation-plan.md) owns goals and exit criteria. The [architecture](../architecture/architecture.md) owns module boundaries and interfaces. A Parity or Adapted ID belongs only to the task that completes it. Follow-up IDs belong to Phase 8.

## Agents

Reassess assignments after Phase 1.

| Agent | Use for | Avoid |
| --- | --- | --- |
| Opus 5.6, medium | Native windows, main-thread coordinator, token renewal, feed, composer, integration | Routine Astra modules |
| Astra 6.3, medium | Specified domain modules with pure tests, relay, bridge, packaging, CI | Final focus, transparency and input judgments |
| Astra 6.3, low | Small fully specified modules and scripts | Cross-module tasks |
| Gemini 4 Neon, medium | Settings UI, themes, styles and cross-document reviews | Native code. Start with T2-07. After two review rejections, transfer remaining tasks to Astra |
| Person | All game, desktop, real-account and signing trials | |

Review with a different model in a fresh session. Supply specification, task and diff. Exclude author conclusions.

## Rules for every task

1. Read [AGENTS.md](../../AGENTS.md), the task’s feature rows, linked sections and module architecture contracts.
2. Edit only assigned files. Report other required edits to the integration owner.
3. Use one branch and separate worktree. Never start agents.
4. Do not add undocumented dependencies, IPC types, settings, traits or fallbacks. Report gaps instead.
5. Add minimal tests for plausible regressions. Limit checks to changed modules with individual timeouts.
6. Mark native behavior untested and list manual steps.
7. Document behavior changes in the owning specification alongside implementation.

- Require passing formatting, Clippy, lint and tests, no open Blocker or Major findings and integration owner merge.
- Report completed IDs, commands, results and open problems.

## Work streams

After T0-06, streams run in parallel. A stream completes the tasks of its modules in all listed phases, so the dependencies between those tasks do not apply. The phase tables own the work, feature IDs and trials. Stream L joins the results.

| Stream | Modules | Tasks | Author | Reviewer |
| --- | --- | --- | --- | --- |
| A | `tests/relay/` | T0-02, mock part of T2-10 and T5-06 | Astra medium | Opus |
| B | `relay/`, `session/` | T1-02, T1-03, T2-03, relay part of T2-10 and T5-06 | Astra medium | Opus |
| C | `account/`, `storage/`, `desktop/callback.rs`, `desktop/picker.rs` | T1-01, T1-04, T2-01, T2-02, T2-10 | Opus | Astra medium |
| D | `chat/`, `format/` | T1-05, T2-06, T4-01 to T4-05, chat part of T5-02 | Astra medium | Opus |
| E | `lifecycle/`, `window/` | T1-06, T3-01, T3-02 | Astra medium | Opus |
| F | `platform/windows/` | T1-07, T3-03 | Opus | Astra medium |
| G | `platform/linux/` | T1-08, T3-04, T3-13 | Opus | Astra medium |
| H | `src/shell/`, `src/chat/` | T1-09, T1-10, T3-07, T3-10, T4-06 to T4-09 | Opus | Astra medium |
| I | `src/settings/`, `src/styles/` | T2-07, T3-08, T3-09, T4-10 | Gemini | Astra medium |
| J | Rest of `desktop/` | T1-13, T3-05 | Astra medium | Opus |
| K | `settings/`, `diagnostics/`, `bridge/` | T2-04, T2-05, T3-06, T5-01, overlay part of T5-06 | Astra medium | Opus |
| L | `app/`, `ipc/`, `src/ipc/`, `main.rs`, manifests | T1-11, T2-08, T3-11, T4-11, T5-03 | Opus | Astra medium |

- Run at most five desktop builds at once.
- Each domain module exposes a struct with `handle(&mut self, now: Now, event: Event) -> Vec<Effect>` and its own `Event` and `Effect`. The caller supplies time and performs effects.
- Review sign-in, window, relay and bridge code in full. Review small modules together.

## Phase 0 — Foundation and feasibility

| Task | Work | Files | Depends on | Author | Reviewer |
| --- | --- | --- | --- | --- | --- |
| T0-01 | Create the project: manifests with every listed dependency, lockfiles, Tauri configuration for Prod and Dev, icons rendered from `assets/icon/`, capability file, isolation script, empty modules, and CI. CI runs formatting, Clippy, lint and tests on native Windows x64 and Ubuntu 22.04 x64 and uploads the unsigned packages of the [branch](../build/build-and-packaging.md#branches) after a merge. A manual job builds any of them | Repository root, `src-tauri/`, `src/`, `.github/` | — | Astra medium | Opus |
| T0-02 | Mock relay with TLS, `auth`, playback, echo, renewal, errors and scripted disconnects. Read all settings from environment variables and package it as a container | `tests/relay/` | T0-01 | Astra medium | Opus |
| T0-05 | Run the window trials on the first integrated build and record the results | Trial records | Integration build | Person | Opus |
| T0-06 | Freeze the interfaces: IPC types with one JSON fixture per variant, `Event`, `Effect` and `dispatch`, platform traits, relay types with the proposed frames, bridge Schema 2 with fixtures, `Row`, `ChatSpan`, `View`, `Route`, `Settings`, `Installation` and `commands.json` | Contract files in `src-tauri/src/`, `src/ipc/`, `src/shared/`, `tests/fixtures/` | T0-01 | Opus | Astra medium and Gemini |

## Phase 1 — Global chat over the game

| Task | Work | Files | Feature IDs | Depends on | Author | Reviewer |
| --- | --- | --- | --- | --- | --- | --- |
| T1-01 | Bounded file read and atomic write | `storage/files.rs` | — | T0-06 | Astra low | Opus |
| T1-02 | WebSocket transport, TLS, directional JSON types, Pong and bounded queues | `relay/` | — | T0-06 | Astra medium | Opus |
| T1-03 | Connection sequence for one account: authenticate, `connected`, playback order and send gate | `session/` | — | T1-02 | Astra medium | Opus |
| T1-04 | Read one account from the token file of the running game's installation | `account/`, `storage/credentials.rs`, `storage/installations.rs` | — | T1-01 | Opus | Astra medium |
| T1-05 | Feed, sequence, Global routing, limits and safe text conversion | `chat/`, `format/` | CHAT-134 | T0-06 | Astra medium | Gemini |
| T1-06 | Visibility, socket demand, activation and return to the game | `lifecycle/`, `window/` | WIN-005, WIN-006, WIN-007, WIN-014, WIN-016, LIFE-022, LIFE-041 | T0-06 | Opus | Astra medium |
| T1-07 | Windows detection, foreground sampling, window operations and activation | `platform/windows/` | WIN-017, LIFE-009, LIFE-010, LIFE-014 | T0-06 | Opus | Astra medium |
| T1-08 | Linux detection, foreground sampling, input shape, X11 activation and stacking | `platform/linux/` | WIN-018, WIN-042, WIN-047, LIFE-011, LIFE-012, LIFE-015 | T0-06 | Opus | Astra medium |
| T1-09 | Window frame, startup strip, connection status, the single notice slot and focus handling | `src/shell/`, `src/styles/` | WIN-015, WIN-053, CHAT-020, CHAT-050 | T0-06 | Astra medium | Gemini |
| T1-10 | Basic feed, composer, character counter, timestamps, sending and copying | `src/chat/` | CHAT-038, CHAT-039, CHAT-040, CHAT-041, CHAT-042, CHAT-056 | T0-06 | Opus | Astra medium |
| T1-11 | Integration: coordinator, IPC, window creation and the complete path | `app/`, `ipc/`, `src/ipc/`, manifests | WIN-001, WIN-002 | T1-03 to T1-10, T1-13 | Opus | Astra medium |
| T1-13 | Register Insert while the game or the overlay is in the foreground and deliver its press event | `desktop/shortcuts.rs` | SET-013 | T0-06 | Opus | Astra medium |
| T1-14 | Electron 1.4.5 packages from the pinned commit with recorded hashes. Process sampler for start time, private memory and CPU of a whole process tree, with the steps of the early performance check | `tests/performance/` | — | T0-06 | Astra medium | Opus |
| T1-12 | Run the exit criteria on both platforms, the early performance check and the Prod connection test | Trial records | — | T1-11, T1-14 | Person | Opus |

## Phase 2 — Account and connection recovery

| Task | Work | Files | Feature IDs | Depends on | Author | Reviewer |
| --- | --- | --- | --- | --- | --- | --- |
| T2-01 | Extend discovery to Steam libraries and the chosen folder, including the native folder picker | `storage/installations.rs`, `desktop/picker.rs` | SET-011 | T1-11 | Astra medium | Opus |
| T2-02 | Account choice from both sources, sign-out, rejected credentials, token renewal and account change | `account/`, `storage/credentials.rs` | AUTH-010, AUTH-011, AUTH-012, AUTH-013, SET-012, SET-095 | T1-11 | Opus | Astra medium |
| T2-03 | Reconnection, backoff, rate limits, playback cursor and connection notices | `session/`, `relay/` | API-001, API-002, API-003, AUTH-015, AUTH-016, CHAT-047, CHAT-049 | T1-11 | Astra medium | Opus |
| T2-04 | Load, validate, migrate, merge and save settings | `settings/` | LIFE-006, SET-076, SET-077, SET-078, SET-079, SET-088 | T1-11 | Astra medium | Gemini |
| T2-05 | Log file, rotation, levels, redaction and crash records | `diagnostics/` | LIFE-046, LIFE-047, LIFE-048, LIFE-049, LIFE-050 | T1-11 | Astra low | Opus |
| T2-06 | History limit and duplicate playback | `chat/` | CHAT-051, CHAT-053 | T1-11 | Astra low | Gemini |
| T2-07 | Setup steps 1 and 2, account panel with **Sign in**, and recovery messages | `src/settings/` | SET-091, SET-092 | T1-11 | Gemini | Astra medium |
| T2-10 | Browser sign-in: `state` and PKCE, loopback listener, `signIn` exchange, encrypted credential file, cancel and timeout. Add the mock sign-in page | `account/sign_in.rs`, `desktop/callback.rs`, `storage/credentials.rs`, `relay/`, `platform/windows/`, `tests/relay/` | AUTH-001 | T2-02, T2-03 | Opus | Astra medium |
| T2-08 | Integration: startup order, second launch, portable layout and identity, and account change across modules | `app/`, `ipc/`, `src/ipc/`, `main.rs` | LIFE-003, LIFE-004, LIFE-007 | T2-01 to T2-07, T2-10 | Opus | Astra medium |
| T2-09 | Run the exit criteria with browser sign-in, a disposable token file and the in-game mod | Trial records | — | T2-08 | Person | Opus |

## Phase 3 — Desktop behavior and settings

| Task | Work | Files | Feature IDs | Depends on | Author | Reviewer |
| --- | --- | --- | --- | --- | --- | --- |
| T3-01 | Game launch and exit, stable presence, manual hide, recovery and grace period | `lifecycle/` | LIFE-013, LIFE-016, LIFE-017, LIFE-018, LIFE-019, LIFE-020, LIFE-021, LIFE-024, LIFE-027, WIN-008, WIN-009, SET-072 | T2-08 | Astra medium | Opus |
| T3-02 | Geometry, presets, input policy, click-through and modal sizing | `window/` | WIN-010, WIN-011, WIN-012, WIN-013, WIN-019, WIN-020, WIN-021, WIN-022, WIN-023, WIN-024, WIN-025, WIN-026, WIN-027, WIN-028, WIN-029, WIN-041, LIFE-032, LIFE-033, SET-026, SET-027, SET-028, SET-062, SET-063, SET-070, SET-071 | T2-08 | Astra medium | Opus |
| T3-03 | Windows stacking, regions, Snap, DPI, gesture completion and the WebView2 editing menu | `platform/windows/` | WIN-003, WIN-040 | T2-08 | Opus | Astra medium |
| T3-04 | KWin script and rule, Plasma panels, their recovery and the WebKitGTK editing menu | `platform/linux/` | WIN-004, WIN-043, WIN-045, LIFE-008, LIFE-036, LIFE-056, SET-065, SET-066 | T2-08 | Opus | Astra medium |
| T3-13 | Hyprland, GNOME, Gamescope detection, input grab warning and cursor repair | `platform/linux/` | WIN-046, WIN-048, WIN-049, WIN-050, WIN-051, LIFE-029, LIFE-035, LIFE-055, SET-067, SET-068 | T3-04 | Opus | Astra medium |
| T3-05 | Tray, shortcuts, notifications, login registration and the link opener with its compiled list | `desktop/` | LIFE-001, LIFE-002, LIFE-028, LIFE-030, LIFE-031, LIFE-034, LIFE-037, LIFE-038, SET-014, SET-015, SET-016, SET-017, SET-018, SET-019, SET-020, SET-025, SET-061, SET-069, SET-096 | T2-08 | Astra medium | Opus |
| T3-06 | Reset, presets and account layouts in the settings model | `settings/` | SET-052 | T2-08 | Astra low | Gemini |
| T3-07 | Header, footer hints, idle collapse, wake, panel host and Escape | `src/shell/` | WIN-030, WIN-031, WIN-032, WIN-033, WIN-034, CHAT-063, SET-039, SET-040, SET-042, SET-089, SET-090 | T2-08 | Opus | Gemini |
| T3-08 | Themes, fonts, opacity, scanlines and scale, ported from the reference | `src/styles/` | WIN-035, WIN-036, WIN-037, WIN-038, WIN-039, WIN-052, SET-032, SET-033, SET-034, SET-035, SET-036, SET-037, SET-038 | T2-08 | Gemini | Astra medium |
| T3-09 | Settings panel, shortcut capture and setup step 3 | `src/settings/` | SET-031, SET-043, SET-044, SET-093, SET-094 | T2-08 | Gemini | Astra medium |
| T3-10 | Main tabs and subtabs with keyboard navigation | `src/chat/` | CHAT-002, CHAT-009, CHAT-010 | T2-08 | Astra medium | Gemini |
| T3-11 | Integration: all effects, shutdown order and Quit | `app/`, `ipc/`, `src/ipc/` | LIFE-039, LIFE-040 | T3-01 to T3-10, T3-13 | Opus | Astra medium |
| T3-12 | Run the exit criteria and repeat window trials 1, 2, 3 and 5 | Trial records | — | T3-11 | Person | Opus |

## Phase 4 — Chat and private conversations

| Task | Work | Files | Feature IDs | Depends on | Author | Reviewer |
| --- | --- | --- | --- | --- | --- | --- |
| T4-01 | Views, channel layout, defaults and selection | `chat/` | CHAT-003, CHAT-006, CHAT-007, SET-053, SET-054, SET-055, SET-056, SET-058, SET-073, SET-074 | T3-11 | Astra medium | Gemini |
| T4-02 | Commands, event calls and browser pages | `chat/` | CHAT-044, CHAT-081, CHAT-082, CHAT-083, CHAT-084, CHAT-085, CHAT-086, CHAT-087, CHAT-088, CHAT-091, CHAT-127, CHAT-128, CHAT-129 | T4-01 | Astra medium | Gemini |
| T4-03 | Mentions, keywords, unread state, sound gap, auto-appear and ignore | `chat/` | CHAT-027, CHAT-028, CHAT-030, CHAT-031, CHAT-032, CHAT-113, CHAT-114, LIFE-023, SET-021, SET-022, SET-023, SET-024, SET-075 | T4-02 | Astra medium | Opus |
| T4-04 | Offline queue and delivery hint | `chat/` | CHAT-045, CHAT-046, CHAT-132 | T4-03 | Astra medium | Opus |
| T4-05 | Whisper peers, threads, read state and quick reply | `chat/` | CHAT-067, CHAT-069, CHAT-070, CHAT-133 | T4-04 | Astra medium | Opus |
| T4-06 | Tab layout and order, labels, colors, unread dots, menus, the notification sound player and the queued count | `src/chat/`, `src/shell/` | CHAT-001, CHAT-004, CHAT-005, CHAT-008, CHAT-011, CHAT-018, CHAT-026, CHAT-029, CHAT-037, CHAT-096, CHAT-135, SET-057, SET-097, SET-098 | T3-11 | Astra medium | Gemini |
| T4-07 | Feed window, scroll position, wrapping, names and links | `src/chat/` | CHAT-019, CHAT-033, CHAT-054, CHAT-055, CHAT-057, CHAT-058, CHAT-075, CHAT-080 | T4-06 | Opus | Astra medium |
| T4-08 | Composer: suggestions, name completion, reply and emoji | `src/chat/` | CHAT-034, CHAT-035, CHAT-036, CHAT-043, CHAT-071, CHAT-072, CHAT-073, SET-099 | T4-07 | Opus | Astra medium |
| T4-09 | Whisper inbox, new whisper and conversation views | `src/chat/` | CHAT-064, CHAT-065, CHAT-066 | T4-08 | Astra medium | Gemini |
| T4-10 | Controls for keywords, sound, ignored players and channel layout | `src/settings/` | — | T3-11 | Gemini | Astra medium |
| T4-11 | Integration and side-by-side comparison build | `app/`, `ipc/`, `src/ipc/` | — | T4-05, T4-09, T4-10 | Opus | Gemini |
| T4-12 | Compare with the reference overlay and run the exit criteria | Trial records | — | T4-11 | Person | Gemini |

## Phase 5 — Server bridge

| Task | Work | Files | Feature IDs | Depends on | Author | Reviewer |
| --- | --- | --- | --- | --- | --- | --- |
| T5-01 | Export discovery, bounded reader, Schema 2 validation, cursor and observed count | `bridge/`, `tests/bridge/` | BRG-002, BRG-003, BRG-004, BRG-005, BRG-006, BRG-007, BRG-008, BRG-009, BRG-010, BRG-019 | T4-11 | Astra medium | Opus |
| T5-05 | Bridge mod: copy the reference mod, export the three lists in Schema 2, rename it, remove the unused parts. Build script for both channels and the copied Haxe tests | `bridge-mod/` | BRG-001 | — | Astra medium | Opus |
| T5-06 | [Send the server and the player lists](../bridge/server-bridge.md#overlay-state-and-send-rule) and add the routing to the mock relay | `bridge/`, `relay/`, `tests/relay/` | BRG-011 | T5-01 | Astra medium | Opus |
| T5-07 | [Install, update and remove](../bridge/server-bridge.md#installation) the mod from the overlay | `bridge/install.rs`, `src/settings/`, `packaging/` | BLD-020 | T5-05 | Opus | Astra medium |
| T5-02 | Tabs 0, 4 and 7, observed players, the send rule and its messages | `chat/`, `src/chat/`, `src/shell/`, `src/settings/` | BRG-012, BRG-013, BRG-014, BRG-015, BRG-016, BRG-017, BRG-018, BRG-023, CHAT-014, CHAT-015, CHAT-016, CHAT-017, CHAT-022, CHAT-023, CHAT-130, SET-030 | T4-11, T5-06 | Astra medium | Gemini |
| T5-03 | Integration | `app/`, `ipc/`, `src/ipc/` | — | T5-02, T5-05 | Opus | Astra medium |
| T5-04 | Run the exit criteria with two accounts, one with ZFE on Windows and one with xScal on Linux | Trial records | — | T5-03 | Person | Opus |

## Phase 6 — Packages

| Task | Work | Files | Feature IDs | Depends on | Author | Reviewer |
| --- | --- | --- | --- | --- | --- | --- |
| T6-01 | Windows setup, portable build and coexistence | `packaging/windows/` | BLD-001, BLD-002, BLD-018, BLD-019 | T5-03 | Astra medium | Opus |
| T6-02 | AppImage, `.deb` and the KWin rule file | `packaging/linux/` | BLD-003, BLD-004, WIN-044 | T5-03 | Astra medium | Opus |
| T6-07 | Integration: bundle configuration for Windows and Linux | Tauri configuration, manifests | — | T6-01, T6-02 | Opus | Astra medium |
| T6-03 | Command-line installers and removal | `packaging/cli/` | BLD-012, BLD-013, BLD-014 | T6-07 | Astra medium | Opus |
| T6-04 | Website and Nexus archives with guides, checksums and the bridge mod. Public README with the [privacy section](../build/publishing.md#support-and-privacy) | `packaging/archives/`, `README.md` | BLD-005, BLD-006, BLD-007, BLD-008, BLD-009, BLD-010, BLD-011, BLD-020 | T6-07 | Astra low | Gemini |
| T6-05 | Release pipeline: Dev artifacts, signing, smoke tests, scans and release checks | `.github/`, `packaging/release/` | BLD-015, BLD-017, BLD-022 | T6-03, T6-04 | Astra medium | Opus |
| T6-06 | Create the CI signing identity, then install, upgrade and remove every package | Trial records | — | T6-05 | Person | Opus |

### Publishing to Nexus Mods and Discord

Use environment variables for all IDs, addresses and credentials per [publishing](../build/publishing.md).

| Task | Work | Files | Feature IDs | Depends on | Author | Reviewer |
| --- | --- | --- | --- | --- | --- | --- |
| T6-08 | Read and validate the environment variables, verify the draft release and print the dry-run plan. Add `.env.example` with every name and no value | `packaging/publish/config.ts`, `packaging/publish/check.ts`, `packaging/publish/.env.example` | BLD-025 | T6-05 | Astra medium | Opus |
| T6-09 | Check the Nexus file groups, copy descriptions and list the uploads that are still missing | `packaging/publish/nexus.ts` | BLD-023 | T6-08 | Astra medium | Opus |
| T6-10 | Build and post the Discord announcement | `packaging/publish/discord.ts` | BLD-024 | T6-08 | Astra low | Gemini |
| T6-11 | Integration: publishing workflow with its four jobs, the pinned upload action and the permissions of each job | `.github/workflows/publish.yml` | — | T6-09, T6-10 | Opus | Astra medium |
| T6-12 | Create the hidden Nexus page, upload the first file of each group, create the Discord webhook and set the variables. Then run the check and post one announcement to a private test channel | Trial records | — | T6-06, T6-11 | Person | Opus |

## Phase 7 — Performance and parity acceptance

| Task | Work | Files | Feature IDs | Depends on | Author | Reviewer |
| --- | --- | --- | --- | --- | --- | --- |
| T7-01 | Timing probes, load sender, the remaining collectors and the result report against the 30% target | `tests/performance/`, `diagnostics/`, `ipc/`, `src/ipc/`, `src/shell/`, `src/chat/`, build script, `tauri.perf.conf.json` | LIFE-051 | T6-05 | Astra medium | Opus |
| T7-02 | Run the performance sessions on both test systems | Raw results | — | T7-01, T6-06 | Person | Astra medium |
| T7-03 | Fix measured misses of the performance targets. Change nothing without a measurement | Files named by the measurement | — | T7-02 | Opus | Astra medium |
| T7-04 | Collect evidence for every Parity and Adapted ID, and confirm that Dropped and Follow-up behavior is absent | `tests/parity/` | — | T6-06 | Gemini | Opus |
| T7-05 | Final security review of sign-in, tokens, IPC, links, packages and logs | Review record | — | T7-03 | Opus | Astra medium |
| T7-06 | Approve the release | Release record | — | T7-02 to T7-05 | Person | |
| T7-07 | Add the reviewer rule, set the release variables, run the publishing workflow and check the Nexus files, the downloads and the announcement | Release record | — | T6-12, T7-06 | Person | Opus |
| T7-08 | Announce the [end of the Electron overlay](../build/publishing.md#end-of-the-electron-overlay) on the release day and stop it after 30 days | Release record | — | T7-07 | Person | |

## Phase 8 — Follow-up features

- Wait for first release and backend adoption of each [request](../features/feature-parity.md#follow-up-features-by-change).
- Task authors update the API specification and mock first. The integration owner handles `app/` and `ipc/` after each task.

| Task | Work | Files | Feature IDs | Depends on | Author | Reviewer |
| --- | --- | --- | --- | --- | --- | --- |
| T8-01 | BR-01: Clan panel, membership, roster, ranks and profile | `chat/`, `src/chat/` | CHAT-098, CHAT-099, CHAT-100, CHAT-101, CHAT-102, CHAT-103, CHAT-104, CHAT-105, CHAT-106, CHAT-107, CHAT-108 | T7-07 | Astra medium | Opus |
| T8-02 | BR-02: kick, mute and player reports | `chat/`, `src/chat/` | CHAT-117, CHAT-118, CHAT-123 | T7-07 | Astra medium | Opus |
| T8-03 | BR-03: edit and remove messages | `relay/`, `chat/`, `src/chat/` | CHAT-115, CHAT-116 | T7-07 | Opus | Astra medium |
| T8-04 | BR-04: sanction notices | `relay/`, `src/shell/` | CHAT-120 | T8-02 | Astra low | Gemini |
| T8-05 | BR-05: update notice and version dot | `relay/`, `lifecycle/`, `src/shell/` | LIFE-043, LIFE-044, BLD-021 | T7-07 | Astra medium | Opus |
| T8-06 | BR-06: change of the public name | `account/`, `relay/`, `src/settings/` | AUTH-009, SET-002 | T7-07 | Astra medium | Opus |
| T8-07 | BR-07: repaint earlier rows after a profile change | `relay/`, `chat/` | CHAT-059 | T8-03 | Astra medium | Opus |
| T8-08 | BR-08: character limits from the relay | `relay/`, `chat/` | CHAT-131 | T7-07 | Astra low | Gemini |
| T8-09 | BR-09: typing indicator | `relay/`, `chat/`, `src/chat/`, `src/settings/` | CHAT-025, SET-041 | T7-07 | Astra medium | Gemini |

## Instructions for the riskiest tasks

Copy the matching text into the task.

### T1-06, T1-07, T1-08, T3-03 and T3-04 — activation and return to the game

- Call `SetForegroundWindow` in the shortcut callback before awaiting. Guard Windows visibility and style changes per [activation rules](../overlay/window-and-rendering.md#windows). Never call window `set_focus`.
- Never synthesize input, change foreground timeout, attach thread input or loop retries.

- Request game activation before hiding. Report refusals. List manual trials. Unit tests cannot establish focus.

### T2-10 — sign-in

- Bind only `127.0.0.1`. Check `state` first. Never log the callback address, `code` or verifier. Never send them to the webview.
- Encrypt before first Windows write. Create Linux files with mode `0600`.

- Test second request, wrong `state`, timeout, mid-exchange cancellation, rejected code and failed save. Preserve previous account except on save failure.

### T5-05 — bridge mod

- Change only the [listed parts](../bridge/server-bridge.md#bridge-mod) of the copy. Keep the order and split of its reading methods, because the game's script runtime rejects some equivalent code. Read only HUD data. No UI, input listener, network or credentials.
- Leave out missing or stale lists. Never export them as empty. Require human verification before claiming in-game success.

### T1-04, T2-02 and T2-03 — token renewal and account change

- Parse into `serde_json::Value`. Change only two token fields. Neither local expiry nor renewal ends sessions.
- Check installation, account generation and pending renewal immediately before rename. Socket changes never cancel saves.

- Unknown keys and a second account survive.
- Renewal after account switch writes nothing.
- Disk wins if the mod changes the file between baseline and reread.
- Dev refuses `textchat.json`.
- No token appears in logs at maximum verbosity.

### T6-08 to T6-11 — publishing

- Only `config.ts` reads `process.env`. Report missing or invalid names only.
- Treat webhook URL as secret. Never expose secrets in arguments, outputs, artifacts or errors.
- Test locally with synthetic HTTP fixtures and a local server. Never contact Nexus Mods or Discord in tests.

- A missing variable stops the run before any request.
- Reject Dev and candidate versions.
- Skip groups already at that version.
- An Old files entry stops all uploads.
- `@everyone` in release notes notifies nobody.
- A lost response after posting is not retried.

### T1-10, T4-07 and T4-08 — feed and composer

- Render only Rust rows. Never insert sent rows. Rust may replace input-owned text only on submit, disconnect recovery or view change.
- Mount at most 300 rows. Preserve first visible row and pixel offset through additions, removals and reflow. No virtual list, state library or HTML injection.

Verify that typing loses no characters as 100 rows arrive, the viewport does not shift during a burst while scrolled up, and editing recovers after reload.

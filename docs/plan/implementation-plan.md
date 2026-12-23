# Implementation plan

Phases 0 to 7 deliver the Windows and Linux x64 overlay. Phase 8 follows the first release. The [task list](task-list.md) assigns work, files and feature IDs by phase. The [feature inventory](../features/feature-parity.md) defines what each ID requires.

## Rules for all phases

- Freeze shared interfaces at the end of Phase 0. Handle later edits as separate integration changes.
- Use pinned Electron 1.4.5 for features and performance. Port no later changes before the first release.
- Each task owns its files. One integration owner edits `app`, `ipc`, `main.rs`, `lib.rs`, manifests, lockfiles, Tauri configuration, capabilities, shared fixtures and CI.
- A phase ends when every exit criterion has recorded evidence with version, platform, package and display session. A missing observation is not a pass.
- A person runs trials requiring the game, a real desktop session or a real account. Agents prepare builds and steps and must not claim a pass.
- Prod uses `wss://relay.fo76.chat`. Dev takes its addresses from [build variables](../build/build-and-packaging.md#build-variables) and uses a hosted mock relay until the backend author supplies one. An unconfigured Dev build shows “Dev backend not configured” and opens no socket.
- Build Phases 1 to 5 by module in parallel after the interface freeze. Window trials run on the first integrated build, without spike code. The [work streams](task-list.md#work-streams) own the order. A phase still ends only with its own evidence.
- Combine the trials of Phases 0 and 1, of Phases 2 and 3, and of Phases 4 and 5 into three sessions.
- Automated tests use the mock relay through the Dev-only [`loopback-relay` feature](../architecture/architecture.md#test-seams) and synthetic accounts. Never send automated traffic to Prod.

## Test systems

| System | Configuration | Bridge provider |
| --- | --- | --- |
| Windows laptop | Windows 11, Steam edition | ZFE |
| Linux desktop | KDE Plasma Wayland, KWin 6.8, NVIDIA, Steam Proton | xScal |

- No other system gets runtime tests. List Windows 10, the Game Pass edition, other GPU vendors on Linux, plain X11, KWin earlier than 6.5, Hyprland, GNOME and Steam Deck in release notes as untested. They have automated tests only.
- Bridge trials need two game accounts, one on each system.

## Phase 0 — Foundation and feasibility

**Goal.** Create the project, the mock relay and the shared interfaces.

- **Window test.** The first integrated build shows a transparent window with a text input and 2,000 rows delivered in one channel snapshot, with isolation, capabilities and CSP enabled.
- **Relay test.** A Rust client tests the handshake, `auth`, `connected`, Ping and reconnect against the mock relay.

**Exit.**

- [Window trials](../overlay/window-and-rendering.md#ranked-feasibility-spikes) 1 to 5 each have a recorded pass, failure or degraded result. Trials 1 to 3 pass.
- The snapshot of 2,000 rows arrives with isolation enabled in both webviews.
- The relay test passes.
- The shared interfaces compile in Rust and TypeScript, and the JSON fixtures match in both.

**Risk.** A failure of trial 1, 2 or 3 stops window work on that platform until it passes. The [release rule](../overlay/window-and-rendering.md#release-rule) allows no degraded focus there.

## Phase 1 — Global chat over the game

**Goal.** Load the token file, connect, display chat, type and return to the game. Use fixed defaults and one in-game mod account. Sign-in follows in Phase 2.

**Exit.** On both platforms:

- The overlay appears over the running game and shows Global playback. It is transparent unless the [release rule](../overlay/window-and-rendering.md#release-rule) allows the opaque theme.
- Insert opens the composer, Enter sends, and focus returns to the game.
- No local row appears before the echo. Exactly one escaped row appears after it, with the text the relay returned.
- The Pong matches its Ping. A send before `connected` is refused.
- No token appears in IPC.
- Copying a message works in both packaged webviews, or the Rust clipboard fallback is added.
- After the mock relay cases pass, the project owner informs the backend author and runs one Prod build once with their own account beside the running game mod. The test only receives and sends no chat. Record the handshake, `connected`, one received row and whether the mod stays connected.
- The [early performance check](../performance/performance-comparison.md#early-check) is recorded for both test systems.

**Risk.** A mocked renderer can hide the loss of the first typed character. Test the packaged build.

## Phase 2 — Account and connection recovery

**Goal.** Replace the fixed startup with browser sign-in, installation discovery, account selection, saved settings and one connection that recovers by itself.

**Exit.**

- All [API conformance cases](../api/backend-api-spec.md#client-conformance-checklist) that apply to the session and storage pass.
- A player signs in through the browser without the game or a mod, and stays signed in after a restart. Cancel, timeout, a wrong `state` and a rejected code leave the previous account unchanged.
- Missing, ambiguous, malformed, replaced and inaccessible token files show the correct [account state](../auth/auth-and-token-storage.md#account-and-session-states). Both game executable names work.
- Renewal preserves unknown keys and other accounts. It works before `connected`, never reconnects, and writes nothing after an account switch.
- No token appears in logs at the most verbose level, including during a renewal.
- Dev never opens the Prod token file, even when it is the only one installed.
- Sign-out persists across restarts. Account switches leave no old rows, drafts or secrets.
- Reconnects never overlap, use bounded jitter and respect `Retry-After`. Written messages are never sent again.
- Corrupt settings recover. A newer settings schema is refused without a write.
- Setup steps 1 and 2 survive a restart after each step.
- Two portable copies in different folders run beside an installed build.

**Risk.** The mod can write the token file between the overlay's last read and its rename. Record this as a remaining risk.

## Phase 3 — Desktop behavior and settings

**Goal.** Complete the [lifecycle](../overlay/game-lifecycle.md), [window](../overlay/window-and-rendering.md) and [settings](../settings/settings-reference.md) behavior, including tray, shortcuts, auto-hide, position presets and the Linux desktop integrations.

**Exit.**

- The setup wizard completes with step 3, Choose keys, including conflicts and game-key warnings.
- The overlay appears after two detections of the game and leaves after three misses. Unknown samples do neither.
- Manual hide, second launch, a missing tray, the 20-second grace period and Quit follow the lifecycle examples.
- Shortcuts register, roll back on failure and never intercept typing.
- Window trials 1, 2, 3 and 5 pass again with real settings, presets, auto-hide and panel recovery.
- All six editing actions of WIN-040 work with selection and undo history.
- Plasma panels, the KWin script or rule and pins are restored after exit and after a crash.

**Risk.** Shortcut grabs, focus refusal and stale compositor state appear only in real desktop sessions.

## Phase 4 — Chat and private conversations

**Goal.** Complete tabs, feed, composer, commands, attention, whispers and the offline queue. Sending on 0, 4 and 7 follows in Phase 5.

**Exit.**

- Tabs, layout, menus and colors match the reference overlay side by side.
- Local commands run locally. Every other slash command reaches the relay unchanged.
- Whisper threads keep separate drafts. Mentions, keywords, ignore and the sound gap follow the [chat rules](../chat/chat-functionality.md).
- More than 2,000 arrivals keep the retention limit, at most 300 mounted rows and a stable scroll position. A reload during editing loses no submitted text.
- 51 queued sends while disconnected drop the oldest, expire after five minutes and drain in order at one per second.
- The delivery hint clears on a matching echo, expires silently after 10 seconds and warns on disconnect.

**Risk.** A matching echo does not prove that it is the player's own message. Phase 7 verifies the whisper rule against a recording.

## Phase 5 — Server bridge

**Goal.** Deliver the [bridge mod](../bridge/server-bridge.md#bridge-mod), read its export and enable sending on Local, Party and Server.

**Exit.**

- All [bridge acceptance cases](../bridge/server-bridge.md#acceptance-cases) pass with fixtures for both providers and the mock relay.
- The mod runs in the game with ZFE and with xScal, adds no visible element and causes no noticeable stall.
- With both players in one world and party, first near each other and then apart, each list shows the right players. The lists stay present during a quiet five-minute wait.
- Against a relay that has adopted the frames, two accounts on the test systems exchange messages on each channel that has a reliable HUD list. A player who is not on the list receives nothing.
- Without the mod, sign-in and all other channels work.

**Risk.** Party and nearby lists depend on HUD data that a game update can change. If the game gives its HUD no reliable party or nearby list, that channel stays receive-only. Names are supplied by the players' computers, so never describe these channels as private.

## Phase 6 — Packages

**Goal.** Produce every supported build in the [build matrix](../build/build-and-packaging.md). A Linux portable AppImage with adjacent data is not offered (BLD-018, LIFE-003).

**Exit.**

- Setup, portable, AppImage, `.deb`, every website and Nexus archive and all three command-line scripts install, start within 15 seconds, upgrade and uninstall.
- Missing FUSE and missing WebView2 work as specified. An automated test covers WebView2, because Windows 11 includes it.
- CI installs, starts, upgrades and removes the `.deb` on Ubuntu 22.04, because no test system uses Debian packages.
- Prod, Dev, portable and the existing Electron overlay run side by side without sharing data.
- Signatures, checksums, archive contents and scan results pass. Prod artifacts contain no test certificate, probe or user data.
- The [publishing pipeline](../build/publishing.md) passes its check with the real Nexus file IDs and posts a test announcement to a private channel.
- Publication waits for Phase 7.

**Risk.** The application identifier must be final before signing and upgrade tests. A wrong identifier can affect another edition's data.

## Phase 7 — Performance and parity acceptance

**Goal.** Compare the frozen packages with the pinned Electron release and confirm every feature ID.

**Exit.**

- All [performance workloads](../performance/performance-comparison.md) have raw results for game alone, Electron and Tauri on both test systems, and the [targets](../performance/performance-comparison.md#targets) are met.
- Every Parity and Adapted ID has [evidence](../features/feature-parity.md). Dropped and Follow-up behavior is absent.
- One recorded whisper and its echo confirm the sender and target rule (OQ-CHAT-01).
- A changed package repeats the affected tests before release.

**Risk.** Lost trace data and background load invalidate a comparison. Repeat the affected block.

## Phase 8 — Follow-up features

**Goal.** Add the 26 [follow-up features](../features/feature-parity.md#follow-up-features-by-change) after the first release. Each request is a separate release.

**Exit.** For each request:

- The backend author has adopted its contract, and the [API specification](../api/backend-api-spec.md) contains it.
- The feature rows change from Follow-up to Adapted with their final behavior, and every ID has evidence.
- An older relay without the contract leaves the feature hidden and everything else working.

## External dependencies

Sign-in, the game context and the whisper recording must arrive before the first release. [Open questions](open-questions.md) lists the defaults until then. [Follow-up features](../features/feature-parity.md#follow-up-features-by-change) lists what Phase 8 needs.

| Phase | Needed from the backend author | Until supplied |
| --- | --- | --- |
| 2 | The Dev relay URL, a separate token store and test accounts | Use the hosted mock relay. Repeat the Phase 2 and 4 relay cases on Dev when it exists. |
| 2 | [Sign-in in the browser](../auth/auth-and-token-storage.md#sign-in-with-the-service) for AUTH-001, with the page addresses | **Blocks the first release.** Build and test against the mock relay. Use accounts of the in-game mod. |
| 5 | The [game context](../bridge/server-bridge.md#proposed-relay-frames) for BRG-011 to 014, CHAT-015 to 017 and CHAT-130 | **Blocks the first release.** Build and test against the mock relay. Receive only. |
| 7 | A redacted whisper and echo recording for CHAT-133 | **Blocks the release, not the work.** Record it with our own accounts if Dev exists first. |

| Phase | Needed from the project owner |
| --- | --- |
| 0 | Both test systems |
| 1 | One Prod connection test |
| 5 | Two game accounts. A request to the author of HUDModLoader to add `TextChatServerBridge` to its default list |
| 6 | A new Nexus Mods page with one file per group, the [publishing credentials](../build/publishing.md#credentials) and a CI signing identity limited to the repository |
| 7 | Release approval |

Electron settings import, a Steam launch wrapper and in-overlay lookup cards are outside the first release. Discord emoji images may follow if the relay delivers Discord tokens. They must then come only from `https://cdn.discordapp.com/emojis/`, fetched by Rust.

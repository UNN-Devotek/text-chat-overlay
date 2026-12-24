# Implementation plan

Phases 0 to 7 deliver the Windows and Linux x64 overlay. Phase 8 follows the first release. All coding tasks of Phases 0 to 7 are built and merged. Open are trials by a person, measurements and release setup. The [task list](task-list.md) holds the tasks, [acceptance cases](acceptance.md) the steps and required results of each trial.

## Rules

- A phase ends when every exit criterion has recorded evidence with version, platform, package and display session. A missing observation is not a pass.
- A person runs every trial that needs the game, a real desktop session or a real account. Nobody else claims such a pass.
- Features and performance are compared with the pinned Electron 1.4.5. Later Electron changes are not ported before the first release.
- Prod uses `wss://relay.fo76.chat`. Dev takes its addresses from [build variables](../build/build-and-packaging.md#build-variables). An unconfigured Dev build shows "Dev backend not configured" and opens no socket.
- Automated tests use the mock relay through the Dev-only [`loopback-relay` feature](../architecture/architecture.md#test-seams) and synthetic accounts. They never send traffic to Prod.

## Test systems

| System | Configuration | Bridge provider |
| --- | --- | --- |
| Windows laptop | Windows 11, Steam edition | xScal. ZFE has fixtures only |
| Linux desktop | KDE Plasma Wayland, KWin 6.8, NVIDIA, Steam Proton | xScal |

- Both systems run xScal, because the in-game Text Chat mod needs it.
- No other system gets runtime tests. List Windows 10, the Game Pass edition, other GPU vendors on Linux, plain X11, KWin earlier than 6.5, Hyprland, GNOME and Steam Deck in release notes as untested. They have automated tests only.
- Bridge trials need two game accounts, one on each system.

## Phase 0: Foundation and feasibility

Built. The overlay was seen transparent over the running game. Trial T0-05 is open.

- [Window trials](acceptance.md#window-trials) 1 to 5 each need a recorded pass, failure or degraded result. Trials 1 to 3 must pass under the [release rule](acceptance.md#release-rule).
- A snapshot of 2,000 rows arrives with isolation enabled in both webviews.

Risk: a failure of trial 1, 2 or 3 stops window work on that platform until it passes.

## Phase 1: Global chat over the game

Built and seen on both systems. Trial T1-12 is open.

- No token appears in IPC.
- Copying a message works in both packaged webviews, or the Rust clipboard fallback is added.
- Prod connection test: one build with the project owner's account beside the running game mod, receiving only. Record the handshake, `connected`, one received row and whether the mod stays connected. A sign-in without a chat message was seen.
- The [early performance check](performance-comparison.md#early-check) is recorded for both systems.

Risk: a mocked renderer can hide a lost first character. Test the packaged build.

## Phase 2: Account and connection recovery

Built. Trial T2-09 is open.

- The [relay client cases](acceptance.md#relay-client) that apply to session and storage pass.
- Browser sign-in with a real in-game mod account survives a restart. Cancel, timeout, a wrong `state` and a rejected code leave the previous account unchanged.
- Missing, ambiguous, malformed, replaced and inaccessible token files show the correct [account state](../auth/auth-and-token-storage.md#account-and-session-states). Both game executable names work.
- Renewal preserves unknown keys and other accounts, works before `connected`, never reconnects and writes nothing after an account switch.
- No token appears in logs at the most verbose level, including during a renewal.
- Setup steps 1 and 2 survive a restart after each step.
- Two portable copies in different folders run beside an installed build.

Risk: the mod can write the token file between the overlay's last read and its rename.

## Phase 3: Desktop behavior and settings

Built. Trial T3-12 is open.

- Window trials 1, 2, 3 and 5 pass again with real settings, presets, auto-hide and panel recovery.
- The six editing actions keep selection and undo history ([input cases](acceptance.md#input-and-idle-cases)).

Risk: shortcut grabs and focus refusal appear only in real desktop sessions.

## Phase 4: Chat and private conversations

Built and seen. Trial T4-12 is open.

- Menus, dialogs and colors match the reference overlay side by side, except where the [inventory](feature-inventory.md#chat) marks a row Adapted, such as the single channel row.
- A reload during editing loses no submitted text.
- The delivery hint clears on a matching echo, expires silently after 10 seconds and warns on disconnect.

Risk: a matching echo does not prove that it is the player's own message.

## Phase 5: Server bridge

Built and seen on both systems with xScal: world ID, lists, and Server, Party and Local messages in both directions. Trial T5-04 is open.

- The mod runs with ZFE, adds no visible element and causes no noticeable stall.
- With both players in one world and party, near each other and then apart, each list shows the right players. `wanted` is true for a wanted player.
- The lists stay present during a quiet five-minute wait and are right after a visit to the main menu. The channels stay available through the HUD replacement of an Expedition, a Daily Op, a Raid and a private world.
- Two accounts exchange messages on each channel that has a reliable HUD list. A player who is not on the list receives nothing.

Risk: Party and nearby lists depend on HUD data that a game update can change. If the game gives its HUD no reliable list, that channel stays receive-only. Players' computers supply the names, so these channels are never private.

## Phase 6: Packages

Built, including the publishing workflow. A Linux portable AppImage with adjacent data is not offered. Trials T6-06 and T6-12 are open.

- Setup, portable, AppImage, `.deb`, every website and Nexus archive and all three command-line scripts install, start within 15 seconds, upgrade and uninstall.
- Missing FUSE works as specified. The Linux package check does not run on Debian 12 or without FUSE.
- CI installs, starts, upgrades and removes the `.deb` on Ubuntu 22.04.
- Prod, Dev, portable and the existing Electron overlay run side by side without sharing data.
- Signatures pass. No check looks for personal data in the release ZIPs.
- The [publishing pipeline](../build/publishing.md) passes its check with the real Nexus file IDs and posts a test announcement to a private channel.
- Publication waits for Phase 7.

Risk: the application identifier must be final before signing and upgrade tests. A wrong identifier can affect another edition's data.

## Phase 7: Performance and parity acceptance

Built: probes, load sender, report and `tests/parity/results.md`. Open: T7-02, T7-03, T7-05 to T7-08.

- All [performance workloads](performance-comparison.md) have raw results for game alone, Electron and Tauri on both systems, and the [targets](performance-comparison.md#targets) are met.
- Every Parity and Adapted ID has [evidence](feature-parity.md): a test, or a trial for each row marked Trial or Absent in the results. Dropped and Follow-up behavior is absent.
- The final security review passes after measured misses are fixed.
- The project owner approves the release, runs the publishing workflow and announces the end of the Electron overlay ([T7-08](task-list.md#open-tasks)).

Risk: lost trace data or background load invalidates a comparison. Repeat the block.

## Phase 8: Follow-up features

Not started. Each request of the [follow-up features](feature-parity.md#follow-up-features-by-change) is a separate release and needs:

- The backend author has adopted its contract, and the [API specification](../api/backend-api-spec.md) contains it.
- Its rows changed from Follow-up to Adapted, with evidence for every ID.
- An older relay without the contract leaves the feature hidden and everything else working.

## External dependencies

| Phase | Needed | From |
| --- | --- | --- |
| 5 | A request to the author of HUDModLoader to add `TextChatServerBridge` to its default list | Project owner |
| 6 | A new Nexus Mods page with one file per group, the [publishing credentials](../build/publishing.md#credentials) including the VirusTotal and Nexus keys, the Discord webhook, the protected `release` environment and a CI signing identity limited to the repository | Project owner |
| 7 | Release approval | Project owner |
| 8 | The contracts of the follow-up features | Backend author |

[Open questions](open-questions.md) lists the defaults until then. Electron settings import, a Steam launch wrapper and in-overlay lookup cards are outside the first release. Discord emoji images may follow if the relay delivers Discord tokens. They must then come only from `https://cdn.discordapp.com/emojis/`, fetched by Rust.

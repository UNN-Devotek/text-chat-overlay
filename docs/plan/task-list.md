# Task list

The [implementation plan](implementation-plan.md) owns the goals, the test systems and the exit criteria. The [acceptance cases](acceptance.md) own the trial steps. The [architecture](../architecture/architecture.md) owns the module boundaries.

## Rules for every task

1. Read [AGENTS.md](../../AGENTS.md), the linked sections and the module contracts of the architecture first.
2. Add no dependency, IPC type, setting, trait or fallback that no document defines. Report the gap instead.
3. Add the smallest test that catches a plausible regression. Run only the changed modules, each with its own timeout.
4. Change the owning specification in the same change as the behavior.
5. A merge needs passing formatting, Clippy, lint and tests, and no open Blocker or Major finding.
6. A task that touches native behavior lists its manual steps. Unit tests cannot show focus, transparency or input.
7. A follow-up task updates the API specification and the mock relay first.

## Open tasks

Every coding task of phases 0 to 7 is built and merged. A person must still run the trials. Parts of their criteria were seen on both test systems with Dev builds, and no trial is complete. The table names only what is missing.

| Task | Work | Who | Waits for, and what is still missing |
| --- | --- | --- | --- |
| T0-05 | Run and record the [window trials](acceptance.md#window-trials) | Person | A written record on both systems |
| T1-12 | Run the phase 1 exit criteria on both platforms | Person | The early performance check against the Electron packages. A Prod connection test beyond the one sign-in. The record |
| T2-09 | Run the phase 2 exit criteria | Person | Browser sign-in, a disposable token file and the in-game mod, with a record |
| T3-12 | Run the phase 3 exit criteria and repeat window trials 1, 2, 3 and 5 | Person | A record on both systems |
| T4-12 | Compare with the Electron overlay and run the phase 4 exit criteria | Person | The comparison and the record |
| T5-04 | Run the phase 5 exit criteria with two accounts, one with ZFE on Windows and one with xScal on Linux | Person | Server from the Linux desktop to the laptop. Party and Local between both systems. `wanted` true. ZFE, which has fixtures only. The [bridge cases](acceptance.md#bridge) with an Expedition, a Daily Op, a Raid and a private world. The lists after the main menu. An unchanged party for five minutes. The present build of the mod has not run in the game |
| T6-06 | Install, upgrade and remove every package | Person | The CI signing identity, which nobody has created. Installed packages (setup and `.deb`), upgrade, removal and signing |
| T6-12 | Create the hidden Nexus page and upload the first file of each group. Create the Discord webhook and set the variables. Run the check and post one announcement to a private test channel. If a group needs a placeholder file, archive it after the release | Person | T6-06. The Nexus page with its first files, the Discord webhook, the Nexus and VirusTotal keys |
| T7-02 | Run the performance sessions on both test systems | Person | T6-06. The sessions, none of which has run |
| T7-03 | Fix measured misses of the performance targets. Change nothing without a measurement | Developer | T7-02 |
| T7-05 | Final security review of sign-in, tokens, IPC, links, packages and logs | Developer | T7-03 |
| T7-06 | Approve the release | Person | T7-02 to T7-05 |
| T7-07 | Add the reviewer rule, run the publishing workflow and check the Nexus files, the downloads and the announcement | Person | T6-12, T7-06. The protected `release` environment, which nobody has created |
| T7-08 | Announce the end of the Electron overlay on the release day | Person | T7-07. The Electron overlay stops 30 days after the first public release. Its update notice and its Nexus page announce the date on release day. What players must do before depends on OQ-AUTH-07 in [open questions](open-questions.md#questions-with-working-defaults) |

## Known gaps

- A temporary copy of `settings.json` that a crash leaves behind is never removed. The credential file has this clean-up.
- Without a usable `settings.json` the setup does not open.
- `install.ps1` checks that the signature is valid, but not who signed.
- No check looks for personal data in the release ZIPs.
- The Linux package check does not run on Debian 12 or on a system without FUSE.
- If the `github` job of the publishing workflow fails after the release is public, a rerun skips the Discord announcement.
- `tests/performance/` has no check that Electron received and showed every message.
- No control opens the download page, although Rust has the link.
- `Event::LastPublic` in `src-tauri/src/chat.rs` has no sender and can go.
- `ipc/types/tests.rs` rejects extra and missing keys only for `Submit`.
- No test covers a failed login registration, which must leave the tray check state at the stored value.

## After the first release

Phase 8 has not started. It waits for the first release and for the backend author to adopt each request in [follow-up features by change](feature-parity.md#follow-up-features-by-change).

| Task | Request | Work | Feature IDs | After |
| --- | --- | --- | --- | --- |
| T8-01 | BR-01 | Clan panel, membership, roster, ranks and profile | CHAT-098 to CHAT-108 | T7-07 |
| T8-02 | BR-02 | Kick, mute and player reports | CHAT-117, CHAT-118, CHAT-123 | T7-07 |
| T8-03 | BR-03 | Edit and remove messages | CHAT-115, CHAT-116 | T7-07 |
| T8-04 | BR-04 | Sanction notices | CHAT-120 | T8-02 |
| T8-05 | BR-05 | Update notice and version dot | LIFE-043, LIFE-044, BLD-021 | T7-07 |
| T8-06 | BR-06 | Change of the public name | AUTH-009, SET-002 | T7-07 |
| T8-07 | BR-07 | Repaint earlier rows after a profile change | CHAT-059 | T8-03 |
| T8-08 | BR-08 | Character limits from the relay | CHAT-131 | T7-07 |
| T8-09 | BR-09 | Typing indicator | CHAT-025, SET-041 | T7-07 |

## Finished tasks

| Phase | Tasks | Content |
| --- | --- | --- |
| 0 | T0-01, T0-02, T0-06 | Project and CI, mock relay, frozen interfaces |
| 1 | T1-01 to T1-11, T1-13, T1-14 | Transport, session, account file, feed, lifecycle, platform window code, shell, composer, Insert, performance harness |
| 2 | T2-01 to T2-08, T2-10 | Installation discovery, accounts, reconnection, settings, diagnostics, history limit, setup, browser sign-in, startup |
| 3 | T3-01 to T3-11, T3-13 | Game lifecycle, window geometry and input, Windows and Linux stacking, desktop services, themes, settings panel, tabs |
| 4 | T4-01 to T4-11 | Views, commands, mentions, offline queue, whispers, feed and composer UI, settings controls |
| 5 | T5-01 to T5-03, T5-05 to T5-07 | Bridge reader, bridge mod, send rule, mod installer |
| 6 | T6-01 to T6-05, T6-07 to T6-11 | Packages, installers, archives, release pipeline, publishing scripts and workflow |
| 7 | T7-01, T7-04 | Performance probes, parity evidence |

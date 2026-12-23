# Performance sessions

Use [the comparison protocol](../../docs/performance/performance-comparison.md) for preparation, timing and release decisions. Use Python 3.10+ x64 and Node 24+. Run the examples from this directory. Save UTF-8 output outside the repository. Use a fresh result directory R for each system and display session.

## Prepare once

1. Run `python reference.py --fetch source.tar.gz`. It checks SHA-256 of the public 1.4.5 source archive at commit `22b24032333aa7d5d247210d861126e7c6f0f6a6`. Extract the complete archive. On each native x64 builder run `npm ci` in `cross-platform-overlay`, then `npm run dist:win -- --publish never` or `npm run dist:linux -- --publish never`. Keep the outputs from `dist-electron`. Never launch a shipping build against a public service.
2. Run `python reference.py --setup SETUP --portable PORTABLE > R/electron.json` or use `--appimage APPIMAGE --deb DEB`. Repeat with untouched Tauri packages to produce `R/tauri.json`. Retain the files and inventories together. Record extra downloads and the environment in the session notes.
3. For timing use isolated synthetic profiles with outbound access restricted to loopback. Prepare the Electron protocol fixture and matching commit instrumentation separately. From the Tauri repository root run `npm run icons` and `npx tauri build --config src-tauri/tauri.perf.conf.json`. The config pairs Vite mode with both Cargo features. Start the [TLS mock](../../docs/api/mock-relay.md) on the default loopback address with history disabled. Give Node its test CA via `NODE_EXTRA_CA_CERTS` and the mock access code via the protected environment. Set `TCO_PROFILE_LOCAL=1` for the Dev overlay only.
4. For each arm use a new directory D under `R/BLOCK/ARM`. Use the installed application PID on Windows and the managed AppImage application PID on Linux. Exclude launchers and collectors. Verify dedicated helpers in the process list. Pass `--shared` for unattributable helpers. Record any inaccessible processes. Stop and repeat interrupted runs.

## Early check

1. Use block 1 and arms `electron` and `tauri`. Record the first visible window from the desktop trace as one JSON line in `D/performance.jsonl` with mark `visible` and numeric Unix milliseconds in `time`. Flag the first cold launch in the notes.
2. Wait 30 seconds. Run `python sample.py PID idle > D/idle.jsonl`. Press Delete, confirm the connection stays up, wait 30 seconds and repeat with `hidden` in both places. Quit, verify helpers exit and wait 15 seconds.
3. Run `python report.py R windows --early` or substitute `linux`. Investigate gains below 30% before Phase 3.

## Full session

1. Use Windows 11 with PresentMon or KDE Wayland with an existing MangoHud per-frame log. Rotate `game electron tauri`, `electron tauri game`, then `tauri game electron` for blocks 1–3. Reset profiles and clear previous probe output between launches. Repeat the two idle and hidden captures above for each overlay.
2. Restore visible chat. Capture 120 seconds of game-only intervals in `D/frames.csv` with header `msBetweenPresents` or `frametime` in ms. Start `node load.mjs game mock` and `python sample.py PID game > D/game.jsonl` together. For game alone use `discard` and skip the process sampler. For Electron replay `node load.mjs game export` through its local fixture at the emitted offsets.
3. For each overlay repeat with `busy` in both commands and filenames. The steady messages arrive halfway through each second. The 100-message burst starts at second 30. Verify 280 unique numbers across both phases and final visible rows. Concurrent senders may interleave. Save the Dev log directory’s `performance.jsonl` in D. Quit and wait as above.
4. Run `growth` separately for each overlay using the same load and sampler commands. Save `R/ARM/growth.jsonl`. Run `python report.py R windows` or `python report.py R linux`. Keep raw files. Exit 1 requires review. Changes are Tauri minus Electron relative to Electron. Negative favors Tauri except for FPS.

## Timing evidence

Use one JSON object per line with Unix milliseconds in `time`. Match clocks and instrumentation boundaries. The page records `shellCommit` and connected `inputReady`. Each `receive` includes numeric `sequence` and row key string `last`. Each `rangeCommit` includes the final mounted key in `last`. Burst drain ends at the commit of the final received burst row. The Dev receipt point is the Rust feed handoff to IPC. It excludes socket decoding and reduction. Compare only equivalent handoffs. Record that limitation alongside the results. Leave unavailable evidence absent.

The first process sample establishes CPU baselines. Memory and CPU summaries use the remaining seconds. Missing counters, lost lifetimes and shared helpers can invalidate a phase. Frame logs must span 120 seconds within one second. Run `python -B test_performance.py -q` for the collector and report fixtures.

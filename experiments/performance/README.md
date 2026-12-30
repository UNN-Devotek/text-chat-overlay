# Performance sessions

Follow the [comparison protocol](../../docs/plan/performance-comparison.md). Use Python 3.10+ x64 and Node 24+. Run commands here. Replace R with a new result directory for each system and display session. Create D under R as BLOCK/ARM for each launch. Use UTF-8 files. Windows PowerShell 5.1 redirection writes UTF-16.

## Prepare once

1. Run `python reference.py --fetch source.tar.gz`. It checks the SHA-256 of the 1.4.5 archive at commit `22b24032333aa7d5d247210d861126e7c6f0f6a6`. Extract it. On each native x64 builder run `npm ci` in `admin-dashboard`, then `npm ci` in `cross-platform-overlay`. In the latter run `npm run dist:win -- --publish never` or `npm run dist:linux -- --publish never`. Both build the renderer. Keep the outputs from `dist-electron`.
2. Run `python reference.py --setup SETUP --portable PORTABLE --output R/electron.json` or substitute `--appimage APPIMAGE --deb DEB`. Repeat with untouched Tauri packages for `R/tauri.json`. Retain packages, inventories, extra download sizes and environment notes.
3. Restrict outbound access to loopback and use clean synthetic profiles. Run `node reference-relay.mjs OVERLAY` where OVERLAY is the extracted cross-platform-overlay directory with its locked ws dependency. Set both `RELAY_HTTP=http://127.0.0.1:18445` and `RELAY_WS=ws://127.0.0.1:18445/ws` in the Electron launch environment. Packaged main reads both at runtime, registers at `POST /api/users` and sends the returned synthetic session in X-Auth-Token on the socket. The fixture uses plain loopback HTTP and WS. Complete onboarding in the preset profile, select General and verify Connected before sampling. Reject any disconnect, retry or missing row.
4. From the Tauri root run `npm run icons` and `npx tauri build --config src-tauri/tauri.perf.conf.json`. Start the [TLS mock](../../docs/api/mock-relay.md) on default loopback with history disabled. Give Node its test CA via NODE_EXTRA_CA_CERTS and mock access code via protected environment. Set `TCO_PROFILE_LOCAL=1` for the Dev overlay only. Reset profiles and clear previous probe output between launches.

## Early check

1. Use block 1 and arms electron and tauri. Run `python visible.py D/visible.jsonl APPLICATION` with the installed Windows executable or managed AppImage. It polls EnumWindows or the X11 client list (xprop and xwininfo, including XWayland). Require the printed PID to own the overlay window. Exclude launchers, shared windows and unrelated helpers. Record first cold launch. A timeout leaves the app running and the measurement missing.
2. Verify dedicated helpers and record inaccessible processes. Pass `--shared` for unattributable helpers. Wait 30 seconds. Run `python sample.py PID idle --output D/idle.jsonl`. Press Delete, verify the socket stays connected, wait 30 seconds and repeat with hidden in both places. Quit, verify helpers exit and wait 15 seconds.
3. Run `python report.py R windows --early` or substitute linux. Investigate gains below 30% before Phase 3.

## Full session

1. Rotate game electron tauri, electron tauri game, then tauri game electron for blocks 1–3. Repeat the launch, idle and hidden steps above. For Tauri press F8 with chat focused before idle, after idle, after restoring hidden chat, and before and after each load phase. Allow the checkpoint to finish outside sampling. Restore game focus. Keep the same connected process through busy.
2. Restore visible chat. Run `node load.mjs game mock` for Tauri or `node load.mjs game discard` for game alone. For Electron enter `game` in the relay terminal. It runs `load.mjs game export` and replays the offsets. On READY after sign-ins start frame capture and `python sample.py PID game --output D/game.jsonl` together. Skip the sampler for game alone.
3. Repeat with busy in both commands and filenames without frame capture. The 100-message burst starts at second 30. Verify 280 unique numbers and the final visible rows. Senders may interleave. After the last F8 copy the Dev log directory’s performance.jsonl into D. Quit and wait as above.
4. Run growth separately for each overlay with the same sender and sampler procedure. Save R/ARM/growth.jsonl. Run `python report.py R windows` or `python report.py R linux`. Exit 1 requires review. Keep raw files. Changes are Tauri minus Electron relative to Electron. Negative favors Tauri except for FPS.

## Game frames

- Windows with PresentMon 2 CLI, run `PresentMon.exe --process_name Fallout76.exe --timed 120 --terminate_after_timed --v1_metrics --output_file D/frames.csv` on READY. Require one game swap chain and msBetweenPresents in milliseconds.
- Linux with MangoHud, use only the game's Steam launch options `MANGOHUD_CONFIG=log_interval=0,log_duration=120,toggle_logging=Shift_L+F2,no_display mangohud %command%`. Press left Shift+F2 on READY. Copy the game's per-frame CSV from the home directory to D/frames.csv. Require frametime in milliseconds. Reject summary logs, multiple games and intervals outside 119–121 seconds total.

## Timing evidence

The first sample establishes CPU baselines. Windows polls for new helpers every 10 ms between samples. A process that starts and exits entirely between polls can escape observation. Linux includes waited children. Keep raw swap counters separately.

Tauri buffers page commits and Rust feed handoffs until a checkpoint. Each sync pairs the page round-trip midpoint with Rust monotonic time. The report applies the nearest offset and uses one Unix clock pair for startup. Receipt excludes socket decoding and reduction. Keep timing probes off for release runs. Run `python -B ../../tests/performance/test_performance.py -q` for the fixtures.

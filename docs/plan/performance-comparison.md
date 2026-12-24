# Overlay performance comparison

Compare Tauri with Electron 1.4.5 on both x64 [test systems](implementation-plan.md#test-systems). Report Windows and Linux separately by display session. One operator needs about an hour per prepared platform. No results exist yet.

The [performance scripts](../../experiments/performance/README.md) build the fixtures, sample, load and score. Their README owns commands, files and step order.

## Preparation

Record hardware, OS, compositor, driver, runtime and collector versions, game build, graphics settings, power plan and artifact hashes.

- Fix machine, borderless scene, resolution and frame cap. Close unrelated apps and overlays. Reboot once. Warm up in a quiet interior with a fixed camera.
- Build the [pinned Electron](feature-parity.md) once, hash and reuse it. Measure the untouched [packages](../build/build-and-packaging.md) once in bytes. Pair setup, portable EXE, AppImage and deb separately. List extra runtime downloads.
- Optimize builds. Match clean preset profiles, chat size and theme. Start with empty history, collapse disabled and devtools closed.
- Use synthetic accounts and loopback services only. Never connect to Prod. Record endpoint and instrumentation differences from release.
- Send identical numbered 64-byte ASCII Global messages from 20 rotating senders via normal sockets, or to a discard sink for game alone. Exclude harness costs.
- Check sequence, duplicates and final visible rows. Record failures and missing samples. Repeat interrupted blocks. Retain valid slow runs.

## Session schedule

- Rotate game alone, Electron and Tauri by one position across three blocks. Game alone runs only Game frames.
- Use one launch per arm and block for all phases.
- Between arms quit, verify helper exit and wait 15 seconds. Restore clean profiles before launch.

| Phase | Duration per arm | Procedure |
| --- | --- | --- |
| Start | One launch | Time process creation to the first visible window externally. Time installed Windows builds and managed Linux AppImages. Record shell render and usable chat in Tauri only, without a limit. Flag the first post-reboot launch. Use fresh processes on a warm OS. |
| Idle | 30 s warm-up + 120 s | Keep chat visible with the game focused and no messages. |
| Hidden | 30 s settle + 120 s | Press Delete. Keep the game running and verify the socket stays connected. |
| Game frames | 120 s | Restore visible chat before sampling. Send one message per second. Record only game frames in all three arms. |
| Busy | 60 s | Send one message per second and add 100 messages together at second 30. Record receipt to DOM commit and time to drain the burst. |

Allow 54 minutes including game alone, plus starts and transitions.

Separately run each overlay once for 15 minutes at one message per second. Investigate private byte growth of 50,000,000 bytes or more between minutes 3 and 15.

## Collection and interpretation

Sample the overlay tree, including dedicated webview helpers, at 1 Hz. Flag unattributable shared processes and unavailable values.

| Metric | Summary per run |
| --- | --- |
| Memory | Compare private memory. Record working set (Windows) or Pss and Rss (Linux) and Swap and SwapPss separately. Report median and peak MiB per phase. |
| CPU | Percent of one core, where one core is 100%. Report mean and p95 for idle, hidden and busy. |
| Start and delivery | Compare the first visible window in ms. For Tauri report steady p95 receipt to commit, and burst drain from the first burst receipt until all burst rows commit. |
| Game | Use [PresentMon](https://github.com/GameTechDev/PresentMon) msBetweenPresents on Windows, or a per-frame [MangoHud](https://github.com/flightlessmango/MangoHud) log enabled identically on Linux. Report median and p99 interval in ms and 1% low FPS as 1000 divided by the mean of the slowest 1% of intervals in ms. |

- Save raw samples and three paired differences (Tauri minus Electron). Report median and per-block game percentage changes against game alone for both overlays.
- Report gains and regressions per metric. Lower favors Tauri except FPS. Mark inconsistent signs or missing evidence inconclusive.

## Targets

For each system require improvement in all three blocks and a median `(Electron − Tauri) / Electron` of at least 30%, subject to the CPU exception.

| Metric | Phases | Exception |
| --- | --- | --- |
| Median private memory | Idle, hidden and busy | None |
| Mean CPU | Idle, hidden and busy | Passes if both overlays stay below 0.5% of one core |
| Process creation to first visible window | Start | None |

Apply these limits to Tauri. No paired target or limit may trail Electron in all three blocks, except under the CPU exception. Delivery and burst drain have only absolute limits.

| Metric | Limit |
| --- | --- |
| Idle CPU, mean and p95 | 10% and 20% |
| Hidden CPU, mean and p95 | 3% and 10% |
| Steady p95 delivery | 250 ms |
| Burst drain | 2 s |
| Rise in game frame time over game alone, median and p99 | 2% and 5% |
| Package size | Not larger than the paired Electron package |

Block release on any miss until a fix passes or the owner accepts the measurement. Trace scheduling only as needed, with the [Windows Performance Toolkit](https://learn.microsoft.com/en-us/windows-hardware/test/wpt/) or [perf sched](https://man7.org/linux/man-pages/man1/perf-sched.1.html).

### Early check

One packaged launch per overlay, scored with `report.py --early`. It measures process creation to first visible window, and idle and hidden private memory and CPU. It decides whether each gain reaches 30%. Investigate any metric below 30% and add a fix task before more features.

Windows memory is the main risk. First test WebView2's low [memory usage target](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2_19) while hidden.

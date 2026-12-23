# Overlay performance comparison

Compare Tauri with Electron 1.4.5 on both x64 [test systems](../plan/implementation-plan.md#test-systems). Build [pinned Electron](../features/feature-parity.md) once, hash and reuse. Report Windows and Linux separately by display session. Allow one operator about an hour per prepared platform. No results yet.

## Preparation

Record hardware, OS, compositor, driver, runtime and collector versions, game build, graphics settings, power plan and artifact hashes.

- Fix machine, borderless scene, resolution and frame cap. Close unrelated apps and overlays. Reboot once. Warm up in a quiet interior with fixed camera.

- Measure untouched [packages](../build/build-and-packaging.md) once in bytes. Pair setup, portable EXE, AppImage and deb separately. List extra runtime downloads. Time installed Windows builds and managed Linux AppImages.

- Optimize builds. Match clean preset profiles, chat size and theme. Start with empty history, collapse disabled and devtools closed.
- Use synthetic accounts and protocol-specific loopback services. Never connect to Prod. Record endpoint and instrumentation differences from release.

- Build Tauri Dev with `loopback-relay`, `perf-probes` and runtime `TCO_PROFILE_LOCAL=1`.

- Replay identical numbered 64-byte ASCII Global messages from 20 rotating senders via normal sockets. For game alone send to a discard sink. Exclude harness costs.
- Check sequence, duplicates and final visible rows. Record failures and missing samples. Repeat interrupted blocks. Retain valid slow runs.

## Session schedule

- Rotate game alone, Electron and Tauri by one position across three blocks. Game alone runs only Game frames.
- Between arms quit, verify helper exit and wait 15 seconds. Restore clean profiles before launch.

| Phase | Duration per arm | Procedure |
| --- | --- | --- |
| Start | One launch | Time process creation to the first visible window externally. Record shell render and usable chat in Tauri only. Flag first post-reboot launch. Use fresh processes on warm OS. |
| Idle | 30 s warm-up + 120 s | Keep chat visible with the game focused and no messages. |
| Hidden | 30 s settle + 120 s | Press Delete. Keep game running and verify socket stays connected. |
| Game frames | 120 s | Restore visible chat before sampling. Send one message per second. Record only game frames in all three arms. |
| Busy | 60 s | Continue at one message per second. Add 100 messages together at second 30. Record receipt to DOM commit and time to drain the burst. |

Allow 54 minutes including game alone, plus starts and transitions.

Separately run each overlay once for 15 minutes at one message per second. Investigate private byte growth ≥50,000,000 bytes between minutes 3 and 15.

## Collection and interpretation

Sample the overlay tree including dedicated webview helpers at 1 Hz. Track lifetimes to avoid PID reuse and double counting. Flag unattributable shared processes and unavailable values.

| Metric | Collection and summary per run |
| --- | --- |
| Memory | Sum Windows PrivateUsage and WorkingSetSize separately. On Linux sum Private_Clean + Private_Dirty + Swap, Pss + SwapPss and Rss separately from each process’s smaps_rollup. Record Swap and SwapPss separately. Report median and peak MiB per phase. Use private memory for comparisons. |
| CPU | Divide summed user and kernel CPU time deltas by elapsed wall time and multiply by 100. One core is 100%. Retain Windows handles for final process times. On Linux difference tree totals of utime, stime, cutime and cstime in seconds. Report mean and p95 for idle, hidden and busy. |
| Start and delivery | Compare first visible window in ms. For Tauri report steady p95 receipt to commit and burst drain from first burst receipt until all burst rows commit. Match the first subsequent commit whose last numeric key covers the row. |
| Game | Use PresentMon msBetweenPresents on Windows or an existing MangoHud per-frame log enabled identically on Linux. Report median and p99 interval in ms and 1% low FPS as 1000 divided by the mean of the slowest 1% of intervals in ms. |

- Save raw samples and three paired differences (Tauri minus Electron). Report median and per-block game percentage changes against game alone for both overlays.
- Report gains and regressions per metric. Lower favors Tauri except FPS. Mark inconsistent signs or missing evidence inconclusive.

## Targets

For each system require improvement in all three blocks and median `(Electron − Tauri) / Electron` of at least 30%, subject to the CPU exception.

| Metric | Phases | Exception |
| --- | --- | --- |
| Median private memory | Idle, hidden and busy | None |
| Mean CPU | Idle, hidden and busy | Passes if both overlays stay below 0.5% of one core |
| Process creation to first visible window | Start | None |

Apply these limits to Tauri. No paired target or limit may trail Electron in all three blocks, subject to the CPU exception. Delivery and burst drain have only absolute limits. Shell render and usable chat are Tauri-only information.

| Metric | Limit |
| --- | --- |
| Idle CPU, mean and p95 | 10% and 20% |
| Hidden CPU, mean and p95 | 3% and 10% |
| Steady p95 delivery | 250 ms |
| Burst drain | 2 s |
| Rise in game frame time over game alone, median and p99 | 2% and 5% |
| Package size | Not larger than the paired Electron package |

Block release on any miss until a fix passes or the owner accepts the measurement. Trace scheduling only as needed.

### Early check

- At Phase 1 exit run packaged start, idle and hidden once per overlay. Time creation to first visible window.
- Aim above 30% before adding features. Investigate any metric below 30% and add a fix task before Phase 3.

Windows memory is the main risk. First test WebView2’s low [memory usage target](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2_19) while hidden.

## References

- [Electron overlay source and diagnostic documents](https://github.com/UNN-Devotek/FCM-Fallout-Chat-Mod/tree/22b24032333aa7d5d247210d861126e7c6f0f6a6)
- [Windows Performance Toolkit](https://learn.microsoft.com/en-us/windows-hardware/test/wpt/), [process memory counters](https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-process_memory_counters_ex) and [WebView2 process model](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/process-model)
- [Linux procfs memory accounting](https://docs.kernel.org/filesystems/proc.html), [perf sched](https://man7.org/linux/man-pages/man1/perf-sched.1.html)
- [PresentMon](https://github.com/GameTechDev/PresentMon) and [MangoHud](https://github.com/flightlessmango/MangoHud)

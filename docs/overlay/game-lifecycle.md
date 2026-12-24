# Game and overlay lifecycle

Rust owns startup, desktop integration, game detection, visibility, connection demand and shutdown on Windows and Linux x64. **Fallout 76 does not start the overlay.** The resident process starts at login or manually. It shows the window on game detection and returns it to the tray on game exit. After Quit, launching the game alone must do nothing.

## Feature inventory

Sources refer to Fallout Chat Mod 1.4.5. In the Source column `O/` is `cross-platform-overlay/` and `C/` is `admin-dashboard/src/features/chat/`. The first release has no Steam launch wrapper. Ignore FCM_* switches and --fcm-debug.

| ID | Feature | Existing behavior | New behavior | Disposition | Source |
| --- | --- | --- | --- | --- | --- |
| LIFE-001 | Windows login | Packaged installed app applies openAtLogin on startup. autoLaunch defaults true. Development and portable skip registration. | Apply the same setting for the current user only, also when the app runs elevated. | Parity | O/main.js isAutoLaunchEnabled, applyAutoLaunch |
| LIFE-002 | Linux login | Installer enables XDG autostart. | On first launch enable Start at login for .deb and managed AppImage only. Preserve later choices. Use `bundle_type()` and identify managed AppImages by adjacent `.tco-version`. | Adapted | Packaging/linux/install.sh AUTOSTART_DIR |
| LIFE-003 | Portable startup | Invalid layout reports failure via stderr and dialog. | Windows only. Validate the [portable layout](../build/build-and-packaging.md) before persistence. Exit 1 on failure. TCO_PORTABLE_NO_DIALOG=1 suppresses only the dialog. Never fall back to installed data. | Adapted | O/overlay-core.js resolvePortableLayout, O/main.js PORTABLE_LAYOUT |
| LIFE-004 | Startup visibility | Returning users may see a flash. | Resolve local setup first. Start ready users hidden without a flash until game confirmation or explicit recovery. | Adapted | O/main.js createWindow, overlay:chat-active |
| LIFE-005 | Profile migration | Migrates installed profiles. | Separate product profile. Never copy old accounts, tokens or state wholesale. | Dropped | O/main.js migrateLegacyUserData, O/overlay-core.js stateHasRealData |
| LIFE-006 | Key migration | Imports legacy bindings. | Use SET-088 only. No `keybinds.cfg`, file watch or legacy reset. | Adapted | O/main.js KEYBIND_RESET_VERSION, startKeybindFileWatch |
| LIFE-007 | Second launch | Restores and focuses outside the game. | Single instance must route recovery through the reducer, clear explicit hide and update connection demand. | Adapted | O/main.js requestSingleInstanceLock, second-instance |
| LIFE-008 | KDE Wayland relaunch | Relaunches itself under X11. | Select the [window backend](window-and-rendering.md) before window creation. No Chromium respawn. | Adapted | O/overlay-core.js planOzoneRelaunch, O/main.js _ozoneRelaunch |
| LIFE-009 | Windows game scan | Case-insensitive Fallout76.exe and Project76_GamePass.exe detection. | Use Tool Help directly in Rust. | Adapted | O/windows-foreground-script.js HasGameProcess |
| LIFE-010 | Windows fallback | Falls back to `tasklist` when the helper fails. | No helper. Treat failure as unknown and retry next tick. | Adapted | O/main.js scanForGame, O/windows-foreground-script.js isGamePresenceFresh |
| LIFE-011 | Linux Proton | Launcher arguments can match. | Match argument basenames directly in bounded procfs reads. | Adapted | O/main.js scanForGame, startGameScan |
| LIFE-012 | Flatpak Steam | Same host ps scan. No sandbox-specific probe or separate interval. | Same host procfs loop. No sandbox escape or new package requirement. | Parity | O/main.js scanForGame |
| LIFE-013 | Presence stability | Two consecutive positives to enter, three negatives to exit. Error or current value clears pending streak. | Keep committed value on error. | Parity | O/overlay-core.js nextPresenceState |
| LIFE-014 | Windows foreground | Stale focus releases keys. | Poll the foreground natively and keep the fail-safe. On Windows focus drives input and stacking, never visibility. | Adapted | O/windows-foreground-script.js buildForegroundScript, O/main.js FG_STALE_MS, O/overlay-core.js nextPollerBackoffMs |
| LIFE-015 | Linux foreground | Every 300 ms, 500 ms kill timeout. Hyprland uses hyprctl, KDE Wayland kdotool then xdotool, X11 reverse order. Three consecutive signal deaths switch tool or disable detection. | Preserve sample and fallback behavior through window adapter. | Parity | O/main.js _runForegroundPoll, O/overlay-core.js preferredForegroundTools |
| LIFE-016 | Alt-tab | Only supported Linux sessions with detection and confirmed same display gate visibility by focus. Enter after one sample, leave after two. | Keep visible on other or unknown display. Unfocused same-display hides must preserve intent. | Parity | O/main.js canShowOverlay, applyGameFocus, O/overlay-core.js nextGameFocusState |
| LIFE-017 | Game launch | Clears userHidden, expands even idle-hidden window, probes output, updates bridge and shortcuts, shows inactive when eligible. | Apply on confirmed launch, including games running at startup. | Parity | O/main.js onGamePresenceChanged |
| LIFE-018 | Game exit | Clears output, updates KWin or Hyprland, restores panel, checks cursor prompt, refreshes bridge and shortcuts, hides ordinary ready chat. Process stays resident. | On confirmed exit return to the tray and wait. | Parity | O/main.js onGamePresenceChanged |
| LIFE-019 | Explicit hide | Delete while visible, /hide, tray Hide and window close set userHidden. Return focus if focused in game. Closing all windows does not quit. | Preserve until explicit recovery, accepted mention or next launch edge. | Parity | O/main.js hideWindowUserExplicit, createWindow, window-all-closed |
| LIFE-020 | Show without game | Tray Show requires eligibility. Denial shows “Launch Fallout 76 to open the overlay.” at most once per 8000 ms. | Preserve gate and throttle. Use available OS notification. | Adapted | O/main.js showWindow, notifyGameRequired |
| LIFE-021 | Toggle recovery | Delete or tray click when hidden clears userHidden and bypasses gate. Inactive in game, active outside. | Preserve where input is delivered. | Parity | O/main.js toggleWindow |
| LIFE-022 | Focus to chat (Insert) | Tray or shortcut can summon outside gate, expand and focus input. | Preserve explicit recovery even without tray. | Parity | O/main.js focusToChat |
| LIFE-023 | Mention recovery | Any eligible live mention, in view or not, requires gate then clears explicit hide and shows. | Preserve for supported [chat events](../chat/chat-functionality.md). | Parity | O/main.js overlay:show-for-mention |
| LIFE-024 | Channel and settings actions | Direct shows bypass gate. nextChannel, prevChannel and openSettings activate. Inactive navigation retains game focus. | Preserve action-specific activation and shortcut eligibility. | Parity | O/main.js nextChannel, prevChannel, openSettings, showWindowInactive |
| LIFE-025 | Privilege | Some roles bypass the game requirement. | No verified roles. Never infer privilege from chat. | Dropped | O/overlay-core.js PRIVILEGED_ROLES, canShowOverlay |
| LIFE-026 | Force visible | Staff can force visibility without a game. | Remove role-only menu and override. | Dropped | O/main.js rebuildTrayMenu, forceVisible |
| LIFE-027 | Onboarding handoff | Setup works without a game. Completion immediately reevaluates without setting explicit hide. | Rust commits setup independently of socket state. | Adapted | O/main.js overlay:onboarding-complete |
| LIFE-028 | Setup notice | Setup complete reports active in game or asks user to launch Fallout 76 for automatic appearance. Click focuses chat. | Keep both messages. Provide tray action if OS activation unavailable. | Adapted | O/main.js showSystemNotification, overlay:onboarding-complete |
| LIFE-029 | Cursor notice | Eligible Wayland exit marks cursorLockPrompted and offers one-time mouse-lock fix on click. | Preserve eligibility and expose manual action when clicks unavailable. | Adapted | O/main.js maybePromptCursorLockFix |
| LIFE-030 | Tray identity | Static 16×16 product icon, fallback gold #C8A840 radius 6 dot then empty. Version tooltip and disabled product/version heading. No online, unread or update icon state. | Preserve identity and heading. Use the small [product icon](../build/build-and-packaging.md#icon). Tooltip and click depend on host. | Adapted | O/main.js createTray, rebuildTrayMenu |
| LIFE-031 | Tray unavailable | Creation failure logs and keeps focus and toggle registered even in inactive contexts. | Keep summon shortcuts where supported and allow second launch. | Parity | O/main.js createTray |
| LIFE-032 | Click-through (always) | Checkbox disables automatic mode and applies checked state. | Preserve. | Parity | O/main.js rebuildTrayMenu |
| LIFE-033 | Auto click-through (interactive on hover) | Checkbox disables click-through when turned off. | Preserve. | Parity | O/main.js rebuildTrayMenu |
| LIFE-034 | Start with Windows | Windows-only checkbox. | Show Start at login on Windows and Linux. Disable for Windows portable. Reflect successful registration only. | Adapted | O/main.js setAutoLaunch, rebuildTrayMenu |
| LIFE-035 | Linux fixes | Disabled heading and Fix FO76 cursor lock (Wayland) invoke manual fix through action item. | Retain Linux-only action per window contract. | Parity | O/main.js fixFo76CursorLock, rebuildTrayMenu |
| LIFE-036 | Hide taskbar while in-game (KDE) | Checkbox persists kdePanelHideInGame, defaults off, synchronizes immediately while visible and running. | Preserve and restore saved modes on release. | Parity | O/main.js syncPanelHideInGame, rebuildTrayMenu |
| LIFE-037 | Debug logging (verbose) | Checkbox persists debugLogging, recalculates effective level and refreshes menu. | Preserve live changes and external overrides. | Parity | O/main.js refreshLogLevel, rebuildTrayMenu |
| LIFE-038 | Open log folder | Opens main log parent in file manager. | Rust opens only resolved log directory. | Parity | O/main.js rebuildTrayMenu |
| LIFE-039 | Quit | Tray Quit saves bounds and exits. | Allow in-app Quit without a tray. | Adapted | O/main.js quitApp |
| LIFE-040 | Shutdown | Saves bounds and restores desktop. | Await bounded cleanup. Cancel focus return and stop profiling, pollers and owned hooks. On Linux, SIGTERM, SIGINT and SIGHUP quit the same way. | Adapted | O/main.js before-quit, will-quit |
| LIFE-041 | Connection demand | Visibility or gameplay keeps chat connected. | Rust owns one socket and grace deadline. | Adapted | O/main.js emitVisibility, C/ChatOverlay.tsx wsGameActive |
| LIFE-042 | In-game status | Reports gameplay to relay. | No matching message. Keep state local. | Dropped | C/ChatOverlay.tsx onGameState |
| LIFE-043 | Update alert | Existing socket receives app:update-available with string payload.latestVersion. Strictly newer triggers once per process. “Update!  v…” notice opens Nexus Mods item 4082. No update request. | Requires backend-authorized overlay release metadata on existing socket and a target listing. | Follow-up | O/main.js updateNotifiedThisSession, showUpdateNotification |
| LIFE-044 | Update indicator | Caches pending version for late shell. Red #e74c3c 7 px dot beside version with Update available tooltip. | Suppress until backend provides release metadata. | Follow-up | O/src/shell.ts applyUpdateDot, getPendingUpdate |
| LIFE-045 | Retired QA build | Inactive QA builds prompt updates. | No old QA service or reserved close interpretation. | Dropped | O/main.js OUTDATED_BUILD |
| LIFE-046 | Log output | ISO timestamps in console and main.log. | Use product logs directory and sanitized console. Portable stays isolated. | Adapted | O/main.js diagPath, diag |
| LIFE-047 | Rotation | At first use and every 50 writes, strictly over 2097152 bytes renames to main.log.1, truncates current on rename failure. | Preserve threshold, interval and one backup. | Parity | O/main.js rotateLogIfNeeded, O/overlay-core.js shouldRotateLog |
| LIFE-048 | Levels | info default, verbose enables per-tick diagnostics. | Check TCO_DEBUG or TCO_VERBOSE, then --tco-debug, --debug or --verbose, then settings.debugLogging. Accept trimmed case-insensitive 1, true, yes, on, verbose, debug. | Adapted | O/overlay-core.js resolveLogLevel |
| LIFE-049 | Redaction | Logs include sensitive data. | Allowlist structured fields before every sink. No partial credentials. | Adapted | O/main.js migrateLegacyUserData, scanForGame, showSystemNotification |
| LIFE-050 | Crash diagnostics | Error and console logs. | Sanitized panic and webview failure records only. No raw console capture or restart loop. | Adapted | O/main.js uncaughtException, unhandledRejection, createWindow |
| LIFE-051 | Local profiling | Local metrics until quit. | Enable local [performance probes](../performance/performance-comparison.md) with TCO_PROFILE_LOCAL=1 in perf-probes builds only. | Adapted | O/main.js startLocalPerformance |
| LIFE-052 | Capture harness | Scripted screenshots. | No runtime script injection or capture switches. | Dropped | O/main.js OVERLAY_SHOT |
| LIFE-053 | Chromium switches | Chromium startup and debugging flags. | No Electron flags or arbitrary renderer URL. | Dropped | O/main.js app.commandLine, O/overlay-core.js configureDevelopmentDevtools |
| LIFE-054 | Legacy service selection | Service and persona overrides. | Remove old service, persona and prototype controls. | Dropped | O/main.js BUILD_CHANNEL, BridgeRelayClass, O/overlay-core.js resolveRelayUrls, resolveAppClientKey |
| LIFE-055 | Input grab warning | Linux warns once per detected run for gamescope --force-grab-cursor or fullscreen -f. | Warn once per run and name borderless windowed mode as the fix, per [desktop support](window-and-rendering.md#linux-desktops). Record the warning category only. Reset on game exit. | Adapted | O/overlay-core.js classifyInputGrab, O/main.js scanForGame |
| LIFE-056 | Desktop crash recovery | Restores panels and desktop rules. | Restore panel modes from panel-recovery.json beside settings.json before detection. Delete it only after successful restoration. Reconcile owned desktop rules. | Adapted | O/main.js readSavedPanelHiding, restorePanelHiding, writeLinuxHelperFiles |

## Rust state machine

The pure reducer must return identical state and ordered effects for identical inputs. Events supply monotonic time, samples or results. The caller handles clocks, I/O and effects.

```rust
fn reduce(state: State, event: Event) -> (State, Vec<Effect>);
trait GameDetector: Send {
    fn sample(&mut self) -> Result<GameSample, DetectionError>;
}
```

State must include

- phase (Starting, Setup, Ready, Quitting)
- presentation (Hidden, Inactive, Active), collapsed, userHidden
- committed gameRunning and gameFocused, pending candidates and counts
- focus capability, same-output result (yes, no, unknown)
- last confirmed surface visibility and optional hide deadline.

Initially use Starting, Hidden, unknown output, false flags, zero counts and no deadline. Collapse changes window geometry only. Explicit hide is session-local.

Apply the first matching rule for each event. Automatic reevaluation runs only on a change of phase, committed presence, focus eligibility or committed focus. Repeated identical samples must leave manual recovery intact. During an output probe, retain the last confirmed output for visibility and withdraw special stacking.

| Priority | Event or condition | Transition and effects |
| --- | --- | --- |
| 1 | Quit or already Quitting | Enter terminal Quitting once. Cancel pending effects, close and clean up. Ignore late results. |
| 2 | Starting | Remain hidden until settings, [credentials](../auth/auth-and-token-storage.md) and window are ready. Queue a second-launch recovery until then. |
| 3 | Close, explicit hide or toggle of visible non-minimized window | Set userHidden. If the overlay is focused and the game runs, request game activation first, then hide without waiting for the result. Stop visible-only work. |
| 4 | Insert, Focus to chat, second launch or toggle from hidden/minimized | Clear userHidden and restore. Insert expands, activates and focuses input. Second launch activates. Toggle uses LIFE-021. These are direct actions even in portable mode. |
| 5 | Tray Show or mention | Evaluate automatic eligibility below without userHidden. If denied, only Show produces feedback. If accepted, clear userHidden. Show activates. A mention shows a hidden or minimized overlay inactive and only expands a visible one. |
| 6 | Eligible navigation or settings command | Show per LIFE-024 without changing userHidden. Settings must be interactive. |
| 7 | Automatic transition | Apply edge effects below first. Hide if userHidden or ineligible. Otherwise show inactive if hidden, retaining focus if already shown. |

Automatic eligibility must follow this order. No backend role or command may override it.

1. Running game with supported same-output focus tracking requires committed gameFocused, even during Setup.
2. Otherwise, a running game or Setup qualifies.
3. Ready without a game never qualifies.

- Start in Setup if local action is required or no credential is stored, otherwise Ready. Enter Ready before notifying. Transport loss never restarts onboarding.
- Sign-out clears userHidden and returns to Setup.
- Apply LIFE-017 before reevaluation. Start the [bridge](../bridge/server-bridge.md).
- On exit apply LIFE-018, stop game work, clear stale focus and reevaluate. Publish local game state on both edges.
- On Linux, count the overlay itself, either game basename with optional .exe, steam_app_1151340 and a successful empty or (null) class as focused while running. Compare case-insensitively. Failed probes must not count as successful empty classes. Without detection, use presence for stacking and shortcut fallback. [Window management](window-and-rendering.md) owns input, geometry and stacking.
- Read XDG_CURRENT_DESKTOP or XDG_SESSION_DESKTOP, XDG_SESSION_TYPE, WAYLAND_DISPLAY and HYPRLAND_INSTANCE_SIGNATURE for session selection. Legacy DISPLAY, GDK_BACKEND, APPDIR, ARGV0 and APPIMAGELAUNCHER_DISABLE diagnostics must not be dumped into logs.

## Sampling budget

- Start one worker immediately. Stop each pass at first hit. On Linux finish the pass, because launchers match before the game and input grab evidence needs all processes. Report the game before launchers. Space passes by at least 2500 ms. Skip busy ticks without catch-up.
- Limit passes to 32768 entries, 8 MiB of command lines and 250 ms checked between calls. Blocking calls can overrun these target budgets. Costs are unmeasured.
- Return errors for exhaustion or unavailable process lists. Apply LIFE-013.

| Host | Presence implementation | Focus implementation |
| --- | --- | --- |
| Windows | CreateToolhelp32Snapshot with TH32CS_SNAPPROCESS, Process32FirstW and Process32NextW. Compare szExeFile against LIFE-009. Close snapshot on every path. | GetForegroundWindow and GetWindowThreadProcessId at 100 ms. Resolve foreground identity separately from presence. Release ordinary shortcuts after 4000 ms without a valid observation. |
| Linux host, including Proton and Steam installed via Flatpak | Enumerate numeric procfs entries for the current user. Read at most 8192 bytes per cmdline and 8 MiB total per pass. Compare complete NUL-delimited arguments by basename using both path separators against Fallout76.exe, ignoring case. Skip vanished PIDs. Treat incomplete coverage of relevant processes as unknown on a miss. | Use LIFE-015 with one outstanding helper, skip busy ticks and reap timed-out helpers. |

A launcher can contain a matching argument. Process detection establishes neither a loaded world nor server membership. **Unverified** across Flatpak Steam and Proton versions is whether the host sees a matching argument throughout play. Validate launch, launcher-only, game exit with Steam still open and inaccessible process data on each package. Do not request elevated permissions or inspect game memory.

## Socket demand

Rust uses confirmed window events and committed presence.

- Start hidden without grace. Successful show sets effective visibility immediately and cancels expiry.
- First hide starts 20000 ms grace. Repeated hides never extend it.
- Clear effective visibility only on matching expiry while still hidden.

Lifecycle requests a socket while the game runs or the window is effectively visible, until shutdown. The session checks credential availability before connecting.

- On demand, open one connection. Keep healthy connections. Retry only under the [API contract](../api/backend-api-spec.md).
- When demand ends, cancel retries and close. Invalid credentials and Quit bypass grace.
- Never send presence or synthetic keepalives. Only the [bridge](../bridge/server-bridge.md#overlay-state-and-send-rule) tells the relay where the player is.

| Reducer test sequence | Expected result |
| --- | --- |
| Ready, absent, positive, unknown, positive, positive | Only final sample commits launch and allows connection. |
| Running, explicit hide, 20000 ms elapse, regain focus | Window stays hidden and socket stays open. Third consecutive miss closes immediately. |
| Visible on exit, hide at 0 ms, hide again at 10000 ms | Close at 20000 ms unless shown again or game returns. |
| Show at 19999 ms then stale expiry | Retain socket. Never open a duplicate. |
| Same display, other app twice, game once | Hide then restore inactive unless explicitly hidden. No socket churn. |
| Complete setup without game, then tray Show, then Insert | Automatic hide, denied Show, active recovery. |
| Quit during grace followed by late game sample | Close once and remain terminal. |

## Desktop integration and failure handling

Use Tauri 2 stable and v2 plugins from Rust. Webviews must have no direct lifecycle plugin permissions.

| Facility | Requirements and limits |
| --- | --- |
| tauri-plugin-single-instance | Register first. Ignore forwarded paths and arguments. Linux uses session D-Bus and sandboxed overlay packages need additional integration. Flatpak Steam does not change the overlay package. |
| Start at login | Rust owns registration on both platforms. Windows uses auto-launch. Linux writes one entry in `autostart` of the XDG configuration folder. An AppImage registers its own file and never its temporary mount. Refresh enabled entries after a move. |
| tauri tray-icon API | Keep the tray handle alive. Use menu order of LIFE-030 heading, Show and Hide, `Focus to chat (<key>)` with LIFE-032 through LIFE-034, LIFE-035 and LIFE-036, LIFE-037 and LIFE-038, Quit, with a separator between the groups. Windows left click toggles, a double click only once. Default Linux tray events and tooltips are unreliable or unsupported. Use menu actions. GNOME may need AppIndicator support. Construction alone does not prove a visible host. Preserve second-launch recovery. |
| tauri-plugin-notification | Use product icon and default sound where supported. Windows requires installed app support. Linux delivery depends on desktop service. Unsupported or denied notifications must not block transitions. Cross-platform desktop click callbacks are **Unverified**. Keep equivalent actions available in app and tray. |
| Log file | One `log::Log` implementation writes the file with LIFE-047 naming and rotation. Accept only records whose target starts with the application crate name, because the WebSocket library logs whole frames at trace level. Set the `log` feature `release_max_level_debug`. Serialize writes. Write only the fixed event text, timestamp, level, component, version, platform and fields with an allowed name. Fields hold state enums, counts, timings and safe error categories. Replace formatted event text with its line number. Never log tokens, headers, frames, chat, names, paths, arguments, environment values or raw errors. Log failure must not terminate chat. |

On normal exit the overlay must

1. Stop accepting commands and persist expanded pre-modal bounds and settings.
2. Stop the bridge, timers and retries. Release shortcuts and input hooks. Close the socket.
3. Restore owned panel changes and pinning.
4. Unload the KWin script and remove only overlay-owned KWin rules, allowing 5000 ms in total.
5. Dispose of the tray last.

When Windows ends the session, save bounds and settings before the exit event returns. The other steps are skipped.

Crashes can bypass cleanup. Apply LIFE-056 before new changes. Record sanitized failure categories when possible. Never upload crash data.

## Update policy

- The [protocol](../api/backend-api-spec.md) lacks release metadata. Omit automatic notices and version dots.
- Open the project’s Nexus Mods page only on user action. Compile the URL from [publishing settings](../build/publishing.md#settings). Omit the link if empty.
- Never poll services, reuse the old listing, download packages or install an updater.

## Open questions

[OQ-LIFE-01 and default](../plan/open-questions.md).

## References

- [Reference source at 22b2403](https://github.com/UNN-Devotek/FCM-Fallout-Chat-Mod/tree/22b24032333aa7d5d247210d861126e7c6f0f6a6/cross-platform-overlay) and its __tests__/overlay-core-visibility.test.js, game-process-detection.test.js, windows-game-presence.test.js, hide-show.test.js, log-level.test.js and update-notification.test.js
- Reference docs/overlay/window-management.md, auto-update.md, diagnostics-logging.md and keybinds.md
- [auto-launch](https://docs.rs/auto-launch/0.6.1/auto_launch/), [AppImage environment](https://docs.rs/tauri/2.13.1/tauri/struct.Env.html), [single instance](https://v2.tauri.app/plugin/single-instance/)
- [Tauri tray builder](https://docs.rs/tauri/latest/tauri/tray/struct.TrayIconBuilder.html), [tray events](https://docs.rs/tauri/latest/tauri/tray/enum.TrayIconEvent.html), [GNOME AppIndicator support](https://extensions.gnome.org/extension/615/appindicator-support/)
- [Tauri 2 notifications](https://v2.tauri.app/plugin/notification/)
- [Windows process snapshots](https://learn.microsoft.com/en-us/windows/win32/toolhelp/taking-a-snapshot-and-viewing-processes), [foreground window](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getforegroundwindow), [window process ID](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getwindowthreadprocessid)
- [Linux process command lines](https://man7.org/linux/man-pages/man5/proc_pid_cmdline.5.html), [Flatpak sandbox permissions](https://docs.flatpak.org/en/latest/sandbox-permissions.html)

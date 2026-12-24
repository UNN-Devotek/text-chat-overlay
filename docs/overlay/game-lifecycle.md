# Game and overlay lifecycle

Rust owns startup, desktop integration, game detection, visibility, connection demand and shutdown on Windows and Linux x64. **Fallout 76 does not start the overlay.** The resident process starts at login or manually. It shows the window on game detection and returns it to the tray on game exit. After Quit, launching the game alone must do nothing.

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

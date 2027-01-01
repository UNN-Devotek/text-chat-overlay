# Game and overlay lifecycle

Rust owns startup, desktop integration, game detection, visibility, connection demand and shutdown on Windows and Linux x64. **Fallout 76 does not start the overlay.** The resident process starts at login or manually. It shows the window when it detects the game and returns it to the tray when the game exits, unless a moderator lets it [stay open](#staying-open-without-the-game). After Quit, launching the game alone must do nothing.

## Rust state machine

`Lifecycle` is a pure reducer. The caller supplies monotonic time, samples and results, and runs the returned effects in order. Detection and foreground sampling run on worker threads behind two traits.

```rust
impl Lifecycle {
    pub fn handle(&mut self, now: Now, event: Event) -> Vec<Effect>;
}
pub trait GameDetector: Send {
    fn sample(&mut self) -> Result<GameSample, DetectionError>;
}
pub trait ForegroundSampler: Send {
    fn sample(&mut self) -> Result<Owner, WindowError>;
}
```

State holds the phase (Starting, Setup, Ready, Quitting), the window intent (Hidden, Inactive, Active), `userHidden` (never saved), committed `running` and `gameFocused` with their streaks, the same-output result (yes, no, unknown), the last foreground owner and the grace deadline. It starts Starting and Hidden, with unknown output, false flags and no deadline. Collapse is window state.

| Event | Rule |
| --- | --- |
| Quit, any phase | Enter Quitting once. Later events return no effects. Order: [Shutdown](#shutdown). |
| Any event while Starting | Record samples and window status. Queue a second launch. Ignore commands. Show nothing until the window, settings and [credentials](../auth/auth-and-token-storage.md) are ready. |
| Start | Enter Setup or Ready. Show active if a second launch is queued, otherwise apply the automatic rule. |
| Close, Hide, tray Hide, `/hide`, Delete on a visible window | Set `userHidden` and hide. If the overlay has focus and the game runs, the window first asks the game to take focus, then hides without waiting for the result. |
| Toggle | On a visible, not minimized window, hide as above. Otherwise clear `userHidden` and show: inactive while the game runs, active otherwise. |
| Focus to chat (Insert, tray) | Clear `userHidden`, expand, activate and focus the composer. |
| Second launch | Clear `userHidden`, show active. |
| Tray Show | If eligible, clear `userHidden` and show active. Otherwise show the "game required" notification, at most once per 8000 ms. |
| Mention | Not eligible: nothing. Hidden or minimized: clear `userHidden`, show inactive. Visible: expand a collapsed window. |
| Settings or account panel opened | In Ready, show interactive without changing `userHidden`. The Settings shortcut closes Settings that are on screen. |
| Panel closed in Setup | Explicit hide. |
| Next and previous channel shortcut | In Ready, navigate and show with the composer focused. |
| Clan chat and go-global shortcut | In Ready, navigate and show inactive, so the game keeps focus. |
| Preset shortcut 1 to 8 | Recall that preset. |
| Change of phase, committed presence or eligibility | Apply the automatic rule. A repeated identical sample leaves a manual recovery intact. |

Automatic rule: if `userHidden` is set or the overlay is not eligible, hide without setting `userHidden`. Otherwise show inactive if the window is hidden or minimized. A window that is already shown keeps its focus.

Eligibility, in this order:

1. Linux, game running, focus detection working and output confirmed the same: eligible only while `gameFocused` is set, also during Setup.
2. Otherwise eligible while the game runs, the phase is Setup or the overlay [stays open](#staying-open-without-the-game).
3. Any other Ready state without a game is not eligible.

Windows focus never decides visibility. On another or unknown output, or without detection, the overlay stays visible during Alt-Tab.

Phases:

- Start in Setup if local action is required or no credential is stored, otherwise in Ready. Start waits for the page and the first account state. Entering Setup clears `userHidden`.
- Leaving Setup enters Ready before the automatic rule and the setup notification. Transport loss never restarts onboarding. Sign-out clears `userHidden` and returns to Setup.

Presence:

- Two consecutive samples with the game start it. Three consecutive samples without it end it. An error, or a sample equal to the committed value, resets the streak. An error never changes the committed value.
- On a confirmed start, also for a game that already runs: clear `userHidden`, expand and probe the output, tell chat and the account, start the [bridge](../bridge/server-bridge.md) and foreground sampling, then apply the automatic rule.
- On a confirmed exit: clear the output result, stop the bridge and foreground sampling, release hidden panels, reset the input-grab warning, offer the Wayland cursor-lock notice, then apply the automatic rule. The process stays resident. `userHidden` stays set until a recovery, an accepted mention or the next start.

Linux focus, with a foreground helper:

- The overlay, the game classes `Fallout76` and `Project76_GamePass` (with or without `.exe`, any case), `steam_app_1151340` and a successful empty or `(null)` class count as focused. A failed probe never counts as an empty class.
- A focused sample sets `gameFocused` at once. An unfocused sample needs a second one in a row. A failed sample cancels the pending loss.
- The Hyprland helper reports no active window as an empty JSON object. A nonempty response must contain a string `class`.
- At game start the game counts as focused until the first sample, and that sample alone decides. The overlay does not hide and show again during launch.
- Without a helper, detection is off and eligibility follows presence. [Window management](window-and-rendering.md) owns input, geometry and stacking.

Shortcuts: none while Starting, Quitting or capturing a key. With overlay focus, no bare printable key. In the game scope (Windows: the game owns the foreground; Linux: the game runs and detection is off or `gameFocused`), all keys. Otherwise, with no tray, only Focus to chat and Toggle. See the [settings reference](../settings/settings-reference.md).

## Staying open without the game

A moderator can let the overlay stay open and connected after the game closes. The relay names moderators in [`connected`](../api/backend-api-spec.md#connected).

- The option is `accounts.<id>.stayOpen`, off by default, in the tray and in the General tab of Settings. Both show it only while the relay names the account a moderator.
- It applies while it is on and the relay has not answered without the flag. Before the first answer of a start the saved choice counts, so the overlay also opens and connects when it starts without the game. A lost connection changes nothing.
- While it applies, the overlay is eligible without the game and [socket demand](#socket-demand) stays on, also while the overlay is hidden. The rules for a running game stay the same.
- Turning it off without the game hides the overlay and starts the grace period.

## Sampling budget

- One presence worker starts with the app. Passes start every 2500 ms. An overrunning pass delays the next, with no catch-up. A gap over 30 s between passes (system sleep) tells chat, the account and the connection that the system resumed.
- A pass reads at most 32768 entries and runs at most 250 ms, checked between calls. A blocking call can overrun. Exhaustion or an unavailable process list is an error.
- Windows stops a pass at the first match. Linux finishes it, because launchers match before the game and the input-grab check needs every process. The game is reported before launchers.

| Host | Presence | Focus |
| --- | --- | --- |
| Windows | `CreateToolhelp32Snapshot` with `TH32CS_SNAPPROCESS`, `Process32FirstW` and `Process32NextW`. Whole name `Fallout76.exe` or `Project76_GamePass.exe`, any case. The snapshot closes on every path. | `GetForegroundWindow` and `GetWindowThreadProcessId` every 100 ms. The owner is the overlay, the game or another program. No window or an ended process is unidentified. A known owner is reused for 1000 ms. Without a successful sample for 4000 ms the owner is forgotten and ordinary shortcuts are released. Visibility does not change. |
| Linux host, including Proton and Flatpak Steam | Numeric procfs entries of the current user. At most 8192 bytes of `cmdline` per process and 8 MiB per pass. Complete NUL-delimited arguments are compared by basename, with both path separators, against `Fallout76.exe`, any case. A match in the first argument is the game, in a later one a launcher. Vanished PIDs are skipped. An argument cut by the read limit is dropped. A miss is unknown if a process could not be read or the pass limit cut a command line. | One helper call every 300 ms, 500 ms limit, only while the game runs: `hyprctl activewindow -j` (Hyprland), `kdotool` then `xdotool` (KWin Wayland), `xdotool` then `kdotool` (X11), with `getactivewindow getwindowclassname`. Other Wayland desktops and Gamescope have no helper. A helper that three times in a row cannot start or dies by a signal makes way for the next tool. With none left, detection is off. |

A launcher can contain a matching argument. Process detection shows neither a loaded world nor server membership. Never request elevated permissions or inspect game memory.

The Linux pass also reads `gamescope` options before `--`. `--force-grab-cursor` outranks `-f` and `--fullscreen`. While the connection is open, a detected option shows "The game holds the mouse. Use borderless windowed mode." once per run (see [desktop support](window-and-rendering.md#linux-desktops)). The log records the category only.

## Socket demand

- Start hidden without grace. A visible window clears the grace deadline.
- Hiding a visible window sets a 20000 ms grace deadline. Later hidden status never extends it. The deadline clears only when it passes.
- Demand is on while the game runs, the overlay [stays open](#staying-open-without-the-game), the window is visible or grace is set, and the phase is not Quitting. The session checks credential availability before it connects.
- On demand, open one connection and keep healthy ones. Retry only under the [API contract](../api/backend-api-spec.md).
- When demand ends, cancel retries and close. Invalid credentials and Quit bypass grace.
- Never send presence or synthetic keepalives. Only the [bridge](../bridge/server-bridge.md#overlay-state-and-send-rule) tells the relay where the player is.

## Desktop integration and failure handling

Use Tauri 2 stable and v2 plugins from Rust. Webviews have no direct lifecycle plugin permissions.

### Start-up failure

A start-up failure prints its message to stderr and exits with code 1. Windows also shows a dialog titled "Text Chat Overlay". In the portable edition `TCO_PORTABLE_NO_DIALOG=1` suppresses only the dialog. Messages: "An X11 or XWayland display is required.", "WebKitGTK 4.1 is not installed.", "Microsoft Edge WebView2 is not installed. Get the Evergreen Runtime at https://developer.microsoft.com/microsoft-edge/webview2", "The folder of the app must be writable and hold its own TCOData folder.", "The settings folder is not available.", "The log is not available.", "The overlay window is not available." and "No monitor is available.". The portable layout is in [build and packaging](../build/build-and-packaging.md).

### Single instance

`tauri-plugin-single-instance` registers first and ignores forwarded paths and arguments. A second launch becomes a second-launch event. Linux uses the session D-Bus.

### Start with the system

Rust owns the registration. It is available for Windows MSI and NSIS installs and for Linux deb and AppImage. Portable, development and other packages cannot register. Then the tray item is disabled and the settings do not show the choice.

- Windows uses `auto-launch` for the current user only, also when the overlay runs elevated.
- Linux writes one `<product name>.desktop` file in the `autostart` folder of the user configuration folder. An AppImage registers its own path, never its temporary mount.
- Every start rewrites an enabled entry, so a moved program is followed. An entry that the player turned off in Task Manager, in the Windows settings or in the Linux desktop stays off, and the tray and the settings show it as off. On Linux the same applies to an entry that the player removed after the overlay had saved the choice. Selecting it there turns it on again.
- `autoLaunch` is null before the first registration and means on. The first successful registration saves it as on. A saved choice is never overridden.
- If the registration fails at a start, the overlay logs it and shows the present state, so that the player can still choose.
- With settings that it cannot read the overlay changes no registration.
- The choice is `Start with Windows` or `Start with Linux` in the tray menu and on the General tab of the settings. It and the saved setting change after the registration succeeds. A failed change shows an error notice and keeps the previous choice. The overlay processes one change at a time.

### Tray

The icon is the small [product icon](../build/build-and-packaging.md#icon) of the channel, with 32 pixels on Windows and 128 on Linux, where the panel scales it. The tooltip is the heading. There is no online, unread or update state. Closing the window hides it and never quits.

Menu order, with separators where shown:

1. `<product name> v<version>` (disabled heading)
2. separator
3. Show
4. Hide
5. Reset position and size
6. separator
7. `Focus to chat (<key>)`, with the current binding and `CommandOrControl` shown as `Ctrl`, or `Focus to chat` without a binding
8. Click-through (always) (check)
9. Auto click-through (interactive on hover) (check)
10. `Start with Windows` or `Start with Linux` (check), then for moderators `Stay open without the game (moderators)` (check)
11. Linux only: separator, `Linux fixes` (disabled), `Fix FO76 cursor lock (Wayland)`, `Hide taskbar while in-game (KDE)` (check)
12. separator
13. Debug logging (verbose) (check)
14. Open log folder
15. separator
16. Quit

- The two click-through items are exclusive pointer modes. Selecting the active one returns to normal.
- Hide taskbar saves `kdePanelHideInGame` (default off). It hides Plasma panels only while the game runs and the window is visible and not minimized ([Plasma panels](window-and-rendering.md#plasma-panels)).
- Debug logging saves `debugLogging` and changes the level at once.
- Open log folder opens the resolved log directory with the desktop opener.
- On Windows a left click toggles the window, and the second click of a double click is ignored.
- On Linux only menu actions count. Tray click events and tooltips are unreliable or unsupported. GNOME needs AppIndicator support. A successful construction does not prove that a host shows the icon.
- On Windows the icon counts as shown only while the taskbar holds it. The overlay checks this at its start and, with each presence sample, after a taskbar announced itself. Windows 10 also announces it after a change of the scale. It adds a missing icon again until the taskbar accepts it. A taskbar that does not answer counts as missing.
- Windows 11 decides whether a shown icon is on the taskbar or behind its arrow **^**. The overlay does not change that.
- Without a tray icon a warning is logged. Focus to chat and Toggle stay available as shortcuts, and a second launch still recovers the window.

### Notifications

`tauri-plugin-notification` shows each notice as `<product name> — <title>`. Linux uses the main binary name as icon. Windows needs installed-app support. Linux delivery depends on the desktop service. A failed notification is logged and never blocks a transition.

| ID | Title | Text | Click |
| --- | --- | --- | --- |
| 1 | Setup complete | "Fallout 76 is already running. The chat overlay is active in-game." or, without the game, "Launch Fallout 76 and the chat overlay will appear automatically." | Focus to chat |
| 2 | Fallout 76 cursor lock | "Select Fix FO76 cursor lock (Wayland) in the tray menu to fix mouse capture." | Repair |
| 3 | Game required | "Launch Fallout 76 to open the overlay." | none |
| 4 | Fallout 76 cursor lock | Repair result: "The cursor lock fix is applied. Start Fallout 76 again.", "Close Fallout 76 first, then try again.", "Install protontricks first, then try again.", "Start Fallout 76 once through Steam, then try again.", "Only a part of the fix is applied. Try again." or "The fix failed. Your game files are unchanged." | none |
| 5 | Chat behind the game | "The game can cover the chat. Add a window rule to your desktop that keeps the chat above other windows. Guide and licenses in the settings has one for KDE." | none |

Notice 2 appears once, after a game exit on Wayland, when the inspection finds the fix missing ([Proton cursor lock](window-and-rendering.md#proton-cursor-lock)). Notice 5 appears once per process, when the desktop refuses to keep the chat above the game.

### Logs

One `log::Log` implementation in `diagnostics` writes the log. The `log` feature `release_max_level_debug` removes finer levels from release builds.

- The file is `main.log` in the log folder of the profile, or `TCOData/<channel>/logs` in the portable edition. Linux mode is 0600. Every line also goes to stderr.
- A line is `<UTC time, milliseconds> <LEVEL> <component> <event>[ key=value...] <version> <platform>`.
- The first write after start, then every 50th write, checks the size. A file strictly over 2097152 bytes is renamed to `main.log.1`, replacing the old one. If the rename fails, the file is truncated. Writes are serialized.
- The default level is info. Debug applies when the `debugLogging` setting is on, when `TCO_DEBUG` or `TCO_VERBOSE` is `1`, `true`, `yes`, `on`, `verbose` or `debug` (trimmed, any case), or when an argument is `--tco-debug`, `--debug` or `--verbose`. The environment or argument wins over the setting.
- Only records whose target starts with the application crate name are accepted, because the WebSocket library logs whole frames at trace level.
- Components: `account`, `bridge`, `chat`, `desktop`, `diagnostics`, `lifecycle`, `platform`, `relay`, `session`, `settings`, `storage`, `window`. Any other module is `app`.
- Only fixed message text is written. A formatted message becomes `redacted line=<n>`. The only fields are `commit`, `error`, `kind`, `owner`, `phase`, `players`, `running`, `runtime`, `source`, `window` and `world`. Never log tokens, headers, frames, chat, names, paths, arguments, environment values or raw errors.
- Info lines for support: the commit of the build after the start, the kind of a rejected sign-in, the reason of a closed connection, and the bridge status with the number of players and whether the world ID is known. The bridge line appears when the status or `world` changes. The commit is `local` outside GitHub Actions.
- A log failure is ignored and never ends chat.

### Crashes and recovery

- A panic logs `panic`. A renderer or browser process exit logs `webview_failure`. A browser process exit quits the overlay. The overlay does not restart its process after a failure, keeps no console output and never uploads crash data.
- Crashes can bypass cleanup. On a Plasma session, before game detection starts, the overlay restores the panel modes in `panel-recovery.json` beside `settings.json`. It deletes the file only after the restoration succeeded. It also removes its own KWin rule ([Linux desktops](window-and-rendering.md#linux-desktops)).

### Shutdown

Quit comes from the tray, the window, a Tauri exit request, a browser process exit, or on Linux SIGTERM, SIGINT or SIGHUP. The overlay then does the following, in order.

1. Stop accepting commands. Finish any active gesture, save the expanded bounds, flush settings and hide the window.
2. Stop the presence and foreground workers, the bridge, timers and retries. Release shortcuts and input hooks. Close the socket.
3. Restore owned panel changes and pinning. Unload the KWin script and remove only overlay-owned KWin rules, allowing 5000 ms in total for the KWin part.
4. Close the account after the socket closed, so that a renewed credential is committed.
5. Exit with code 0 once settings are saved, shortcuts are released, the account is closed and desktop cleanup ends. Log a failed desktop restoration. On Linux end the render process, because its regular exit can crash in the NVIDIA driver. Flush the log and dispose of the tray last.

After 12000 ms the process exits anyway and logs "closing before every step finished". When Windows ends the session, the overlay finishes any active gesture and saves bounds and settings before the exit event returns. It also waits for a running save of a renewed token.

## Update policy

- A Prod build asks GitHub for the latest release at its start and every 6 hours. It sends one `HEAD` request to the page `releases/latest` of the repository and reads the version from the redirect. The request holds no data of the player. A failure changes nothing and shows nothing.
- If that version is higher than its own, the status dot changes between its color and red every second, the popup of the dot names the version, and the menu of the arrow offers **Download vX.Y.Z**. It opens that page in the browser. A Dev build never asks.
- GitHub calls only a full release the latest one. A prerelease or a release for one platform does not count.
- The overlay never downloads or installs a package. The player gets the new one.
- A build that starts while another build with the same identity runs asks that one to quit, waits up to 15 s and takes its place. Two builds differ if the bytes of their programs differ. A second start of the same build shows the running overlay.
- On Linux the overlay looks at its own file every 2.5 s, the AppImage or the program of the Debian package. When a new executable file is complete there, it starts it, and the new build takes its place.
- Position, size, theme and all other settings stay, because every quit saves them.

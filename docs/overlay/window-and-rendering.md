# Overlay window and rendering

Rust owns one Tauri 2 window, labelled `overlay`, over Fallout 76 in windowed or borderless windowed mode on Windows and Linux x64. Exclusive fullscreen and exclusive input grabs are not supported. Windows must be version 1903 or later, because the overlay asks it whether the window is snapped. On Linux the window runs on X11 or XWayland. [Lifecycle](game-lifecycle.md) decides when the window shows. See also [settings](../settings/settings-reference.md) and [chat](../chat/chat-functionality.md).

Windows 10, the Game Pass edition, Linux GPUs other than NVIDIA, plain X11, KWin before 6.5, Hyprland, GNOME and Steam Deck are untested and have automated tests only. See the [test systems](../plan/implementation-plan.md#test-systems).

## Surface

Baseline versions are Tauri 2.13.1, tauri-runtime-wry 2.14.0, Tao 0.38.0 and Wry 0.58.2.

- The window starts hidden, unfocused and below topmost. It is transparent, resizable, minimizable and maximizable, with no decorations, shadow or menu bar. Developer tools and the browser accelerator keys (print, find, reload) are off.
- It keeps its taskbar entry, icon and Alt+Tab access. The overlay never sets `WS_EX_TOOLWINDOW`.
- The window shows only after the page reports its first layout and the account state is read.
- html, body, `#root` and the webview are transparent from first paint. The chat root paints the window opacity. The native window opacity is never used.
- The window denies new windows and downloads. It navigates only to its own pages.

| Platform | Setup | Reason |
| --- | --- | --- |
| Windows | The WebView2 runtime version is logged at startup. `no_redirection_bitmap(true)` is set. `DWMWA_BORDER_COLOR` is `DWMWA_COLOR_NONE`, which removes the Windows 11 border. Windows 10 rejects that attribute and the overlay ignores it. | WebView2 accepts only alpha 0 or 255 for `DefaultBackgroundColor`. The page is transparent black and CSS composes partial alpha. Without `no_redirection_bitmap` an opaque surface can show. Runtime 154 renders opaque in dark mode (WebView2Feedback 5752). Tauri reports black regions after style changes or long use (15947, 16341). |
| Linux | The WebKitGTK 4.1 background has alpha 0 on a composited screen, else alpha 1. | Without composition the surface cannot be transparent. |
| Linux, NVIDIA driver | If `/proc/driver/nvidia/version` exists and none of `WEBKIT_FORCE_DMABUF_RENDERER`, `WEBKIT_DMABUF_RENDERER_FORCE_SHM`, `WEBKIT_DISABLE_DMABUF_RENDERER` and `WEBKIT_DISABLE_COMPOSITING_MODE` is set, the overlay sets the first two to `1` before GTK starts. | WebKitGTK 2.50.4 of the AppImage turns its renderer off on NVIDIA, and new text then paints over old text. It cannot create GBM buffers there, so the renderer uses shared memory. With DMA-BUF disabled, transparency is lost or ghosting appears (Tauri 14924). |

When the render process ends, the window ends gestures, keeps their result, ends size requests, expands, restores the normal size limits and discards the input regions. It reloads the page, but not within 5 s of the previous reload. On Windows the exit of the WebView2 browser process quits the overlay. The exit of the GPU process only raises the window.

To free memory, the overlay unloads the page 60 s after the window is hidden while no game runs. The game start or a shown window loads it again. On Linux this ends the render process. On Windows an empty page replaces it and WebView2 gets the low memory target. After an unload and after each load the overlay ignores measurements until the new page subscribes, because the old page can still answer. The relay connection and the state stay in the Rust process.

A page is ready with its first valid measurement. If it is not ready 20 s after a load, it loads again, because a busy computer can need more than 12 s. Each further attempt waits twice as long, up to 80 s. Each load opens the address of the page. A reload would repeat the empty page or an error page on Windows, and do nothing on Linux for a page that ended before it was there.

Under XWayland the webview's GDK window uses discrete scroll events, because the first smooth step can read zero.

The full hide fades through the body opacity, so portals and pseudo-elements fade with the page.

### Appearance

| Value | Rule |
| --- | --- |
| Window opacity | `--tco-chrome-alpha`, 0 to 1, step 0.01, default 0.9. It applies to the chat root background only. Popups and toasts use at least 0.96 and settings panels 0.985, so they stay readable. A soft halo in black, or in white on a light background, keeps the text readable over the game. In the message list it is a filter that the graphics card draws, because text shadows there cost much processor time with each message. |
| Text opacity | `--tco-text-alpha`, 0.3 to 1, step 0.01, default 1. It is independent of the window opacity. |
| Chat scale | CSS `zoom` on the chat root and on the panels of settings and setup: `fontSize / 14`, clamped to 0.5 to 2.5, unset within 0.005 of 1. |
| Scanlines | A static layer above the chat and the panels that takes no input: one black pixel at 60% alpha per three CSS pixels, scaled by the intensity setting (0 to 1, step 0.01, default 0.08). The Vault-Tec green and amber themes add a fixed layer over the chat: one black pixel at 6% alpha per two CSS pixels. Intensity 0 removes both. The first layer is hidden in both collapse modes. |
| Motion | No decorative animation repeats. The unread dot is static. Transitions end at once under the reduced-motion preference. |

## Input routing

Rust owns one policy per window. The first matching state applies. Only successful applications are cached. The webview never supplies an OS handle or a desktop-wide capture rectangle.

| Priority | Condition | Input surface |
| --- | --- | --- |
| 1 | Hidden or minimized | Sampling stops and the regions are discarded. |
| 2 | Settings or onboarding open, or a captured gesture active | Whole client. |
| 3 | Manual click-through | Empty. Insert and Home clear it. |
| 4 | Automatic hover | Union of the visible UI rectangles, or empty without a valid report. Not while the window is fully hidden. |
| 5 | Game has the foreground on the output of the overlay, overlay not focused, 800 ms focus guard not running | Empty. |
| 6 | Otherwise | Whole client. A collapsed window gets the client clipped to the strip height. A fully hidden window keeps the whole client, so that the pointer wakes it anywhere in its place. |

- Each active show starts the focus guard for 800 ms.
- On Linux without foreground detection, a running game counts as having the foreground.
- On Linux a window without a class is not the game. KWin shows X11 programs such a window while a Wayland window is active.
- On Linux a game on another output never makes the overlay click-through. On an unknown output it counts as on the same one. On Windows only the foreground decides.
- Manual click-through also makes the window not focusable, so a click or Alt+Tab cannot focus it. Manual click-through and automatic hover replace each other. Both are off by default. Turning manual click-through on shows a notice with the key that turns it off, or points to the tray menu when no key works. Without the game no key works while a tray icon exists, and only the chat key without one. Turning it off shows "Click-through off.". While it is on, the header shows "Click-through" with that key, also in the collapsed strip. A narrow window leaves out the key.
- Turning manual click-through off while the game has the foreground activates the overlay. Turning it on while the overlay is focused starts the return to the game.

The page reports the chat root and each open popup, menu and picker, clipped to the viewport and, while collapsed, to the strip height.

- A report carries the layout generation and viewport size. The page sends a changed report at most once per animation frame, also after scroll, zoom and transitions, or after 100 ms if the page draws no frame.
- Rust rejects a stale generation or a nonfinite, empty or out-of-viewport rectangle, and asks for a new report. On Linux the page has no size before the first map and reports again after it.
- Rust scales by client extent divided by viewport extent and rounds outward.

| Adapter | Mechanism |
| --- | --- |
| Windows | Whole and empty set `WS_EX_TRANSPARENT` through `set_ignore_cursor_events`. In hover mode a worker reads `GetCursorPos`, converts with `ScreenToClient` and tests the cached physical rectangles every 8 ms. It posts to the window only for the first sample and at a boundary crossing, and only then the ignore style changes. No sample causes IPC. Entering the strip wakes the chat. A click within one interval of a crossing can reach the game and is never replayed. |
| X11 and XWayland | After realization the overlay calls GDK `input_shape_combine_region` on the GTK thread: null for whole, an empty region for empty, otherwise the rectangles in window coordinates rounded outward by the scale factor. It updates once per changed layout and does not poll. |

## Visibility, activation and stacking

[Lifecycle](game-lifecycle.md) applies eligibility before every automatic presentation. The window never polls to trigger an activation.

| Show | Used for | Effect |
| --- | --- | --- |
| Passive | Automatic show, an eligible mention on a hidden window, Delete while the game runs, jumps to Clan or Global | Restores a minimized window, shows it without activation and raises it. DOM input keeps its state. |
| Active | Tray Show, second launch, Delete while no game runs | Passive steps, then activation. |
| Interactive | Opening Settings or onboarding | Active steps, and clears manual click-through. |
| Composer | Insert, channel navigation | Interactive steps, then focus on the composer, or on the search field of the whisper inbox. |

Each show except Passive cancels a pending return to the game, starts the focus guard, expands the window and restores the input surface. No activation happens while manual click-through makes the window not focusable. The Settings key closes Settings that are already shown.

The visible overlay stays above other windows: `HWND_TOPMOST` on Windows, GTK keep-above on Linux. The coordinator samples the foreground every 50 ms for at most 4 s to decide each activation: activated, denied, timed out or superseded. A denied activation shows "Could not take keyboard focus. Click the overlay." On Windows a failed `SetForegroundWindow` also requests user attention. The overlay never attaches thread input, never changes the foreground timeout and never synthesizes keys.

### Windows

Tao declares PerMonitorV2 before the window exists. The overlay never calls `ClipCursor`.

- Tao ends each style change of a visible window with an activating `ShowWindow`, and keeps its own visible flag that it applies at the next style change. Every change therefore runs under a guard: a window subclass adds `SWP_NOACTIVATE` to `WM_WINDOWPOSCHANGING`. The guard also corrects Tao's minimized flag, which Tao misses when the shell minimizes or restores the window. A stale flag makes Tao write styles that leave a minimized window unrestorable.
- Only the Win32 adapter calls the Tauri window methods for visibility, minimize, restore, maximize, topmost, `WS_EX_TRANSPARENT`, `WS_EX_LAYERED` and activation, inside the guard. Nobody shows or hides the window handle directly. Nobody calls the window method `set_focus`, because Tao can send a synthetic Alt key.
- A passive show calls `set_focusable(false)`, `show`, `unminimize` if minimized, and restores `set_focusable` last. In another order Tao shows a hidden window, hides it and shows it again.
- Raise: `SetWindowPos(HWND_TOPMOST, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE)`, because Tao skips a repeated topmost request. It does not run during a native move or resize.
- While the window is visible and not minimized, an out-of-context `SetWinEventHook` for `EVENT_SYSTEM_FOREGROUND` runs on the main thread. A raise follows 50 ms after each foreground change, restore, completed move or resize, finished page load and exit of the WebView2 GPU process. A burst makes one raise.
- The foreground owner is the root window of `GetForegroundWindow`, identified by process ID. The overlay's own ID is Overlay. `Fallout76.exe` and `Project76_GamePass.exe` are Game. An unchanged window is identified again every 1 s.

**Chat key**

1. Cancel a pending return, clear manual click-through, start the focus guard, expand, restore input and raise with a passive show.
2. In the same step, before any await or webview round trip, call `SetForegroundWindow` and check that the overlay owns the foreground.
3. Call `Webview::set_focus` on the child webview and start the composer focus attempts.

**Return to game**

1. It needs a running game and a focused overlay. Otherwise a requested hide completes at once. Cancel the composer attempts, blur the composer now and after 100 ms, and start a 3000 ms deadline.
2. Revalidate the foreground and the main window of the game. Restore the game with `SW_RESTORE` only if it is minimized. Call `SetForegroundWindow` before any blur or hide. Refuse unless the overlay owns the foreground or the game has it already.
3. An explicit hide hides at once and does not wait, also after a failed validation. The return stops on a denial, another application, a new activation, the exit of the game or the deadline. It never retries in a loop.

Escape without modifiers outside a panel blurs the focused element and requests the return. A send that returns focus requests it too, as the [settings](../settings/settings-reference.md) describe.

### Linux

- Wayland needs XWayland and `DISPLAY`. Without `DISPLAY` the backend is unavailable. Before GTK or any other thread starts, the process sets `GDK_BACKEND=x11`, also over a user value. Programs that the overlay starts get the original values and the desktop and session variables.
- The window sticks to all workspaces. `set_focus_on_map(false)` makes every map passive. Tauri's window focus and cursor-ignore calls are never used on Linux.
- To show a minimized window passively, hide it first and map it again, because window managers may focus a restored window. Before each map or unmap wait up to 200 ms until `WM_STATE` shows that the window manager handled the previous one. Otherwise KWin can leave the window visible but unmanaged, without focus or stacking. A hide remembers the position and sets it again, because window managers place a window anew on each map.
- Each activation sends `_NET_ACTIVE_WINDOW` to the root window with source 2 and the current X server time. The target must show in the root property within 500 ms.
- Keep-above and a raise apply on each map and restore. A heartbeat raises the visible window every 3 s unless it is minimized or a pointer button is pressed. It stops when the window is hidden. It does not run on KWin Wayland, where the [script](#kwin-fullscreen-script) or the [rule](#kwin-window-rule) keeps the order.
- The overlay's own window is read from the X11 root property. For other windows a helper reads the class of the active window: `kdotool` then `xdotool` on KWin Wayland, `xdotool` then `kdotool` on X11, `hyprctl activewindow -j` on Hyprland. The sampler runs on a worker every 300 ms with a 500 ms limit per call. Three crashes in a row drop a helper. Without a helper the overlay logs that the active window is unknown and runs without foreground detection. GNOME and Gamescope have no helper.

**Chat key**

1. Cancel a pending return, clear manual click-through, start the guard, expand, restore input, map and raise.
2. Request the activation of the overlay. The player can click if it is denied.
3. Focus the webview and start the composer focus attempts.

**Return to game**

1. It needs a running game and the active overlay. Otherwise a requested hide completes at once. Cancel the composer attempts and blur the composer now and after 100 ms.
2. Revalidate the game window and the active overlay. Send and flush the game activation request before the unmap.
3. An explicit hide unmaps at once, also on failure. The return stops on another application, a new activation, the exit of the game or a 500 ms deadline.

### Linux desktops

`XDG_CURRENT_DESKTOP` (else `XDG_SESSION_DESKTOP`), split at colons, and the session variables select the desktop. Wayland means `XDG_SESSION_TYPE=wayland` or a set `WAYLAND_DISPLAY`.

| Desktop | Detected when | Behavior |
| --- | --- | --- |
| Gamescope | `gamescope` in the desktop name, or `GAMESCOPE_WAYLAND_DISPLAY` set | Not supported, including Steam Deck game mode and nested Gamescope sessions. Steam Deck Desktop Mode is supported and untested. The player gets the one-time warning "The game holds the mouse. Use borderless windowed mode." See [lifecycle](game-lifecycle.md). |
| Hyprland | `HYPRLAND_INSTANCE_SIGNATURE` set | The [pin](#hyprland-pin). |
| X11 | Not Wayland | Ordinary keep-above and the 3 s heartbeat. No compositor changes. Input shapes need composition. |
| KWin Wayland | KDE or Plasma, Wayland | The [fullscreen script](#kwin-fullscreen-script). If KWin has no window constraints, the [window rule](#kwin-window-rule). |
| Other Wayland, such as GNOME | Everything else | XWayland with ordinary stacking. No managed elevation. The player plays windowed or on a second display. |

- The constant `text-chat-overlay` is the WM_CLASS instance and class. Game detection, the KWin script and rule and Hyprland use it. It never matches the old overlay. The overlay sets it with `gdk::property_change` on each realization of the GTK window, before the first map.
- Game classes are `Fallout76`, `Project76_GamePass` (each with an optional `.exe`) and `steam_app_1151340`. Classes compare without regard to case.
- The game window is the largest managed X11 window of those classes. The game output is the monitor that holds its origin. The overlay output is the monitor with the greatest overlap. The outputs are shared if both are the same monitor. A pending, unknown, ambiguous or failed probe withdraws special stacking, and obsolete results are ignored. The KWin script compares outputs itself without a probe.
- The shared output is recomputed when the game starts or exits, when a monitor changes, when the overlay finishes a move, and when the game window position differs at a [presence sample](game-lifecycle.md#sampling-budget). It is computed once for KWin and Hyprland, and an unknown output clears the wanted stacking.
- A worker applies the latest stacking target one step at a time and retries a failure after 2.5, 5, 10, 30 and 60 s. A new target or game launch restarts the retries. After the last failure the overlay keeps ordinary stacking and shows once per run the notice "Chat behind the game": "The game can cover the chat. Add a window rule to your desktop that keeps the chat above other windows. The Linux ZIP file contains one for KDE."

#### KWin fullscreen script

KWin 6.5 and later have `workspace.constrain(below, above)`. The script keeps the taskbar entry and controls of the game.

1. After each map of the overlay, write the bundled script to a private file (mode 0600) in the runtime directory. The file begins with the process ID, the window class and a unique script name. Call `org.kde.kwin.Scripting.loadScript` at `/Scripting`, call `run` on `/Scripting/Script<id>` and delete the file.
2. The script matches the overlay by process ID and class. It keeps each fullscreen window on the overlay's output below the overlay, only while the overlay is keep-above and neither window is hidden or minimized. It removes the constraint when any condition ends.
3. The overlay unloads the script on unmap and on Quit, and finishes an unload before the next load. The script unloads itself when the overlay window closes, when it finds no overlay within 3000 ms and when `workspace.constrain` is missing.
4. After `run`, call `isScriptLoaded`. On the first load poll for 500 ms, because KWin removes a self-unloaded script only after its next event loop turn. If the script is gone while the overlay is still in the same map, use the window rule until the next launch. After an unmap wait for the next map instead.
5. Send all calls to the bus owner found at the start, so a restarted KWin never receives an old ID. A load or unload takes at most 3000 ms. Never start KWin through D-Bus. Refuse a script ID whose object existed before the load, because KWin can reuse IDs.

#### KWin window rule

The rule is wanted while the game runs and shares the overlay's output, whether or not the overlay is visible. The overlay edits `kwinrulesrc` with `kreadconfig6` and `kwriteconfig6`, keeps unrelated groups, their order and the `General` entries, adds the group `text-chat-overlay-keepabove`, updates the count and calls `org.kde.KWin /KWin reconfigure`. When unwanted it removes only that group and its list entry.

The group holds `Description`, `wmclass=text-chat-overlay`, `wmclassmatch=2`, `wmclasscomplete=false`, `above=true`, `aboverule=3`, `layer=overlay` and `layerrule=2`. Game rules stay untouched.

- Applying and removing take at most 8 s each. Changes are serialized, only the latest wanted state applies, and the file is read back. Startup removes a stale group.
- Quit cleanup has one 5 s deadline. It removes the rule before it unloads the script, because the script also ends with the window.
- `text-chat-overlay-keepabove.kwinrule` is for KWin before 6.5. **Guide and licenses** at the end of the settings opens its folder. Both Linux packages also hold it under `/usr/share/<package>/`. The player imports it in System Settings, Window Management, Window Rules. It applies, whether or not the game runs, until the player deletes it there.

#### Hyprland pin

`hyprctl clients -j` must list exactly one client with the overlay's process ID, the class `text-chat-overlay` and a hexadecimal address (`0x` and digits). The pin is wanted while the game runs on the overlay's output and the overlay is mapped. It needs a floating XWayland client and a reported pin state. Then:

1. Run `hyprctl dispatch pin address:ADDRESS`, which toggles the pin.
2. If the state did not change as wanted, run `hl.dsp.window.pin({ action = "enable", window = "address:ADDRESS" })` (`"disable"` to unpin), for a Lua configuration.

Each call takes at most 2 s, and the client is read again after each. If the state still differs, the pin fails. The pin ends with the window. Quit and an unwanted state unpin.

#### Plasma panels

The setting `kdePanelHideInGame` is off by default. While it is on, the game runs, and the overlay is visible and not minimized, every unlocked Plasma panel is set to auto-hide. This applies only in a Plasma session that is not nested.

- The overlay calls `org.kde.PlasmaShell.evaluateScript` at `/PlasmaShell` of `org.kde.plasmashell` with a 6 s limit.
- `panel-recovery.json` in the profile holds the original modes (`none`, `autohide`, `dodgewindows`, `windowsgobelow`) by panel ID. It exists exactly while originals wait for restoration, is at most 64 KiB and is written before any change. Temporary values never replace an existing record. Panels that already auto-hide are not recorded.
- The overlay restores the panels when the condition ends, the setting turns off, on exit, on Quit and at startup. It deletes the record after each panel reports its original mode. A failed restore keeps the record and retries with the stacking delays. Quit waits at most 6 s.

### Proton cursor lock

On a Wayland session the overlay inspects the Proton prefix when the game exits. It reads `steamapps/compatdata/1151340/pfx/user.reg` in each Steam library that the [shared Steam discovery](../auth/auth-and-token-storage.md#locate-the-file) finds, including Flatpak Steam. It reads only `GrabFullscreen` and `GrabPointer` in `Software\Wine\X11 Driver`, accepts `Y` or `y`, and reads at most 64 MiB.

- Without a readable prefix the prompt stays pending. After a read, `cursorLockPrompted` is set, also if both values are enabled, and the prompt does not return. A missing or disabled value shows the notice "Select Fix FO76 cursor lock (Wayland) in the tray menu to fix mouse capture." Only selecting the notification or the Linux tray entry starts the repair.
- The repair prefers `protontricks` on `PATH`, then `flatpak run com.github.Matoking.protontricks`. It runs on a worker. Before each step it checks that the game is not running. It runs the two fixed argument sequences in order, stops at a failure, and allows 120 s per step. No text from the renderer enters these commands. The overlay never changes game files.

```text
1151340 grabfullscreen=y
-c 'wine reg add "HKCU\Software\Wine\X11 Driver" /v GrabPointer /t REG_SZ /d Y /f && wineserver -w' 1151340
```

| Result | Notice |
| --- | --- |
| Applied | The cursor lock fix is applied. Start Fallout 76 again. |
| Game running | Close Fallout 76 first, then try again. |
| No protontricks | Install protontricks first, then try again. |
| No prefix | Start Fallout 76 once through Steam, then try again. |
| Partial (the second step failed, so the first value may be written) | Only a part of the fix is applied. Try again. |
| Failed | The fix failed. Your game files are unchanged. |

## Geometry and collapse

Settings keep desktop logical bounds. The overlay selects monitors by physical rectangles and converts with monitor-relative offsets. It never scales a global desktop origin by one factor, and it rounds only the final rectangle.

- The default size is 520 × 500. The minimum is 320 × 280, capped to the work area. Expansion releases the maximum size.
- The first placement uses the monitor nearest to the saved origin, else the primary monitor. Without a saved position the window starts 60 from the left edge of the work area, in the middle of its height, because the in-game chat shows its verification code at the top left. Negative origins stay. The whole rectangle is clamped into the work area.
- On a display change (topology, work area or scale) the overlay reconciles the work area and size once and invalidates the old input regions. During a native move the change applies at its end. A captured gesture ends. The overlay ignores reports with identical display geometry. On a hot unplug the window fits its ordinary bounds into the nearest surviving work area using the display of those bounds. If the surviving area cannot hold them, the saved bounds stay until the player moves or resizes the window, and they return with their display.
- For 500 ms after an owned placement or after the window appears, ordinary bounds that differ from the requested ones are ignored, then the bounds are read once. The bounds of a hidden window are never read. The same read follows any captured gesture that issued a placement, including one that returned to its starting bounds. The position applies first, then the size.
- A move or resize saves after 400 ms of quiet. The saved size changes only if a dimension differs by more than 2 logical pixels. Minimized, maximized and snapped geometry is never saved. Quit saves the expanded size, also during an animation.
- An open panel never changes the size or position of the window. The panel fits into it and scrolls.
- A preset with a geometry restores x, y, width and height, clamped to the nearest work area, and is saved.
- Reset position and size in the tray places the default size in the center of the work area of the present monitor, saves it and shows the window. Other settings stay.
- A numeric size request from the appearance settings is validated on both sides. Rust places the clamped size and finishes at the first matching resize or after a 250 ms readback. It reports the observed size or a failure, never an unobserved size. It fails while the window is minimized, maximized or snapped.

### Moving and resizing

- A panel (setup, account or settings) opens as a popover over the chat, which keeps its full size. It is as high as its content, at most the window height less 6 px at the top and bottom.
- An open panel does not lock the overlay. Only the panel itself takes the pointer. The chat around it stays usable: its header moves the window, and its tabs and composer work. Escape in the chat returns to the game, elsewhere it closes the panel.
- A gesture starts from any `data-drag` area. Controls, links, inputs and `data-no-drag` areas never start one. Windows uses `start_dragging` and keeps native Snap. A double click on a drag area toggles maximize. On Linux the gesture is captured.
- A collapsed strip expands before a gesture anchors. During the gesture the logical size is fixed and the destination scale converts it. Idle collapse is off until the release.
- A drag of a maximized or snapped window restores its ordinary size after 4 logical pixels of travel.
- In a captured gesture the page captures the primary pointer and reports a move at most once per animation frame. Rust then reads the pointer position from the system and places the window. The page sends no position, because WebKitGTK reports wrong screen positions while the window moves.
- A resize is captured on both systems. The page draws eight handles above the chat and the panels: edges of 6 px, 4 px at the top, bottom corners of 18 px and top corners of 8 px. The bottom right corner shows a grip. The handles are off while the window is collapsed. A resize holds the opposite edges fixed. The moved edges stop at the work area of the monitor. A resize of a maximized or snapped window starts at its current size. Its first step ends the maximized or snapped state, so the new size is saved. Windows keeps a window snapped through every `SetWindowPos`, so each placement of a visible snapped window first calls `SetWindowPlacement` with its present rectangle.
- The 4 to 5 px resize borders of Tauri hide the pointer from the page. The overlay disconnects their handlers on Linux and destroys their child window on Windows. A native resize under KWin 6.8 also ends after its first step.
- A captured gesture ends at release, cancellation, lost pointer capture, blur, Hide, minimize or Quit. Rust also ends it 500 ms after it sees no pressed button. Once the gesture ends, Rust stops polling for the release.
- After a gesture the window reasserts topmost, updates its output and debounces the save.

### Collapse and wake

Collapse is off by default (`fadeWhenIdle`). The idle time is `idleCollapseSeconds`, 5 to 120, default 25. The page ticks every 1 s and Rust owns the geometry.

| Phase | Rule |
| --- | --- |
| Idle | The timer resets on mouse movement to a new screen position, press, key, wheel, a visible show, channel navigation, and an active message or mention. Typing, open popups and menus, settings, onboarding, blocking setup and movement keep it reset. |
| Allowed | Rust collapses only a visible, expanded window that is not minimized, maximized or snapped, not in a gesture, size request or panel, and taller than the strip. |
| Measure | The strip ends with the line below the channel row: the bottom of the row minus the top of the chat root, in visual pixels, including a visible child that hangs below the row by up to 8 px, rounded up. A probe detects whether the browser reports rectangles after CSS zoom. A measurement from 12 to 160 is used, any other becomes 62. Rust converts it with the ratio of window width to viewport width, because a text scale of the desktop makes page pixels larger than window pixels. The full hide reports 1 and has no strip. |
| Hide | The `tabs` mode clips the body below the strip and fades the content after it. The `full` mode fades the entire body. Both take 240 ms with `ease`. On the next animation frame the page awaits the matching `body` transitions with `Promise.allSettled`. Without a transition it completes at once. A superseded generation never shrinks the window. |
| Native shrink | Rust keeps the expanded height, lowers the minimum to 320 × the strip height, freezes the maximum width and sets the strip height in one step at the current origin. The clipped page already shows nothing below the strip. In the full hide the window keeps its size and only the page is invisible. |
| Expand | Rust releases the maximum, restores the remembered height (at least 280, default 500) in one step and then the normal minimum. If the desktop moved the strip to a place without room for the whole window, the window moves into the work area and saves its adjusted position. The page waits until the window has grown, at most 260 ms, and then removes the clip over 240 ms. The chat keeps its expanded height while the window is a strip, so its layout and scroll position do not change. |
| Wake | Interaction, an active message, a mention, a show, a focus request and a change of view expand the window. A mention that needs a show shows the window passively. |
| Recovery | A resize of a collapsed window that the overlay did not cause is debounced for 60 ms and ignored within 550 ms of a transition. The page then resets the scroll offsets of host and document, measures again and restores the constraints. It does not replace the expanded snapshot. |
| Focus | The page tries to focus the composer at 0, 16, 50, 150, 300 and 600 ms. It stops on success, an open panel, a newer request or a blur request. The caret goes to the end of the text. The feed scrolls to the newest message at 16, 120 and 350 ms. After a reload, a window that has focus and an unfocused body tries again at 800 ms. |

After a `focus` request the content shows at once, without waiting for the native window.

Before the chat mounts, and on error screens, a draggable strip shows a status text and the buttons Settings, Minimize and Quit. A native close request hides the overlay, and so does the header Close button.

## Platform boundary

Windows and X11 implement `OverlayWindow`. Handles stay private. GTK and webview operations run on their UI thread. The coordinator owns the deadlines and drops stale snapshots before it applies them.

```rust
trait OverlayWindow {
    fn show_passive(&self) -> Result<(), WindowError>;
    fn hide(&self) -> Result<(), WindowError>;
    fn minimize(&self) -> Result<(), WindowError>;
    fn restore(&self) -> Result<(), WindowError>;
    fn toggle_maximize(&self) -> Result<(), WindowError>;
    fn set_topmost(&self, enabled: bool) -> Result<(), WindowError>;
    fn set_focusable(&self, enabled: bool) -> Result<(), WindowError>;
    fn activate(&self, target: Target) -> Result<(), WindowError>;
    fn apply(&self, surface: InputSurface) -> Result<(), WindowError>;
}
trait ForegroundSampler: Send {
    fn sample(&mut self) -> Result<Owner, WindowError>;
}
trait OutputStacking {
    fn reconcile(&self, wanted: bool) -> Result<AppliedState, WindowError>;
}
```

`InputSurface` is empty, whole or regions. `activate` returns once the request is dispatched. The coordinator decides activated, denied, expired or superseded from later foreground samples. A Windows activation of the overlay has no wait: a sample that does not show the overlay is a denial. `ForegroundSampler` runs on a worker because its Linux helpers can block for 500 ms. KWin and Hyprland return verified stacking state. OS errors propagate.

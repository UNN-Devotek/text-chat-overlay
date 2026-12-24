# Overlay window and rendering

Rust owns one Tauri 2 chat window over composited borderless windowed Fallout 76 on Windows and Linux x64. Support requires the feasibility tests below. See [lifecycle](game-lifecycle.md), [settings](../settings/settings-reference.md) and [chat](../chat/chat-functionality.md).

## Surface contract

Baseline versions are Tauri 2.13.1, tauri-runtime-wry 2.14.0, Tao 0.38.0 and Wry 0.58.2.

- After platform initialization create the window hidden. Map after layout acknowledgement and input setup.
- Keep html, body, root and webview transparent from first paint. Only panels paint backgrounds at WIN-035 alpha.
- Reset temporary constraints on reload. Suppress the menu bar and deny new windows. Disable the browser keys of WebView2, such as print, find and reload.

| Platform | Required setup | Evidence and failure handling |
| --- | --- | --- |
| Windows | Log the WebView2 runtime version at startup. Use transparent black for DefaultBackgroundColor (alpha 0 or 255 only). Compose partial alpha in CSS. Set `no_redirection_bitmap(true)` so that no opaque window surface can flash through. Set DWMWA_BORDER_COLOR to DWMWA_COLOR_NONE to remove the Windows 11 border. | Issue 5752 reports opaque output on runtime 154 in dark mode. Issues 15947 and 16341 report black regions after style changes or prolonged use. |
| Linux | Verify RGBA visual and app-paintable GTK 3 parent before realization, composition and transparent WebKitGTK 4.1 background. | An opaque page masks the background. Without composition use a normal opaque window. |
| NVIDIA or blank Linux surface | With the NVIDIA driver (`/proc/driver/nvidia/version` exists) default to WEBKIT_FORCE_DMABUF_RENDERER=1 and WEBKIT_DMABUF_RENDERER_FORCE_SHM=1. WebKitGTK 2.50.4 of the AppImage turns its renderer off on NVIDIA, and new text then appears over old text. WebKitGTK cannot create GBM buffers there. Compare this with separate runs of WEBKIT_DISABLE_DMABUF_RENDERER=1, WEBKIT_DISABLE_COMPOSITING_MODE=1 and no switch. Also test both disable switches together. | Issue 14924 reports lost transparency or ghosting with DMA-BUF disabled. Limit switches to the overlay before GTK startup. Preserve user overrides. |

Reload when the render process ends. Wait until 5 s after the previous reload. On XWayland, enable discrete scroll events and disable smooth ones on the webview’s GDK window. The first smooth step can read zero.

Full fade must include portals and pseudo-elements through body opacity. Transparent pixels do not determine input routing.

## Input routing

Rust must own one policy per window. Apply the first matching state. Cache successful applications only. A webview must never supply an OS handle or a desktop-wide capture rectangle.

| Priority | Condition | Input surface |
| --- | --- | --- |
| 1 | Hidden, minimized or destroyed | Stop sampling and discard regions. |
| 2 | Settings or onboarding open, or active captured gesture | Whole client until last close, release, cancellation or lost capture. |
| 3 | Manual ignore | Empty. Insert and Home clear it. |
| 4 | Automatic hover | Union of visible UI rectangles. Full hide retains only the wake strip. |
| 5 | Game foreground and overlay blurred outside the guard | Empty. |
| 6 | Otherwise | Client clipped to visible height, or wake strip for full hide. |

Manual ignore must also block focus. A game may hold the pointer until the overlay gains focus.

- Turning ignore off with the game in front activates the overlay.
- Turning it on with the overlay focused starts the return to the game.

- Send short lists of clipped CSS rectangles for the entire host (even clear), bar, open portals and active handles.
- Include generation and viewport size. Send layout changes including scroll, zoom and transitions at most once per frame.
- Reject stale, nonfinite or invalid lists. On missing layout pass through and request a snapshot.
- Scale once by client extent divided by viewport extent. Round outward.

| Adapter | Mechanism | Proposed budget under game load |
| --- | --- | --- |
| Windows | In visible hover mode only, convert GetCursorPos with ScreenToClient. Test cached physical rectangles locally. Change ignore styles only on boundary crossings. Wake once on strip entry. | Sample every 8 ms, ≤125/s, no per-sample IPC. Crossing to applied state p99 ≤16 ms. Immediate clicks can miss. Never replay them. |
| X11 and XWayland | After realization use only GDK input_shape_combine_region on the GTK thread. Supply a Cairo region in window coordinates or null for default. Verify resize and remap. | One update per changed layout, no polling. Layout to effective shape p99 ≤33 ms at 60 Hz. |

## Visibility, activation and stacking

Apply lifecycle eligibility before automatic presentation. Never poll to trigger activation.

Use [LIFE-014–016](game-lifecycle.md) for foreground sampling, fallback and focus thresholds. Windows tracks foreground HWND and PID. The reference refreshes unchanged ownership every 1 s.

- Linux gates visibility only with detection and confirmed shared output. Accept game, overlay or unreadable foreground. When a game starts, the first foreground sample alone decides. Until then the overlay stays visible. Without detection use game presence for mouse policy.
- Windows keeps the visible overlay above other apps.

### Windows

Declare PerMonitorV2 before HWND creation. Preserve WS_EX_APPWINDOW and native resize. Verify restored placement. Never call ClipCursor.

- Guard visible style changes against Tao’s activating ShowWindow(SW_SHOW). Temporarily subclass the window to add SWP_NOACTIVATE to WM_WINDOWPOSCHANGING.
- Within one guard call `set_focusable(false)`, `show`, `unminimize` if minimized, then restore `set_focusable`. In the other order Tao shows a hidden window, hides it and shows it again.

- Raise with SetWindowPos(HWND_TOPMOST, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE). Tao skips repeated topmost requests.
- Only while visible, install an out-of-context SetWinEventHook for EVENT_SYSTEM_FOREGROUND on the main thread.

**Chat key**

1. In the global shortcut callback cancel pending return, clear userHidden and manual ignore, start the focus guard, expand, restore input and raise using passive presentation.
2. Call SetForegroundWindow synchronously before any async work or webview round trip. Check the foreground root HWND. On refusal request attention and allow click or Alt+Tab. Never change the foreground timeout or synthesize keys.
3. Call `Webview::set_focus` on the child webview, verify keyboard focus and run the composer retries. Check that the game released the cursor.

**Return to game**

1. Require a running game and focused overlay. Otherwise complete any requested hide immediately and stop. Start a 3000 ms deadline, cancel composer retries and request DOM composer blur now and after 100 ms unless superseded.
2. Revalidate foreground and the main HWND of Fallout76.exe or Project76_GamePass.exe. Restore with SW_RESTORE only if minimized. Call SetForegroundWindow before any native blur or hide.
3. On explicit hide, hide immediately without waiting for success, including on validation failure. Verify game foreground and cursor lock. Stop on denial, another app, new activation, game exit or deadline. Never retry in a loop.

### Linux

- Wayland requires XWayland and DISPLAY. Otherwise report backend unavailable. Set GDK_BACKEND=x11 before GTK or other threads, also over a value of the user. Start other programs with the original value. Preserve desktop and session identity.
- Map passively with GTK set_focus_on_map(false). To show a minimized window passively, hide it first and map it again, because window managers may focus a restored window. Before each map or unmap wait up to 200 ms until `WM_STATE` shows that the window manager handled the last one. Otherwise KWin can leave the window visible but unmanaged, without focus or stacking. Never use Tauri window focus or cursor-ignore calls on Linux.
- For either activation send `_NET_ACTIVE_WINDOW` to root with source 2 and current X server timestamp. Verify target XID via root property within 500 ms.

**Chat key**

1. Cancel pending return, clear userHidden and manual ignore, start the guard, expand, restore input, map and raise.
2. Request overlay activation. On failed readback report refusal and allow a click.
3. Focus the webview and run composer retries. Verify cursor release and reachability.

**Return to game**

1. Require a running game and active overlay. Otherwise complete any requested hide immediately and stop. Cancel composer retries and blur the DOM composer now and after 100 ms unless superseded.
2. Revalidate the game XID and active overlay. Send and flush the game activation request before unmapping.
3. On explicit hide unmap immediately even on failure. Check readback and game cursor lock. Stop on another app, new activation, exit or the 500 ms deadline.

### Linux desktops

- Use one class constant for detection, manual and managed rules and Hyprland. Proposed WM_CLASS instance and class are text-chat-overlay. Never match the old overlay.
- After hidden GTK realization, set WM_CLASS via `gdk::property_change` before first map. Repeat on native recreation.
- Check xprop and compositor class per package. If overwritten, set GDK program class and GLib program name before window creation and retest.

- Probe Fallout76, Project76_GamePass or steam_app_1151340 geometry within 2 s. The KWin script compares outputs itself without probing.
- Compare game-origin output to greatest overlay intersection in common coordinates. Resolve compositor output identities before comparing scaled XWayland and native geometry.
- Withdraw special stacking on pending, unknown, ambiguous or failed probes. Ignore obsolete results.
- Subscribe to monitor and overlay move completion events. Compare the game window position with each [presence sample](game-lifecycle.md#sampling-budget). Reconcile on launch, game exit and shutdown.

| Desktop | Required behavior |
| --- | --- |
| KWin Wayland | Run the [fullscreen script](#kwin-fullscreen-script). If KWin has no window constraints, use the [window rule](#kwin-window-rule). |
| Hyprland | Read hyprctl clients -j. Require matching class and PID, unique hexadecimal address, floating client and known pin state. On mismatch use `hyprctl dispatch pin address:ADDRESS`. If the pin does not change, use `hl.dsp.window.pin({ action = "enable", window = "address:ADDRESS" })`, or `"disable"` to unpin, for a Lua configuration. Limit calls to 2 s. Verify client and state or stop and show the manual window rule. |
| X11 | Use ordinary keep-above, workspace request and heartbeat. Validate compositor and input-shape availability. No KWin Wayland edits. |
| GNOME Wayland and others | No managed elevation. The reference suggests PROTON_NO_WM_DECORATION=1 %command% outside KDE. Effect is **Unverified**. Do not change launch options automatically. |
| Gamescope | Steam Deck game mode and any nested Gamescope session are unsupported. Steam Deck Desktop Mode is supported but untested. |

#### KWin fullscreen script

KWin 6.5+ supports `workspace.constrain(below, above)`. Preserve taskbar entry and controls.

1. After each map of the overlay write the bundled script to a private file, preceded by the process ID, the window class and a unique script name. Call `org.kde.kwin.Scripting.loadScript` at `/Scripting`, call `run` on `/Scripting/Script<id>`, then delete the file.
2. Match by process ID and class. Keep fullscreen windows on its output below it only while the overlay is keep-above and neither window is hidden or minimized. Remove the constraint when any condition ends.
3. Unload the script on unmap and on Quit. Finish unloading before the next load. Self-unload when the overlay window closes, when it finds no overlay within 3000 ms and when `workspace.constrain` is missing.
4. After `run`, call `isScriptLoaded`. On the first load poll it for 500 ms, because KWin removes the script asynchronously. If the script is gone while the overlay is still in the same map, use the window rule until the next launch. After an unmap wait for the next map instead.
5. Send all calls to the bus owner found at the start, so that a restarted KWin never receives an old ID. Limit each load or unload to 3000 ms in total and never start KWin through D-Bus. Refuse a script ID whose object existed before the load, because KWin can reuse IDs.

#### KWin window rule

Desired rule equals game running AND confirmed same output, independent of overlay visibility. Use kreadconfig6 and kwriteconfig6 with kwinrulesrc. Preserve unrelated groups, ordering and General/rules entries. Add one owned text-chat-overlay-keepabove group, update count, then call org.kde.KWin /KWin reconfigure over D-Bus. Remove only that group and list entry when undesired. Reconcile stale state at startup and remove on quit.

Set wmclass=text-chat-overlay, wmclassmatch=2, wmclasscomplete=false, above=true, aboverule=3, layer=overlay and layerrule=2. Test unintended matches, live reconfiguration and layer priority. Leave game rules untouched.

Bound apply and removal to 8 s each and quit cleanup to 5 s. The cleanup shares one deadline and removes the rule before it unloads the script, because the script also ends with the window. Serialize mutations, coalesce to latest desired state and verify readback. Retry after 2.5, 5, 10, 30 and 60 s. Cancel on target change. After the last failure retain ordinary stacking and offer manual import. Retry on the next game launch or output change.

#### Plasma panels

For optional panel hiding, use org.kde.plasmashell at /PlasmaShell with org.kde.PlasmaShell.evaluateScript and a 6 s timeout. In `panel-recovery.json` persist original none, autohide, dodgewindows or windowsgobelow values by panel ID before mutation. Never overwrite a pending restore snapshot with temporary values. Skip locked panels. Treat rule cleanup and panel restoration independently.

### Proton cursor lock

On Wayland game exit inspect `steamapps/compatdata/1151340/pfx/user.reg` in each library found by the [shared Steam discovery](../auth/auth-and-token-storage.md#locate-the-file), including Flatpak Steam. Read only GrabFullscreen and GrabPointer in Software\Wine\X11 Driver. Accept Y or y. Leave the prompt pending without a prefix. Once inspected, mark prompted even if both values are enabled. Only the user selecting the notification or Linux tray repair may start changes.

Prefer protontricks on PATH, then flatpak run com.github.Matoking.protontricks. Recheck game absence, run the following fixed argument sequences in order and stop on failure. Each has a 120 s timeout. No renderer strings may enter these commands.

```text
1151340 grabfullscreen=y
-c 'wine reg add "HKCU\Software\Wine\X11 Driver" /v GrabPointer /t REG_SZ /d Y /f && wineserver -w' 1151340
```

Report fo76-running, no-protontricks, no-prefix, error or applied. If the second operation fails, report possible partial application. Verify persistence after Wine flush and test after relaunch. Effectiveness for a given Proton version is **Unverified**.

## Geometry and transition contract

Persist desktop logical bounds. Use physical monitor rectangles for selection and monitor-relative offsets for conversion. Never scale a global desktop origin by a single factor. Keep fractional accumulated deltas until rounding the final rectangle.

On Moved, Resized, ScaleFactorChanged or WM_DPICHANGED, reconcile the destination work area and converted size once. For 500 ms after an owned write or after the window appears, ignore ordinary bounds that differ from the requested ones, then read the bounds once. Do not read the bounds of a hidden window. Apply size before final origin, or use one native placement transaction. On hot unplug, choose the nearest surviving work area. If it cannot hold the ordinary bounds, keep the saved ones until the player moves or resizes the window, and restore them when their display returns. During a native drag, apply a display change at its end. Invalidate old input regions.

Drag only from the shell bar, designated chat drag areas and settings or onboarding headers. Exclude controls, editable content, no-drag regions, resize handles and backdrop surfaces. Expand a collapsed strip before anchoring. During resize hold the opposite edges fixed until clamping. End on release, cancel, lost capture or blur.

Reassert topmost, update output and debounce persistence. Keep separate last-good sizes for modal growth and ordinary saves. Explicit size changes reset both baselines. Save expanded size on quit even during an animation.

| Phase | Requirement |
| --- | --- |
| Idle | Reset on mouse movement, press, keydown, wheel, visible show, channel navigation, active message and mention. Coalesce observed message-list additions for 1500 ms. Exclude typing, menus, settings, onboarding, blocking setup and movement. |
| Measure | Convert subtab bottom minus host top to visual units, including visible child overhang up to 8 px. Detect CSS zoom scaling with a probe. Accept 24–160, else use 62. Target is round(bar height + ceil(measurement)) + 1. Retain matching chrome behind both tab rows. |
| Hide | Clip below the tabs and fade following siblings, or fade the entire body. CSS duration 240 ms ease. On the next animation frame await matching body getAnimations().finished promises with allSettled. No transition means immediate completion. A superseded generation must never shrink. |
| Native shrink | Snapshot expanded height once, using the pending expansion target if interrupted. Lower minimum to 320 × target, freeze maximum width, then animate height over 240 ms at 12 ms intervals using 1 − (1 − t)³ and current origin. Snap differences under 2 directly. Cap final height at target. |
| Expand | Release maximum, use minimum height min(current, 280), then restore remembered height ≥280 or 500. Restore normal minimum after completion. Ordinary reveal follows at 260 ms. Force-expand immediately clears all hidden classes and pending callbacks. |
| Recovery | Debounce unexpected collapsed resize 60 ms, skip within 550 ms of transition. Reset host and document scroll offsets, remeasure and repair constraints without replacing the expanded snapshot. |
| Focus | Try immediately, next animation frame and at 50, 150, 300 and 600 ms. Stop on success, modal, supersession or blur. Reissue after explicit expansion. Restore previously focused input after reload at 800 ms only if ownership remains. Scroll on next frame and again after 120 and 350 ms. |

## Platform boundary

One Win32 adapter owns visibility, minimize, restore, maximize, topmost, WS_EX_TRANSPARENT, WS_EX_LAYERED and activation for the overlay HWND. Only this adapter may call the Tauri window methods for these operations, inside the [activation guard](#windows). Never show or hide the HWND directly, because Tao keeps its own visible flag and applies it at the next style change. Never call the window method `set_focus`, because Tao can send a synthetic Alt key.

Windows and X11 implement OverlayWindow. Keep handles private and run GTK and webview operations on their UI thread. The coordinator owns deadlines and drops stale snapshots before apply. Window logic computes shared_output once for KWin and Hyprland. Unknown output clears wanted stacking.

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

InputSurface selects empty, whole or regions. Manual click-through makes the window not focusable. `activate` returns once the request is dispatched. The coordinator keeps the deadline and decides activated, denied, expired or superseded from later foreground samples. `ForegroundSampler` runs on a worker because its Linux helpers can block for 500 ms. KWin and Hyprland return verified stacking state. Propagate OS errors.

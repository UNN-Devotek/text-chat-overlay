# Overlay window and rendering

Rust owns one Tauri 2 chat window over composited borderless windowed Fallout 76 on Windows and Linux x64. Support requires the feasibility tests below. See [lifecycle](game-lifecycle.md), [settings](../settings/settings-reference.md) and [chat](../chat/chat-functionality.md).

## Feature inventory

Source paths are relative to the [reference repository](https://github.com/UNN-Devotek/FCM-Fallout-Chat-Mod/tree/22b24032333aa7d5d247210d861126e7c6f0f6a6). `O/` denotes `cross-platform-overlay/`.

| ID | Feature | Existing behavior | New behavior | Disposition | Source |
| --- | --- | --- | --- | --- | --- |
| WIN-001 | Surface | Hidden until ready, frameless, transparent, shadowless, resizable, minimizable and maximizable. | Rust must use WebviewWindowBuilder with visible(false), decorations(false), transparent(true), shadow(false) and those three controls enabled. Start unfocused and below topmost. A header double click toggles maximize. | Parity | O/main.js createWindow |
| WIN-002 | Task switching | Normal window with icon, taskbar entry and Alt+Tab access. | Set skip_taskbar(false). Keep the product title and icon. Never set WS_EX_TOOLWINDOW. | Parity | O/main.js createWindow |
| WIN-003 | Stacking level | Always requests topmost while visible, even outside the game. | Use HWND_TOPMOST on Windows and compositor policy on Linux. | Adapted | O/main.js applyZOrder |
| WIN-004 | Workspaces | Requests all workspaces including fullscreen where available. | Use set_visible_on_all_workspaces(true) on Linux subject to compositor policy. Windows virtual desktop replication is unsupported. | Adapted | O/main.js createWindow |
| WIN-005 | Passive show | Automatic show, eligible mentions, in-game Delete restore and direct guild or Fallout tab jumps keep gameplay focus. | Restore minimized windows and show without activation via ShowWindow or GTK focus-on-map control. Do not focus DOM input. | Parity | O/main.js showWindowInactive, toggleWindow, guildChat, goFo76, overlay:show-for-mention |
| WIN-006 | Active show | Tray Show, standalone Delete restore, Home and channel navigation activate. Home clears manual pass-through. | Cancel pending return, restore, raise and activate. Channel navigation selects the composer, or the search field of the whisper inbox. Home closes Settings that are already on screen. | Parity | O/main.js _doShow, openSettings, nextChannel, prevChannel |
| WIN-007 | Explicit hide | Delete, close, tray Hide and /hide hide to tray. A focused overlay hands back to a running game. | Prevent CloseRequested unless quitting. Set userHidden and follow the platform return sequence. Automatic hide preserves the latch. | Parity | O/main.js hideWindowUserExplicit, createWindow, window:hide-via-slash |
| WIN-008 | Visibility gate | Setup and privileged users can bypass game presence. | Apply [lifecycle](game-lifecycle.md) eligibility and same-output rules. Never infer privileges. | Adapted | O/overlay-core.js canShowOverlay, visibilityDecision |
| WIN-009 | Wake from explicit hide | Game launch clears userHidden and expands. Eligible mention clears it and shows inactive. Tray Show checks eligibility. | Reevaluate on lifecycle events. Cancel stale collapse on launch. Preserve mention gating before clearing the latch. | Parity | O/main.js onGamePresenceChanged, showWindow, overlay:show-for-mention |
| WIN-010 | Focus-driven pass-through | Game foreground plus blurred overlay ignores mouse even with both tray switches off. Other applications leave chat clickable. | Rust must recompute on foreground and focus changes with an 800 ms user-focus guard. | Parity | O/main.js applyFocusClickThrough |
| WIN-011 | Manual pass-through | End or tray always mode disables hover and toggles whole-window ignore. Default off. Linux shows state for 1500 ms with 200 ms fade. | Use Windows ignore styles or an empty GDK input region after Linux realization. Keep timed notice and keyboard recovery on both. Follow [input routing](#input-routing). | Adapted | O/main.js setClickThrough, registerHotkeys, rebuildTrayMenu, O/src/shell.ts showClickThroughToast |
| WIN-012 | Automatic hover | Tray opt-in, default off. Detects UI under pointer. Turning off clears manual ignore. | Use native hit regions. Automatic mode clears manual mode. | Adapted | O/main.js overlay:set-interactive, rebuildTrayMenu, O/src/shell.ts lastInteractive |
| WIN-013 | Modal capture | Open settings or onboarding forces the entire surface interactive, including backdrop during slider drags. | Override every ignore request until the last modal closes. Recompute current policy on close. | Parity | O/main.js overlay:set-modal, O/src/shell.ts syncModalPin |
| WIN-014 | Chat key | Insert restores hidden, minimized or collapsed chat, clears manual ignore, raises and requests foreground even if already shown. | Verify foreground ownership or report refusal. The cursor must become visible and reach every control. The game must regain its cursor lock on return without a click. | Adapted | O/main.js focusToChat, _stealForegroundWin32 |
| WIN-015 | Composer focus | Focus rich editor, textarea or text input, caret at end. Blocking UI stops attempts. Scroll to latest. | Use scoped DOM focus with cancellable retries and post-expansion focus. | Parity | O/src/focus-chat.ts focusChatInput, O/src/main.tsx wireShellInputBehaviour |
| WIN-016 | Return to game | Submit, Escape or focused hide can restore game focus. | After a send that returns focus under [CHAT-042](../chat/chat-functionality.md#composition-and-feed), local Escape or focused hide, request game activation without synthetic input. Handle denial. | Adapted | O/main.js returnFocusToGame, O/windows-focus-worker.js buildFocusScript |
| WIN-017 | Windows restacking | Focus, blur, show and completed moves reconcile topmost. In-game 1500 ms check skips unchanged state and drags. | Raise with SetWindowPos and SWP_NOACTIVATE 50 ms after a foreground change, restore, completed move, page load or webview GPU process exit. Coalesce bursts. Do not poll. | Parity | O/main.js startForegroundZOrder, applyZOrder |
| WIN-018 | Linux restacking | Show raises. Hide releases ordinary topmost. Visible non-KDE-Wayland windows reassert every 3000 ms outside drags. | Apply GTK keep-above and raise on map and on restore. Keep the heartbeat outside KDE Wayland and stop it when hidden. Keep special compositor policy independent. | Parity | O/main.js _startLinuxZOrderHeartbeat, applyZOrder |
| WIN-019 | Surface refresh | Windows repaints periodically. | Repaint on events. Invalidate every 250 ms only while visible and only if it fixes a failing stale-frame test. | Adapted | O/main.js repaintNow, startRepaintTimer |
| WIN-020 | Header drag | Windows uses native drag regions and thick frame for Snap. Linux captures primary pointer and accumulates movement. | Use start_dragging on Windows and captured deltas on Linux. Keep interactive exclusions. | Parity | O/src/shell-core.ts isDragTarget, O/main.js overlay:move-start |
| WIN-021 | Size lock | Linux move snapshots dimensions, cancels collapse and expands before anchoring. | Rust must lock logical dimensions throughout a move, convert at destination DPI and suppress idle collapse until release. | Parity | O/main.js overlay:move-tick, O/overlay-core.js resolveMoveDeltaPosition |
| WIN-022 | Resize | Windows native edges. Linux four 6 px edges and four 14 px corners, disabled while collapsed or modal. | Keep native Windows edges. On Linux capture the pointer from the same handles and place the window. A native resize under KWin 6.8 ends after its first step. Disconnect the 5 px edge handlers of Tauri, which hide the events from the page. | Parity | O/src/shell.ts ZONE_THICKNESS, CORNER_SIZE, O/src/shell-core.ts computeResizeBounds |
| WIN-023 | Size limits | Default 520 × 500, minimum 320 × 280. Expansion releases maximum. | Use set_min_size and set_max_size with temporary collapse limits. Cap to available space even on undersized desktops. | Adapted | O/main.js createWindow, expandFromHeader, O/overlay-core.js clampToWorkArea |
| WIN-024 | Placement | Nearest display to requested origin, primary fallback. Missing coordinates default to work-area origin plus 60 per axis. | Use available_monitors and Monitor::work_area. Preserve negative desktop origins and clamp the entire rectangle. | Parity | O/main.js clampToWorkArea, setWindowBoundsGuarded |
| WIN-025 | Bounds drift | Move and resize saves debounce 400 ms. Ignore minimized geometry. Both dimensions within 2 rounded logical pixels retain previous size. | Persist live position with canonical expanded size. Apply tolerance to incidental readback only. Never save minimized, maximized or snapped geometry. | Parity | O/main.js persistBounds, O/overlay-core.js resolvePersistedSize |
| WIN-026 | Position presets | Eight SET POS slots, Shift+F1 through Shift+F8. Capture live position and underlying chat size. Only bound saved slots snap. | Clamp restored x, y, w, h. Global presets also invalidate modal restore. | Adapted | O/main.js window:get-bounds, registerHotkeys, window:set-bounds |
| WIN-027 | Numeric size | Appearance accepts positive safe integers. Apply retains origin where possible, waits 250 ms, persists and displays actual size or failure. | Validate on both sides. Await matching resize or 250 ms readback. Never report an unobserved request as applied. | Parity | O/main.js window:apply-size |
| WIN-028 | Temporary modal growth | Settings and onboarding grow deficient axes to 560 × 720 within the work area. Closing restores size at current position. | Snapshot once only when growth occurs outside collapse or animation. Exclude temporary dimensions from saves and presets. Explicit resize or preset supersedes restore. | Parity | O/main.js growWindowForModal, restoreWindowAfterModal, O/overlay-core.js modalFitBounds |
| WIN-029 | Monitor changes | Game display probed at launch, detector readiness and Linux move completion. Unknown disables special stacking. | Also invalidate on topology, scale, game move and preset changes. Re-clamp displaced windows and reconcile output identity. | Adapted | O/main.js probeGameDisplay, isOverlaySameOutputAsGame, overlay:move-end |
| WIN-030 | Idle timer | fadeWhenIdle off, idleCollapseSeconds 25, rounded and clamped 5–120, 1 s tick. | Keep activity and exclusion rules in the renderer. Rust owns geometry. | Parity | O/src/shell.ts tickIdle, startIdleLoop, O/src/shell-core.ts clampIdleCollapseSeconds |
| WIN-031 | Header collapse | Default subtabs leaves both tab rows at normal scale, hides following content and clips the body. | Measure the rendered strip. Hide residual surface below it and constrain native height. | Parity | O/src/shell.ts headerStripHeight, applyCollapsedHidden |
| WIN-032 | Full auto-hide | full fades all content and requests a transparent 1 px wake strip. | Preserve a single logical pixel wake region even if the native minimum is larger. | Parity | O/main.js FULL_AUTO_HIDE_HEIGHT, O/src/shell.ts setCollapsed |
| WIN-033 | Hide animation | Body opacity or clip-path transitions before native shrink. Reversal revokes pending completion. | Await matching CSS transition settlement then animate native bounds with cancellation. | Parity | O/src/hide-transition.ts afterHideTransition, O/main.js animateHeightTo |
| WIN-034 | Wake and recovery | Interaction, active message, mention, show and explicit focus restore chat. Reassert collapsed layout on unexpected resize. | Cancel stale work, restore expanded dimensions and reveal all hidden siblings. | Parity | O/src/shell.ts markActivity, reassertCollapsed, onForceExpand |
| WIN-035 | Window opacity | Native opacity stays 1. windowOpacity changes chrome backgrounds only, default 0.9. | Use --tco-chrome-alpha from 0 to 1 in 0.01 steps. Keep settings readable. | Parity | O/src/shell.ts applyWindowVisual, O/main.js window:set-opacity |
| WIN-036 | Text opacity | Default 1, slider 0.3–1 step 0.01. | Apply slider limits to stored textOpacity. Use --tco-text-alpha independently. | Adapted | O/src/shell-core.ts textOpacityValue, O/src/shell.ts applyWindowVisual |
| WIN-037 | Effect layers | Black dim layer pinned to zero. Fixed pointer-transparent scanlines behind content. | Preserve z-index 0 below root 1. Hide dim, scanlines and body pseudo-elements in both collapse modes. | Parity | O/index.html #shell-bg-dim, #shell-scanline, O/src/shell.ts applyVisualLayers |
| WIN-038 | Scanlines | Behind content, one black pixel at 30% alpha per three CSS pixels. Intensity 0–1, step 0.01, default 0.08. Over chat, vault-tec-green and amber add one black pixel at 6% alpha per two CSS pixels, fixed. | Keep both static layers with repeating-linear-gradient. The [intensity setting](../settings/settings-reference.md) scales the layer behind the content. At 0 remove both layers. | Adapted | O/index.html #shell-scanline, O/src/shell-core.ts scanlineOpacityValue, admin-dashboard/src/features/chat/ChatOverlay.tsx scanlinesEnabled |
| WIN-039 | Decorative motion | Decorative animations pause. | No repeating decorative animation. Draw the unread dot static. Interaction transitions follow the reduced-motion preference. | Adapted | O/src/ambient-motion.ts observeAmbientMotion, scheduleGlitch |
| WIN-040 | Input context menu | Undo, Redo, separator, Cut, Copy, Paste, separator, Select All at pointer. | Use WebView2 and WebKitGTK editing menus filtered to these commands. Tauri predefined Undo and Redo lack Windows and Linux support. | Adapted | O/main.js input:context-menu |
| WIN-041 | Fullscreen limits | Desktop overlay relies on composition and recommends borderless. | Support windowed and validated borderless play. Exclusive fullscreen and exclusive input grabs are unsupported. | Parity | O/main.js LINUX_README_TEXT |
| WIN-042 | Linux backend | KDE defaults to XWayland. | Use GDK X11 before GTK startup. No native Wayland. | Adapted | O/overlay-core.js planOzoneRelaunch |
| WIN-043 | KDE stacking | KWin raises overlay above game. | Use a temporary [script](#kwin-fullscreen-script) without changing user settings. Before KWin 6.5 use the [rule](#kwin-window-rule) only on confirmed shared output. | Adapted | O/overlay-core.js buildKwinKeepAboveScript, shouldInstallKeepAboveRule |
| WIN-044 | Manual KDE fallback | Importable rule always applies after import, independent of the game. | Ship equivalent .kwinrule for the new class, for KWin before 6.5, and explain manual removal. | Parity | O/assets/fallout-chatmod-keepabove.kwinrule wmclass |
| WIN-045 | Plasma panel hiding | kdePanelHideInGame defaults off. While enabled, game running and overlay visible and unminimized, all panels auto-hide. | Save modes by panel ID before Plasma scripting. Restore on hide, disable, exit, quit or stale startup. Retain failed restore state for retry. | Adapted | O/main.js syncPanelHideInGame, restorePanelHiding |
| WIN-046 | Hyprland | Conditional pin by class, PID and client address with readback. | Require floating XWayland client. Verify version-specific hyprctl support and resulting state. | Adapted | O/main.js syncHyprlandPin |
| WIN-047 | Plain X11 | Ordinary keep-above and foreground helpers, no special rule. | Use GTK and X11 input shapes on a composited desktop. | Parity | O/overlay-core.js preferredForegroundTools, O/main.js applyZOrder |
| WIN-048 | GNOME and other Wayland | Conditional visibility above game, no managed compositor rule. | XWayland best effort with ordinary stacking. Provide windowed or second-display fallback. | Adapted | O/main.js LINUX_README_TEXT |
| WIN-049 | Gamescope | Warn once for force-grab-cursor or possible fullscreen grab with -f. | Keep the warning and direct users to the [supported desktop mode](#linux-desktops). | Parity | O/overlay-core.js classifyInputGrab |
| WIN-050 | Cursor-lock prompt | Wayland game exit checks Proton registry once when prefix exists. | Offer opt-in fix if either grab value is absent or disabled. Persist cursorLockPrompted after inspection. | Parity | O/main.js maybePromptCursorLockFix, O/overlay-core.js shouldPromptCursorLock |
| WIN-051 | Proton cursor repair | Linux tray or notification action invokes protontricks for Fallout 76 only while stopped. | Run fixed arguments off the UI thread and report result. Never change game files. | Parity | O/main.js fixFo76CursorLock, applyFo76Grab |
| WIN-052 | Chat scale | Chat zoom follows font size, separate from settings. | Set CSS zoom on the chat root to fontSize / 14 clamped to 0.5–2.5. Unset when within 0.005 of unity. Keep settings at native scale. | Parity | O/src/shell-core.ts scaleZoomValue, O/src/shell.ts applyScale |
| WIN-053 | Startup window controls | Draggable Settings, Minimize and Close strip before chat mounts. | Keep on startup and error screens until chat mounts. Rename Close to Quit. Native close hides. | Adapted | O/src/main.tsx mountShellBar, O/main.js window:close, O/index.html #shell-bar.mounted |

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

## Ranked feasibility spikes

Run on the [test systems](../plan/implementation-plan.md#test-systems) in order. Record package, runtime, driver and compositor versions and results in the [performance comparison](../performance/performance-comparison.md). For spikes 2 and 3 run 100 Insert, type, Enter or Escape cycles per configuration across shown, hidden, minimized and collapsed states with recent game input. Require zero lost or misdirected characters and cursor release and relock without clicks every cycle.

| Rank | Question | Test | Pass criterion | Fallback | Gates |
| --- | --- | --- | --- | --- | --- |
| 1 | Can KWin layer chat above Proton and preserve cursor lock? | Check packaged XWayland class and layer, change outputs, activate, return, hide, exit, interrupt and restart. Test the script. The rule for KWin earlier than 6.5 has no test system. Compare before and after opt-in prefix repair. | Visible on shared output, confined in play, free in chat, relocked on return without clicks. Constraint or rule absent on separation and exit. Script unloaded after hide, Quit and a killed process. All unrelated rules and panel modes intact. | Try pre-GTK class setup and manual import, then separate output or windowed play. | KWin borderless support |
| 2 | Can Linux transfer keyboard focus both ways? | Run the cycles on KWin Wayland via XWayland. | Expected _NET_ACTIVE_WINDOW within 500 ms in both directions every cycle. | Require click to type and list desktop as degraded. | Linux keyboard parity |
| 3 | Does the Win32 adapter preserve focus? | Run the cycles on Windows 11 with the Steam edition. Add passive shows, style toggles and Alt+Tab during return. | All uninterrupted returns within 3000 ms. Zero unintended hides, passive activations or focus steals. Detect every refusal. | Require click or Alt+Tab and report degraded focus. | Windows keyboard and passive presentation parity |
| 4 | Does alpha survive load? | Compare each webview with a plain Win32 or GTK window using identical styles and a painted transparent background. Test current stable WebView2 in light and dark mode with no_redirection_bitmap(true) and false. Test NVIDIA on Linux with the surface switches. Exercise minimize, hover, focus, gameplay, idle, fade and scroll for ten minutes per run. Keep one Windows run open four hours. | Zero opaque, black, white, stale, ghosted or blank frames and no unintended text dimming. Meet game frame-time budgets and record CPU by mode. | Offer an opaque theme and list affected stacks as degraded. A fixed runtime requires owner approval due to download size. | Transparency per stack and renderer choice |
| 5 | Do constraints, DPI and Snap coexist? | Repeat 100 drag, edge and corner resize, preset, modal, collapse and wake cycles at 100%, 125%, 150% and 200%. Include negative origins, unplug, reload, Windows Snap and placement through XWayland. | No cumulative drift, incidental error ≤2 logical pixels per axis, all controls reachable and no input outside the strip when collapsed. | Use WIN-022 fallback or a larger clipped host with restricted input. | Native resize and collapse |
| 6 | Which other desktops support stacking and focus? | Not run in the first release, because no test system exists. When one exists, run 20 cycles each on Hyprland, plain X11, GNOME Wayland and each additional target. Check pin cleanup and missing helpers. | Chat visible over focused borderless game, Insert types into chat and Enter returns focus in 20/20 cycles per desktop. No persistent pin or repeated warning. | Mark each failure degraded and recommend windowed or second-output play. | Per-desktop support listing |
| 7 | Can hover regions replace forwarding? | Timestamp 1000 crossings and clicks per platform including immediate clicks, portals, modal sliders, wake strip and scale changes. Record routing delay and recipient. | Meet routing budgets. Zero misroutes after ≥32 ms in the new region. Report earlier misses separately. Zero leaked modal clicks or polling when hidden or hover disabled. | Disable hover with a diagnostic. Keep manual and focus-driven modes. | Optional hover only, off by default. Does not gate release. |

Only spike 4 may trigger reconsideration of the overlay webview. All four conditions must hold.

1. Output remains opaque, black or ghosted, or game frame time exceeds budget.
2. The failure reproduces on the current stable runtime on the test system of that platform.
3. No documented switch fixes it.
4. The native control passes there.

A failure limited to Linux NVIDIA uses the opaque theme on that stack.

### Release rule

- Borderless play on Windows and on KDE Plasma Wayland through XWayland must pass trials 1 to 3 with full keyboard focus. Neither may ship degraded.
- Where only transparency fails, the opaque theme may ship.
- The release notes must list every configuration without a test system as untested.

## Acceptance tests

- WIN-039 must schedule no timer or animation frame for decoration while the overlay is idle, shown or hidden.
- WIN-040 must preserve rich input selection and undo history across all six commands. Use an editor-owned menu if filtering fails. WebKitGTK binds no keys to the history, so on Linux the page must handle Ctrl+Z, Ctrl+Shift+Z and Ctrl+Y in text fields. Undo and Redo must change only the focused field, and must never restore a sent message or the text of another conversation.

## References

- [Reference overlay](https://github.com/UNN-Devotek/FCM-Fallout-Chat-Mod/tree/22b24032333aa7d5d247210d861126e7c6f0f6a6/cross-platform-overlay) and its [window, Linux and focus notes](https://github.com/UNN-Devotek/FCM-Fallout-Chat-Mod/tree/22b24032333aa7d5d247210d861126e7c6f0f6a6/docs/overlay).
- Tauri 2.13.1 [builder](https://docs.rs/tauri/2.13.1/tauri/webview/struct.WebviewWindowBuilder.html), [window methods](https://docs.rs/tauri/2.13.1/tauri/webview/struct.WebviewWindow.html), [monitor](https://docs.rs/tauri/2.13.1/tauri/window/struct.Monitor.html), [events](https://docs.rs/tauri/2.13.1/tauri/enum.WindowEvent.html) and [predefined menu limitations](https://docs.rs/tauri/2.13.1/tauri/menu/struct.PredefinedMenuItem.html).
- [Tao Windows styles](https://docs.rs/crate/tao/0.38.0/source/src/platform_impl/windows/window_state.rs), [GTK window creation](https://docs.rs/crate/tao/0.38.0/source/src/platform_impl/linux/window.rs), [GTK input handling](https://docs.rs/crate/tao/0.38.0/source/src/platform_impl/linux/event_loop.rs) and [Wry WebKitGTK implementation](https://docs.rs/crate/wry/0.58.2/source/src/webkitgtk/mod.rs).
- [WebView2 background](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/winrt/microsoft_web_webview2_core/corewebview2controlleroptions), [WebView2 menus](https://learn.microsoft.com/en-us/microsoft-edge/webview2/how-to/context-menus), [WebKitGTK background](https://webkitgtk.org/reference/webkit2gtk/2.40.5/method.WebView.set_background_color.html) and [context menu](https://webkitgtk.org/reference/webkit2gtk/2.40.5/signal.WebView.context-menu.html).
- [Webview focus](https://docs.rs/tauri/2.13.1/tauri/webview/struct.Webview.html#method.set_focus), [hotkey activation](https://devblogs.microsoft.com/oldnewthing/20090226-00/?p=19013), [Tao activation](https://docs.rs/crate/tao/0.38.0/source/src/platform_impl/windows/window.rs), [Linux input](https://github.com/tauri-apps/tao/issues/1409) and [resize](https://github.com/tauri-apps/tauri/issues/16266).
- [WebView2 dark mode](https://github.com/MicrosoftEdge/WebView2Feedback/issues/5752), [long sessions](https://github.com/tauri-apps/tauri/issues/16341), [DMA-BUF](https://github.com/tauri-apps/tauri/issues/14924), [KWin cursor lock](https://bugs.kde.org/show_bug.cgi?id=485409) and [Hyprland dispatchers](https://wiki.hypr.land/configuring/core/dispatchers/).
- Tauri reports [Windows transparency race](https://github.com/tauri-apps/tauri/issues/15947) and [NVIDIA rendering failures](https://github.com/tauri-apps/tauri/issues/9304).
- Win32 [foreground restrictions](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setforegroundwindow), [foreground grants](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-allowsetforegroundwindow), [styles](https://learn.microsoft.com/en-us/windows/win32/winmsg/extended-window-styles), [show modes](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-showwindow), [stacking](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowpos) and [DPI awareness](https://learn.microsoft.com/en-us/windows/win32/hidpi/setting-the-default-dpi-awareness-for-a-process).
- Win32 [cursor position](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getcursorpos), [client conversion](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-screentoclient), [foreground handle](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getforegroundwindow), [owner PID](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getwindowthreadprocessid) and [DPI changes](https://learn.microsoft.com/en-us/windows/win32/hidpi/wm-dpichanged).
- GTK 3 [backend selection](https://docs.gtk.org/gtk3/running.html), [focus on map](https://docs.gtk.org/gtk3/method.Window.set_focus_on_map.html), [program class](https://docs.gtk.org/gdk3/func.set_program_class.html), [input shape](https://docs.gtk.org/gdk3/method.Window.input_shape_combine_region.html) and [EWMH activation](https://specifications.freedesktop.org/wm-spec/latest-single/).
- KDE [KWin 6.5 constraints](https://github.com/KDE/kwin/blob/v6.5.0/src/scripting/workspace_wrapper.h), [script loading](https://github.com/KDE/kwin/blob/v6.5.0/src/scripting/scripting.h), [KWin 6.3 rule schema](https://github.com/KDE/kwin/blob/v6.3.0/src/rulesettings.kcfg), [matching](https://github.com/KDE/kwin/blob/master/src/rules.cpp), [Plasma scripting](https://develop.kde.org/docs/plasma/scripting/) and Hyprland [rules](https://wiki.hypr.land/0.54.0/configuring/window-rules/), [hyprctl](https://wiki.hypr.land/configuring/core/advanced-configuration/using-hyprctl/).
- [Protontricks usage](https://github.com/Matoking/protontricks), [Winetricks verbs](https://github.com/Winetricks/winetricks/blob/master/src/winetricks) and [gamescope](https://github.com/ValveSoftware/gamescope).

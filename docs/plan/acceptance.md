# Acceptance cases

Trials and test cases by area. The [implementation plan](implementation-plan.md) names the phase that needs them, the [task list](task-list.md) who runs them.

## Window

### Window trials

Run on the [test systems](implementation-plan.md#test-systems) in order. Record package, runtime, driver and compositor versions and results in the [performance comparison](performance-comparison.md). For spikes 2 and 3 run 100 Insert, type, Enter or Escape cycles per configuration across shown, hidden, minimized and collapsed states with recent game input. Require zero lost or misdirected characters and cursor release and relock without clicks every cycle.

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

### Input and idle cases

- WIN-039 must schedule no timer or animation frame for decoration while the overlay is idle, shown or hidden.
- WIN-040 must preserve rich input selection and undo history across all six commands. Use an editor-owned menu if filtering fails. WebKitGTK binds no keys to the history, so on Linux the page must handle Ctrl+Z, Ctrl+Shift+Z and Ctrl+Y in text fields. Undo and Redo must change only the focused field, and must never restore a sent message or the text of another conversation.

## Relay client

- [ ] Verify TLS, both application headers and upgrade validation. Reject plaintext, bad certificates and redirects before sending credentials.
- [ ] Reassemble fragmented JSON and return byte-identical Pong payloads, including empty and non-text bytes.
- [ ] Verify one socket, one initial auth, no early sends and no credential exposure in UI, errors or logs.
- [ ] Exercise multiple file keys, integral decimal expiry, invalid IDs, both auth rejections and a subsequent close. Verify no automatic retry after rejection.
- [ ] Simulate the one-hour close, early proxy loss, failed handshakes and shutdown. Check deadlines, jitter bounds, saturation, reset and timer cancellation.
- [ ] Test absent cursor, empty playback, malformed siblings, repeated confirmations, four-field playback matches, identical live rows, out-of-order and equal timestamps, account isolation and reconnect.
- [ ] Verify rotation writes only the selected entry with the correct spelling. Test renewal before and after `connected`, clock skew, concurrent mod writes, stale socket events, write failure and absent renewal.
- [ ] Exercise every channel at and above its limit, including multi-byte and combining characters. Receive on 0, 4 and 7 without the bridge and refuse sends there. Reject unsupported sends and missing DM recipients.
- [ ] Verify echo-only display, DM peer fallback, server truncation, failed commands and silent drops without automatic resend.
- [ ] Test HTML, invalid colors, omitted flair, null fields, unknown channels, extra keys, malformed JSON and arbitrary configuration on either side of authentication.

## Lifecycle

| Reducer test sequence | Expected result |
| --- | --- |
| Ready, absent, positive, unknown, positive, positive | Only final sample commits launch and allows connection. |
| Running, explicit hide, 20000 ms elapse, regain focus | Window stays hidden and socket stays open. Third consecutive miss closes immediately. |
| Visible on exit, hide at 0 ms, hide again at 10000 ms | Close at 20000 ms unless shown again or game returns. |
| Show at 19999 ms then stale expiry | Retain socket. Never open a duplicate. |
| Same display, other app twice, game once | Hide then restore inactive unless explicitly hidden. No socket churn. |
| Complete setup without game, then tray Show, then Insert | Automatic hide, denied Show, active recovery. |
| Quit during grace followed by late game sample | Close once and remain terminal. |

## Bridge

| Scenario | Required result |
| --- | --- |
| No bridge mod | Sign-in and all other channels work. Rows on 0, 4 and 7 are shown. Sending there explains the missing mod |
| Static file at startup, wrong environment, schema 1, pipe, partial JSON or 8,193 bytes | No initial live snapshot |
| Two live paths or an inactive write from the sole provider | Clear selection and count |
| Holding, repeated reads or HUD replacement | Preserve only the remaining deadline and enforce the handoff cap |
| Two players on one server | Both receive each other's messages on Server |
| The player changes the server | One `joinServer` with the new ID, then a player list |
| The player leaves the world | No message to the relay. Sending is disabled |
| Reconnect on the same server | `joinServer` again |
| A lists B as nearby | A message from A on Local reaches B |
| Party members in different worlds | Party works. Server and Local do not connect them |
| No recipient is online in the chat | The relay sends an Alert. The message does not appear |
| `party` or `nearby` is absent | Only Party or Local is unavailable |
| Installation beside other mods, repeated and removed | The mod appears once in both lists. After the removal all other entries are unchanged |
| Expiry or disconnect during composition | Disable the channel until live data and the connection return, and retain the text |

## Parity

1. **Parity rows.** Run the same scenario on the old overlay at the pinned revision and on the new one. Compare visible state, timing, focus, persistence and recovery. Record the package, platform, display session and account state.
2. **Adapted rows.** Replay the normal and failure cases of the owning document against the mock relay, including unavailable states. Never count an untested integration as passed.
3. **Both.** Exercise packaged startup, game transitions, reconnect, account changes and shutdown. Check that an unavailable action cannot post to another audience. Record evidence and failures by ID, and apply the [performance targets](performance-comparison.md#targets).

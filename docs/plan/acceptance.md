# Acceptance cases

`Check` names the automated test for the case, or `Trial`, which needs a person on a [test system](implementation-plan.md#test-systems). A test that covers a part leaves the rest a trial. The [task list](task-list.md) names who runs the trials.

## Window

Run the trials in order. Record package, runtime, driver and compositor versions and results in the [performance comparison](performance-comparison.md). Trials 2 and 3 run 100 cycles of Insert, type, Enter or Escape per configuration, in shown, hidden, minimized and collapsed states, with recent game input. Every cycle loses or misdirects no character and releases and relocks the cursor without clicks.

### Window trials

| Case | Required result | Check |
| --- | --- | --- |
| 1. Can KWin layer chat above Proton and keep cursor lock? Packaged XWayland class and layer, output changes, hide, exit, interrupt, restart, the script; before and after the opt-in prefix repair. No test system for KWin before 6.5. | Visible on a shared output, confined in play, free in chat, relocked on return without clicks. No constraint or rule after separation and exit. Script unloaded after hide, Quit and a killed process. Unrelated rules and panel modes intact. | `loads_one_script_per_map_and_unloads_it`, `records_the_original_modes_and_restores_them_after_a_crash` cover unload and panel restore. Rest and killed process: Trial. |
| 2. Can Linux transfer keyboard focus both ways? KWin Wayland via XWayland. | `_NET_ACTIVE_WINDOW` as expected within 500 ms in both directions every cycle. | `linux_activation_waits_for_owner_change` covers the 500 ms wait. Cycles: Trial. |
| 3. Does the Win32 adapter keep focus? Windows 11, Steam edition, with passive shows, style toggles and Alt+Tab during return. | Uninterrupted returns within 3000 ms. Zero unintended hides, passive activations or focus steals. Every refusal detected. | `insert_restores_input_before_show_and_waits_for_verified_ownership`, `passive_show_and_unfocused_hide_never_request_activation` cover the order of steps. Cycles and 3000 ms: Trial. |
| 4. Does alpha survive load? Each webview against a plain Win32 or GTK window. Current stable WebView2, light and dark, with `no_redirection_bitmap(true)` and `false`. NVIDIA on Linux with the surface switches. Ten minutes per run of minimize, hover, focus, gameplay, idle, fade and scroll. One Windows run open four hours. | Zero opaque, black, white, stale, ghosted or blank frames. No unintended text dimming. Frame-time budgets met, CPU recorded by mode. | Trial |
| 5. Do constraints, DPI and Snap coexist? 100 drag, resize, preset, modal, collapse and wake cycles at 100%, 125%, 150% and 200%, with negative origins, unplug, reload, Windows Snap and XWayland placement. | No cumulative drift, incidental error of at most 2 logical pixels per axis, all controls reachable, no input outside the strip when collapsed. | `incidental_drift_snap_and_hot_unplug_preserve_ordinary_geometry` covers drift, Snap, unplug. Cycles: Trial. |
| 6. Which other desktops support stacking and focus? No test system yet. Then 20 cycles each on Hyprland, plain X11, GNOME Wayland and every further target, with pin cleanup and missing helpers. | Chat visible over the focused borderless game, Insert types into chat, Enter returns focus, in 20 of 20 cycles per desktop. No persistent pin, no repeated warning. | `pins_once_and_unpins` covers the Hyprland pin. Rest: Trial. |
| 7. Can hover regions replace forwarding? 1000 crossings and clicks per platform, including immediate clicks, portals, modal sliders, the wake strip and scale changes. Not a release gate. | Routing budgets met. Zero misroutes after 32 ms in the new region, earlier misses reported apart. Zero leaked modal clicks, no polling when hidden or with hover off. | `region_edges_are_half_open` covers the edges. Delay and misroutes: Trial. |

Only trial 4 may reopen the choice of the overlay webview, and only if the failure reproduces on the current stable runtime on that platform's test system, no documented switch fixes it and the native control passes.

### Release rule

- Borderless play on Windows and on KDE Plasma Wayland through XWayland must pass trials 1 to 3 with full keyboard focus. Neither may ship degraded.
- Where only transparency fails, the opaque theme may ship. A failure limited to Linux NVIDIA uses it on that stack.
- The release notes list every configuration without a test system as untested.

### Input and idle cases

| Case | Required result | Check |
| --- | --- | --- |
| Idle overlay, shown or hidden | No timer or animation frame for decoration. | Trial |
| Edit history of the rich input across all six commands | Selection and history survive every command. On Linux the page handles Ctrl+Z, Ctrl+Shift+Z and Ctrl+Y in text fields, because WebKitGTK binds no keys. Undo and Redo change only the focused field and never restore a sent message or another conversation's text. | `the keys of the edit history work only in text fields`, `a field never brings back the text of another conversation or changes another field` cover Ctrl+Z, Ctrl+Shift+Z and isolation. Ctrl+Y, selection, the six commands: Trial. |

## Relay client

| Case | Required result | Check |
| --- | --- | --- |
| TLS, upgrade and framing | Only `wss`, with both application headers. Plaintext, bad certificates and redirects rejected before credentials go out. Fragmented JSON reassembled. Pong payloads byte-identical, also empty and non-text. | `handshake_is_secure_and_identifies_release`, `a_certificate_for_another_name_is_refused`, `tls_rejection_auth_ping_echo_and_close` (Pong). Redirects, fragments: Trial. |
| Sign-in and rejection | One socket, one initial auth, no early sends, no credential in UI, errors or logs. Several file keys, integral decimal expiry and invalid IDs handled. Both auth rejections end in a close, no automatic retry. | `auth_and_playback_precede_chat_and_resume_with_maximum`, `secrets_stay_out_of_debug_and_expiry_stays_off_wire`, `malformed_accounts_stay_visible_without_hiding_others`, `rejection_wins_over_close_until_token_changes`, `chat_instead_of_connected_means_an_unknown_account_after_a_short_wait`. UI and error text: Trial. |
| Timers | One-hour close, early proxy loss, failed handshakes and shutdown keep deadlines, jitter bounds, saturation, reset and timer cancellation. | `jitter_doubles_up_to_its_limit_and_resets_after_recovery`, `a_relay_cannot_stop_retries_for_more_than_an_hour`, `timeout_and_shutdown_never_overlap_connections` |
| Playback | Absent cursor, empty playback, malformed siblings, repeated confirmations, four-field matches, identical live rows, out-of-order and equal timestamps, account isolation and reconnect. | `playback_validates_siblings_independently`, `history_is_arrival_ordered_and_live_duplicates_survive`, `an_account_switch_forgets_the_cursor`. Four-field matches: Trial. |
| Renewal | Rotation writes only the selected entry, spelled correctly. Renewal before and after `connected`, clock skew, concurrent mod writes, stale socket events, write failure and absent renewal handled. At the most detailed log level neither token appears. | `a_renewal_changes_only_two_fields`, `the_mod_wins_if_it_writes_after_the_baseline`, `a_renewal_survives_a_full_queue`, `maximum_verbosity_never_formats_payloads` (logger). Clock skew, a real renewal at that log level: Trial. |
| Channels and sending | Each channel accepts text at its limit and rejects more, also multi-byte and combining characters. Channels 0, 4 and 7 receive without the bridge and refuse sends. Unsupported sends and missing DM recipients rejected. Only the echo is displayed, a DM falls back to the peer, and truncation, failed commands and silent drops never resend. | `validate_final_body_and_fence_completion_across_accounts`, `gate_checks_final_scalars_recipients_and_bridge_routes`, `delivery_keeps_newer_draft_and_matches_decoded_echo`, `a_refused_write_keeps_the_queued_message`. Combining characters: Trial. |
| Hostile content | HTML, invalid colors, omitted flair, null fields, unknown channels, extra keys, malformed JSON and arbitrary configuration are safe before and after authentication. | `inert_and_decoded_once`, `relay text never becomes markup` |
| Message styles | `b`, `i`, `u` and `font` with `color` style text, also misnested and across links and line breaks. `msgColor` colors the message. The mention color of the player replaces `[[MENTION_COLOR]]` and marks rows. | `only_the_fixed_set_of_markup_styles_text`, `a message shows only the styles that Rust read from its markup`, `the mention color applies at once and returns to the theme` |
| Sign-in listener | Listens on `127.0.0.1` only. Accepts one `GET /callback` with the matching `state`, answers all else with 404. Closes after the match, on Cancel, on a second Sign in and on Quit. Limits: 5 minutes, 10 seconds per request, 16 connections, 8,192 bytes of request head. An idle connection never blocks the match. | `accepts_only_the_expected_request`, `closes_after_the_matching_request`, `cancelling_closes_the_listener`. Limits, second Sign in: Trial. |
| Dev build and `textchat.json` | A Dev build refuses `textchat.json`, also through a link, and uses `textchat-dev.json`. | `dev_refuses_the_prod_file` (Linux). A link on Windows: Trial. |

## Chat

| Case | Required result | Check |
| --- | --- | --- |
| `/wiki` with a term that needs encoding | The browser opens the wiki search with that term. | Trial |

## Lifecycle

| Case | Required result | Check |
| --- | --- | --- |
| Ready, absent, positive, unknown, positive, positive | Only the final sample commits the launch and allows the connection. | `presence_errors_break_streak_and_hidden_game_maintains_demand` |
| Running, explicit hide, 20000 ms elapse, regain focus | Window stays hidden, socket stays open. A third consecutive miss closes it immediately. | Same test. Regained focus: Trial. |
| Visible on exit, hide at 0 ms, hide again at 10000 ms | Close at 20000 ms unless shown again or the game returns. Show at 19999 ms then a stale expiry keeps the socket and opens no duplicate. | `grace_is_confirmed_and_never_extended` |
| Same display, other app twice, game once | Hide, then restore inactive unless explicitly hidden. No socket churn. | `linux_gate_requires_two_consecutive_misses_and_preserves_explicit_hide`, `restored_focus_reverses_an_unconfirmed_hide` |
| Complete setup without the game, tray Show, Insert | Automatic hide, denied Show, active recovery. | `setup_handoff_throttles_denials_but_allows_direct_recovery` |
| Quit during grace, then a late game sample | Close once and remain terminal. | `quit_during_grace_is_terminal` |
| Linux game started from native Steam and from Flatpak Steam, with several Proton versions. Launcher only, game exit while Steam stays open, unreadable process data. | The overlay detects the game during all of play, ignores the launcher and treats unreadable data as unknown. | `a_miss_is_unknown_when_a_process_could_not_be_read` covers unreadable data. The rest: Trial. |
| Tray on GNOME with AppIndicator. Clicks on notifications on Windows and on each Linux desktop. | The tray icon shows. A click reaches the overlay. | Trial |

## Bridge

Rows that name the mock relay test only the mock. The real relay: Trial.

| Case | Required result | Check |
| --- | --- | --- |
| No bridge data | Sign-in and other channels work. Rows on 0, 4 and 7 show. Sending there names bridge mode. | `a bridge channel names the first thing that stops sending` (explanation). Rest: Trial. |
| A file of an earlier game, a pipe, a partial JSON text, a file above 32,768 bytes, wrong field types | None of them makes a channel available or clears held values. A wrong optional field counts as missing. | `a_leftover_file_never_counts`, `an_unreadable_file_changes_nothing`, `a_document_needs_only_its_time_and_the_own_name`, `a_wrong_optional_field_counts_as_missing`, `a_file_above_32_kib_is_not_read`. Pipe: Trial. |
| No write for two minutes, then a HUD that leaves out lists or shows them empty at first. No write for five minutes. | All three channels stay available for five minutes, then end. An empty list, or no nearby list, counts after 15 seconds of new documents. | `values_last_through_a_reload_and_end_after_five_minutes`, `a_new_hud_keeps_the_values_that_it_cannot_read_yet`, `an_empty_list_counts_after_fifteen_seconds`, `an_empty_list_starts_again_after_a_name_a_gap_or_a_pause`, `nearby_players_end_when_the_hud_stops_telling_them` |
| Two script extenders, or a file of each | The mod writes through xScal. The overlay uses the first file that counts, xScal before ZFE. | `the_file_of_xscal_comes_before_the_one_of_zfe`, `the_first_file_that_counts_supplies_the_data`. Both extenders in the game: Trial. |
| Expedition with a party: enter, wait for the HUD to load again, return to the world | Party and Server accept messages all the time, also while the HUD loads. Afterwards Server and Local name the players of the present place. | Trial |
| Daily Op: the same steps | The same result | Trial |
| Raid: the same steps, with a new HUD in each stage | The same result | Trial |
| Private world with one other player: fast travel, an Expedition and the return, one reconnect of the overlay while the HUD loads | Server and Party stay available. The reconnect sends `joinServer` with the ID of the private world, and the other player receives the next Server message. | `a_reconnect_during_a_reload_joins_the_server_again` (frames). Rest: Trial. |
| Two players on one server. A lists B as nearby. Party members in different worlds. No recipient online. | Both receive each other on Server. A's Local message reaches B. Party works across worlds, Server and Local do not. With no recipient the relay sends an Alert and the message does not appear. | `server_chat_reaches_the_joined_server_and_listed_players`, `local_and_party_reach_the_names_of_the_message` (mock relay) |
| The player changes the server, goes to the main menu, or reconnects on the same server | A change sends one `joinServer` with the new ID, then a player list, and drops the players of the old server but not the party. The main menu sends nothing. A reconnect sends `joinServer` again. | `a_server_is_joined_once_per_connection`, `another_world_id_drops_the_server_and_keeps_the_party`, `without_an_id_a_world_without_a_known_player_is_new`, `an_empty_list_does_not_hide_a_new_world` (frames and values). Main menu: Trial. |
| World details appear, change or go missing | `joinServer` carries all three details or none. A change to the details alone resends the join and keeps the player list timer. The details stay with the held world ID. | `world_details_are_all_or_none`, `details_last_as_long_as_the_held_world_id`, `changed_world_details_resend_only_the_join`, `game_frames_use_the_names_of_the_relay` |
| Bridge mode turned on, repeated and turned off | Only the value of `bridgeMode` changes. The line of the old mod disappears. All other bytes stay. A missing or older Text Chat mod changes nothing. | `switches_only_its_own_line_and_ends_the_old_mod`, `a_missing_or_older_mod_is_needed_and_stays_unchanged` |
| Expiry or disconnect during composition | The channel is disabled until live data and the connection return. The text is retained. | `a bridge channel names the first thing that stops sending` (disabling). Retained text: Trial. |

## Packaged builds

| Case | Required result | Check |
| --- | --- | --- |
| A snapshot of 2,000 rows, a page reload during playback and denied command labels, in both packaged webviews | The snapshot arrives with isolation on. A reload during playback loses nothing. A denied command gets the label `denied` and keeps its reply callback. | `history_is_arrival_ordered_and_live_duplicates_survive` (2,000 rows in Rust), `isolation denies unknown commands without dropping the reply callback` (hook). The packaged webviews: Trial. |
| Portable updates from a different folder with an installed build present | Each channel keeps its own Windows portable profile, token file and relay. The installed profile stays separate. | `portable_migration_preserves_the_shared_profile_and_the_original_files`, `each_channel_keeps_its_own_relay_and_token_file`, Windows package smoke test. |
| Linux package check on Debian 12 and on a system without FUSE | The deb and the AppImage install and start on Debian 12. Without FUSE the installer uses `--appimage-extract-and-run` and the AppImage starts. | Trial |

## Parity

| Case | Required result | Check |
| --- | --- | --- |
| Parity rows | The same scenario on the old overlay at the pinned revision and on the new one gives the same visible state, timing, focus, persistence and recovery. Record package, platform, display session and account state. | Trial |
| Adapted rows | The normal and failure cases of the owning document, including unavailable states, pass against the mock relay. An untested integration never counts as passed. | The test named per ID in [`tests/parity/results.md`](../../tests/parity/results.md). `Trial` and `Reading` rows: Trial. |
| Both | Packaged startup, game transitions, reconnect, account changes and shutdown work. An unavailable action cannot post to another audience. Record evidence and failures by ID. Meet the [performance targets](performance-comparison.md#targets). | `whisper_route_is_fenced_by_preview_and_private_audience` (audience). Rest: Trial. |

# Parity results

[README.md](README.md) defines the columns.

## API

| ID | Result | Code | Check |
| --- | --- | --- | --- |
| API-001 | Done | `src-tauri/src/session/protocol.rs` | `jitter_doubles_up_to_its_limit_and_resets_after_recovery` |
| API-002 | Done | `src-tauri/src/session/protocol.rs` | `auth_and_playback_precede_chat_and_resume_with_maximum` |
| API-003 | Done | `src-tauri/src/chat/feed.rs` | `history_is_arrival_ordered_and_live_duplicates_survive` |

## AUTH

| ID | Result | Code | Check |
| --- | --- | --- | --- |
| AUTH-001 | Done | `src-tauri/src/account.rs` | `selects_the_service_account_first_and_a_sole_mod_account_second` |
| AUTH-002 | Absent | — | — |
| AUTH-003 | Absent | — | — |
| AUTH-004 | Absent | — | — |
| AUTH-005 | Absent | — | — |
| AUTH-006 | Absent | — | — |
| AUTH-007 | Absent | — | — |
| AUTH-008 | Absent | — | — |
| AUTH-009 | Absent | — | — |
| AUTH-010 | Done | `src-tauri/src/account.rs` | `sign_out_deletes_only_the_service_credential` |
| AUTH-011 | Done | `src-tauri/src/account/disk.rs` | `only_a_changed_token_ends_a_rejection` |
| AUTH-012 | Done | `src-tauri/src/account.rs` | `an_account_switch_forgets_the_cursor` |
| AUTH-013 | Done | `src-tauri/src/account/disk.rs` | `selects_the_service_account_first_and_a_sole_mod_account_second` |
| AUTH-014 | Absent | — | — |
| AUTH-015 | Done | `src/shell/Notice.tsx` | `a connection problem stays visible and can be retried` |
| AUTH-016 | Done | `src/shell/Notice.tsx` | `rate_limit_survives_manual_retry_and_permanent_failure_stops` |

## CHAT

| ID | Result | Code | Check |
| --- | --- | --- | --- |
| CHAT-001 | Done | `src/chat/ChannelRow.tsx` | Trial |
| CHAT-002 | Done | `src-tauri/src/chat/views.rs` | `the_row_keeps_the_saved_order_and_hides_channels_without_a_player` |
| CHAT-003 | Done | `src/chat/channels.ts` | `hiding the default channel opens all channels and removes its rows from them` |
| CHAT-004 | Done | `src/chat/FeedRow.tsx` | Trial |
| CHAT-005 | Done | `src/chat/useTabDrag.ts` | `moving a tab keeps the saved place of a channel that has no tab` |
| CHAT-006 | Done | `src/settings/ChannelLayout.tsx` | `hiding the default channel opens all channels and removes its rows from them` |
| CHAT-007 | Done | `src-tauri/src/chat/views.rs` | `server_default_reveals_without_granting_access` |
| CHAT-008 | Done | `src/settings/ChannelLayout.tsx` | `rejected_setup_is_atomic_and_resets_preserve_account_data` |
| CHAT-009 | Done | `src-tauri/src/chat/views.rs` | `the_row_keeps_the_saved_order_and_hides_channels_without_a_player` |
| CHAT-010 | Done | `src-tauri/src/app/chat.rs` | `attention_is_live_only_and_combined_preserves_dots` |
| CHAT-011 | Done | `src/chat/contrast.ts` | `an unreadable color keeps its hue and turns lighter or darker` |
| CHAT-012 | Absent | — | — |
| CHAT-013 | Absent | — | — |
| CHAT-014 | Done | `src/chat/channels.ts` | `hiding the default channel opens all channels and removes its rows from them` |
| CHAT-015 | Done | `src-tauri/src/chat/send.rs` | `server_default_reveals_without_granting_access` |
| CHAT-016 | Done | `src-tauri/src/chat/send.rs` | `a bridge channel names the first thing that stops sending` |
| CHAT-017 | Done | `src-tauri/src/session.rs` | `gate_checks_final_scalars_recipients_and_bridge_routes` |
| CHAT-018 | Done | `src-tauri/src/relay/codec.rs` | `playback_validates_siblings_independently` |
| CHAT-019 | Done | `src-tauri/src/format.rs` | `only_valid_visible_urls` |
| CHAT-020 | Done | `src/shell/HeaderControls.tsx` | `a panel closes open popups, holds the focus and gives it back` |
| CHAT-021 | Absent | — | — |
| CHAT-022 | Done | `src/shell/HeaderControls.tsx` | `the_server_list_includes_the_team_and_nearby_players` |
| CHAT-023 | Done | `src/shell/HeaderControls.tsx` | `server_default_reveals_without_granting_access` |
| CHAT-024 | Absent | — | — |
| CHAT-025 | Absent | — | — |
| CHAT-026 | Done | `src-tauri/src/chat/feed.rs` | `attention_is_live_only_and_combined_preserves_dots` |
| CHAT-027 | Done | `src-tauri/src/chat/feed.rs` | `attention_is_live_only_and_combined_preserves_dots` |
| CHAT-028 | Done | `src-tauri/src/chat/feed.rs` | `attention_is_live_only_and_combined_preserves_dots` |
| CHAT-029 | Done | `src/chat/sound.ts` | `attention_is_live_only_and_combined_preserves_dots` |
| CHAT-030 | Done | `src-tauri/src/chat/feed.rs` | Trial |
| CHAT-031 | Done | `src/shell/useIdle.ts` | Trial |
| CHAT-032 | Done | `src/chat/ChannelRow.tsx` | `attention_is_live_only_and_combined_preserves_dots` |
| CHAT-033 | Done | `src-tauri/src/chat/views.rs` | Trial |
| CHAT-034 | Done | `src/chat/suggestions.ts` | `suggestions complete a command at the start and a public name at the caret` |
| CHAT-035 | Done | `src/chat/Inbox.tsx` | `suggestions complete a command at the start and a public name at the caret` |
| CHAT-036 | Done | `src/chat/Composer.tsx` | Trial |
| CHAT-037 | Done | `src/chat/MessageMenu.tsx` | Trial |
| CHAT-038 | Done | `src/chat/copy.ts` | Trial |
| CHAT-039 | Done | `src/chat/Composer.tsx` | `Enter sends once, clears the composer and leaves the focus to Rust` |
| CHAT-040 | Done | `src/chat/Composer.tsx` | `only the body of a channel command counts towards the limit` |
| CHAT-041 | Done | `src/chat/drafts.ts` | `text typed during a submission stays, and a failure keeps everything` |
| CHAT-042 | Done | `src-tauri/src/chat/send.rs` | `whisper_route_is_fenced_by_preview_and_private_audience` |
| CHAT-043 | Done | `src/chat/suggestions.ts` | `Enter completes a suggestion instead of sending` |
| CHAT-044 | Done | `src-tauri/src/chat/routes.rs` | `commands_keep_inner_text_and_notice_contains_only_verb` |
| CHAT-045 | Done | `src-tauri/src/chat/send.rs` | `queue_is_bounded_paced_and_only_unwritten_retries` |
| CHAT-046 | Done | `src-tauri/src/chat/send.rs` | `delivery_keeps_newer_draft_and_matches_decoded_echo` |
| CHAT-047 | Done | `src-tauri/src/session/protocol.rs` | Reading |
| CHAT-048 | Absent | — | — |
| CHAT-049 | Done | `src-tauri/src/chat.rs` | `outage_notice_only_after_thirty_seconds` |
| CHAT-050 | Done | `src/shell/Notice.tsx` | `attention_is_live_only_and_combined_preserves_dots` |
| CHAT-051 | Done | `src-tauri/src/chat/feed.rs` | `history_is_arrival_ordered_and_live_duplicates_survive` |
| CHAT-052 | Absent | — | — |
| CHAT-053 | Done | `src-tauri/src/chat/feed.rs` | `history_is_arrival_ordered_and_live_duplicates_survive` |
| CHAT-054 | Done | `src/chat/feedWindow.ts` | `the mounted window never exceeds 300 rows and always covers the viewport` |
| CHAT-055 | Done | `src/chat/useFeedScroll.ts` | Trial |
| CHAT-056 | Done | `src/chat/time.ts` | Trial |
| CHAT-057 | Done | `src/chat/FeedRow.tsx` | Trial |
| CHAT-058 | Done | `src-tauri/src/chat/feed.rs` | `inert_and_decoded_once` |
| CHAT-059 | Absent | — | — |
| CHAT-060 | Absent | — | — |
| CHAT-061 | Absent | — | — |
| CHAT-062 | Absent | — | — |
| CHAT-063 | Done | `src/shell/Hints.tsx` | Trial |
| CHAT-064 | Done | `src/chat/whispers.ts` | `whispers form one thread per name, and a search reads every message` |
| CHAT-065 | Done | `src/chat/Inbox.tsx` | `whisper_route_is_fenced_by_preview_and_private_audience` |
| CHAT-066 | Done | `src/chat/Chat.tsx` | `whisper_route_is_fenced_by_preview_and_private_audience` |
| CHAT-067 | Done | `src-tauri/src/chat/views.rs` | `whisper_route_is_fenced_by_preview_and_private_audience` |
| CHAT-068 | Absent | — | — |
| CHAT-069 | Done | `src-tauri/src/chat/routes.rs` | `whisper_route_is_fenced_by_preview_and_private_audience` |
| CHAT-070 | Done | `src-tauri/src/chat/routes.rs` | `whisper_route_is_fenced_by_preview_and_private_audience` |
| CHAT-071 | Done | `src/chat/EmojiPicker.tsx` | Trial |
| CHAT-072 | Done | `src-tauri/src/settings/mod.rs` | `rejected_setup_is_atomic_and_resets_preserve_account_data` |
| CHAT-073 | Done | `src-tauri/src/format.rs` | `inert_and_decoded_once` |
| CHAT-074 | Absent | — | — |
| CHAT-075 | Done | `src-tauri/src/format.rs` | `only_valid_visible_urls` |
| CHAT-076 | Absent | — | — |
| CHAT-080 | Done | `src/chat/FeedRow.tsx` | `only_valid_visible_urls` |
| CHAT-081 | Done | `src-tauri/src/chat/routes.rs` | `wiki_term_stays_in_one_path_segment` |
| CHAT-082 | Done | `src-tauri/src/app/chat.rs` | `wiki_term_stays_in_one_path_segment` |
| CHAT-083 | Done | `src-tauri/src/format.rs` | `only_valid_visible_urls` |
| CHAT-084 | Done | `src-tauri/src/chat/routes.rs` | Reading |
| CHAT-085 | Done | `src-tauri/src/chat/routes.rs` | Reading |
| CHAT-086 | Done | `src-tauri/src/chat/routes.rs` | Reading |
| CHAT-087 | Done | `src-tauri/src/chat/routes.rs` | Reading |
| CHAT-088 | Done | `src-tauri/src/format.rs` | `only_valid_visible_urls` |
| CHAT-089 | Absent | — | — |
| CHAT-090 | Absent | — | — |
| CHAT-091 | Done | `src-tauri/src/chat/routes.rs` | `delivery_keeps_newer_draft_and_matches_decoded_echo` |
| CHAT-092 | Absent | — | — |
| CHAT-093 | Absent | — | — |
| CHAT-094 | Absent | — | — |
| CHAT-095 | Absent | — | — |
| CHAT-096 | Done | `src-tauri/src/chat/routes.rs` | `a rejected message stays in the composer and shows the reason` |
| CHAT-097 | Absent | — | — |
| CHAT-098 | Absent | — | — |
| CHAT-099 | Absent | — | — |
| CHAT-100 | Absent | — | — |
| CHAT-101 | Absent | — | — |
| CHAT-102 | Absent | — | — |
| CHAT-103 | Absent | — | — |
| CHAT-104 | Absent | — | — |
| CHAT-105 | Absent | — | — |
| CHAT-106 | Absent | — | — |
| CHAT-107 | Absent | — | — |
| CHAT-108 | Absent | — | — |
| CHAT-109 | Absent | — | — |
| CHAT-110 | Absent | — | — |
| CHAT-111 | Absent | — | — |
| CHAT-112 | Absent | — | — |
| CHAT-113 | Done | `src-tauri/src/chat/feed.rs` | `ignored_game_row_reveals_on_unignore_and_links_require_visible_row` |
| CHAT-114 | Done | `src-tauri/src/settings/mod.rs` | `rejected_setup_is_atomic_and_resets_preserve_account_data` |
| CHAT-115 | Absent | — | — |
| CHAT-116 | Absent | — | — |
| CHAT-117 | Absent | — | — |
| CHAT-118 | Absent | — | — |
| CHAT-119 | Absent | — | — |
| CHAT-120 | Absent | — | — |
| CHAT-121 | Absent | — | — |
| CHAT-122 | Absent | — | — |
| CHAT-123 | Absent | — | — |
| CHAT-124 | Absent | — | — |
| CHAT-125 | Absent | — | — |
| CHAT-126 | Absent | — | — |
| CHAT-127 | Done | `src/chat/LocalHelp.tsx` | Trial |
| CHAT-128 | Done | `src-tauri/src/chat/routes.rs` | `validate_final_body_and_fence_completion_across_accounts` |
| CHAT-129 | Done | `src-tauri/src/chat/send.rs` | `commands_keep_inner_text_and_notice_contains_only_verb` |
| CHAT-130 | Done | `src-tauri/src/chat/send.rs` | `server_default_reveals_without_granting_access` |
| CHAT-131 | Absent | — | — |
| CHAT-132 | Done | `src-tauri/src/chat/send.rs` | `delivery_keeps_newer_draft_and_matches_decoded_echo` |
| CHAT-133 | Done | `src-tauri/src/chat/whispers.rs` | `whispers form one thread per name, and a search reads every message` |
| CHAT-134 | Done | `src-tauri/src/format.rs` | `inert_and_decoded_once` |
| CHAT-135 | Done | `src/shell/HeaderControls.tsx` | `queue_is_bounded_paced_and_only_unwritten_retries` |

## WIN

| ID | Result | Code | Check |
| --- | --- | --- | --- |
| WIN-001 | Done | `src-tauri/src/app/startup.rs` | Trial |
| WIN-002 | Done | `src-tauri/src/app/startup.rs` | Trial |
| WIN-003 | Done | `src-tauri/src/platform/windows/overlay.rs` | Trial |
| WIN-004 | Done | `src-tauri/src/platform/linux/window.rs` | Trial |
| WIN-005 | Done | `src-tauri/src/window/activation.rs` | `passive_show_and_unfocused_hide_never_request_activation` |
| WIN-006 | Done | `src-tauri/src/window/activation.rs` | `insert_restores_input_before_show_and_waits_for_verified_ownership` |
| WIN-007 | Done | `src-tauri/src/lifecycle/commands.rs` | `return_precedes_hide_even_on_denial_and_new_activation_revokes_blur` |
| WIN-008 | Done | `src-tauri/src/lifecycle.rs` | `linux_gate_requires_two_consecutive_misses_and_preserves_explicit_hide` |
| WIN-009 | Done | `src-tauri/src/lifecycle/commands.rs` | `linux_gate_requires_two_consecutive_misses_and_preserves_explicit_hide` |
| WIN-010 | Done | `src-tauri/src/window/input.rs` | `input_guard_expires_and_modal_overrides_manual` |
| WIN-011 | Done | `src/shell/Notice.tsx` | `a change of manual click-through shows a notice` |
| WIN-012 | Done | `src-tauri/src/window/input.rs` | `hover_rounds_outward_and_rejects_invalid_layout` |
| WIN-013 | Done | `src-tauri/src/window/input.rs` | `input_guard_expires_and_modal_overrides_manual` |
| WIN-014 | Done | `src-tauri/src/platform/windows/overlay.rs` | `insert_restores_input_before_show_and_waits_for_verified_ownership` |
| WIN-015 | Done | `src/shell/useComposerFocus.ts` | Trial |
| WIN-016 | Done | `src-tauri/src/window/activation.rs` | `return_precedes_hide_even_on_denial_and_new_activation_revokes_blur` |
| WIN-017 | Done | `src-tauri/src/platform/windows/overlay.rs` | Trial |
| WIN-018 | Done | `src-tauri/src/platform/linux/window.rs` | Trial |
| WIN-019 | Done | `src-tauri/src/platform/windows/overlay.rs` | Trial |
| WIN-020 | Done | `src/settings/Dialog.tsx` | `modal_drag_keeps_the_saved_size_and_preset_supersedes_restore` |
| WIN-021 | Done | `src-tauri/src/window/placement.rs` | `modal_drag_keeps_the_saved_size_and_preset_supersedes_restore` |
| WIN-022 | Done | `src/shell/ResizeHandles.tsx` | `a_captured_resize_holds_the_opposite_edges_and_is_saved` |
| WIN-023 | Done | `src-tauri/src/window/transition.rs` | `incidental_drift_snap_and_hot_unplug_preserve_ordinary_geometry` |
| WIN-024 | Done | `src-tauri/src/window/geometry.rs` | `incidental_drift_snap_and_hot_unplug_preserve_ordinary_geometry` |
| WIN-025 | Done | `src-tauri/src/window/placement.rs` | `incidental_drift_snap_and_hot_unplug_preserve_ordinary_geometry` |
| WIN-026 | Done | `src-tauri/src/window/placement.rs` | `modal_drag_keeps_the_saved_size_and_preset_supersedes_restore` |
| WIN-027 | Done | `src-tauri/src/window/placement.rs` | `size_persists_only_observed_bounds_and_rejects_late_readback` |
| WIN-028 | Done | `src-tauri/src/window/placement.rs` | `temporary_modal_placement_never_replaces_normal_origin` |
| WIN-029 | Done | `src-tauri/src/window.rs` | `output_reconciliation_withdraws_stale_probes_and_ambiguous_intersections` |
| WIN-030 | Done | `src/shell/useIdle.ts` | Trial |
| WIN-031 | Done | `src-tauri/src/window/transition.rs` | `collapsed_move_keeps_origin_and_native_minimum_does_not_loop` |
| WIN-032 | Done | `src-tauri/src/window/input.rs` | `interrupted_collapse_and_native_minimum_preserve_expanded_height` |
| WIN-033 | Done | `src/shell/useCollapse.ts` | `interrupted_collapse_and_native_minimum_preserve_expanded_height` |
| WIN-034 | Done | `src-tauri/src/window/transition.rs` | `collapsed_move_keeps_origin_and_native_minimum_does_not_loop` |
| WIN-035 | Done | `src/styles/useAppearance.ts` | `applies theme, font, opacity, scanlines and chat scale to document root` |
| WIN-036 | Done | `src/styles/useAppearance.ts` | `applies theme, font, opacity, scanlines and chat scale to document root` |
| WIN-037 | Done | `src/styles/themes.css` | Reading |
| WIN-038 | Done | `src/styles/themes.css` | `disables scanlines at zero and unsets zoom at 14pt` |
| WIN-039 | Done | `src/styles/base.css` | Reading |
| WIN-040 | Done | `src-tauri/src/platform/linux/webview.rs` | Trial |
| WIN-041 | Done | `src/shell/messages.ts` | Trial |
| WIN-042 | Done | `src-tauri/src/platform/linux/backend.rs` | `keeps_the_renderer_that_the_user_chose` |
| WIN-043 | Done | `src-tauri/src/app/native/linux.rs` | `loads_one_script_per_map_and_unloads_it` |
| WIN-044 | Done | `packaging/linux/text-chat-overlay-keepabove.kwinrule` | `the_shipped_rule_file_equals_the_managed_rule` |
| WIN-045 | Done | `src-tauri/src/platform/linux/panels.rs` | `records_the_original_modes_and_restores_them_after_a_crash` |
| WIN-046 | Done | `src-tauri/src/app/native/linux.rs` | `pins_once_and_unpins` |
| WIN-047 | Done | `src-tauri/src/platform/linux/window.rs` | Trial |
| WIN-048 | Done | `src-tauri/src/platform/linux/stacking.rs` | `selects_the_desktop_from_the_session_variables` |
| WIN-049 | Done | `src-tauri/src/platform/linux/detector.rs` | `reports_the_strongest_gamescope_grab_only_for_its_own_options` |
| WIN-050 | Done | `src-tauri/src/app/integration.rs` | `reads_only_the_global_driver_section` |
| WIN-051 | Done | `src-tauri/src/app/integration.rs` | `repairs_only_a_stopped_game_and_verifies_the_registry` |
| WIN-052 | Done | `src/styles/themes.ts` | `font resolution and scale clamping handle invalid and extreme values` |
| WIN-053 | Done | `src/shell/StartupStrip.tsx` | Reading |

## LIFE

| ID | Result | Code | Check |
| --- | --- | --- | --- |
| LIFE-001 | Done | `src-tauri/src/desktop/autostart.rs` | `packaging_defaults_never_override_an_explicit_choice` |
| LIFE-002 | Done | `src-tauri/src/desktop/autostart/linux.rs` | `writes_and_removes_one_quoted_entry` |
| LIFE-003 | Done | `src-tauri/src/app/startup.rs` | `a_portable_profile_stays_beside_the_executable` |
| LIFE-004 | Done | `src-tauri/src/app/surface.rs` | `startup_records_samples_without_showing_until_ready` |
| LIFE-005 | Absent | — | — |
| LIFE-006 | Done | `src-tauri/src/settings/load.rs` | `migrate_fields_independently_without_restoring_cleared_bindings` |
| LIFE-007 | Done | `src-tauri/src/desktop/tray.rs` | `setup_handoff_throttles_denials_but_allows_direct_recovery` |
| LIFE-008 | Done | `src-tauri/src/platform/linux/backend.rs` | `keeps_the_renderer_that_the_user_chose` |
| LIFE-009 | Done | `src-tauri/src/platform/windows/process.rs` | `matches_complete_game_names_only` |
| LIFE-010 | Done | `src-tauri/src/platform/windows/process.rs` | `presence_errors_break_streak_and_hidden_game_maintains_demand` |
| LIFE-011 | Done | `src-tauri/src/platform/linux/detector.rs` | `matches_a_complete_argument_by_basename` |
| LIFE-012 | Done | `src-tauri/src/platform/linux/detector.rs` | `matches_a_complete_argument_by_basename` |
| LIFE-013 | Done | `src-tauri/src/lifecycle.rs` | `presence_errors_break_streak_and_hidden_game_maintains_demand` |
| LIFE-014 | Done | `src-tauri/src/platform/windows/foreground.rs` | `stale_windows_foreground_releases_keys_without_hiding` |
| LIFE-015 | Done | `src-tauri/src/platform/linux/foreground.rs` | `three_consecutive_crashes_switch_the_tool_and_then_end_detection` |
| LIFE-016 | Done | `src-tauri/src/lifecycle.rs` | `linux_gate_requires_two_consecutive_misses_and_preserves_explicit_hide` |
| LIFE-017 | Done | `src-tauri/src/lifecycle.rs` | `presence_errors_break_streak_and_hidden_game_maintains_demand` |
| LIFE-018 | Done | `src-tauri/src/lifecycle.rs` | `presence_errors_break_streak_and_hidden_game_maintains_demand` |
| LIFE-019 | Done | `src-tauri/src/lifecycle/commands.rs` | `linux_gate_requires_two_consecutive_misses_and_preserves_explicit_hide` |
| LIFE-020 | Done | `src-tauri/src/lifecycle/commands.rs` | `setup_handoff_throttles_denials_but_allows_direct_recovery` |
| LIFE-021 | Done | `src-tauri/src/lifecycle/commands.rs` | Reading |
| LIFE-022 | Done | `src-tauri/src/lifecycle/commands.rs` | `setup_handoff_throttles_denials_but_allows_direct_recovery` |
| LIFE-023 | Done | `src-tauri/src/lifecycle/commands.rs` | `linux_gate_requires_two_consecutive_misses_and_preserves_explicit_hide` |
| LIFE-024 | Done | `src-tauri/src/lifecycle/commands.rs` | Reading |
| LIFE-025 | Absent | — | — |
| LIFE-026 | Absent | — | — |
| LIFE-027 | Done | `src-tauri/src/lifecycle.rs` | `setup_handoff_throttles_denials_but_allows_direct_recovery` |
| LIFE-028 | Done | `src-tauri/src/desktop/notifications.rs` | Trial |
| LIFE-029 | Done | `src-tauri/src/app/integration.rs` | Trial |
| LIFE-030 | Done | `src-tauri/src/desktop/tray.rs` | Trial |
| LIFE-031 | Done | `src-tauri/src/desktop/tray.rs` | `stale_windows_foreground_releases_keys_without_hiding` |
| LIFE-032 | Done | `src-tauri/src/desktop/tray.rs` | Trial |
| LIFE-033 | Done | `src-tauri/src/desktop/tray.rs` | Trial |
| LIFE-034 | Done | `src-tauri/src/desktop/tray.rs` | `packaging_defaults_never_override_an_explicit_choice` |
| LIFE-035 | Done | `src-tauri/src/desktop/tray.rs` | Trial |
| LIFE-036 | Done | `src-tauri/src/desktop/tray.rs` | `records_the_original_modes_and_restores_them_after_a_crash` |
| LIFE-037 | Done | `src-tauri/src/app/settings.rs` | Trial |
| LIFE-038 | Done | `src-tauri/src/app/integration.rs` | Trial |
| LIFE-039 | Done | `src/shell/HeaderControls.tsx` | `the menu offers Quit only without a tray` |
| LIFE-040 | Done | `src-tauri/src/app/shutdown.rs` | `quit_during_grace_is_terminal` |
| LIFE-041 | Done | `src-tauri/src/lifecycle.rs` | `grace_is_confirmed_and_never_extended` |
| LIFE-042 | Absent | — | — |
| LIFE-043 | Absent | — | — |
| LIFE-044 | Absent | — | — |
| LIFE-045 | Absent | — | — |
| LIFE-046 | Done | `src-tauri/src/diagnostics.rs` | `maximum_verbosity_never_formats_payloads` |
| LIFE-047 | Done | `src-tauri/src/diagnostics.rs` | `maximum_verbosity_never_formats_payloads` |
| LIFE-048 | Done | `src-tauri/src/diagnostics.rs` | Reading |
| LIFE-049 | Done | `src-tauri/src/diagnostics.rs` | `maximum_verbosity_never_formats_payloads` |
| LIFE-050 | Done | `src-tauri/src/window.rs` | `a_page_that_keeps_crashing_loads_again_after_the_pause` |
| LIFE-051 | Done | `src-tauri/src/diagnostics/performance.rs` | `only_numbered_fixture_rows` |
| LIFE-052 | Absent | — | — |
| LIFE-053 | Absent | — | — |
| LIFE-054 | Absent | — | — |
| LIFE-055 | Done | `src-tauri/src/app/surface.rs` | `reports_the_strongest_gamescope_grab_only_for_its_own_options` |
| LIFE-056 | Done | `src-tauri/src/app/native/linux.rs` | `records_the_original_modes_and_restores_them_after_a_crash` |

## SET

| ID | Result | Code | Check |
| --- | --- | --- | --- |
| SET-001 | Absent | — | — |
| SET-002 | Absent | — | — |
| SET-003 | Absent | — | — |
| SET-004 | Absent | — | — |
| SET-005 | Absent | — | — |
| SET-006 | Absent | — | — |
| SET-007 | Absent | — | — |
| SET-008 | Absent | — | — |
| SET-009 | Absent | — | — |
| SET-010 | Absent | — | — |
| SET-011 | Done | `src-tauri/src/account/game_folder.rs` | `another_game_folder_needs_a_choice_and_ends_the_mod_session` |
| SET-012 | Done | `src-tauri/src/account.rs` | `a_switch_waits_for_the_save_and_ends_late_renewals` |
| SET-013 | Done | `src-tauri/src/lifecycle.rs` | `insert_restores_input_before_show_and_waits_for_verified_ownership` |
| SET-014 | Done | `src-tauri/src/lifecycle.rs` | `return_precedes_hide_even_on_denial_and_new_activation_revokes_blur` |
| SET-015 | Done | `src-tauri/src/lifecycle.rs` | `setup_handoff_throttles_denials_but_allows_direct_recovery` |
| SET-016 | Done | `src-tauri/src/chat/views.rs` | Trial |
| SET-017 | Done | `src-tauri/src/chat/views.rs` | Trial |
| SET-018 | Done | `src-tauri/src/chat/views.rs` | Trial |
| SET-019 | Done | `src-tauri/src/chat/views.rs` | Trial |
| SET-020 | Done | `src-tauri/src/window/input.rs` | `input_guard_expires_and_modal_overrides_manual` |
| SET-021 | Done | `src-tauri/src/chat/feed.rs` | `history_is_arrival_ordered_and_live_duplicates_survive` |
| SET-022 | Done | `src-tauri/src/chat/feed.rs` | `attention_is_live_only_and_combined_preserves_dots` |
| SET-023 | Done | `src/chat/sound.ts` | `attention_is_live_only_and_combined_preserves_dots` |
| SET-024 | Done | `src/chat/sound.ts` | `appearance and notification sliders enforce documented ranges and steps` |
| SET-025 | Done | `src-tauri/src/settings/model.rs` | `migrate_fields_independently_without_restoring_cleared_bindings` |
| SET-026 | Done | `src-tauri/src/app/commands.rs` | `modal_drag_keeps_the_saved_size_and_preset_supersedes_restore` |
| SET-027 | Done | `src-tauri/src/window/geometry.rs` | `size_persists_only_observed_bounds_and_rejects_late_readback` |
| SET-028 | Done | `src-tauri/src/window/geometry.rs` | `size_persists_only_observed_bounds_and_rejects_late_readback` |
| SET-029 | Absent | — | — |
| SET-030 | Done | `src/shell/HeaderControls.tsx` | Trial |
| SET-031 | Done | `src/chat/ChannelRow.tsx` | `attention_is_live_only_and_combined_preserves_dots` |
| SET-032 | Done | `src/styles/useAppearance.ts` | `applies theme, font, opacity, scanlines and chat scale to document root` |
| SET-033 | Done | `src/styles/useAppearance.ts` | `font resolution and scale clamping handle invalid and extreme values` |
| SET-034 | Done | `src/styles/useAppearance.ts` | `applies theme, font, opacity, scanlines and chat scale to document root` |
| SET-035 | Done | `src/styles/useAppearance.ts` | `appearance and notification sliders enforce documented ranges and steps` |
| SET-036 | Done | `src/styles/useAppearance.ts` | `disables scanlines at zero and unsets zoom at 14pt` |
| SET-037 | Done | `src/styles/useAppearance.ts` | `font resolution and scale clamping handle invalid and extreme values` |
| SET-038 | Done | `src/shell/Hints.tsx` | Trial |
| SET-039 | Done | `src/shell/useIdle.ts` | Trial |
| SET-040 | Done | `src/shell/useCollapse.ts` | `interrupted_collapse_and_native_minimum_preserve_expanded_height` |
| SET-041 | Absent | — | — |
| SET-042 | Done | `src/shell/useIdle.ts` | `appearance and notification sliders enforce documented ranges and steps` |
| SET-043 | Done | `src/chat/FeedRow.tsx` | Trial |
| SET-044 | Done | `src/chat/time.ts` | Trial |
| SET-045 | Absent | — | — |
| SET-046 | Absent | — | — |
| SET-047 | Absent | — | — |
| SET-048 | Absent | — | — |
| SET-049 | Absent | — | — |
| SET-050 | Absent | — | — |
| SET-051 | Absent | — | — |
| SET-052 | Done | `src-tauri/src/settings/mod.rs` | `rejected_setup_is_atomic_and_resets_preserve_account_data` |
| SET-053 | Done | `src-tauri/src/chat/views.rs` | `moving a tab keeps the saved place of a channel that has no tab` |
| SET-054 | Done | `src-tauri/src/chat/views.rs` | `hiding the default channel opens all channels and removes its rows from them` |
| SET-055 | Done | `src-tauri/src/chat/views.rs` | `server_default_reveals_without_granting_access` |
| SET-056 | Done | `src-tauri/src/settings/mod.rs` | `rejected_setup_is_atomic_and_resets_preserve_account_data` |
| SET-057 | Done | `src-tauri/src/settings/model.rs` | `colors_accept_only_six_digits` |
| SET-058 | Done | `src-tauri/src/settings/model.rs` | `the_row_keeps_the_saved_order_and_hides_channels_without_a_player` |
| SET-059 | Absent | — | — |
| SET-060 | Absent | — | — |
| SET-061 | Done | `src-tauri/src/desktop/autostart.rs` | `unrelated_writes_leave_start_at_login_unset` |
| SET-062 | Done | `src-tauri/src/window/input.rs` | `input_guard_expires_and_modal_overrides_manual` |
| SET-063 | Done | `src-tauri/src/window/input.rs` | `hover_rounds_outward_and_rejects_invalid_layout` |
| SET-064 | Absent | — | — |
| SET-065 | Done | `src-tauri/src/platform/linux/panels.rs` | `records_the_original_modes_and_restores_them_after_a_crash` |
| SET-066 | Done | `src-tauri/src/platform/linux/panels.rs` | `keeps_the_record_until_the_restoration_succeeds` |
| SET-067 | Done | `src-tauri/src/platform/linux/cursor_lock.rs` | `repairs_only_a_stopped_game_and_verifies_the_registry` |
| SET-068 | Done | `src-tauri/src/app/native/linux.rs` | Trial |
| SET-069 | Done | `src-tauri/src/diagnostics.rs` | `maximum_verbosity_never_formats_payloads` |
| SET-070 | Done | `src-tauri/src/window/placement.rs` | `size_persists_only_observed_bounds_and_rejects_late_readback` |
| SET-071 | Done | `src-tauri/src/window/geometry.rs` | `interrupted_collapse_and_native_minimum_preserve_expanded_height` |
| SET-072 | Done | `src-tauri/src/lifecycle.rs` | `linux_gate_requires_two_consecutive_misses_and_preserves_explicit_hide` |
| SET-073 | Done | `src-tauri/src/chat/views.rs` | `the_row_keeps_the_saved_order_and_hides_channels_without_a_player` |
| SET-074 | Done | `src-tauri/src/chat/views.rs` | `server_default_reveals_without_granting_access` |
| SET-075 | Done | `src-tauri/src/chat/feed.rs` | `attention_is_live_only_and_combined_preserves_dots` |
| SET-076 | Done | `src-tauri/src/settings/mod.rs` | `setup wizard gates step 1 on usable account and submits bindings on finish` |
| SET-077 | Done | `src-tauri/src/settings/load.rs` | `migrate_fields_independently_without_restoring_cleared_bindings` |
| SET-078 | Done | `src-tauri/src/settings/load.rs` | `invalid_saved_keys_use_defaults_but_clears_survive` |
| SET-079 | Done | `src-tauri/src/settings/load.rs` | `quarantine_precedes_replacement_and_newer_schema_blocks_all_saves` |
| SET-080 | Absent | — | — |
| SET-081 | Absent | — | — |
| SET-082 | Absent | — | — |
| SET-083 | Absent | — | — |
| SET-084 | Absent | — | — |
| SET-085 | Absent | — | — |
| SET-086 | Absent | — | — |
| SET-087 | Absent | — | — |
| SET-088 | Done | `src-tauri/src/settings/persistence.rs` | `coalesce_latest_edit_serialize_and_retry_only_unsaved_changes` |
| SET-089 | Done | `src/shell/App.tsx` | `Escape closes the open menu before it leaves the composer` |
| SET-090 | Done | `src/shell/useCollapse.ts` | `interrupted_collapse_and_native_minimum_preserve_expanded_height` |
| SET-091 | Done | `src/settings/SetupPanel.tsx` | `setup wizard gates step 1 on usable account and submits bindings on finish` |
| SET-092 | Done | `src/settings/SetupPanel.tsx` | `setup wizard gates step 1 on usable account and submits bindings on finish` |
| SET-093 | Done | `src/settings/SetupPanel.tsx` | `setup wizard gates step 1 on usable account and submits bindings on finish` |
| SET-094 | Done | `src-tauri/src/settings/mod.rs` | `rejected_setup_is_atomic_and_resets_preserve_account_data` |
| SET-095 | Done | `src-tauri/src/account.rs` | `sign_out_deletes_only_the_service_credential` |
| SET-096 | Done | `src/settings/shortcuts.ts` | `normalizes modifiers, letters, arrows, Space, Return and a literal plus` |
| SET-097 | Done | `src/chat/ChannelRow.tsx` | Trial |
| SET-098 | Done | `src/shell/surface.ts` | Reading |
| SET-099 | Done | `src-tauri/src/settings/mod.rs` | Trial |

## BRG

| ID | Result | Code | Check |
| --- | --- | --- | --- |
| BRG-001 | Done | `bridge-mod/package.py` | `test_build_is_reproducible_and_complete` |
| BRG-002 | Done | `src-tauri/src/bridge/paths.rs` | `discovery_deduplicates_aliases_before_the_first_export` |
| BRG-003 | Done | `src-tauri/src/app/bridge.rs` | `finds_the_game_in_every_steam_library` |
| BRG-004 | Done | `bridge-mod/TextChatBridgeStorage.hx` | `test_storage_responses_use_gfx_reader` |
| BRG-005 | Done | `bridge-mod/TextChatBridgeStorage.hx` | `test_storage_responses_use_gfx_reader` |
| BRG-006 | Done | `src-tauri/src/bridge.rs` | `discovery_repeats_until_a_file_counts_and_keeps_known_files` |
| BRG-007 | Done | `src-tauri/src/bridge.rs` | `the_first_file_that_counts_supplies_the_data` |
| BRG-008 | Done | `src-tauri/src/bridge/held.rs` | `values_last_through_a_reload_and_end_after_five_minutes` |
| BRG-009 | Done | `src-tauri/src/bridge/export.rs` | `an_unreadable_file_changes_nothing` |
| BRG-010 | Done | `src-tauri/src/bridge.rs` | `a_game_exit_another_account_or_a_sleep_clears_the_data` |
| BRG-011 | Done | `src-tauri/src/bridge/sender.rs` | `a_server_is_joined_once_per_connection` |
| BRG-012 | Done | `src-tauri/src/chat/send.rs` | `gate_checks_final_scalars_recipients_and_bridge_routes` |
| BRG-013 | Done | `src-tauri/src/chat/send.rs` | `gate_checks_final_scalars_recipients_and_bridge_routes` |
| BRG-014 | Done | `src-tauri/src/chat/send.rs` | `gate_checks_final_scalars_recipients_and_bridge_routes` |
| BRG-015 | Done | `src-tauri/src/chat/views.rs` | `a bridge channel names the first thing that stops sending` |
| BRG-016 | Done | `src-tauri/src/chat/feed.rs` | `history_is_arrival_ordered_and_live_duplicates_survive` |
| BRG-017 | Done | `src-tauri/src/session.rs` | `auth_and_playback_precede_chat_and_resume_with_maximum` |
| BRG-018 | Done | `src-tauri/src/chat/feed.rs` | `server_default_reveals_without_granting_access` |
| BRG-019 | Done | `src/shell/HeaderControls.tsx` | Trial |
| BRG-020 | Absent | — | — |
| BRG-021 | Absent | — | — |
| BRG-022 | Absent | — | — |
| BRG-023 | Done | `src-tauri/src/chat/send.rs` | `text typed during a submission stays, and a failure keeps everything` |

## BLD

| ID | Result | Code | Check |
| --- | --- | --- | --- |
| BLD-001 | Done | `packaging/build.mjs` | Trial |
| BLD-002 | Done | `packaging/build.mjs` | Trial |
| BLD-003 | Done | `packaging/build.mjs` | Trial |
| BLD-004 | Done | `packaging/build.mjs` | Trial |
| BLD-005 | Done | `packaging/archives/build.mjs` | `release ZIPs contain only the expected payload and reproducible checksums` |
| BLD-006 | Done | `packaging/archives/build.mjs` | `release ZIPs contain only the expected payload and reproducible checksums` |
| BLD-007 | Done | `packaging/archives/build.mjs` | `release ZIPs contain only the expected payload and reproducible checksums` |
| BLD-008 | Done | `packaging/archives/build.mjs` | `release ZIPs contain only the expected payload and reproducible checksums` |
| BLD-009 | Done | `packaging/archives/build.mjs` | `release ZIPs contain only the expected payload and reproducible checksums` |
| BLD-010 | Done | `packaging/archives/build.mjs` | `release ZIPs contain only the expected payload and reproducible checksums` |
| BLD-011 | Done | `packaging/archives/build.mjs` | `release ZIPs contain only the expected payload and reproducible checksums` |
| BLD-012 | Done | `packaging/cli/install.ps1` | Trial |
| BLD-013 | Done | `packaging/cli/install.sh` | `managed AppImage plan, verification, upgrade and removal` |
| BLD-014 | Done | `packaging/cli/uninstall.sh` | `managed AppImage plan, verification, upgrade and removal` |
| BLD-015 | Done | `.github/workflows/ci.yml` | Trial |
| BLD-016 | Absent | — | — |
| BLD-017 | Done | `packaging/build.mjs` | Trial |
| BLD-018 | Done | `packaging/build.mjs` | Trial |
| BLD-019 | Done | `packaging/windows/hooks.nsh` | Trial |
| BLD-020 | Done | `packaging/archives/build.mjs` | `release ZIPs contain only the expected payload and reproducible checksums` |
| BLD-021 | Absent | — | — |
| BLD-022 | Done | `packaging/release/sign.ps1` | `scan requires completed results for the exact file` |
| BLD-023 | Done | `packaging/publish/nexus.ts` | `Nexus prefers current descriptions, skips existing versions and blocks Old files` |
| BLD-024 | Done | `packaging/publish/discord.ts` | `Discord cuts at a full line, restricts mentions and retries only known failures` |
| BLD-025 | Done | `packaging/publish/config.ts` | `reports invalid names together without credential values` |

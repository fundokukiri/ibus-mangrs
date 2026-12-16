// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! GUI widget scenarios, grouped by topic. support.rs holds the shared helpers;
//! each other file holds one group of scenarios. Most scenarios are plain functions
//! called from gtk_widget_scenarios, because GTK initializes once per process.

use super::*;

mod support;
use support::*;

mod combos;
use combos::*;
mod editors;
use editors::*;
mod shortcuts;
use shortcuts::*;
mod app_rules;
use app_rules::*;
mod settings_rows;
use settings_rows::*;
mod nhip;
use nhip::*;
mod window_layout;
use window_layout::*;
mod debug_about;
use debug_about::*;
mod experimental;
use experimental::*;
mod language_save;
use language_save::*;

#[test]
fn restart_script_respawns_the_xim_bridge_on_wayland() {
    // The Wayland restart must bring ibus-x11 back: nothing else respawns
    // the bridge (the distro hook runs once per login) and XIM apps lose
    // input until the next logout without it.
    let script = pages::other::restart_script(Some("wayland"));
    assert!(script.starts_with("ibus restart"));
    assert!(
        script.contains("pgrep -x ibus-x11"),
        "skip the spawn when a bridge already runs: {script}"
    );
    assert!(
        script.contains("nohup /usr/lib/ibus/ibus-x11"),
        "spawn the bridge the way the distro hook does: {script}"
    );
    assert_eq!(
        pages::other::restart_script(Some("x11")),
        "ibus restart",
        "an X11 session keeps its own bridge under the daemon's --xim"
    );
}

/// GTK initializes once per process and only ever on the thread that did
/// it, while libtest hands every `#[test]` its own thread — separate GTK
/// tests flake with "Attempted to initialize GTK from two different
/// threads" depending on the scheduler. One test runs every widget
/// scenario sequentially on the one thread that initialized GTK; each
/// scenario keeps its own assertions. Needs a display, and fails rather
/// than skips without one (see `virtual_display`).
#[test]
fn gtk_widget_scenarios() {
    // Serialized against the text.rs language tests: both sides read the
    // process-global language, and libtest runs tests on separate threads.
    let _g = crate::gui::text::LANG_TEST_LOCK
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    // No silent skip: a suite that quietly tested nothing would still look
    // like a green gate, so a missing display is a failure that names the
    // supported way to run it.
    if gtk4::init().is_err() {
        panic!("gui: GTK could not start — run ./scripts/gui-test.sh");
    }
    // These scenarios present real windows, and the owner asked for none
    // flashing over the desktop they work on: a compositor that is not the
    // virtual broadway display means a misconfigured run, which fails loudly
    // here instead of quietly drawing on someone's screen.
    if !virtual_display() {
        panic!(
            "gui: refusing to open windows on the real desktop — run \
             ./scripts/gui-test.sh, or set MANGRS_GUI_TESTS=1 to allow it"
        );
    }
    // Sandbox the config dir for the whole scenario run: the rebuild
    // scenario drives the REAL row handler, whose save funnel writes the
    // config files. Concurrent unit tests keep reading the sandboxed dir —
    // they are self-contained writers, so that stays consistent.
    let original_config_dir = std::env::var("XDG_CONFIG_HOME").ok();
    let sandbox = crate::test_support::TempDir::new("mangrs-gui-test");
    std::env::set_var("XDG_CONFIG_HOME", sandbox.path());
    refresh_round_trips_every_widget();
    shortcut_helpers_render_and_capture();
    external_reload_refreshes_without_saving();
    row_texts_render_as_plain_text();
    nhip_table_edits_and_resets_every_timing();
    nhip_rows_name_their_config_key();
    nhip_header_carries_the_reset();
    nhip_rows_name_their_modes();
    the_switch_rows_fade_with_their_switch();
    the_timing_catalogue_matches_the_table();
    rules_add_group_merges_the_focus_chip();
    rule_rows_round_trip_through_read();
    a_rule_row_offers_per_app_tuning();
    the_app_dialog_marks_only_the_rows_that_differ();
    the_app_dialog_offers_every_per_app_setting();
    the_tuning_dialog_writes_and_clears_an_app_block();
    the_per_app_tuning_window_can_be_closed();
    closing_the_tuning_popup_saves_the_number();
    the_behaviour_rows_write_and_drop_overrides();
    the_address_bar_row_maps_both_keys();
    the_trial_rows_follow_the_trial_gate();
    the_choice_rows_carry_the_settings_windows_own_items();
    the_retone_row_carries_one_choice_for_the_pair();
    the_retone_row_never_resizes_itself();
    the_reset_puts_the_rows_back_in_front_of_the_user();
    the_import_window_offers_sources_and_lands_the_block();
    the_marker_pause_follows_the_address_bar_style();
    the_adaptive_switch_sits_on_the_tuning_page();
    a_picker_request_opens_the_app_tuning_window();
    macro_page_preview_follows_chrono();
    the_text_view_sits_in_its_card();
    the_table_draws_a_key_and_a_value_column();
    every_cell_is_a_field();
    editing_a_row_saves_the_new_value();
    editing_the_key_rewrites_the_left_side();
    escape_cancels_an_edit();
    leaving_a_cell_saves_it();
    the_delete_button_still_removes_the_row();
    the_add_button_carries_its_label();
    table_css_parses();
    close_test_windows();
    the_add_button_opens_a_dialog();
    adding_from_the_table_saves();
    a_duplicate_key_is_refused_out_loud();
    macros_editor_follows_the_switch();
    emoji_editor_follows_the_switch();
    toggling_off_releases_the_editor_caret();
    close_test_windows();
    the_debug_tab_follows_the_switch();
    close_test_windows();
    every_sidebar_row_names_a_page();
    each_column_carries_its_own_header_bar();
    the_window_can_shrink_to_fit_a_small_screen();
    close_test_windows();
    close_test_windows();
    the_search_button_opens_the_entry();
    close_test_windows();
    every_switch_on_a_page_lands_on_the_same_edge();
    close_test_windows();
    the_debug_tab_row_appears_only_with_debug_mode();
    the_open_log_pane_picks_up_what_is_written();
    the_debug_page_opens_as_one_centred_column();
    close_test_windows();
    the_merged_rows_fit_the_window_width();
    the_about_page_and_its_detail_dialog_split_the_facts();
    the_debug_page_shows_the_log_the_two_tabs_and_the_facts();
    the_debug_toggles_survive_the_live_reload();
    the_check_button_answers_in_a_dialog();
    the_suggestion_language_row_follows_the_strip_switch();
    the_shortcut_picker_groups_every_function_once();
    the_function_picker_marks_a_selected_row();
    the_dodge_row_saves_the_style_it_shows();
    the_general_tab_offers_an_update_check();
    the_extras_group_title_renders();
    close_test_windows();
    close_test_windows();
    every_switch_triggers_save();
    the_retone_switch_saves_its_key();
    the_restore_switch_saves_its_key();
    debug_mode_switch_keeps_the_dialog_choice();
    group_descriptions_become_title_tooltips();
    experimental_badge_sits_beside_the_title();
    the_atomic_rewrite_row_is_saved_and_locked_by_the_gate();
    experimental_css_parses();
    the_custom_action_names_line_up();
    hotkey_action_choices_list_every_trial_switch_and_mark_the_locked_ones();
    experimental_gate_toggle_keeps_the_saved_values();
    popover_list_buttons_read_from_the_left();
    row_popover_items_read_from_the_left();
    mode_dropdowns_list_every_mode();
    cycle_subtitle_lists_the_five_modes();
    close_test_windows();
    close_test_windows();
    experimental_gate_locks_rows_and_preserves_values();
    preferred_backend_combo_saves_loads_and_survives_the_gate();
    combo_value_stays_right_after_a_pick();
    close_test_windows();
    popup_marks_the_selected_item();
    close_test_windows();
    combo_popups_do_not_select_on_hover();
    format_combos_keep_presets_and_unknowns();
    close_test_windows();
    language_row_round_trips();
    nav_key_row_round_trips();
    the_backspace_row_offers_six_behaviours();
    language_switch_rebuilds_the_window();
    language_handler_rebuilds_both_ways();
    save_round_skips_unchanged_files_and_stamps_self_writes();
    poll_reloads_skips_self_writes();
    close_test_windows();
    save_before_poll_keeps_external_change();
    // Restore before the sandbox dir could be cleaned under a racing test.
    match original_config_dir {
        Some(dir) => std::env::set_var("XDG_CONFIG_HOME", dir),
        None => std::env::remove_var("XDG_CONFIG_HOME"),
    }
    close_test_windows();
    the_empty_log_pane_keeps_polling_for_new_lines();
    the_window_controls_survive_a_narrow_window();
    resizing_never_leaves_the_open_page();
}

/// The combo item lists (mode/charset/method/...) render in the window's
/// language; positions stay the index contract either way. `labels()` keeps a
/// direct assert on one surviving list, `mode_label` on the mode helper.
#[test]
fn labels_follow_the_language() {
    let _g = crate::gui::text::LANG_TEST_LOCK
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    set_language("vi");
    assert_eq!(labels(BACKSPACE_TONE_CHOICES)[0], "Gỡ dấu trước");
    assert_eq!(mode_label(ModeConfig::Preedit), "Gạch chân");
    set_language("en");
    assert_eq!(labels(BACKSPACE_TONE_CHOICES)[0], "Remove the mark");
    assert_eq!(mode_label(ModeConfig::Preedit), "Underline");
    // Restore for other tests; LANG is process-global and the GTK scenario
    // runner asserts Vietnamese text in a parallel thread.
    set_language("vi");
}

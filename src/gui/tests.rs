// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
use super::*;

/// True on GTK's virtual broadway display, where a presented window goes
/// nowhere the user can see. `MANGRS_GUI_TESTS=1` allows a deliberate run on
/// a real desktop; `=0` and an empty value count as off, so setting it to
/// "off" cannot open windows.
fn virtual_display() -> bool {
    let allowed =
        std::env::var("MANGRS_GUI_TESTS").is_ok_and(|value| !value.is_empty() && value != "0");
    allowed
        || gtk4::gdk::Display::default()
            .is_some_and(|d| d.backend() == gtk4::gdk::Backend::Broadway)
}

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

/// Close every mapped toplevel. The scenarios present real windows only to
/// run map-time checks; left alive, they sit frozen on the desktop for the
/// rest of the run and the session offers a force-close when the test
/// process exits.
fn close_test_windows() {
    for w in gtk4::Window::list_toplevels() {
        if let Some(win) = w.downcast_ref::<gtk4::Window>() {
            win.destroy();
        }
    }
    for _ in 0..3 {
        gtk4::glib::MainContext::default().iteration(false);
    }
}

/// Every widget below `w` matching `T`, in tree order. Test-only — the
/// combo internals (popover, value view) have no public accessors.
fn descendants<T: IsA<gtk4::Widget>>(w: &gtk4::Widget) -> Vec<T> {
    fn walk<T: IsA<gtk4::Widget>>(w: &gtk4::Widget, out: &mut Vec<T>) {
        if let Some(matched) = w.downcast_ref::<T>() {
            out.push(matched.clone());
        }
        let mut child = w.first_child();
        while let Some(c) = child {
            walk(&c, out);
            child = c.next_sibling();
        }
    }
    let mut out = Vec::new();
    walk(w, &mut out);
    out
}

/// The widened combo value stays right-aligned after a pick: the value
/// view rebuilds the item widget for the new selection, so the align poke
/// must run on the selection change too — a one-time poke left the picked
/// value at the default alignment (the text jumped toward the center
/// until the window reopened).
fn combo_value_stays_right_after_a_pick() {
    let ui = widgets();
    let page = crate::gui::pages::typing::build(&ui);
    let win = gtk4::Window::new();
    win.set_child(Some(page.upcast_ref::<gtk4::Widget>()));
    win.present();
    for _ in 0..10 {
        gtk4::glib::MainContext::default().iteration(false);
    }
    let view = combo_value_view(&ui.method).expect("the combo's value view");
    let label = first_label(&view).expect("the value label after map");
    assert_eq!(label.xalign(), 1.0, "map aligns the selected value");
    // Pick another item: the displayed label is rebuilt for it.
    let model = ui.method.model().expect("the combo model");
    let next = (ui.method.selected() + 1) % model.n_items();
    ui.method.set_selected(next);
    for _ in 0..10 {
        gtk4::glib::MainContext::default().iteration(false);
    }
    let view = combo_value_view(&ui.method).expect("the value view after pick");
    let label = first_label(&view).expect("the value label after pick");
    assert_eq!(label.xalign(), 1.0, "a pick must not reset the alignment");
}

/// The Backspace row asks one question: six behaviours in one dropdown, the
/// tone-key flag folded into the two entries it actually moves.
fn the_backspace_row_offers_six_behaviours() {
    use BackspaceToneConfig as B;
    // No language lock here: this scenario builds windows and saves config, and
    // holding the text lock across those calls deadlocked the runner.
    // Every stored pair lands on one of the six entries, and the two dead-flag
    // pairs share theirs (the mark-first models ignore the flag).
    let pairs = [
        (B::ToneFirst, true, 0),
        (B::ToneFirst, false, 0),
        (B::UnikeyWalk, true, 1),
        (B::UnikeyWalk, false, 1),
        (B::WholeChar, true, 2),
        (B::WholeChar, false, 3),
        (B::WholeCharRestore, true, 4),
        (B::WholeCharRestore, false, 5),
    ];
    for (model, follow, want) in pairs {
        assert_eq!(
            crate::gui::backspace_tone_choice(model, follow),
            want,
            "{model:?} follow={follow}"
        );
    }
    // And each entry stores its model; the flag is stored only where the
    // engine reads it, so a mark-first pair keeps whatever the file holds.
    for (model, follow, _) in pairs {
        let (stored, _) =
            crate::gui::backspace_tone_value(crate::gui::backspace_tone_choice(model, follow));
        assert_eq!(stored, model);
    }

    let ui = widgets();
    let page = crate::gui::pages::tune::build(&ui);
    let win = gtk4::Window::new();
    win.set_child(Some(page.upcast_ref::<gtk4::Widget>()));
    win.present();
    for _ in 0..10 {
        gtk4::glib::MainContext::default().iteration(false);
    }
    // One control on the row, six items in it, and a pick round-trips.
    let items = ui
        .backspace_tone
        .model()
        .and_downcast::<gtk4::StringList>()
        .map(|m| m.n_items())
        .unwrap_or(0);
    assert_eq!(items, crate::gui::BACKSPACE_TONE_CHOICES.len() as u32);
    assert_eq!(
        descendants::<adw::ComboRow>(ui.backspace_tone_row.upcast_ref()).len(),
        1,
        "one combo, not a second control beside it"
    );
    for choice in 0..6 {
        let (model, follow) = crate::gui::backspace_tone_value(choice);
        ui.backspace_tone.set_selected(choice);
        let read = ui.read();
        assert_eq!(read.backspace_tone, model, "entry {choice}");
        if !matches!(model, B::ToneFirst | B::UnikeyWalk) {
            assert_eq!(read.backspace_tone_follow_style, follow, "entry {choice}");
        }
    }
    // A mark-first pair cannot be told apart on the row, so saving it must not
    // rewrite the flag the file holds.
    Config {
        backspace_tone: B::ToneFirst,
        backspace_tone_follow_style: false,
        ..Config::default()
    }
    .save()
    .expect("seed config");
    ui.refresh(&Config::load(), &crate::macros::Macros::load());
    assert_eq!(ui.backspace_tone.selected(), 0);
    assert!(
        !ui.read().backspace_tone_follow_style,
        "the dead flag is left as the file had it"
    );
    // The row shows what the config file holds, and says what it does.
    let saved = Config {
        backspace_tone: B::WholeChar,
        backspace_tone_follow_style: false,
        ..Config::default()
    };
    ui.refresh(&saved, &crate::macros::Macros::load());
    assert_eq!(ui.backspace_tone.selected(), 3);
    let subtitle = ui
        .backspace_tone_row
        .subtitle()
        .map(|s| s.to_string())
        .unwrap_or_default();
    assert!(
        subtitle.contains("tiêng"),
        "the subtitle spells out the picked behaviour: {subtitle}"
    );
    win.destroy();
}

/// The popup list marks the combo's selected item with a checkmark: the
/// checkmark exists only in libadwaita's default factory, which the
/// widened combos replace, so the popup factory rebuilds it. With the
/// popup open, exactly one checkmark must be lit — the selected item's.
fn popup_marks_the_selected_item() {
    let ui = widgets();
    let page = crate::gui::pages::typing::build(&ui);
    let win = gtk4::Window::new();
    win.set_child(Some(page.upcast_ref::<gtk4::Widget>()));
    win.present();
    for _ in 0..10 {
        gtk4::glib::MainContext::default().iteration(false);
    }
    let popover = descendants::<gtk4::Popover>(ui.method.upcast_ref())
        .into_iter()
        .next()
        .expect("the combo popover");
    popover.present();
    for _ in 0..10 {
        gtk4::glib::MainContext::default().iteration(false);
    }
    // Template order: the inline value view first, the popup list second.
    let list = descendants::<gtk4::ListView>(ui.method.upcast_ref())
        .into_iter()
        .nth(1)
        .expect("the popup list view");
    let lit = descendants::<gtk4::Image>(list.upcast_ref())
        .into_iter()
        .filter(|icon| icon.opacity() == 1.0)
        .count();
    assert_eq!(lit, 1, "exactly the selected item carries a lit checkmark");
}

/// Combo popups must not select whatever row the pointer merely crosses:
/// libadwaita's combo template ships its popup ListView with single-click-
/// activate on, which GTK reads as "activate on click and SELECT on hover" —
/// the selected look (accent row, checkmark) swept along with the mouse
/// instead of waiting for a press. The builder turns the flag off below
/// every combo row; picking happens on click instead (see widgets.rs).
fn combo_popups_do_not_select_on_hover() {
    let ui = widgets();
    let combos = [
        &ui.method,
        &ui.mode,
        &ui.charset,
        &ui.w2u,
        &ui.nav_key_while_preedit,
        &ui.bracket,
        &ui.preferred_backend,
        &ui.language,
    ];
    for row in combos {
        let sweeps_with_hover = descendants::<gtk4::ListView>(row.upcast_ref())
            .into_iter()
            .any(|view| view.is_single_click_activate());
        assert!(
            !sweeps_with_hover,
            "{}'s popup must not select rows on hover",
            row.title()
        );
    }
}

/// While typing in a raw table, a switch turned off (by hand or by a live
/// config reload) must not leave the caret blinking in the dead editor —
/// focus is released. The text itself stays.
fn toggling_off_releases_the_editor_caret() {
    let ui = widgets();
    let page = crate::gui::pages::macros::build(&ui);
    let win = gtk4::Window::new();
    win.set_child(Some(page.upcast_ref::<gtk4::Widget>()));
    win.present();
    for _ in 0..10 {
        gtk4::glib::MainContext::default().iteration(false);
    }
    ui.macros_text.grab_focus();
    for _ in 0..10 {
        gtk4::glib::MainContext::default().iteration(false);
    }
    let scroll = find_card_scroll(page.upcast_ref()).expect("the editor card");
    // The editor must be live to take focus at all (switch on first).
    ui.macro_enabled.set_active(true);
    for _ in 0..10 {
        gtk4::glib::MainContext::default().iteration(false);
    }
    // grab_focus is unreliable in a test window the display never
    // activates; the focus-widget property is the same state the gate
    // releases.
    gtk4::prelude::GtkWindowExt::set_focus(&win, Some(&ui.macros_text));
    for _ in 0..10 {
        gtk4::glib::MainContext::default().iteration(false);
    }
    let focused = gtk4::prelude::GtkWindowExt::focus(&win);
    println!(
        "DEBUG focus after set_focus: {:?} inside={}",
        focused.as_ref().map(|f| f.type_().name().to_string()),
        focused.as_ref().is_some_and(|f| f.is_ancestor(&scroll))
    );
    assert!(
        focused.is_some_and(|f| f.is_ancestor(&scroll)),
        "the caret starts inside the editor"
    );
    ui.macro_enabled.set_active(false);
    for _ in 0..10 {
        gtk4::glib::MainContext::default().iteration(false);
    }
    let focused = gtk4::prelude::GtkWindowExt::focus(&win);
    assert!(
        !focused.is_some_and(|f| f.is_ancestor(&scroll)),
        "no caret may stay in the disabled editor"
    );
    // The text survives the round trip.
    ui.macro_enabled.set_active(true);
    for _ in 0..5 {
        gtk4::glib::MainContext::default().iteration(false);
    }
    assert!(scroll.is_sensitive());
}

/// The editor card of a raw-table page: the page's only ScrolledWindow
/// with the card class.
fn find_card_scroll(w: &gtk4::Widget) -> Option<gtk4::ScrolledWindow> {
    if let Some(s) = w.downcast_ref::<gtk4::ScrolledWindow>() {
        if s.has_css_class("card") {
            return Some(s.clone());
        }
    }
    let mut child = w.first_child();
    while let Some(c) = child {
        if let Some(s) = find_card_scroll(&c) {
            return Some(s);
        }
        child = c.next_sibling();
    }
    None
}

/// With "Bật gõ tắt" off, the macro editor visibly disables with the
/// switch (the shared editor's behavior) — but never stops saving.
fn macros_editor_follows_the_switch() {
    let ui = widgets();
    let page = crate::gui::pages::macros::build(&ui);
    let scroll = find_card_scroll(page.upcast_ref()).expect("the editor card");
    ui.macro_enabled.set_active(true);
    for _ in 0..5 {
        gtk4::glib::MainContext::default().iteration(false);
    }
    assert!(scroll.is_sensitive(), "editor editable with Gõ tắt on");
    ui.macro_enabled.set_active(false);
    for _ in 0..5 {
        gtk4::glib::MainContext::default().iteration(false);
    }
    assert!(!scroll.is_sensitive(), "editor dead with Gõ tắt off");
}

/// Same gating on the Emoji page: with "Gõ tắt emoji" off the shortcode
/// table is uneditable.
fn emoji_editor_follows_the_switch() {
    let ui = widgets();
    let page = crate::gui::pages::emoji::build(&ui);
    let scroll = find_card_scroll(page.upcast_ref()).expect("the editor card");
    ui.emoji_enabled.set_active(true);
    for _ in 0..5 {
        gtk4::glib::MainContext::default().iteration(false);
    }
    assert!(scroll.is_sensitive(), "editor editable with the switch on");
    ui.emoji_enabled.set_active(false);
    for _ in 0..5 {
        gtk4::glib::MainContext::default().iteration(false);
    }
    assert!(!scroll.is_sensitive(), "editor dead with the switch off");
}

/// The dialog the panel opened, if any.
fn add_dialog() -> adw::Dialog {
    crate::gui::pages::key_value_editor::last_dialog().expect("the add dialog")
}

/// "Thêm" opens the same kind of alert the "Khôi phục mặc định?" button opens,
/// so it is exactly as wide, with Huỷ/Thêm along its bottom.
fn the_add_button_opens_a_dialog() {
    let ui = widgets();
    let page = crate::gui::pages::macros::build(&ui);
    let reveal = find_widget_named(page.upcast_ref(), "add-reveal")
        .and_downcast::<gtk4::Button>()
        .expect("the reveal button");
    reveal.emit_clicked();
    let dialog = add_dialog();
    let alert = dialog
        .downcast_ref::<adw::AlertDialog>()
        .expect("an alert, like the reset confirmation");
    assert_eq!(
        alert.heading().as_deref(),
        Some("Thêm mục mới"),
        "titled like a confirmation"
    );
    assert!(dialog.is_visible(), "it is on screen");
    assert!(
        find_widget_named(dialog.upcast_ref(), "add-key").is_some(),
        "with the key field"
    );
    assert!(
        find_widget_named(dialog.upcast_ref(), "add-value").is_some(),
        "and the value field"
    );
    let content = find_widget_named(dialog.upcast_ref(), "add-fields").expect("the field column");
    assert!(
        content.width_request() >= 440,
        "wide enough for the fields: {}",
        content.width_request()
    );
    assert!(!reveal.is_sensitive(), "its button waits for the dialog");
    dialog.close();
}

/// Fill the dialog and press Enter, the way its button does. (A detailed
/// `response::apply` handler cannot be fired from a test: emitting the plain
/// signal carries no detail.)
fn add_through_the_dialog(page: &gtk4::Widget, key: &str, value: &str) {
    let reveal = find_widget_named(page, "add-reveal")
        .and_downcast::<gtk4::Button>()
        .expect("the reveal button");
    reveal.emit_clicked();
    let dialog = add_dialog();
    for (name, text) in [("add-key", key), ("add-value", value)] {
        let row = find_widget_named(dialog.upcast_ref(), name)
            .and_downcast::<gtk4::Editable>()
            .expect(name);
        gtk4::prelude::EditableExt::set_text(&row, text);
    }
    let row = find_widget_named(dialog.upcast_ref(), "add-key").expect("the key field");
    row.emit_by_name::<()>("apply", &[]);
}

/// A key that is already in the list is refused inside the dialog, which stays
/// open with the typed text, instead of appending a row the engine ignores.
fn a_duplicate_key_is_refused_out_loud() {
    let ui = widgets();
    ui.macros_text.buffer().set_text("tks = cảm ơn bạn");
    let page = crate::gui::pages::macros::build(&ui);
    add_through_the_dialog(page.upcast_ref(), "TKS", "khác");
    assert_eq!(
        text_of(&ui.macros_text),
        "tks = cảm ơn bạn",
        "the list is left alone"
    );
    let dialog = add_dialog();
    let label = find_widget_named(dialog.upcast_ref(), "add-error")
        .and_downcast::<gtk4::Label>()
        .expect("the complaint line");
    assert_eq!(label.text(), "Khoá này đã có rồi", "it says why");
    dialog.close();
}

/// A row added from the table must be written to the file: it never touches
/// the text view, so the text view's focus-leave save cannot fire for it (the
/// row was lost when the window was closed and reopened).
fn adding_from_the_table_saves() {
    let ui = widgets();
    let saves = Rc::new(std::cell::Cell::new(0));
    {
        let saves = saves.clone();
        *ui.save_cb.borrow_mut() = Some(Rc::new(move || saves.set(saves.get() + 1)));
    }
    let page = crate::gui::pages::macros::build(&ui);
    ui.macro_enabled.set_active(true);
    add_through_the_dialog(page.upcast_ref(), "tks", "cảm ơn bạn");
    assert_eq!(saves.get(), 1, "the page saved the new row");
    assert_eq!(
        text_of(&ui.macros_text).trim(),
        "tks = cảm ơn bạn",
        "and the row reached the buffer the save funnel writes"
    );
}

/// The table's body: the list carrying the table class.
fn table_rows(page: &gtk4::Widget) -> Vec<gtk4::ListBoxRow> {
    let list = descendants::<gtk4::ListBox>(page)
        .into_iter()
        .find(|l| l.has_css_class("table-rows"));
    let Some(list) = list else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut child = list.first_child();
    while let Some(c) = child {
        if let Some(row) = c.downcast_ref::<gtk4::ListBoxRow>() {
            out.push(row.clone());
        }
        child = c.next_sibling();
    }
    out
}

/// The two hidden fields a row keeps for editing.
fn row_entries(row: &gtk4::ListBoxRow) -> Vec<gtk4::Entry> {
    descendants::<gtk4::Entry>(row.upcast_ref())
}

/// The first controller of one type a widget carries, for driving it by hand.
fn controller<C: gtk4::prelude::IsA<gtk4::glib::Object>>(w: &gtk4::Widget) -> Option<C> {
    let model = w.observe_controllers();
    (0..model.n_items()).find_map(|i| model.item(i).and_downcast::<C>())
}

fn labels_with_text(w: &gtk4::Widget, text: &str) -> usize {
    descendants::<gtk4::Label>(w)
        .into_iter()
        .filter(|l| l.text() == text)
        .count()
}

/// A row reads as two cells: the key in monospace and the value beside it,
/// with the column names above the list. The old shape put the value in the
/// row title with the key squeezed in front of it.
fn the_table_draws_a_key_and_a_value_column() {
    let ui = widgets();
    ui.macros_text.buffer().set_text("vn = Việt Nam\ndc = được");
    let page = crate::gui::pages::macros::build(&ui);
    let page: gtk4::Widget = page.upcast();
    assert_eq!(
        labels_with_text(&page, &"Khoá".to_uppercase()),
        1,
        "a caption names the key column"
    );
    assert_eq!(
        labels_with_text(&page, &"Nội dung".to_uppercase()),
        1,
        "and one names the value column"
    );
    let rows = table_rows(&page);
    assert_eq!(rows.len(), 2, "one row per line");
    let first = rows[0].clone();
    let cell = descendants::<gtk4::Box>(first.upcast_ref())
        .into_iter()
        .find(|b| b.has_css_class("key-cell"))
        .expect("the row has a cell for its key column");
    let entries = row_entries(&first);
    assert_eq!(entries.len(), 2, "a key field and a value field");
    assert_eq!(entries[0].text(), "vn");
    assert_eq!(entries[1].text(), "Việt Nam");
    assert!(
        entries[0].has_css_class("key-input"),
        "the key field carries the chip's own look"
    );
    assert!(
        first.downcast_ref::<adw::ActionRow>().is_none(),
        "the row is no longer an ActionRow with the value as its title"
    );
    // The captions must sit over their columns, or the table reads as two
    // unrelated lists stacked on top of each other.
    let caption_key = descendants::<gtk4::Label>(&page)
        .into_iter()
        .find(|l| l.text() == "Khoá".to_uppercase())
        .expect("the key caption");
    let caption_value = descendants::<gtk4::Label>(&page)
        .into_iter()
        .find(|l| l.text() == "Nội dung".to_uppercase())
        .expect("the value caption");
    for (caption, field, what) in [
        (&caption_key, &entries[0], "key"),
        (&caption_value, &entries[1], "value"),
    ] {
        let to_caption = field
            .upcast_ref::<gtk4::Widget>()
            .compute_point(caption, &gtk4::graphene::Point::new(0.0, 0.0))
            .expect("both are on screen");
        assert!(
            to_caption.x().abs() < 2.0,
            "the {what} caption sits over its column (off by {})",
            to_caption.x()
        );
    }
    assert!(
        gtk4::prelude::WidgetExt::is_visible(&cell),
        "the key column is on screen"
    );
}

/// Every cell is a field the whole time: nothing swaps in on a click, so no
/// text moves under the pointer and the caret cannot land in the wrong cell.
fn every_cell_is_a_field() {
    let ui = widgets();
    ui.macros_text.buffer().set_text("vn = Việt Nam\ndc = được");
    let page = crate::gui::pages::macros::build(&ui);
    let page: gtk4::Widget = page.upcast();
    for row in table_rows(&page) {
        let entries = row_entries(&row);
        assert_eq!(entries.len(), 2, "a key field and a value field");
        assert!(
            entries.iter().all(gtk4::prelude::WidgetExt::is_visible),
            "both are on screen without being opened"
        );
        assert!(!row.is_activatable(), "the row itself is not the button");
    }
}

/// Enter in a cell writes that line and saves it.
fn editing_a_row_saves_the_new_value() {
    let ui = widgets();
    let saves = Rc::new(std::cell::Cell::new(0));
    {
        let saves = saves.clone();
        *ui.save_cb.borrow_mut() = Some(Rc::new(move || saves.set(saves.get() + 1)));
    }
    ui.macros_text.buffer().set_text("vn = Việt Nam");
    let page = crate::gui::pages::macros::build(&ui);
    let page: gtk4::Widget = page.upcast();
    let rows = table_rows(&page);
    let value_in = row_entries(&rows[0])
        .into_iter()
        .nth(1)
        .expect("the value field");
    value_in.set_text("Việt Nam (đã sửa)");
    value_in.emit_by_name::<()>("activate", &[]);
    assert_eq!(
        text_of(&ui.macros_text),
        "vn = Việt Nam (đã sửa)",
        "the buffer line was rewritten"
    );
    assert_eq!(saves.get(), 1, "and the page saved it");
    let rows = table_rows(&page);
    let shown = row_entries(&rows[0])
        .into_iter()
        .any(|e| e.text() == "Việt Nam (đã sửa)");
    assert!(shown, "the table redrew with the new value");
}

/// Clicking a key cell and typing edits the key, not the value.
fn editing_the_key_rewrites_the_left_side() {
    let ui = widgets();
    ui.macros_text.buffer().set_text("vn = Việt Nam");
    let page = crate::gui::pages::macros::build(&ui);
    let page: gtk4::Widget = page.upcast();
    let rows = table_rows(&page);
    let key_in = row_entries(&rows[0])
        .into_iter()
        .next()
        .expect("the key field");
    key_in.set_text("vietnam");
    key_in.emit_by_name::<()>("activate", &[]);
    assert_eq!(
        text_of(&ui.macros_text),
        "vietnam = Việt Nam",
        "only the key side changed"
    );
}

/// Esc puts the row back and leaves the buffer alone.
fn escape_cancels_an_edit() {
    let ui = widgets();
    ui.macros_text.buffer().set_text("vn = Việt Nam");
    let page = crate::gui::pages::macros::build(&ui);
    let page: gtk4::Widget = page.upcast();
    let rows = table_rows(&page);
    let entries = row_entries(&rows[0]);
    let value_in = entries[1].clone();
    let key_in = entries[0].clone();
    key_in.set_text("xx");
    value_in.set_text("sai rồi");
    let keys: gtk4::EventControllerKey =
        controller(value_in.upcast_ref()).expect("the field listens for Escape");
    keys.emit_by_name::<bool>(
        "key-pressed",
        &[
            &gtk4::gdk::Key::Escape,
            &0u32,
            &gtk4::gdk::ModifierType::empty(),
        ],
    );
    assert_eq!(text_of(&ui.macros_text), "vn = Việt Nam", "nothing changed");
    assert_eq!(key_in.text(), "vn", "the key came back");
    assert_eq!(value_in.text(), "Việt Nam", "and so did the value");
}

/// Leaving a cell saves it, so a click on another row or another page is a
/// save and not a silent discard.
fn leaving_a_cell_saves_it() {
    let ui = widgets();
    let saves = Rc::new(std::cell::Cell::new(0));
    {
        let saves = saves.clone();
        *ui.save_cb.borrow_mut() = Some(Rc::new(move || saves.set(saves.get() + 1)));
    }
    ui.macros_text.buffer().set_text("vn = Việt Nam");
    let page = crate::gui::pages::macros::build(&ui);
    let page: gtk4::Widget = page.upcast();
    let rows = table_rows(&page);
    let value_in = row_entries(&rows[0])
        .into_iter()
        .nth(1)
        .expect("the value field");
    value_in.set_text("Việt Nam!");
    let focus: gtk4::EventControllerFocus =
        controller(value_in.upcast_ref()).expect("the field commits on focus-out");
    focus.emit_by_name::<()>("leave", &[]);
    assert_eq!(text_of(&ui.macros_text), "vn = Việt Nam!", "saved on leave");
    assert_eq!(saves.get(), 1);
}

/// The delete button still deletes.
fn the_delete_button_still_removes_the_row() {
    let ui = widgets();
    ui.macros_text.buffer().set_text("vn = Việt Nam\ndc = được");
    let page = crate::gui::pages::macros::build(&ui);
    let page: gtk4::Widget = page.upcast();
    let rows = table_rows(&page);
    assert_eq!(rows.len(), 2);
    let button = descendants::<gtk4::Button>(rows[0].upcast_ref())
        .into_iter()
        .find(|b| b.has_css_class("row-delete"))
        .expect("the row's own delete button");
    button.emit_clicked();
    assert_eq!(
        text_of(&ui.macros_text),
        "dc = được",
        "the first row is gone"
    );
    assert_eq!(table_rows(&page).len(), 1);
}

/// The add button is a labelled pill, not a bare plus sign on the toolbar.
fn the_add_button_carries_its_label() {
    let ui = widgets();
    ui.macros_text.buffer().set_text("vn = Việt Nam");
    let page = crate::gui::pages::macros::build(&ui);
    let page: gtk4::Widget = page.upcast();
    let button = find_widget_named(&page, "add-reveal")
        .and_downcast::<gtk4::Button>()
        .expect("the add button");
    assert!(button.has_css_class("add-entry"), "it is the pill style");
    let label = descendants::<gtk4::Label>(button.upcast_ref())
        .into_iter()
        .next()
        .expect("the button shows its word");
    assert_eq!(label.text(), "Thêm");
    assert!(
        !descendants::<gtk4::Image>(button.upcast_ref()).is_empty(),
        "and keeps its icon"
    );
}

/// The table's CSS is a block the theme can parse, like the experimental page's.
fn table_css_parses() {
    let provider = gtk4::CssProvider::new();
    provider.load_from_data(crate::gui::pages::key_value_editor::TABLE_CSS);
}

fn find_widget_named(w: &gtk4::Widget, name: &str) -> Option<gtk4::Widget> {
    if w.widget_name() == name {
        return Some(w.clone());
    }
    let mut child = w.first_child();
    while let Some(c) = child {
        if let Some(found) = find_widget_named(&c, name) {
            return Some(found);
        }
        child = c.next_sibling();
    }
    None
}

/// The Văn bản side of the editor must really be on screen: the card the page
/// had before (class `card` + `raw-editor`, 240..420 high) holding the page's
/// own view, so the mode switch lands on a frame and not on a blank strip.
fn the_text_view_sits_in_its_card() {
    let ui = widgets();
    let page = crate::gui::pages::macros::build(&ui);
    let view: gtk4::Widget = ui.macros_text.clone().upcast();
    let card = find_scroll_holding(page.upcast_ref(), &view).expect("the text card");
    assert!(card.has_css_class("card"), "it is the card frame");
    assert!(
        card.has_css_class("raw-editor"),
        "and the old editor card at that"
    );
    assert!(
        card.min_content_height() >= 240,
        "with the bounded height the page always had"
    );
}

/// The first scrolled card whose subtree holds `view`.
fn find_scroll_holding(w: &gtk4::Widget, view: &gtk4::Widget) -> Option<gtk4::ScrolledWindow> {
    if let Some(scroll) = w.downcast_ref::<gtk4::ScrolledWindow>() {
        // The page's own scroller holds everything too, so only the card counts.
        if scroll.has_css_class("card") && holds(scroll.upcast_ref(), view) {
            return Some(scroll.clone());
        }
    }
    let mut child = w.first_child();
    while let Some(c) = child {
        if let Some(found) = find_scroll_holding(&c, view) {
            return Some(found);
        }
        child = c.next_sibling();
    }
    None
}

fn holds(w: &gtk4::Widget, view: &gtk4::Widget) -> bool {
    if w == view {
        return true;
    }
    let mut child = w.first_child();
    while let Some(c) = child {
        if holds(&c, view) {
            return true;
        }
        child = c.next_sibling();
    }
    false
}

/// The format preview rejects invalid strftime patterns (chrono's own verdict,
/// the same call the engine's expand makes) and renders a valid one.
fn macro_page_preview_follows_chrono() {
    use crate::gui::pages::macros::preview;
    let shown = preview("%H:%M").expect("a valid pattern previews");
    assert_eq!(shown.len(), 5, "HH:MM shape");
    assert!(preview("%").is_none(), "a lone % is an invalid pattern");
    assert_eq!(
        preview("").as_deref(),
        Some(""),
        "empty pattern, empty preview"
    );
}

/// The reworked "Phím tắt" helpers: the stored spec renders as keycaps with
/// the dim fallback for unassigned or unconvertible values, conflicts
/// compare on the engine parse, and the capture dialog offers only "Hủy".
fn shortcut_helpers_render_and_capture() {
    // Accelerator rendering: modifiers first; modifier-only specs have no
    // keycap shape.
    assert_eq!(
        accelerator_label("Control+Alt+v").as_deref(),
        Some("<Control><Alt>v")
    );
    assert_eq!(
        accelerator_label("Control+space").as_deref(),
        Some("<Control>space")
    );
    assert_eq!(
        accelerator_label("Control+f5").as_deref(),
        Some("<Control>F5")
    );
    // Punctuation keys render as keycaps too: the accelerator string uses
    // the canonical keyval name GTK's parser accepts, and ShortcutLabel
    // shows the plain character again.
    assert_eq!(
        accelerator_label("Shift+~").as_deref(),
        Some("<Shift>asciitilde")
    );
    assert_eq!(accelerator_label("Alt+,").as_deref(), Some("<Alt>comma"));
    assert_eq!(
        accelerator_label("Control+`").as_deref(),
        Some("<Control>grave")
    );
    // A modifier-only combo has no key to draw a keycap for.
    assert_eq!(accelerator_label("Shift+Control"), None);
    assert!(same_combo("Alt+Control+v", "Control+Alt+v"));
    assert!(!same_combo("Control+v", "Control+Alt+v"));
    // The display swaps keycaps and the dim fallback.
    let display = ShortcutDisplay::new("Phím tắt đổi chế độ gõ");
    let stack = display.widget();
    display.render("");
    let label = stack
        .visible_child()
        .unwrap()
        .downcast_ref::<gtk4::Label>()
        .unwrap()
        .clone();
    assert_eq!(label.text(), "Chưa gán");
    display.render("Control+Alt+v");
    // The keycaps sit in their own right-aligned box inside the fixed slot.
    let keys = descendants::<gtk4::ShortcutLabel>(stack.visible_child().unwrap().upcast_ref())
        .into_iter()
        .next()
        .expect("a shortcut label");
    assert_eq!(keys.accelerator().as_deref(), Some("<Control><Alt>v"));
    // A modifier-only combo draws keycaps, not the raw spec text.
    display.render("Shift+Control");
    let caps: Vec<(String, bool)> =
        descendants::<gtk4::Label>(stack.visible_child().unwrap().upcast_ref())
            .into_iter()
            .map(|l| (l.text().to_string(), l.has_css_class("modifier-keycap")))
            .collect();
    assert_eq!(
        caps,
        vec![
            ("Ctrl".to_string(), true),
            ("+".to_string(), false),
            ("Shift".to_string(), true)
        ]
    );
    // An unparseable spec still falls back to the plain text.
    display.render("not-a-combo");
    let label = stack
        .visible_child()
        .unwrap()
        .downcast_ref::<gtk4::Label>()
        .unwrap()
        .clone();
    assert_eq!(label.text(), "not-a-combo");
    // The capture dialog: only the Hủy response, no rejection note yet.
    let (dialog, _preview, note) = build_capture_dialog(
        "Phím tắt đổi chế độ gõ",
        "Nhấn tổ hợp phím mới. Esc để hủy, Backspace để xóa.",
        None,
    );
    assert_eq!(dialog.heading().as_deref(), Some("Phím tắt đổi chế độ gõ"));
    assert_eq!(dialog.close_response(), "cancel");
    assert!(!note.is_visible());
}

/// The merged add-rule form: the focused app surfaces only as the entry's
/// placeholder hint plus the copy/apply pair — never over typed text — and
/// the hint alone is enough to enable Thêm.
fn rules_add_group_merges_the_focus_chip() {
    let ui = widgets();
    // Build time has no detection yet: copy/apply stay hidden, Thêm is
    // dead, and the placeholder is the fallback example.
    assert!(!ui.rule_copy_btn.is_visible());
    assert!(!ui.rule_apply_btn.is_visible());
    assert!(!ui.rule_add_btn.is_sensitive());
    assert_eq!(
        ui.rule_name_entry.placeholder_text().as_deref(),
        Some("vd: firefox, org.gnome.Console")
    );
    // A detected app lights the form up even with the field empty: the
    // hint alone can be added, and detection never writes into the field.
    *ui.rule_focus_value.borrow_mut() = "sublime_text".to_string();
    ui.update_rule_add_state();
    assert!(ui.rule_copy_btn.is_visible());
    assert!(ui.rule_apply_btn.is_visible());
    assert!(ui.rule_add_btn.is_sensitive());
    assert!(ui.rule_name_entry.text().is_empty());
    // A typed name rules over the hint and keeps Thêm enabled.
    ui.rule_name_entry.set_text("fire");
    assert!(ui.rule_add_btn.is_sensitive());
    // Block A's icon buttons share one 36px box; measure works even while
    // the pair is hidden (no detected app). The seen-apps chevron is built
    // with the same request on the page.
    for btn in [&ui.rule_copy_btn, &ui.rule_apply_btn] {
        let (min_w, _, _, _) = btn.measure(gtk4::Orientation::Horizontal, -1);
        let (min_h, _, _, _) = btn.measure(gtk4::Orientation::Vertical, -1);
        assert_eq!((min_w, min_h), (36, 36), "icon buttons must share 36px");
    }
}

/// The rules tab offers per-app timings from the row's own menu: the entry
/// sits above the move/delete items, first thing in the popover.
/// The per-app window must be closable: the first version used
/// `adw::PreferencesDialog`, whose floating sheet draws no header bar and no
/// close button at all, so the only way out was Esc and the window read as
/// stuck. It is a plain window now, with the header bar's own close button.
fn the_per_app_tuning_window_can_be_closed() {
    let app = adw::Application::builder()
        .application_id("org.freedesktop.IBus.mangrs.test-per-app-close")
        .build();
    Config::default().save().expect("config on");
    let parent = crate::gui::content::build(&app, Some("rules"));
    parent.present();
    let ui = widgets();
    let (window, _rows, _choices, _resets) =
        crate::gui::pages::app_tuning_dialog::build(&ui, "kate", "Kate");
    window.set_transient_for(Some(&parent));
    window.present();
    let ctx = gtk4::glib::MainContext::default();
    let pump = |n: usize| {
        for _ in 0..n {
            while ctx.pending() {
                ctx.iteration(false);
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    };
    pump(30);
    assert_eq!(
        window.title().as_deref(),
        Some("Tùy chỉnh riêng cho Kate"),
        "the title names the app"
    );
    // The window mirrors the settings window's own grouping, in its order:
    // same keys, same names, same order.
    // Group titles are Pango markup wherever libadwaita parses them, so the
    // widget hands back "&" for an escaped "&amp;" in the source; comparing the
    // text a reader sees keeps this independent of the libadwaita version.
    let visible = |text: &str| text.replace("&amp;", "&");
    let titles: Vec<String> = descendants::<adw::PreferencesGroup>(window.upcast_ref())
        .into_iter()
        .map(|g| visible(&g.title()))
        .collect();
    // The trial group is not drawn while the gate is shut, so it is not
    // expected either: the window shows what can apply right now.
    let gate = crate::config::Config::load().experimental_features;
    let expected: Vec<String> = crate::gui::pages::app_tuning_dialog::GROUPS
        .iter()
        .filter(|g| gate || !g.experimental)
        .map(|g| visible(&crate::gui::t(&format!("{}.title", g.key), g.title)))
        .chain(std::iter::once(visible(&crate::gui::t(
            "groups.tune.nhip.title",
            "Nhịp gõ",
        ))))
        .collect();
    let shown: Vec<&String> = titles.iter().filter(|t| expected.contains(t)).collect();
    assert_eq!(shown, expected.iter().collect::<Vec<_>>(), "{titles:?}");
    let header = descendants::<adw::HeaderBar>(window.upcast_ref())
        .into_iter()
        .next()
        .expect("the window has a header bar");
    assert!(
        header.shows_end_title_buttons(),
        "the header keeps the window's close button"
    );
    assert!(
        window.is_decorated(),
        "the window is decorated, so the compositor draws a close button"
    );
    window.close();
    pump(20);
    assert!(!window.is_visible(), "closing hides the window");
}

fn a_rule_row_offers_per_app_tuning() {
    let ui = widgets();
    ui.fill_rules(&[crate::config::AppRule {
        pattern: "kate".into(),
        mode: ModeConfig::Preedit,
    }]);
    let row = ui
        .rules_box
        .row_at_index(0)
        .and_downcast::<adw::ActionRow>()
        .expect("rule row");
    let more = descendants::<gtk4::MenuButton>(row.upcast_ref())
        .into_iter()
        .next()
        .expect("the row has a ⋮ menu");
    let pop = more.popover().expect("the menu button holds a popover");
    let labels: Vec<String> = descendants::<gtk4::Label>(pop.upcast_ref())
        .iter()
        .map(|l| l.text().to_string())
        .collect();
    assert_eq!(
        labels.first().map(String::as_str),
        Some("Tùy chỉnh"),
        "the tuning entry leads the menu: {labels:?}"
    );
}

/// A row that answers differently from the shared setting says so: the
/// "Modify" marker is on for that row and off for the rest, and a row with no
/// override shows the value in force, not the shipped default.
fn the_app_dialog_marks_only_the_rows_that_differ() {
    use crate::config::{Config, MethodConfig};
    // A global answer that differs from the shipped default on purpose.
    Config {
        method: MethodConfig::Vni,
        bypass_url: false,
        ..Config::default()
    }
    .save()
    .expect("seed config");
    let ui = widgets();
    ui.refresh(&Config::load(), &crate::macros::Macros::load());

    let count_badges = |win: &adw::Window| {
        descendants::<gtk4::Label>(win.upcast_ref())
            .iter()
            .filter(|l| l.text() == "Modify" && l.is_visible())
            .count()
    };
    let (win, _rows, _choices, _resets) =
        crate::gui::pages::app_tuning_dialog::build(&ui, "kate", "Kate");
    win.present();
    for _ in 0..10 {
        gtk4::glib::MainContext::default().iteration(false);
    }
    assert_eq!(count_badges(&win), 0, "no override yet, so no marker");
    // The method row shows the shared answer (Vni), not the first entry.
    let want = crate::gui::METHOD_VALUES
        .iter()
        .position(|v| *v == "vni")
        .expect("vni is a method value");
    let method_row = descendants::<adw::ActionRow>(win.upcast_ref())
        .into_iter()
        .find(|r| r.title().contains("Kiểu gõ"))
        .expect("the method row");
    let method_pick = descendants::<gtk4::DropDown>(method_row.upcast_ref())
        .into_iter()
        .next()
        .expect("the row's dropdown");
    assert_eq!(
        method_pick.selected() as usize,
        want,
        "a row with no override shows the value in force"
    );
    win.close();

    // One override, one marker.
    let mut block = crate::app_tuning::Tuning::default();
    block.set_bool("em_dash", Some(true));
    ui.app_tuning.borrow_mut().insert("kate".to_string(), block);
    let (win, _rows, _choices, _resets) =
        crate::gui::pages::app_tuning_dialog::build(&ui, "kate", "Kate");
    win.present();
    for _ in 0..10 {
        gtk4::glib::MainContext::default().iteration(false);
    }
    assert_eq!(count_badges(&win), 1, "only the overridden row carries it");
    win.close();
    ui.app_tuning.borrow_mut().clear();
    Config::default().save().expect("reset sandbox config");
}

/// The per-app dialog offers every setting an app may override, and nothing
/// else: every row names a real config key, and every key the per-app block
/// can carry has a row. A new setting added to `Tuning` without a row would
/// silently be unreachable per app — the drift this test exists to stop.
fn the_app_dialog_offers_every_per_app_setting() {
    use crate::gui::pages::app_tuning_dialog::{Row, GROUPS};
    // The keys the dialog shows.
    let mut shown: Vec<&str> = Vec::new();
    for group in GROUPS {
        for row in group.rows {
            match row {
                Row::Bool { key, .. } | Row::Pick { key, .. } => shown.push(key),
                Row::PickPair { keys, .. } => {
                    shown.push(keys.0);
                    shown.push(keys.1);
                }
            }
        }
    }
    // Every one of them is a key a fresh config actually has, so a renamed
    // config key cannot leave a row writing nowhere.
    let toml = toml::to_string(&crate::config::Config::default()).expect("a config");
    let real: toml::Table = toml::from_str(&toml).expect("round trip");
    for key in &shown {
        assert!(
            real.contains_key(*key),
            "the app dialog names {key}, which the config does not have"
        );
    }
    // And the per-app block's own field list (its serialized shape) is
    // covered: a row or the timing table must reach each key.
    let timings: Vec<&str> = crate::gui::pages::nhip::catalogue()
        .iter()
        .map(|m| m.key)
        .collect();
    let per_app = [
        "modern_tone_style",
        "free_tone_marking",
        "auto_correct",
        "extended_onsets",
        "extended_finals",
        "bypass_url",
        "keep_repeats_raw",
        "dodge_inline_autocomplete",
        "auto_capitalize",
        "double_space_period",
        "em_dash",
        "macro_enabled",
        "capitalize_macro",
        "macro_in_off_mode",
        "macro_expand_valid_words",
        "emoji_enabled",
        "abbreviations",
        "hide_underline",
        "forward_repeat_delete",
        "preedit_for_xim",
        "suggest_words",
        "suggest_language",
        "flow_atomic_rewrite",
        "retone_committed",
        "retone_scope",
        "method",
        "charset",
        "bracket",
        "backspace_tone",
        "backspace_tone_follow_style",
        "nav_key_while_preedit",
    ];
    let mut missing = Vec::new();
    for key in per_app.iter().chain(timings.iter()) {
        if !shown.contains(key) && !timings.contains(key) {
            missing.push(*key);
        }
    }
    assert!(
        missing.is_empty(),
        "per-app settings with no row in the app dialog: {missing:?}"
    );
}

/// Turning a row on writes an override, turning it off removes it — and a
/// block that loses its last key leaves no empty table in config.toml.
fn the_tuning_dialog_writes_and_clears_an_app_block() {
    let ui = widgets();
    let (_dialog, rows, _choices, _resets) =
        crate::gui::pages::app_tuning_dialog::build(&ui, "kate", "Kate");
    assert_eq!(
        rows.len(),
        9,
        "nine of the ten rows get a per-app override (the · marker pause does not)"
    );
    assert!(
        !rows.iter().any(|r| r.key == "marker_wait_ms"),
        "the · marker pause is not tunable per app"
    );
    let row = rows
        .iter()
        .find(|r| r.key == "backspace_interval_ms")
        .expect("the pacing row");
    let block = |ui: &Rc<Ui>| ui.read().app_tuning;

    row.switch.set_active(true);
    row.spin.set_value(25.0);
    assert_eq!(
        block(&ui)["kate"].backspace_interval_ms,
        Some(25),
        "the switch and the spin both write the override"
    );
    assert!(row.spin.is_sensitive(), "an override can be edited");

    row.switch.set_active(false);
    assert!(
        !ui.read().app_tuning.contains_key("kate"),
        "clearing the last key drops the block"
    );
    assert!(!row.spin.is_sensitive(), "a cleared row is locked again");
}

/// A value typed in the popup must survive closing it: in the standalone
/// popup the process quits right afterwards, so the debounced save would be
/// lost (the owner reported exactly that for the numbers, while the switches
/// saved).
fn closing_the_tuning_popup_saves_the_number() {
    let ui = widgets();
    let parent = gtk4::Window::new();
    let (dialog, rows, _choices, _resets) =
        crate::gui::pages::app_tuning_dialog::open(&ui, &parent, "kate", "Kate");
    let row = rows
        .iter()
        .find(|r| r.key == "post_delay_ms")
        .expect("the delivery pace row");
    row.switch.set_active(true);
    row.spin.set_value(90.0);
    dialog.close();

    let saved = crate::config::Config::load();
    assert_eq!(
        saved.app_tuning.get("kate").and_then(|t| t.post_delay_ms),
        Some(90),
        "closing the popup writes what was typed"
    );
}

/// A behaviour row is the mockup's switch: it shows the answer in force, a
/// flip writes the opposite for this app only, and the reset drops the
/// override so the row follows the global value again.
fn the_behaviour_rows_write_and_drop_overrides() {
    let ui = widgets();
    let saved = crate::config::Config {
        auto_capitalize: true,
        ..crate::config::Config::default()
    };
    let macros = crate::gui::Macros::load();
    saved.save().expect("seed config");
    ui.refresh(&saved, &macros);
    let (_dialog, _rows, choices, _resets) =
        crate::gui::pages::app_tuning_dialog::build(&ui, "kate", "Kate");
    let row = choices
        .iter()
        .find(|r| r.key == "auto_capitalize")
        .expect("the capitalising switch");
    let switch = row.switch.clone().expect("a switch row");

    assert!(switch.is_active(), "the switch shows the global answer");
    switch.set_active(false);
    assert_eq!(
        ui.read()
            .app_tuning
            .get("kate")
            .and_then(|t| t.auto_capitalize),
        Some(false),
        "an app can turn off what the global setting turns on"
    );
    switch.set_active(true);
    assert!(
        !ui.read().app_tuning.contains_key("kate"),
        "going back to the global answer drops the block"
    );

    // A choice row stores the same spelling config.toml uses.
    let keying = choices
        .iter()
        .find(|r| r.key == "method")
        .expect("the method row");
    keying
        .choice
        .clone()
        .expect("a dropdown row")
        .set_selected(3); // "Telex + VNI", in the settings window's order
    assert!(
        ui.read()
            .app_tuning
            .get("kate")
            .is_some_and(|t| t.choice_is("method", "telexvni")),
        "the pick lands as the config spelling"
    );

    // Carrying the block to another rule copies the overrides and leaves the
    // source alone.
    crate::gui::pages::app_tuning_dialog::copy_block(&ui, "kate", "chrome");
    let read = ui.read().app_tuning;
    assert_eq!(read.get("chrome"), read.get("kate"));
    // An empty source clears the target rather than writing an empty table.
    crate::gui::pages::app_tuning_dialog::copy_block(&ui, "nothing", "chrome");
    assert!(!ui.read().app_tuning.contains_key("chrome"));
}

/// The trial rows in the per-app window are absent while the trial switch is
/// off: a greyed row still asks the reader to work out why it is grey.
fn the_trial_rows_follow_the_trial_gate() {
    let ui = widgets();
    let macros = crate::gui::Macros::load();

    crate::config::Config {
        experimental_features: false,
        ..crate::config::Config::default()
    }
    .save()
    .expect("gate off on disk");
    ui.refresh(&crate::config::Config::load(), &macros);
    let (_dialog, _rows, choices, _resets) =
        crate::gui::pages::app_tuning_dialog::build(&ui, "kate", "Kate");
    assert!(
        !choices.iter().any(|r| r.key == "suggest_words"),
        "a trial row is drawn while the gate is shut"
    );

    crate::config::Config {
        experimental_features: true,
        ..crate::config::Config::default()
    }
    .save()
    .expect("gate on");
    ui.refresh(&crate::config::Config::load(), &macros);
    let (_dialog, _rows, choices, _resets) =
        crate::gui::pages::app_tuning_dialog::build(&ui, "kate", "Kate");
    let trial = choices
        .iter()
        .find(|r| r.key == "suggest_words")
        .expect("a trial row");
    let strip = trial.switch.clone().expect("a switch");
    assert!(strip.is_sensitive(), "gate on makes it editable again");
    // The language picker answers the strip's question, so it hides with the
    // switch here exactly as it does on the experimental page.
    let picker = choices
        .iter()
        .find(|r| r.key == "suggest_language")
        .and_then(|r| r.choice.clone())
        .expect("the language picker");
    let row = picker
        .ancestor(adw::ActionRow::static_type())
        .and_downcast::<adw::ActionRow>()
        .expect("the row holding the picker");
    // The row leaves the group while the strip is off and comes back with it.
    let attached = |row: &adw::ActionRow| row.parent().is_some();
    assert!(!attached(&row), "the picker is gone while the strip is off");
    strip.set_active(true);
    assert!(attached(&row), "and is back with the strip");
    strip.set_active(false);
    assert!(!attached(&row), "hidden again when the strip goes off");
}

/// Every choice row lists the settings window's own items, and every value it
/// carries is a spelling `config.toml` accepts — a typo here would silently
/// pick nothing.
/// The retone row carries the fix and its scope as one choice, so the stored
/// pair has to come back as the same entry and go out as the same pair.
fn the_retone_row_carries_one_choice_for_the_pair() {
    let ui = widgets();
    let macros = crate::gui::Macros::load();
    let off = crate::config::Config {
        retone_committed: crate::config::RetoneMode::Off,
        retone_scope: crate::config::RetoneScope::WordEnd,
        experimental_features: true,
        ..crate::config::Config::default()
    };
    ui.refresh(&off, &macros);
    assert_eq!(ui.retone_choice.selected(), 0, "off is the first choice");
    assert!(
        ui.retone_choice
            .subtitle()
            .is_some_and(|line| line.contains("bình thường")),
        "and the row says the keys type as usual"
    );

    for (index, mode, scope) in [
        (
            1u32,
            crate::config::RetoneMode::Mark,
            crate::config::RetoneScope::WordEnd,
        ),
        (
            2,
            crate::config::RetoneMode::Mark,
            crate::config::RetoneScope::Anywhere,
        ),
        (
            3,
            crate::config::RetoneMode::MarkLineEnd,
            crate::config::RetoneScope::WordEnd,
        ),
        (
            4,
            crate::config::RetoneMode::MarkLineEnd,
            crate::config::RetoneScope::Anywhere,
        ),
    ] {
        let config = crate::config::Config {
            retone_committed: mode,
            retone_scope: scope,
            experimental_features: true,
            ..crate::config::Config::default()
        };
        ui.refresh(&config, &macros);
        assert_eq!(
            ui.retone_choice.selected(),
            index,
            "the pair shows as one choice"
        );
        let back = ui.read();
        assert_eq!(back.retone_committed, mode, "the mode round-trips");
        assert_eq!(back.retone_scope, scope, "the scope round-trips");
    }

    // The trial master gate: closed locks the row, and reopening it brings the
    // saved choice back, not the displayed default.
    crate::config::Config {
        retone_committed: crate::config::RetoneMode::Mark,
        retone_scope: crate::config::RetoneScope::Anywhere,
        experimental_features: true,
        ..crate::config::Config::default()
    }
    .save()
    .expect("seed the gate-on state");
    ui.set_experimental_sensitive(false);
    ui.show_experimental_defaults();
    assert!(
        !ui.retone_choice.is_sensitive(),
        "the closed gate locks the row"
    );
    ui.restore_experimental_saved();
    ui.set_experimental_sensitive(true);
    assert!(
        ui.retone_choice.is_sensitive(),
        "the reopened gate gives the row back"
    );
    assert_eq!(
        ui.retone_choice.selected(),
        2,
        "with the saved pair showing"
    );
    crate::config::Config::default()
        .save()
        .expect("config back off");
}

/// The merged retone row's subtitle changes with both dropdowns. A longer
/// sentence must not grow the row (or the window) — the owner saw the window
/// jump while flipping the mode.
fn the_retone_row_never_resizes_itself() {
    // One dropdown whose subtitle changes: the row must measure the same for
    // every choice, or flipping it moves the window.
    let ui = widgets();
    let _page = crate::gui::pages::experimental::build(&ui);
    let row = ui.retone_choice.clone();
    // Near the narrowest the settings window may be dragged to.
    const NARROW: i32 = 360;
    let mut size: Option<(i32, i32)> = None;
    for choice in 0..crate::gui::RETONE_CHOICES.len() as u32 {
        ui.retone_choice.set_selected(choice);
        row.set_subtitle(&crate::gui::pages::experimental::retone_line(choice));
        let (nat_w, _, _, _) = row.measure(gtk4::Orientation::Horizontal, -1);
        let (_, nat_h, _, _) = row.measure(gtk4::Orientation::Vertical, NARROW);
        let now = (nat_w, nat_h);
        match size {
            None => size = Some(now),
            Some(before) => assert_eq!(
                now, before,
                "choice {choice} resizes the row: {now:?} vs {before:?}"
            ),
        }
    }
    // One dropdown is still wider than a plain row's switch: 475 px against
    // 394 measured, where two side-by-side dropdowns asked for 505. The bound
    // keeps a second control from creeping back in.
    let (plain, _, _, _) = ui
        .flow_atomic_rewrite
        .measure(gtk4::Orientation::Horizontal, -1);
    let (min, _, _, _) = row.measure(gtk4::Orientation::Horizontal, -1);
    assert!(
        min <= plain + 90,
        "the merged row is {min} px against a plain row's {plain}: a second control is back"
    );
}

fn the_choice_rows_carry_the_settings_windows_own_items() {
    use crate::gui::pages::app_tuning_dialog::{Row, GROUPS};
    for group in GROUPS {
        for row in group.rows {
            let Row::Pick {
                key, pairs, values, ..
            } = row
            else {
                continue;
            };
            assert_eq!(
                pairs.len(),
                values.len(),
                "{key}: labels and values must line up"
            );
            for value in *values {
                let mut tuning = crate::app_tuning::Tuning::default();
                assert!(tuning.set_choice(key, Some(value)), "{key} is not a choice");
                assert!(
                    tuning.choice_is(key, value),
                    "{key}: {value:?} does not parse back"
                );
            }
        }
    }
}

/// Resetting an app must show on screen at once: the row goes back to the
/// shared answer while the window stays open (it used to look untouched until
/// the popup was reopened).
fn the_reset_puts_the_rows_back_in_front_of_the_user() {
    let ui = widgets();
    let mut block = crate::app_tuning::Tuning::default();
    block.set_bool("auto_capitalize", Some(false));
    block.set("echo_stale_ms", Some(300));
    let mut config = crate::config::Config {
        auto_capitalize: true,
        echo_stale_ms: 120,
        ..crate::config::Config::default()
    };
    config.app_tuning.insert("kate".to_string(), block);
    config.save_fresh().expect("globals on disk");
    ui.refresh(&crate::config::Config::load(), &crate::gui::Macros::load());

    let (_window, rows, choices, resets) =
        crate::gui::pages::app_tuning_dialog::build(&ui, "kate", "Kate");
    let switch = choices
        .iter()
        .find(|r| r.key == "auto_capitalize")
        .and_then(|r| r.switch.clone())
        .expect("the capitalising switch");
    assert!(!switch.is_active(), "the app's own answer leads");
    let timing = rows
        .iter()
        .find(|r| r.key == "echo_stale_ms")
        .expect("the echo spin");
    assert!(
        timing.switch.is_active(),
        "this app overrides the echo wait"
    );
    assert_eq!(timing.spin.value() as u64, 300);

    for (_, reset) in &resets {
        reset(&crate::app_tuning::Tuning::default());
    }

    assert!(switch.is_active(), "the shared answer is back on screen");
    assert!(!timing.switch.is_active(), "and the timing is cleared");
    assert_eq!(
        timing.spin.value() as u64,
        120,
        "the number shows the shared value again"
    );
    assert!(
        !ui.read()
            .app_tuning
            .get("kate")
            .is_some_and(|t| !t.is_empty()),
        "the block is gone too"
    );
}

/// The import window offers only the rules that carry a block, groups the
/// profiles of one app, and lands the chosen block on this app with the row
/// steps following it.
fn the_import_window_offers_sources_and_lands_the_block() {
    let ui = widgets();
    let mut config = crate::config::Config::default();
    for pattern in ["*firefox*", "*firefox-p*", "org.gnome.Terminal", "code"] {
        config.app_rules.push(crate::config::AppRule {
            pattern: pattern.to_string(),
            mode: crate::config::ModeConfig::ALL[0],
        });
    }
    for pattern in ["*firefox*", "*firefox-p*"] {
        config.app_tuning.insert(
            pattern.to_string(),
            crate::app_tuning::Tuning {
                echo_stale_ms: Some(90),
                ..Default::default()
            },
        );
    }
    config.save_fresh().expect("rules on disk");
    ui.refresh(&crate::config::Config::load(), &crate::gui::Macros::load());

    // "code" has no block, and the target itself is never a source.
    let sources = crate::gui::pages::import_dialog::plan(&ui, "org.gnome.Terminal");
    assert_eq!(sources.len(), 2, "only rules with something to give");
    assert_eq!(
        sources
            .iter()
            .filter(|s| s.stem.as_deref() == Some("firefox"))
            .count(),
        2,
        "two profiles fall in one group"
    );

    let (_window, rows, _choices, steps) =
        crate::gui::pages::app_tuning_dialog::build(&ui, "org.gnome.Terminal", "Terminal");
    crate::gui::pages::import_dialog::apply(&ui, "*firefox-p*", "org.gnome.Terminal", &steps);
    assert_eq!(
        ui.read()
            .app_tuning
            .get("org.gnome.Terminal")
            .and_then(|t| t.echo_stale_ms),
        Some(90),
        "the source block landed on this app"
    );
    let timing = rows
        .iter()
        .find(|r| r.key == "echo_stale_ms")
        .expect("the echo spin");
    assert!(timing.switch.is_active(), "and the row follows it");
    assert_eq!(timing.spin.value() as u64, 90);
}

/// The rebuilt rule rows: the empty list renders one dim row, and a loaded
/// rule reads back through `read()` unchanged.
fn rule_rows_round_trip_through_read() {
    let ui = widgets();
    // Empty list: one plain row, not activatable, carrying the notice.
    ui.fill_rules(&[]);
    let empty = ui.rules_box.row_at_index(0).expect("empty-state row");
    assert!(!empty.is_activatable());
    assert!(empty.downcast_ref::<adw::ActionRow>().is_none());

    // One rule: the row round-trips through read().
    ui.fill_rules(&[crate::config::AppRule {
        pattern: "kate".into(),
        mode: ModeConfig::Preedit,
    }]);
    assert_eq!(
        ui.read().app_rules,
        vec![crate::config::AppRule {
            pattern: "kate".into(),
            mode: ModeConfig::Preedit,
        }]
    );
    let row = ui
        .rules_box
        .row_at_index(0)
        .and_downcast::<adw::ActionRow>()
        .expect("rule row");
    // The row reads the app's own name; the stored pattern stays the class
    // the rule matches, which the assertion above already covers.
    assert_eq!(row.title().as_str(), "Kate");
    assert_eq!(row.tooltip_text().as_deref(), Some("kate"));
}

/// The extension row must name the real situation and offer only the action
/// that fixes it: a working extension has nothing left to press.
#[test]
fn the_extension_row_offers_one_action_per_state() {
    use crate::gui::{extension_row_for, ExtensionRequest, ExtensionState};
    let cases = [
        (ExtensionState::Missing, Some(ExtensionRequest::InstallNew)),
        (ExtensionState::Stale, Some(ExtensionRequest::Update)),
        (ExtensionState::Disabled, Some(ExtensionRequest::Enable)),
        (ExtensionState::NeedsLogout, Some(ExtensionRequest::Logout)),
        (ExtensionState::Running, None),
    ];
    let mut subtitles = Vec::new();
    for (state, action) in cases {
        let text = extension_row_for(state);
        assert_eq!(text.button.map(|(_, action)| action), action, "{state:?}");
        assert!(!text.subtitle.1.is_empty());
        assert!(
            !subtitles.contains(&text.subtitle.1),
            "{state:?} reuses one"
        );
        subtitles.push(text.subtitle.1);
    }
    // A missing extension is installed, never "turned on" or "logged out of".
    let label = extension_row_for(ExtensionState::Missing).button;
    assert_eq!(label.map(|((_, text), _)| text), Some("Cài đặt"));

    // Every request has its own confirmation, so an update never says
    // "install" and a removal says what it deletes.
    let mut headings = Vec::new();
    for request in [
        ExtensionRequest::InstallNew,
        ExtensionRequest::Update,
        ExtensionRequest::Enable,
        ExtensionRequest::Logout,
    ] {
        let (heading, body, apply) = crate::gui::pages::other::extension_dialog(request);
        assert!(!heading.is_empty() && !body.is_empty() && !apply.is_empty());
        assert!(!headings.contains(&heading), "{request:?} reuses a heading");
        headings.push(heading);
    }
    // A running extension asks nothing to fix and offers no button: turning it
    // off or removing it is GNOME's Extensions app job, not this window's.
    let running = extension_row_for(ExtensionState::Running);
    assert!(running.button.is_none());
}

/// "Chế độ gỡ lỗi" is one switch: the two log tiers come from its dialog,
/// stay saved while it is off, and the row says what it is recording.
fn debug_mode_switch_keeps_the_dialog_choice() {
    use crate::gui::content::{debug_choice, wire_debug_mode};
    let ui = widgets();
    let macros = Macros::load();
    ui.refresh(&Config::default(), &macros);
    assert!(!ui.debug_log.is_active(), "off by default");
    assert_eq!(*ui.debug_tiers.borrow(), (false, false));
    *ui.save_cb.borrow_mut() = Some(Rc::new({
        let ui = ui.clone();
        move || ui.save_all().expect("debug save")
    }));
    wire_debug_mode(&ui);

    // The dialog's verdict lands in the three config keys and the row says
    // what it records.
    ui.debug_log.set_active(true); // no parent window: the saved choice applies
    debug_choice(&ui, true, true);
    assert_eq!(*ui.debug_tiers.borrow(), (true, true));
    assert!(
        ui.debug_log
            .subtitle()
            .is_some_and(|s| s.contains("nội dung đang gõ + từng phím")),
        "the row reports the tiers: {:?}",
        ui.debug_log.subtitle()
    );
    let saved = Config::load();
    assert!(saved.debug_log && saved.debug_log_text && saved.debug_log_keys);

    // Off is immediate and keeps the tiers for next time.
    ui.debug_log.set_active(false);
    let off = Config::load();
    assert!(!off.debug_log, "the switch is a kill switch");
    assert!(off.debug_log_text && off.debug_log_keys, "tiers remembered");
    assert_eq!(*ui.debug_tiers.borrow(), (true, true));
    assert!(ui
        .debug_log
        .subtitle()
        .is_some_and(|s| !s.contains("Đang bật")));

    // Reopening the window shows the switch off with the tiers still known;
    // turning it on re-applies them without asking again in this harness.
    ui.refresh(&off, &macros);
    assert_eq!(*ui.debug_tiers.borrow(), (true, true));
    ui.debug_log.set_active(true);
    let back_on = Config::load();
    assert!(back_on.debug_log && back_on.debug_log_text && back_on.debug_log_keys);
}

/// Group headers stay one line: the description moves into the title's
/// tooltip instead of sitting under it.
fn group_descriptions_become_title_tooltips() {
    let group = adw::PreferencesGroup::builder()
        .title("Dấu thanh")
        .description("Kiểu đặt dấu trên nguyên âm")
        .build();
    let page = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    page.append(&group);
    crate::gui::build::descriptions_into_tooltips(&page);
    assert!(
        group.description().is_none_or(|d| d.is_empty()),
        "the line under the title is gone: {:?}",
        group.description()
    );
    let title = crate::gui::build::find_label(group.upcast_ref(), "Dấu thanh")
        .expect("the title label stays");
    assert_eq!(
        title.tooltip_text().as_deref(),
        Some("Kiểu đặt dấu trên nguyên âm")
    );

    // Titles are Pango markup: the escaped "&amp;" must still match the label
    // showing "&", or that one group keeps its line (the "Sao lưu" bug).
    let marked = adw::PreferencesGroup::builder()
        .title("Sao lưu &amp; khôi phục")
        .description("Một tệp JSON chứa cấu hình, gõ tắt và từ điển.")
        .build();
    page.append(&marked);
    crate::gui::build::descriptions_into_tooltips(&page);
    assert!(
        marked.description().is_none_or(|d| d.is_empty()),
        "an escaped title must not keep its description"
    );
    let marked_title =
        crate::gui::build::find_label(marked.upcast_ref(), "Sao lưu &amp; khôi phục")
            .expect("the escaped title label is found");
    assert_eq!(
        marked_title.tooltip_text().as_deref(),
        Some("Một tệp JSON chứa cấu hình, gõ tắt và từ điển.")
    );
}

/// The experimental badge is an amber "[Thử nghiệm]" tag in front of the title.
fn experimental_badge_sits_beside_the_title() {
    let ui = widgets();
    widgets::decorate_experimental(&ui.suggest_words);
    let title = widgets::row_title(&ui.suggest_words).expect("the title label");
    let badge = title
        .prev_sibling()
        .and_downcast::<gtk4::Label>()
        .expect("the badge leads the title");
    assert_eq!(badge.text(), "[Thử nghiệm]");
    assert!(badge.has_css_class("warning"));
    assert_eq!(badge.parent(), title.parent(), "both share one line");
}

/// The seen-apps and add-item popover lists read from the left edge: the
/// stock button centers its label.
fn popover_list_buttons_read_from_the_left() {
    let btn = widgets::list_button("firefox");
    let label = btn.child().and_downcast::<gtk4::Label>().expect("a label");
    assert_eq!(label.xalign(), 0.0);
    assert_eq!(label.halign(), gtk4::Align::Start);
    assert!(btn.has_css_class("flat"));
}

/// Both row popovers (the panel menu's ⋮ and the rules' ⋮) build their
/// items through `list_button`: stock buttons centre the label, which made
/// the popover read as a column of loose words.
fn row_popover_items_read_from_the_left() {
    let ui = widgets();
    *ui.menu.borrow_mut() = Config::default().default_menu();
    let menu_more = ui.menu_more_button(vec![0], "root");
    let rule_more = widgets::list_button("Kiểm tra");
    assert_eq!(
        rule_more
            .child()
            .and_downcast::<gtk4::Label>()
            .expect("a label")
            .xalign(),
        0.0
    );
    let labels = descendants::<gtk4::Label>(menu_more.upcast_ref());
    assert!(!labels.is_empty(), "the row menu has items");
    for label in labels {
        assert_eq!(label.xalign(), 0.0, "{} centres its text", label.text());
    }
}

/// B3 regression: the import path pushes a config into every widget through
/// `refresh`, so a widget `refresh` forgets keeps its old value and the next
/// save writes that stale value back over the imported settings.
fn refresh_round_trips_every_widget() {
    let ui = widgets();
    let mut macros = Macros::load();
    macros.set_entries([("gs".to_string(), "giờ sáng".to_string())].into_iter());

    // `read()` starts from the file, and two fields pass through it
    // untouched now: `quick_menu` (its checkbox list was replaced by the
    // menu editor; the list is only the design default) and anything
    // else without a widget.
    let baseline = ui.read();
    let config = Config {
        debug_log_paused: false,
        debug_hide_text: true,
        suggest_language: crate::config::SuggestLanguageConfig::English,
        enabled: false,
        method: MethodConfig::Vni,
        mode: ModeConfig::ForwardBackspace,
        retone_scope: crate::config::RetoneScope::Anywhere,
        charset: CharsetConfig::Tcvn3,
        modern_tone_style: false,
        free_tone_marking: true,
        auto_correct: false,
        extended_finals: true,
        extended_onsets: crate::config::ExtendedOnsetsConfig::All,
        keep_repeats_raw: true,
        backspace_tone_follow_style: true,
        flow_atomic_rewrite: false,
        retone_committed: RetoneMode::Mark,
        suggest_words: true,
        forward_repeat_delete: true,
        dodge_inline_autocomplete: true,
        autocomplete_fix: crate::config::AutocompleteFix::Raw,
        preferred_backend: crate::config::PreferredBackendConfig::WlrVirtualKeyboard,
        bypass_url: false,
        w2u: W2uConfig::NonStart,
        backspace_tone: BackspaceToneConfig::ToneFirst,
        bracket: BracketConfig::Everywhere,
        em_dash: true,
        auto_capitalize: true,
        double_space_period: true,
        macro_enabled: false,
        capitalize_macro: false,
        macro_in_off_mode: true,
        macro_expand_valid_words: true,
        time_format: "%H".into(),
        date_format: "%Y".into(),
        language: "vi".into(),
        abbreviations: false,
        cycle_mode_hotkey: "Control+Alt+v".into(),
        enabled_hotkey: "Control+Alt+space".into(),
        app_rule_hotkey: String::new(),
        emoji_hotkey: "Control+Alt+e".into(),
        emoji_enabled: true,
        hide_underline: true,
        backspace_interval_ms: 7,
        post_delay_ms: 12,
        unicode_channel: crate::config::UnicodeChannel::Commit,
        echo_stale_enabled: true,
        echo_stale_ms: 250,
        idle_commit_enabled: true,
        idle_commit_ms: 800,
        flow_per_key_delay_ms: 80,
        flow_backspace_restore_delay_ms: 40,
        echo_apply_grace_ms: 45,
        key_delete_grace_ms: 25,
        focus_bounce_ms: 120,
        marker_wait_ms: 5,
        experimental_features: true,
        show_toasts: false,
        debug_log: true,
        debug_log_text: true,
        debug_log_keys: true,
        x11_delete_without_report: true,
        preedit_for_xim: true,
        nav_key_while_preedit: "forward".into(),
        app_rules: vec![crate::config::AppRule {
            pattern: "kate".into(),
            mode: ModeConfig::Preedit,
        }],
        app_tuning: baseline.app_tuning,
        adaptive_wait_enabled: baseline.adaptive_wait_enabled,
        // One custom shortcut: the round-trip must carry it through
        // refresh/read like the menu design does.
        custom_hotkeys: vec![crate::config::CustomHotkey {
            spec: "Control+Shift".into(),
            action: "emoji".into(),
        }],
        // Passes through read() untouched (see baseline above).
        quick_menu: baseline.quick_menu,
        menu_modes: baseline.menu_modes,
        // The editor always produces a design, and refresh normalizes an
        // absent/empty one to the shipped shape; here a small tree that
        // must survive the store round-trip unchanged.
        menu: Some(vec![
            MenuNode::Toggle {
                key: "enabled".into(),
            },
            MenuNode::Folder {
                label: "Cá nhân".into(),
                children: vec![
                    MenuNode::Toggle {
                        key: "em_dash".into(),
                    },
                    MenuNode::Separator,
                    MenuNode::Action {
                        key: "settings".into(),
                    },
                ],
            },
            MenuNode::Radios {
                group: "display".into(),
                children: vec!["preedit".into(), "flow".into()],
            },
        ]),
    };
    ui.refresh(&config, &macros);

    // The mode combo must render the config's mode under the right label:
    // labels are looked up by mode value now, so a hidden mode leaves no
    // positional hole to drift into.
    assert_eq!(
        MODE_LABELS[0].0,
        ModeConfig::Preedit,
        "the table must lead with the first display mode"
    );
    assert!(
        !MODE_LABELS
            .iter()
            .any(|(_, vi, en)| matches!(*vi, "Tự động" | "Gõ mặc định")
                || matches!(*en, "Tự động" | "Gõ mặc định")),
        "removed modes must not linger in the table"
    );
    let all_modes = vec![
        ModeConfig::Preedit,
        ModeConfig::Surrounding,
        ModeConfig::Flow,
        ModeConfig::ForwardBackspace,
        ModeConfig::Off,
    ];
    for m in &all_modes {
        let i = mode_index(&all_modes, *m) as usize;
        assert!(i < all_modes.len(), "{m:?} index {i} outside the list");
        assert_eq!(
            mode_at(&all_modes, i as u32),
            *m,
            "index round-trip for {m:?}"
        );
    }
    // Flow sits between Surrounding and Forward Backspace in the fixed
    // table — by neighbors, so removing a row does not shift the claim.
    let flow = MODE_LABELS
        .iter()
        .position(|(m, ..)| *m == ModeConfig::Flow)
        .expect("Flow row");
    assert_eq!(MODE_LABELS[flow - 1].0, ModeConfig::Surrounding);
    assert_eq!(MODE_LABELS[flow + 1].0, ModeConfig::ForwardBackspace);
    assert_eq!(
        ui.mode.selected(),
        mode_index(&all_modes, ModeConfig::ForwardBackspace),
        "refresh must place the config's mode at the right list position"
    );

    assert_eq!(ui.read(), config);
    assert_eq!(
        ui.read().app_rules,
        vec![crate::config::AppRule {
            pattern: "kate".into(),
            mode: ModeConfig::Preedit,
        }]
    );
    assert_eq!(
        super::parse_macros(&super::text_of(&ui.macros_text)),
        vec![("gs".to_string(), "giờ sáng".to_string())]
    );
}

/// The live-reload path pushes fresh file contents through the same change
/// handlers a user edit fires; none of them may reach the save funnel.
fn external_reload_refreshes_without_saving() {
    let ui = widgets();
    let calls = Rc::new(Cell::new(0u32));
    {
        let calls = calls.clone();
        *ui.save_cb.borrow_mut() = Some(Rc::new(move || calls.set(calls.get() + 1)));
    }
    ui.fire_save();
    assert_eq!(calls.get(), 1, "the funnel saves when not suppressed");
    ui.external_reload();
    assert_eq!(calls.get(), 1, "external_reload must not save");
    assert!(!ui.suppress_save.get(), "the flag must be cleared after");
}

/// A save that lands before the live-reload poll must not write stale
/// widget values over an external change: fields the user moved win,
/// fields they did not touch keep the file's newer values.
fn save_before_poll_keeps_external_change() {
    let path = Config::path().expect("config path");
    let original = std::fs::read_to_string(&path).ok();
    let ui = widgets();
    let macros = Macros::load();
    // Baseline: file and widgets agree on Preedit, hide_underline off.
    let base = Config {
        mode: ModeConfig::Preedit,
        hide_underline: false,
        ..Config::default()
    };
    base.save().expect("baseline save");
    ui.suppress_save.set(true);
    ui.refresh(&base, &macros);
    ui.suppress_save.set(false);
    // An external writer (the engine's hotkey) changes the mode.
    let mut ext = Config::load();
    ext.mode = ModeConfig::Flow;
    ext.save().expect("external save");
    assert_eq!(Config::load().mode, ModeConfig::Flow);
    // The user flips an unrelated switch; the save funnel runs before the
    // 500 ms poll would refresh the widgets.
    let ui_for_save = Rc::clone(&ui);
    *ui.save_cb.borrow_mut() = Some(Rc::new(move || {
        ui_for_save.save_all().expect("save_all before poll");
    }));
    ui.hide_underline.set_active(true);
    ui.fire_save();
    let after = Config::load();
    assert_eq!(
        after.mode,
        ModeConfig::Flow,
        "the external change survives a save that beat the poll"
    );
    assert!(after.hide_underline, "the user's own move still lands");
    match &original {
        Some(text) => {
            let _ = std::fs::write(&path, text);
        }
        None => {
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// The "Nhịp gõ" table edits every timing it lists, and each row goes back
/// to its shipped default on its own.
fn nhip_table_edits_and_resets_every_timing() {
    let ui = widgets();
    let macros = Macros::load();
    {
        let ui_for_save = Rc::clone(&ui);
        *ui.save_cb.borrow_mut() = Some(Rc::new(move || {
            ui_for_save.save_all().expect("nhịp gõ save");
        }));
    }
    ui.refresh(
        &Config {
            echo_apply_grace_ms: 45,
            key_delete_grace_ms: 25,
            focus_bounce_ms: 120,
            marker_wait_ms: 5,
            ..Config::default()
        },
        &macros,
    );
    assert_eq!(
        ui.echo_apply_grace_spin.value(),
        45.0,
        "refresh shows the file value"
    );
    assert_eq!(
        ui.focus_bounce_spin.value(),
        120.0,
        "refresh shows the file value"
    );
    ui.echo_apply_grace_spin.set_value(30.0);
    ui.key_delete_grace_spin.set_value(10.0);
    ui.focus_bounce_spin.set_value(80.0);
    ui.marker_wait_spin.set_value(7.0);
    ui.fire_save();
    let saved = Config::load();
    assert_eq!(saved.echo_apply_grace_ms, 30, "the spin saves its key");
    assert_eq!(saved.key_delete_grace_ms, 10, "the spin saves its key");
    assert_eq!(saved.focus_bounce_ms, 80, "the spin saves its key");
    assert_eq!(saved.marker_wait_ms, 7, "the spin saves its key");
    // The row resets write the shipped value back through the same funnel.
    let reset = ui.echo_apply_grace_spin.clone();
    reset.set_value(Config::default().echo_apply_grace_ms as f64);
    ui.fire_save();
    assert_eq!(
        Config::load().echo_apply_grace_ms,
        Config::default().echo_apply_grace_ms,
        "the reset value lands in the file"
    );
}

/// The marker pause is only reachable while the address-bar style is the
/// `·` marker: the other two styles never press it.
fn the_marker_pause_follows_the_address_bar_style() {
    let ui = widgets();
    let _page = crate::gui::pages::tune::build(&ui);
    // The address-bar picker left the experimental tab, so the master gate
    // no longer locks it: a closed gate must not strand the user on "Tắt".
    ui.experimental_features.set_active(false);
    ui.set_experimental_sensitive(false);
    for (pick, editable) in [(0u32, false), (1, false), (2, true)] {
        ui.dodge_fix.set_selected(pick);
        assert!(
            ui.dodge_fix.is_sensitive(),
            "pick {pick}: the picker stays usable with the gate closed"
        );
        assert_eq!(
            ui.marker_wait_spin.is_sensitive(),
            editable,
            "pick {pick}: the marker pause editable == {editable}"
        );
        // The whole row dims with it, like a gated row — not just the number.
        let row = owning_row(&ui.marker_wait_spin);
        assert_eq!(
            row.is_sensitive(),
            editable,
            "pick {pick}: the row dims as a whole"
        );
    }
}

/// The address-bar row is one dropdown over two config keys: off first,
/// then the two fix styles, and picking "off" must not forget the style.
/// The adaptive wait is a trial: it only rides the experimental gate, and
/// its switch is the one thing the user sets (the wait itself is learnt).
/// The picker's tune row cannot pass arguments to a window that is already
/// running (single instance), so the engine leaves a request file and the
/// window consumes it. A stale one must never pop a dialog, and the hotkey
/// must bring up the popup alone — not the whole settings window.
fn a_picker_request_opens_the_app_tuning_window() {
    let toplevels = || -> Vec<gtk4::Window> {
        let model = gtk4::Window::toplevels();
        let mut out = Vec::new();
        for i in 0..model.n_items() {
            if let Some(obj) = model.item(i) {
                if let Ok(window) = obj.downcast::<gtk4::Window>() {
                    out.push(window);
                }
            }
        }
        out
    };
    let tuning_windows = || -> Vec<gtk4::Window> {
        toplevels()
            .into_iter()
            .filter(|w| w.title().as_deref() == Some("Tùy chỉnh riêng cho Kate"))
            .collect()
    };
    let app = adw::Application::builder()
        .application_id("org.freedesktop.IBus.mangrs.test-tuning-request")
        .build();
    Config::default().save().expect("config on");
    let path = Config::path()
        .expect("config path")
        .parent()
        .expect("dir")
        .join("tuning-request");
    // A request older than the window's patience is dropped, not acted on.
    std::fs::write(&path, "1 kate").expect("stale request");
    assert_eq!(
        crate::config::take_app_tuning_request(),
        None,
        "a stale request is not a dialog"
    );
    assert!(!path.exists(), "taking it removes the file either way");

    crate::config::request_app_tuning("kate").expect("request");
    assert_eq!(
        crate::config::take_app_tuning_request().as_deref(),
        Some("kate")
    );
    assert_eq!(
        crate::config::take_app_tuning_request(),
        None,
        "one request opens one window"
    );

    // The hotkey path: the popup appears and the settings window does not.
    let popups_before = tuning_windows().len();
    let visible_titles = |skip: &str| -> Vec<String> {
        toplevels()
            .into_iter()
            .filter(|w| w.is_visible())
            .filter_map(|w| w.title().map(|t| t.to_string()))
            .filter(|t| t != skip)
            .collect()
    };
    let others_before = visible_titles("Tùy chỉnh riêng cho Kate").len();
    crate::config::request_app_tuning("kate").expect("request");
    let dialog = crate::gui::content::build_dialog_only(&app).expect("a dialog");
    assert!(dialog.is_visible(), "the per-app window is on screen");
    // A popup-only process must know a popup is up: that is what makes a
    // second launch build the settings window instead of quitting.
    assert!(crate::gui::content::popup_is_open());
    assert_eq!(
        tuning_windows().len(),
        popups_before + 1,
        "one popup, not a settings window"
    );
    assert_eq!(
        visible_titles("Tùy chỉnh riêng cho Kate").len(),
        others_before,
        "the settings window stays closed"
    );
    dialog.close();
    for _ in 0..20 {
        gtk4::glib::MainContext::default().iteration(false);
    }
    assert!(
        !crate::gui::content::popup_is_open(),
        "a closed popup leaves no claim behind"
    );
    dialog.destroy();
    assert!(
        crate::gui::content::build_dialog_only(&app).is_none(),
        "no request, nothing to show"
    );

    // With the window already open, the poller's path opens it over that
    // window instead (the same dialog, now transient for the settings one).
    crate::config::request_app_tuning("kate").expect("request");
    let window = crate::gui::content::build(&app, Some("rules"));
    assert!(
        !tuning_windows().is_empty(),
        "the request opens the timing window"
    );
    for popped in tuning_windows() {
        popped.destroy();
    }
    window.destroy();
}

fn the_adaptive_switch_sits_on_the_tuning_page() {
    let ui = widgets();
    let tune = crate::gui::pages::tune::build(&ui);
    assert!(
        ui.adaptive_wait.is_ancestor(&tune),
        "the switch lives on the tuning page now"
    );
    let experimental = crate::gui::pages::experimental::build(&ui);
    assert!(
        !ui.adaptive_wait.is_ancestor(&experimental),
        "it no longer rides the experimental tab"
    );

    ui.adaptive_wait.set_active(false);
    assert!(!ui.read().adaptive_wait_enabled);
    ui.adaptive_wait.set_active(true);
    assert!(ui.read().adaptive_wait_enabled, "the switch writes the key");

    // The experimental gate no longer locks it: it is a plain setting.
    ui.experimental_features.set_active(false);
    ui.set_experimental_sensitive(false);
    assert!(ui.adaptive_wait.is_sensitive(), "gate off leaves it alone");
    assert!(
        ui.adaptive_wait.is_active(),
        "gate off keeps the saved choice"
    );
}

fn the_address_bar_row_maps_both_keys() {
    use super::{dodge_from_index, dodge_index};
    use crate::config::AutocompleteFix;
    assert_eq!(dodge_index(false, AutocompleteFix::Raw), 0);
    assert_eq!(dodge_index(false, AutocompleteFix::Marker), 0);
    assert_eq!(dodge_index(true, AutocompleteFix::Raw), 1);
    assert_eq!(dodge_index(true, AutocompleteFix::Marker), 2);
    assert_eq!(dodge_from_index(0), (false, None));
    assert_eq!(dodge_from_index(1), (true, Some(AutocompleteFix::Raw)));
    assert_eq!(dodge_from_index(2), (true, Some(AutocompleteFix::Marker)));
}

/// The nearest `adw::ActionRow` above a widget — a timing row's spin sits
/// in suffixes, so no direct parent link leads to the row.
fn owning_row(widget: &impl IsA<gtk4::Widget>) -> adw::ActionRow {
    let mut at = widget.parent();
    while let Some(w) = at {
        if let Ok(row) = w.clone().downcast::<adw::ActionRow>() {
            return row;
        }
        at = w.parent();
    }
    panic!("the widget sits in an action row");
}

/// The per-app dialog and the "Nhịp gõ" table read one catalogue: a rename on
/// either side must not silently drop a row from the other, and a key the
/// config does not carry would be a number nobody can save.
#[test]
fn the_timing_catalogue_matches_the_table() {
    let cat = crate::gui::pages::nhip::catalogue();
    assert_eq!(cat.len(), 10, "the table ships ten timings");
    // Every catalogue row names a real `Tuning` field: the dialog writes the
    // same keys this list holds.
    let all = crate::app_tuning::Tuning {
        backspace_interval_ms: Some(1),
        post_delay_ms: Some(1),
        echo_apply_grace_ms: Some(1),
        key_delete_grace_ms: Some(1),
        flow_per_key_delay_ms: Some(1),
        flow_backspace_restore_delay_ms: Some(1),
        focus_bounce_ms: Some(1),
        marker_wait_ms: Some(1),
        echo_stale_ms: Some(1),
        idle_commit_ms: Some(1),
        ..Default::default()
    };
    let text = toml::to_string(&all).unwrap();
    for m in cat {
        assert!(
            text.contains(m.config),
            "{} is not a Tuning field",
            m.config
        );
        assert!(m.key.starts_with("rows."), "{} needs a text key", m.config);
    }
}

/// A row whose switch is off fades as a whole, but the switch itself stays
/// clickable — the feature can still come back.
fn the_switch_rows_fade_with_their_switch() {
    let ui = widgets();
    let _page = crate::gui::pages::tune::build(&ui);
    for (switch, spin) in [
        (&ui.echo_stale_switch, &ui.echo_stale_spin),
        (&ui.idle_commit_switch, &ui.idle_commit_spin),
    ] {
        let row = owning_row(spin);
        let off = |row: &adw::ActionRow| row.has_css_class("nhip-off");
        // Toggling saves through the shared funnel, which the later
        // scenarios and the tests on other threads read back: put the
        // switch where it was.
        let was = switch.is_active();
        switch.set_active(false);
        assert!(off(&row), "switch off fades the row");
        assert!(
            switch.is_sensitive(),
            "the switch stays live so the feature can come back"
        );
        switch.set_active(true);
        assert!(!off(&row), "switch on restores the row");
        switch.set_active(was);
    }
}

/// The tooltip's three catalogue lines follow the window's language: an
/// English window that kept Vietnamese tooltips was the report.
#[test]
fn the_table_tooltip_speaks_the_window_language() {
    let _g = crate::gui::text::LANG_TEST_LOCK
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    let tip = |lang: &str| {
        super::text::set_language(lang);
        let mut text = String::new();
        for key in [
            "backspace_interval_ms",
            "echo_apply_grace_ms",
            "key_delete_grace_ms",
            "flow_per_key_delay_ms",
            "focus_bounce_ms",
            "marker_wait_ms",
        ] {
            let line = |field: &str| super::t(&format!("nhip.{key}.{field}"), "THIẾU");
            text.push_str(&line("purpose"));
            text.push_str(&line("scope"));
            text.push_str(&line("effect"));
        }
        text
    };
    let vi = tip("vi");
    let en = tip("en");
    super::text::set_language("vi");
    assert!(!vi.is_empty() && !en.is_empty());
    assert_eq!(
        en.matches("THIẾU").count(),
        0,
        "every tooltip line needs an English entry"
    );
    assert!(
        en.contains("Higher:") && !en.contains("Tăng:"),
        "the English tooltip must not fall back to Vietnamese"
    );
}

/// Every row names the modes it acts on under its subtitle: the Flow pair
/// is Flow-only, the parked grace covers the three delete transports.
fn nhip_rows_name_their_modes() {
    let ui = widgets();
    let page = crate::gui::pages::tune::build(&ui);
    let rows = descendants::<adw::ActionRow>(page.upcast_ref());
    let badge_of = |needle: &str| {
        let row = rows
            .iter()
            .find(|r| r.title().contains(needle))
            .expect("the row");
        row.subtitle()
            .and_then(|s| s.split(' ').next().map(|w| w.to_string()))
            .filter(|w| w.starts_with('['))
            .unwrap_or_default()
    };
    assert_eq!(badge_of("Flow: hiện dấu"), "[F]");
    assert_eq!(badge_of("Chờ sau phím xoá thật"), "[S]");
    assert_eq!(badge_of("Hoãn reset khi mất focus"), "[P,S,F,FB]");
    assert_eq!(badge_of("Chờ sau phím xoá"), "[S,F,FB]");
}

/// The reset lives in the group header, right of the title: it acts on the
/// whole table, so it does not take a row of its own. The table is ten rows
/// long, so it carries no filter.
fn nhip_header_carries_the_reset() {
    let ui = widgets();
    let page = crate::gui::pages::tune::build(&ui);
    let group = descendants::<adw::PreferencesGroup>(page.upcast_ref())
        .into_iter()
        .find(|g| g.title().contains("Nhịp gõ"))
        .expect("the table's group");
    let suffix = group.header_suffix().expect("a header suffix");
    assert_eq!(
        descendants::<gtk4::DropDown>(&suffix).len(),
        0,
        "no filter dropdown in the header"
    );
    let reset = descendants::<gtk4::Button>(&suffix)
        .into_iter()
        .find(|b| b.label().is_some_and(|l| l.contains("Khôi phục")))
        .expect("the reset button in the header");
    // Reset puts the spins back to the shipped values.
    let shipped = crate::config::Config::default().echo_apply_grace_ms;
    ui.echo_apply_grace_spin.set_value(37.0);
    reset.emit_clicked();
    assert_eq!(
        ui.echo_apply_grace_spin.value(),
        shipped as f64,
        "the header reset restores the shipped value"
    );
}

/// Every row of the "Nhịp gõ" table names the config key it edits in its
/// tooltip, so a user can go straight to config.toml and a bug report can
/// quote the key.
fn nhip_rows_name_their_config_key() {
    let ui = widgets();
    let page = crate::gui::pages::tune::build(&ui);
    let rows = descendants::<adw::ActionRow>(page.upcast_ref());
    let tip_of = |needle: &str| {
        rows.iter()
            .find(|r| r.title().contains(needle))
            .and_then(|r| r.tooltip_text())
            .map(|t| t.to_string())
            .unwrap_or_default()
    };
    for (needle, key) in [
        ("Xoá lùi", "backspace_interval_ms"),
        ("Chờ sau phím xoá thật", "key_delete_grace_ms"),
        ("Chờ sau phím xoá", "echo_apply_grace_ms"),
        ("Hoãn reset khi mất focus", "focus_bounce_ms"),
        ("Chờ sau dấu ·", "marker_wait_ms"),
    ] {
        let tip = tip_of(needle);
        assert!(
            tip.starts_with(&format!("`{key}`")),
            "{needle}: the tooltip must lead with `{key}`, got {tip:?}"
        );
        assert!(
            tip.contains("Áp dụng:"),
            "{needle}: the tooltip must say which modes the value reaches, got {tip:?}"
        );
        assert!(
            tip.contains("Chỉnh:") && tip.contains("Tăng:") && tip.contains("giảm:"),
            "{needle}: the tooltip must say what raising and lowering does, got {tip:?}"
        );
        assert!(
            !tip.contains("modes_tooltip"),
            "{needle}: the badge tooltip must stay on the badge"
        );
    }
}

/// Adw rows parse Pango markup in title/subtitle by default; the URL
/// rule's subtitle carries a bare `&`, which failed to parse and rendered
/// as nothing. The row builders switch markup off — assert one row per
/// builder, plus the subtitle data of the reported row.
fn row_texts_render_as_plain_text() {
    let ui = widgets();
    for markup_off in [!ui.bypass_url.uses_markup(), !ui.method.uses_markup()] {
        assert!(markup_off, "row titles and subtitles must be plain text");
    }
    assert_eq!(
        ui.bypass_url.subtitle().as_deref(),
        Some("URL giữ nguyên tới dấu cách")
    );
}

/// Every mode dropdown renders the five modes in `ModeConfig::ALL` order —
/// the same list the panel submenu, the rule pickers and the cycle walk.
fn mode_dropdowns_list_every_mode() {
    let ui = widgets();
    let config = Config::default();
    let macros = Macros::load();
    ui.refresh(&config, &macros);
    assert_eq!(*ui.mode_choices.borrow(), ModeConfig::ALL.to_vec());
    assert_eq!(ui.mode_choices.borrow().len(), 5);
    assert_eq!(
        mode_at(&ui.mode_choices.borrow()[..], ui.mode.selected()),
        config.mode,
        "the combo shows the configured mode"
    );
}

/// The cycle hotkey's expander derives from the same visible list the
/// engine cycles: the count reads five and the sequence row joins the five
/// labels in shipped order — a mode added or removed shows up here too.
fn cycle_subtitle_lists_the_five_modes() {
    let ui = widgets();
    let page = crate::gui::pages::hotkeys::build(&ui);
    let win = gtk4::Window::new();
    win.set_child(Some(page.upcast_ref::<gtk4::Widget>()));
    win.present();
    for _ in 0..10 {
        gtk4::glib::MainContext::default().iteration(false);
    }
    let expander = descendants::<adw::ExpanderRow>(page.upcast_ref())
        .into_iter()
        .find(|row| row.title() == "Thứ tự khi đổi chế độ")
        .expect("the cycle-order expander");
    assert_eq!(
        expander.subtitle().as_str(),
        "5 chế độ, xoay vòng",
        "the count follows the five visible modes"
    );
    let sequence = descendants::<adw::ActionRow>(expander.upcast_ref())
        .into_iter()
        .find(|row| row.subtitle().is_some_and(|s| s.contains(" → ")))
        .expect("the sequence row");
    assert_eq!(
        sequence.subtitle().as_ref().map(|s| s.as_str()),
        Some("Gạch chân → Surrounding text → Flow → Forward Backspace → OFF"),
        "the sequence joins the five labels in shipped order"
    );
}

/// The "Gỡ lỗi" tab is the one conditional page: its row is in the sidebar
/// only while debug mode is on, and the switch that turns it on lives on
/// another page, so the removal has to happen without a rebuild.
fn the_debug_tab_follows_the_switch() {
    let ui = widgets();
    let seen = Rc::new(RefCell::new(Vec::new()));
    {
        let seen = seen.clone();
        *ui.debug_tab.borrow_mut() = Some(Rc::new(move |visible: bool| {
            seen.borrow_mut().push(visible)
        }));
    }
    crate::gui::content::wire_debug_tab(&ui);
    ui.debug_log.set_active(true);
    ui.debug_log.set_active(false);
    assert_eq!(
        *seen.borrow(),
        vec![true, false],
        "the row follows the switch"
    );
}

/// A window built while debug mode is on carries the row, one built while it
/// is off does not.
fn the_debug_tab_row_appears_only_with_debug_mode() {
    let app = adw::Application::builder()
        .application_id("org.freedesktop.IBus.mangrs.test-debug-tab")
        .build();
    let nav = |w: &adw::ApplicationWindow, name: &str| {
        descendants::<gtk4::ListBoxRow>(w.upcast_ref())
            .into_iter()
            .find(|r| r.widget_name() == name)
    };
    Config::default().save().expect("config off");
    let win = crate::gui::content::build(&app, Some("typing"));
    assert!(
        nav(&win, "debugging").is_none(),
        "no debug tab while debug mode is off"
    );
    win.close();
    Config {
        debug_log: true,
        ..Config::default()
    }
    .save()
    .expect("config on");
    let win = crate::gui::content::build(&app, Some("debugging"));
    assert!(
        nav(&win, "debugging").is_some(),
        "the tab is there with debug mode on"
    );
    win.close();
    Config::default().save().expect("config back off");
    // The same rebuild, twice in a row on a bare Ui — the import path does
    // exactly that, and the second `set_model` is the one GTK crashed on.
    let ui = widgets();
    ui.rebuild_mode_choices(None);
    ui.rebuild_mode_choices(None);
    let modes = ui.mode.model().expect("the mode dropdown keeps a model");
    assert_eq!(
        modes.n_items() as usize,
        ModeConfig::ALL.len(),
        "the rebuild leaves every visible mode in the list"
    );
    // A language switch rewrites every label, so the reload has to install a
    // new model on a row that is on screen: the change the guard cannot skip.
    crate::gui::text::set_language("en");
    ui.rebuild_mode_choices(None);
    crate::gui::text::set_language("vi");
    ui.rebuild_mode_choices(None);
    // A real change does install a new list, and lands on the row.
    *ui.mode_choices.borrow_mut() = ModeConfig::ALL[..2].to_vec();
    ui.rebuild_mode_choices(Some(ModeConfig::ALL[0]));
    assert_eq!(
        ui.mode
            .model()
            .expect("the mode dropdown keeps a model")
            .n_items(),
        2,
        "hiding three modes leaves two in the list"
    );
}

/// Every sidebar row must point at a page that exists. A row left behind by
/// a removed page shows an empty label and still takes clicks (a removed
/// dictionary entry did), so the stack is the only authority: the row's own
/// name has to be one of its children.
fn every_sidebar_row_names_a_page() {
    let app = adw::Application::builder()
        .application_id("org.freedesktop.IBus.mangrs.test-sidebar-rows")
        .build();
    Config::default().save().expect("config on");
    let win = crate::gui::content::build(&app, Some("typing"));
    let stack = descendants::<gtk4::Stack>(win.upcast_ref())
        .into_iter()
        .next()
        .expect("the shell holds a stack");
    let names: Vec<String> = descendants::<gtk4::ListBox>(win.upcast_ref())
        .into_iter()
        .filter(|list| list.has_css_class("navigation-sidebar"))
        .flat_map(|list| descendants::<gtk4::ListBoxRow>(list.upcast_ref()))
        .filter(|row| row.is_selectable())
        .map(|row| row.widget_name().to_string())
        .collect();
    assert!(!names.is_empty(), "the sidebar has rows");
    // The update icon rides on the About row and stays hidden until a check
    // finds a release: an offer on every launch would be noise.
    let update = descendants::<gtk4::Button>(win.upcast_ref())
        .into_iter()
        .find(|button| button.has_css_class("update-badge"))
        .expect("the update icon on the About row");
    assert!(!update.is_visible(), "no release, no icon");
    // Reported once, from a window that said "Cập nhật 1.4.0": a label on this
    // button replaces the circle, so the child has to stay the icon.
    assert!(
        update
            .child()
            .is_some_and(|child| child.is::<gtk4::Image>()),
        "the badge carries an icon, never text"
    );
    let about = descendants::<gtk4::ListBoxRow>(win.upcast_ref())
        .into_iter()
        .find(|row| row.widget_name() == "about")
        .expect("the About row");
    assert!(
        update.is_ancestor(&about),
        "the update icon belongs to the About row, not a row of its own"
    );
    for name in names {
        assert!(!name.is_empty(), "a sidebar row carries no page name");
        assert!(
            stack.child_by_name(&name).is_some(),
            "sidebar row {name:?} has no page in the stack"
        );
    }
}

/// Both split-view pages carry a header bar. A collapsed split view shows the
/// sidebar as the root page, so a sidebar without one loses the window controls
/// — the close button disappeared as soon as the window got narrow.
fn each_column_carries_its_own_header_bar() {
    let app = adw::Application::builder()
        .application_id("org.freedesktop.IBus.mangrs.test-sidebar-header")
        .build();
    Config::default().save().expect("config on");
    let win = crate::gui::content::build(&app, Some("typing"));
    let split = descendants::<adw::NavigationSplitView>(win.upcast_ref())
        .into_iter()
        .next()
        .expect("the shell is a split view");
    // Both columns start at the top of the window: a bar on each, so neither
    // leaves an empty strip above its first row.
    for page in [split.sidebar(), split.content()] {
        let page = page.expect("both pages exist");
        assert_eq!(
            descendants::<adw::HeaderBar>(page.upcast_ref()).len(),
            1,
            "each column carries exactly one header bar"
        );
    }
    // The search button lives in the sidebar's bar, not in a row of its own.
    let sidebar_bar = descendants::<adw::HeaderBar>(split.sidebar().unwrap().upcast_ref())
        .into_iter()
        .next()
        .expect("the sidebar bar");
    assert!(
        descendants::<gtk4::Button>(sidebar_bar.upcast_ref())
            .into_iter()
            .any(|b| b.icon_name().is_some_and(|i| i.contains("search"))),
        "the search button sits in the sidebar's bar"
    );
    // The window controls live in the content column's bar.
    let content_bar = descendants::<adw::HeaderBar>(split.content().unwrap().upcast_ref())
        .into_iter()
        .next()
        .expect("the content bar");
    assert!(
        descendants::<gtk4::WindowControls>(content_bar.upcast_ref())
            .into_iter()
            .any(|c| c.side() == gtk4::PackType::End),
        "the window controls live in the content bar"
    );
    // The window holds the split view directly: nothing above either column.
    assert!(
        win.content()
            .and_downcast::<adw::NavigationSplitView>()
            .is_some(),
        "the split view is the window's own content"
    );
    win.close();
    Config::default().save().expect("config back off");
}

/// The window's own minimum width has to stay under what a small screen
/// allows: a content wider than its window also makes the header bar wider
/// than the window, and the close button at its right end falls outside.
/// Measured at 1030 px while the footer kept its four labels on one row.
fn the_window_can_shrink_to_fit_a_small_screen() {
    let app = adw::Application::builder()
        .application_id("org.freedesktop.IBus.mangrs.test-window-min")
        .build();
    Config {
        debug_log: true,
        ..Config::default()
    }
    .save()
    .expect("config on");
    let win = crate::gui::content::build(&app, Some("debugging"));
    let split = descendants::<adw::NavigationSplitView>(win.upcast_ref())
        .into_iter()
        .next()
        .expect("the shell is a split view");
    let (min, _, _, _) = split.measure(gtk4::Orientation::Horizontal, -1);
    assert!(
        min <= 600,
        "the window cannot shrink below {min} px, so a narrower screen clips its close button"
    );
    win.close();
    Config::default().save().expect("config back off");
}

/// The close button must survive a resized window: at 700 px the header bar
/// (window level, outside the split view) still holds the window controls and
/// the sidebar has collapsed. This is the case that used to push the controls
/// past the window edge, because each page carried its own header bar at the
/// page's minimum width.
fn the_window_controls_survive_a_narrow_window() {
    let app = adw::Application::builder()
        .application_id("org.freedesktop.IBus.mangrs.test-narrow-window")
        .build();
    Config {
        debug_log: true,
        ..Config::default()
    }
    .save()
    .expect("config on");
    let win = crate::gui::content::build(&app, Some("debugging"));
    win.set_default_size(700, 700);
    win.present();
    let ctx = gtk4::glib::MainContext::default();
    for _ in 0..40 {
        while ctx.pending() {
            ctx.iteration(false);
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    // Whichever pane is shown, one bar inside the window carries the controls.
    let end = descendants::<gtk4::WindowControls>(win.upcast_ref())
        .into_iter()
        .filter(|c| c.side() == gtk4::PackType::End)
        .find(|c| c.is_mapped() && c.allocation().x() >= 0 && c.width() > 0)
        .expect("a visible set of window controls");
    assert!(
        end.allocation().x() + end.width() <= win.width(),
        "the window controls end at {} px, past the window's {} px",
        end.allocation().x() + end.width(),
        win.width()
    );
    let split = descendants::<adw::NavigationSplitView>(win.upcast_ref())
        .into_iter()
        .next()
        .expect("the shell is a split view");
    assert!(
        split.is_collapsed(),
        "900 px is the collapse width, so 700 px is collapsed"
    );
    // The pages' own minimum (623 px) must not reach the window: a horizontal
    // scroller under the header bar keeps the bar at the window's width even
    // when the window is narrower than every page.
    let content_min = win
        .content()
        .map(|c| c.measure(gtk4::Orientation::Horizontal, -1).0)
        .unwrap_or(-1);
    assert!(
        content_min <= 420,
        "the window content asks for {content_min} px, so the window cannot be narrowed to its own minimum"
    );
    win.close();
    Config::default().save().expect("config back off");
}

/// The search button sits in the sidebar's header bar now, and pressing it has
/// to open the entry: the row it lives in starts hidden, and an entry inside a
/// hidden row is neither mapped nor focusable.
fn the_search_button_opens_the_entry() {
    let app = adw::Application::builder()
        .application_id("org.freedesktop.IBus.mangrs.test-search-button")
        .build();
    Config::default().save().expect("config on");
    let win = crate::gui::content::build(&app, Some("typing"));
    win.set_default_size(1000, 700);
    win.present();
    let ctx = gtk4::glib::MainContext::default();
    let pump = |ticks: usize| {
        for _ in 0..ticks {
            while ctx.pending() {
                ctx.iteration(false);
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    };
    pump(60);
    let split = descendants::<adw::NavigationSplitView>(win.upcast_ref())
        .into_iter()
        .next()
        .expect("the shell is a split view");
    let sidebar = split.sidebar().expect("the sidebar page");
    let btn = descendants::<gtk4::Button>(sidebar.upcast_ref())
        .into_iter()
        .find(|b| {
            b.tooltip_text()
                .is_some_and(|t| t.contains("Tìm chức năng"))
        })
        .expect("the search button");
    let entry = descendants::<gtk4::SearchEntry>(sidebar.upcast_ref())
        .into_iter()
        .next()
        .expect("the search entry");
    assert!(!entry.is_visible(), "the entry starts hidden");
    btn.emit_clicked();
    pump(30);
    assert!(entry.is_visible(), "pressing the button opens the entry");
    assert!(
        entry.is_mapped(),
        "the entry is on screen, not just visible"
    );
    entry.set_text("ứng");
    pump(40);
    let content = split.content().expect("the content page");
    assert!(
        descendants::<gtk4::Label>(content.upcast_ref())
            .into_iter()
            .any(|l| l.text().contains("Ứng")),
        "typing in the entry lists matching rows over the page"
    );
    win.close();
    Config::default().save().expect("config back off");
}

/// Every switch on a page ends on the same vertical edge (an expanded
/// suffix box packed its children from the left, leaving that switch short
/// of the others).
fn every_switch_on_a_page_lands_on_the_same_edge() {
    let app = adw::Application::builder()
        .application_id("org.freedesktop.IBus.mangrs.test-switch-line")
        .build();
    Config::default().save().expect("config on");
    let win = crate::gui::content::build(&app, Some("tune"));
    win.set_default_size(1180, 740);
    win.present();
    let ctx = gtk4::glib::MainContext::default();
    for _ in 0..60 {
        while ctx.pending() {
            ctx.iteration(false);
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let right_edge = |row: &adw::ActionRow| -> Option<i32> {
        let sw = descendants::<gtk4::Switch>(row.upcast_ref())
            .into_iter()
            .next()?;
        let (mut x, _) = (0, 0);
        let mut cur = Some(sw.upcast_ref::<gtk4::Widget>().clone());
        while let Some(c) = cur {
            x += c.allocation().x();
            cur = c.parent();
        }
        Some(x + sw.width())
    };
    let rows: Vec<adw::ActionRow> = descendants::<adw::ActionRow>(win.upcast_ref());
    let pick = |needle: &str| {
        rows.iter()
            .find(|r| r.title().contains(needle))
            .and_then(right_edge)
    };
    let first = pick("Xoá đuôi từ").expect("the X11 delete row");
    let second = pick("Preedit cho ứng dụng XIM").expect("the XIM row");
    assert_eq!(
        first, second,
        "every switch on the page must end on the same edge"
    );
    win.close();
    Config::default().save().expect("config back off");
}

fn the_debug_page_opens_as_one_centred_column() {
    let app = adw::Application::builder()
        .application_id("org.freedesktop.IBus.mangrs.test-open-width")
        .build();
    let saved = Config::load();
    Config {
        debug_log: true,
        ..saved
    }
    .save()
    .expect("config on");
    let win = crate::gui::content::build(&app, Some("debugging"));
    win.present();
    for _ in 0..300 {
        while gtk4::glib::MainContext::default().iteration(false) {}
        if win.width() > 1 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    std::thread::sleep(std::time::Duration::from_millis(250));
    while gtk4::glib::MainContext::default().iteration(false) {}

    let split_view = descendants::<adw::NavigationSplitView>(win.upcast_ref());
    assert!(
        split_view.iter().all(|view| !view.is_collapsed()),
        "the sidebar stays open at the default size"
    );
    // No two-column body is left: the page is one centred column of groups,
    // the shape every other tab has.
    assert!(
        descendants::<gtk4::Box>(win.upcast_ref())
            .iter()
            .all(|box_| !box_.has_css_class("diag-body")),
        "the log and the tools are no longer side by side"
    );
    let pane = descendants::<gtk4::Box>(win.upcast_ref())
        .into_iter()
        .find(|box_| box_.has_css_class("log-pane"))
        .expect("the log pane");
    let mut node = pane.parent();
    let mut in_group = false;
    while let Some(ancestor) = node {
        if ancestor.is::<adw::PreferencesGroup>() {
            in_group = true;
            break;
        }
        node = ancestor.parent();
    }
    assert!(in_group, "the log pane sits in a preference group");
    win.close();
    Config::default().save().expect("config back off");
}

/// A window the user is looking at picks up what the engine writes: the pane
/// used to need a tab switch, because the writer rewrote the newline of the
/// line above and the reader never saw the bytes that moved behind it.
fn the_open_log_pane_picks_up_what_is_written() {
    let dir = crate::debug_log::TempLogDir::new("live-log");
    let path = dir.dir().join("debug.log");
    std::fs::write(&path, "1795619563000 ctx start uinput=1\n").expect("a log");
    let ui = widgets();
    // The page captures the log path when it is built; nothing else in this
    // binary shares the file afterwards. The guard keeps the override swap
    // off every other test's logging window: a parallel scenario's engine
    // (configs with debug_log on) would otherwise write into this file while
    // the page is being built against it.
    let guard = crate::debug_log::test_guard();
    *crate::debug_log::PATH_OVERRIDE.lock().unwrap() = Some(path.clone());
    let overlay = pages::debug::build(&ui);
    *crate::debug_log::PATH_OVERRIDE.lock().unwrap() = None;
    drop(guard);

    let win = gtk4::Window::builder()
        .default_width(1180)
        .default_height(740)
        .build();
    win.set_child(Some(&overlay));
    win.present();
    let pump = |ms: u64| {
        let end = std::time::Instant::now() + std::time::Duration::from_millis(ms);
        while std::time::Instant::now() < end {
            while gtk4::glib::MainContext::default().iteration(false) {}
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    };
    for _ in 0..300 {
        while gtk4::glib::MainContext::default().iteration(false) {}
        if win.width() > 1 && overlay.is_mapped() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    pump(700);

    // Append-only, the way the engine writes: two lines in one write, then a
    // repeat run and the line that ends it.
    {
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .expect("the log file");
        file.write_all(b"1795619563100 ctx step=7\n1795619563200 ctx step=7 rep=3\n")
            .expect("a write");
        // Enough to overflow the box, so following has to keep the newest
        // line in view.
        for i in 0..40 {
            file.write_all(format!("1795619563300 ctx fill={i}\n").as_bytes())
                .expect("a write");
        }
    }
    // The log's own scroller keeps the newest line in view: no pause unless
    // the button says so.
    let log_scroller = descendants::<gtk4::ScrolledWindow>(overlay.upcast_ref())
        .into_iter()
        .find(|sc| {
            sc.child()
                .is_some_and(|child| child.downcast_ref::<gtk4::TextView>().is_some())
        })
        .expect("the log's scroller");
    let adj = log_scroller.vadjustment();
    let buffer = descendants::<gtk4::TextView>(overlay.upcast_ref())
        .first()
        .map(|view| view.buffer())
        .expect("the log's view");
    let arrived = |buffer: &gtk4::TextBuffer| {
        buffer
            .text(&buffer.start_iter(), &buffer.end_iter(), false)
            .contains("ctx fill=39")
    };
    let at_bottom = |adj: &gtk4::Adjustment| adj.value() >= adj.upper() - adj.page_size() - 2.0;
    // The pane reads the file on its own timer, so wait for the lines and the
    // follow instead of a fixed pause: a fixed one left the view at the top on
    // a slow host (1 run in 10 on the virtual display).
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while std::time::Instant::now() < deadline && !(arrived(&buffer) && at_bottom(&adj)) {
        pump(20);
    }
    assert!(
        at_bottom(&adj),
        "the newest line is the one in view: value={} upper={} page={}",
        adj.value(),
        adj.upper(),
        adj.page_size()
    );
    let view = descendants::<gtk4::TextView>(overlay.upcast_ref());
    let text = view
        .first()
        .map(|v| {
            let buffer = v.buffer();
            buffer
                .text(&buffer.start_iter(), &buffer.end_iter(), false)
                .to_string()
        })
        .unwrap_or_default();
    assert!(text.contains("ctx step=7"), "the line arrived: {text}");
    assert!(text.contains("ctx step=7 rep=3"), "its count too: {text}");
    assert!(
        text.lines().all(|line| line.contains("ctx ")),
        "no fragment lines: {text}"
    );
    win.close();
}

/// The merged rows share one title column sized from the window: a fixed
/// request kept every page wider than a narrowed window, and the value
/// controls ended up cut in half instead of sliding left.
fn the_merged_rows_fit_the_window_width() {
    for (window, expected) in [
        (1180, 260),
        (900, 260),
        (700, 260),
        (600, 240),
        (400, 160),
        (300, 150),
    ] {
        assert_eq!(
            widgets::title_width_for(window),
            expected,
            "a {window}px window"
        );
    }
}

/// The about page keeps its links outside and the detail dialog holds only
/// what the page cannot: the author and the homepage. The version label is the
/// page's, the icon name is the one install.sh ships (`mangrs`).
fn the_about_page_and_its_detail_dialog_split_the_facts() {
    let page = pages::about::build();
    let titles: Vec<String> = descendants::<adw::ActionRow>(page.upcast_ref())
        .into_iter()
        .map(|row| row.title().to_string())
        .collect();
    let expected = [
        "Mã nguồn GitHub",
        "Giấy phép",
        "Ghi công",
        "Báo cáo lỗi",
        "Giới thiệu chi tiết",
    ];
    assert_eq!(titles, expected, "the rows, in this order");
    for home in ["Tác giả", "Trang chủ"] {
        assert!(
            !titles.iter().any(|title| title == home),
            "{home} belongs to the dialog"
        );
    }
    let credits = descendants::<adw::ActionRow>(page.upcast_ref())
        .into_iter()
        .find(|row| row.title() == "Ghi công")
        .expect("the credit row");
    let credits_text = credits.subtitle().unwrap_or_default().to_string();
    assert_eq!(credits_text.lines().count(), 4, "one line per project");
    assert!(credits_text.contains("Dao Trong Nguyen"), "{credits_text}");
    assert!(credits_text.contains("fcitx5-lotus"), "{credits_text}");
    let version = descendants::<gtk4::Label>(page.upcast_ref())
        .into_iter()
        .find(|label| label.has_css_class("about-version"))
        .expect("the version label");
    assert_eq!(
        version.text(),
        format!("Phiên bản {}", env!("CARGO_PKG_VERSION"))
    );

    let dialog = pages::about::detail_dialog();
    assert_eq!(dialog.application_icon(), "mangrs", "the installed icon");
    assert_eq!(
        dialog.website(),
        "https://mangrs.fundoku.io.vn",
        "the homepage, not the repository"
    );
    assert!(
        dialog.version().is_empty(),
        "the version lives on the page now"
    );
    assert!(
        dialog.issue_url().is_empty(),
        "the issue tracker lives on the page now"
    );
    let developers: Vec<String> = dialog.developers().iter().map(|d| d.to_string()).collect();
    assert_eq!(developers.len(), 1, "one line, not two");
    assert!(developers[0].contains("fundoku.io.vn"), "{developers:?}");
}

fn the_debug_page_shows_the_log_the_two_tabs_and_the_facts() {
    let ui = widgets();
    let overlay = pages::debug::build(&ui);
    // One kind dropdown beside the search box.
    let menus = descendants::<gtk4::DropDown>(overlay.upcast_ref());
    assert_eq!(menus.len(), 1, "one kind dropdown");
    let kinds = &menus[0];
    assert_eq!(
        kinds.model().map(|m| m.n_items()),
        Some(6),
        "every kind and the rest"
    );
    assert_eq!(kinds.selected(), 0, "every kind is the default");
    let row = kinds.parent().expect("the toolbar holding the dropdown");
    let mut siblings = Vec::new();
    let mut child = row.first_child();
    while let Some(widget) = child {
        siblings.push(widget.type_().name().to_string());
        child = widget.next_sibling();
    }
    let at = |name: &str| siblings.iter().position(|kind| kind == name);
    let menu_at = at("GtkDropDown").expect("the dropdown");
    assert!(
        at("GtkSearchEntry").is_some_and(|box_| box_ < menu_at),
        "the dropdown sits to the right of the search box: {siblings:?}"
    );
    // The pause toggle carries an icon, not a word, and the clear button keeps
    // the far edge.
    let pause = descendants::<gtk4::ToggleButton>(overlay.upcast_ref())
        .into_iter()
        .find(|btn| btn.icon_name().is_some_and(|icon| icon.contains("pause")))
        .expect("the log pause toggle");
    assert!(!pause.is_active(), "the engine writes by default");
    assert!(
        pause.tooltip_text().is_some_and(|tip| !tip.is_empty()),
        "an icon-only button needs a tooltip"
    );
    assert!(
        at("GtkToggleButton").is_some_and(|toggle| toggle > menu_at),
        "the buttons stay right of the filter: {siblings:?}"
    );
    assert!(
        descendants::<gtk4::ToggleButton>(overlay.upcast_ref())
            .iter()
            .all(|btn| btn.label().is_none()),
        "no labelled toggle is left"
    );
    // Two tabs over one column of groups, with the checks on the facts tab in
    // reading order. The insert and file groups carry no header: their rows say
    // what they are, and a title over them only repeated it.
    let titles: Vec<String> = descendants::<adw::PreferencesGroup>(overlay.upcast_ref())
        .into_iter()
        .map(|group| group.title().to_string())
        .collect();
    for banner in ["Cách chèn", "Tệp"] {
        assert!(
            !titles.iter().any(|title| title == banner),
            "{banner} still heads a group: {titles:?}"
        );
    }
    // The rows are still there: the headers went, the content did not.
    let rows: Vec<String> = descendants::<adw::ActionRow>(overlay.upcast_ref())
        .into_iter()
        .map(|row| row.title().to_string())
        .collect();
    let model_row = crate::gui::text::t("misc.debug_model_title", "Model gợi ý từ");
    assert!(
        rows.iter().any(|row| row == &model_row),
        "{model_row} vanished with its header: {rows:?}"
    );
    assert!(
        titles.iter().any(|title| title == "Kiểm tra nhanh"),
        "the check group keeps its header: {titles:?}"
    );
    // Both columns must start at the same height, so neither of their first
    // groups may carry a header: a title sits above the card and pushes that
    // card down.
    let columns = descendants::<gtk4::Box>(overlay.upcast_ref())
        .into_iter()
        .find(|box_| box_.is_homogeneous() && box_.orientation() == Orientation::Horizontal)
        .expect("the two columns");
    for (side, column) in [
        ("left", columns.first_child()),
        ("right", columns.last_child()),
    ] {
        let first = column
            .and_then(|c| c.first_child())
            .and_then(|c| c.downcast::<adw::PreferencesGroup>().ok())
            .unwrap_or_else(|| panic!("{side} column starts with a group"));
        assert_eq!(
            first.title(),
            "",
            "the {side} column starts under a header, which misaligns the two cards"
        );
    }
    let mut order = titles.iter();
    let mut last = 0;
    for expected in ["Kiểm tra nhanh"] {
        let at = order
            .by_ref()
            .position(|title| title == expected)
            .map(|step| last + step)
            .unwrap_or_else(|| panic!("{expected} is out of order in {titles:?}"));
        last = at;
    }
    // The facts tab is two equal columns, the log tab is one.
    let columns = descendants::<gtk4::Box>(overlay.upcast_ref())
        .into_iter()
        .find(|box_| box_.is_homogeneous())
        .expect("the two-column box");
    assert_eq!(columns.orientation(), Orientation::Horizontal);
    assert!(
        descendants::<adw::StatusPage>(overlay.upcast_ref()).len() == 1,
        "an empty log says so instead of showing a blank pane"
    );
    // The download button belongs to a model that is missing: with the file in
    // place it would read as "update me" while fetching the same version.
    let model_title = crate::gui::text::t("misc.debug_model_title", "Model gợi ý từ");
    let model_row = |overlay: &adw::ToastOverlay| {
        descendants::<adw::ActionRow>(overlay.upcast_ref())
            .into_iter()
            .find(|row| row.title() == model_title)
            .expect("the model row")
    };
    let has_button =
        |row: &adw::ActionRow| !descendants::<gtk4::Button>(row.upcast_ref()).is_empty();
    assert!(
        has_button(&model_row(&overlay)),
        "no model installed, so the row offers the download"
    );
    // Install one (a stand-in file: only its presence is read here) and rebuild.
    let config = std::path::PathBuf::from(std::env::var("XDG_CONFIG_HOME").expect("sandbox"));
    let model_dir = config.join("ibus-mangrs").join("model");
    std::fs::create_dir_all(&model_dir).unwrap();
    let stand_in = model_dir.join("mangrs-ngram-v1.1.bin");
    std::fs::write(&stand_in, b"x").unwrap();
    let installed = pages::debug::build(&ui);
    let row = model_row(&installed);
    assert!(
        !has_button(&row),
        "an installed model keeps its row but offers no download"
    );
    std::fs::remove_file(&stand_in).unwrap();
}

/// The general tab's last row is the only on-demand check: the sidebar badge
/// appears a day late by design, so the window needs one place that asks now.
fn the_general_tab_offers_an_update_check() {
    let ui = widgets();
    let page = pages::typing::build(&ui);
    let title = crate::gui::text::t("update.check_title", "Kiểm tra phiên bản mới");
    let row = descendants::<adw::ActionRow>(page.upcast_ref())
        .into_iter()
        .find(|row| row.title() == title)
        .expect("the check row");
    assert!(
        row.subtitle().is_some_and(|text| !text.is_empty()),
        "the row says what it asks and where"
    );
    let button = descendants::<gtk4::Button>(row.upcast_ref())
        .into_iter()
        .next()
        .expect("the check button");
    assert_eq!(
        button.label().unwrap_or_default(),
        crate::gui::text::t("update.check_button", "Kiểm tra ngay")
    );
    assert!(
        button.tooltip_text().is_some(),
        "the button explains itself"
    );
    assert!(button.is_sensitive());
    assert!(
        !button.has_css_class("flat") && !button.has_css_class("suggested-action"),
        "the button wears the window's own button background, not an accent colour"
    );
}

/// Every switch wired by `wire_switch_saves` must fire the save funnel
/// when toggled — a row missing from that list edits on screen only and
/// never reaches `config.toml` (the "Ẩn gạch chân" switch). Each row
/// flips away from its current state, so the notify always fires.
fn every_switch_triggers_save() {
    let ui = widgets();
    let saves = Rc::new(Cell::new(0u32));
    let counter = saves.clone();
    wire_switch_saves(&ui, Rc::new(move || counter.set(counter.get() + 1)));
    let rows: [&adw::SwitchRow; 20] = [
        &ui.enabled,
        &ui.modern,
        &ui.free,
        &ui.auto_correct,
        &ui.abbrev,
        &ui.bypass_url,
        &ui.em_dash,
        &ui.auto_capitalize,
        &ui.experimental_features,
        &ui.show_toasts,
        &ui.double_space,
        &ui.macro_enabled,
        &ui.capitalize_macro,
        &ui.macro_in_off_mode,
        &ui.macro_valid_words,
        &ui.emoji_enabled,
        &ui.forward_repeat,
        &ui.hide_underline,
        // `debug_log` has its own confirmation dialog and is covered by
        // `debug_mode_switch_keeps_the_dialog_choice` instead.
        &ui.x11_delete,
        &ui.preedit_xim,
    ];
    for row in rows {
        let before = saves.get();
        row.set_active(!row.is_active());
        assert!(saves.get() > before, "a switch toggled without saving");
    }
    // The merged "Thử nghiệm" rows carry bare GtkSwitch suffixes — same
    // wiring, different widget type.
    let switches: [&gtk4::Switch; 2] = [&ui.echo_stale_switch, &ui.idle_commit_switch];
    for switch in switches {
        let before = saves.get();
        switch.set_active(!switch.is_active());
        assert!(saves.get() > before, "a switch toggled without saving");
    }
    // The reported bug end to end: the toggled state survives read(), so
    // the next save writes it and refresh restores it after a reopen.
    ui.hide_underline.set_active(true);
    assert!(
        ui.read().hide_underline,
        "read() must see the toggled switch"
    );
}

/// The tab's one CSS rule must parse: an unknown colour name drops the whole
/// rule and every switch silently stays the theme's blue.
fn experimental_css_parses() {
    let provider = gtk4::CssProvider::new();
    let errors = Rc::new(std::cell::RefCell::new(Vec::new()));
    {
        let errors = Rc::clone(&errors);
        provider.connect_parsing_error(move |_, _, err| errors.borrow_mut().push(err.to_string()));
    }
    provider.load_from_data(pages::experimental::EXPERIMENTAL_CSS);
    let errors = errors.borrow();
    assert!(errors.is_empty(), "{errors:?}");
}

/// The experimental master gate lives inside the "Thử nghiệm" tab: off
/// locks every experimental row and displays the shipped defaults, while
/// the save funnel keeps the file's values and reopening restores them.
/// widgets() has no page wiring, so the gate's presentation runs through
/// the same methods its handler calls, and the file round trip runs
/// through a real save_cb.
fn experimental_gate_locks_rows_and_preserves_values() {
    let ui = widgets();
    // The tab's amber switch trough is scoped by a page class; a class on
    // the row never reached the switch the merged rows wrap.
    let page = pages::experimental::build(&ui);
    assert!(page.has_css_class("experimental-page"));
    // The gated timing rows live in the "Nhịp gõ" table now; building that
    // page registers them with the gate, exactly like the real window.
    let _tune = pages::tune::build(&ui);
    let macros = Macros::load();
    {
        let ui_for_save = Rc::clone(&ui);
        *ui.save_cb.borrow_mut() = Some(Rc::new(move || {
            ui_for_save.save_all().expect("scenario save");
        }));
    }

    // Seed the sandbox file: the gate on, distinctive saved values.
    let saved = Config {
        experimental_features: true,
        echo_stale_enabled: true,
        echo_stale_ms: 250,
        flow_per_key_delay_ms: 200,
        ..Config::default()
    };
    saved.save().expect("seed config");
    let on = Config::load();
    ui.refresh(&on, &macros);
    assert!(ui.macro_valid_words.is_sensitive());
    assert!(ui.suggest_words.is_sensitive());
    // The merged row locks as one unit with the gate.
    assert!(ui.echo_stale_switch.is_sensitive());
    assert_eq!(ui.echo_stale_spin.value(), 250.0);

    // Off (driven through the file, as the real funnel produces it): rows
    // locked, shipped defaults on display.
    let mut off = on.clone();
    off.experimental_features = false;
    off.save().expect("seed off");
    let off = Config::load();
    ui.refresh(&off, &macros);
    assert!(!ui.macro_valid_words.is_sensitive());
    assert!(!ui.suggest_words.is_sensitive());
    // The two parked timings left the gate: off does not lock them and does
    // not swap in a default (the reported "cannot toggle them" bug).
    assert!(ui.echo_stale_switch.is_sensitive());
    assert_eq!(ui.echo_stale_spin.value(), 250.0);
    // Their own switch is the only thing that locks the number.
    ui.echo_stale_switch.set_active(false);
    assert!(!ui.echo_stale_spin.is_sensitive());
    ui.echo_stale_switch.set_active(true);
    assert!(ui.echo_stale_spin.is_sensitive());

    // A save with the gate off — the funnel reads the default-displaying
    // widgets — must not wipe the file's values.
    ui.fire_save();
    let closed = Config::load();
    assert!(!closed.experimental_features);
    assert_eq!(closed.echo_stale_ms, 250, "no wipe on save");
    assert_eq!(closed.flow_per_key_delay_ms, 200);

    // Reopen (what the real toggle does: flip the switch, then the
    // presentation runs in the handler's order — restore first, sensitivity
    // second, so the twin corrections see the restored switch states).
    ui.experimental_features.set_active(true);
    ui.restore_experimental_saved();
    ui.set_experimental_sensitive(true);
    assert!(ui.echo_stale_switch.is_sensitive());
    assert_eq!(
        ui.echo_stale_spin.value(),
        250.0,
        "reopening restores the saved value"
    );

    // Close again: locked and defaults on display.
    ui.experimental_features.set_active(false);
    ui.set_experimental_sensitive(false);
    ui.show_experimental_defaults();
    assert!(!ui.macro_valid_words.is_sensitive());
    // Hand the sandbox file to the later scenarios the way they expect it:
    // with the gate off, read() reports the file's experimental fields, so
    // a leftover saved value would trip their refresh asserts.
    Config::default().save().expect("reset sandbox config");
}

/// The picker's two label tables are zipped by position, so a name left
/// behind after a feature is dropped renames every entry under it.
fn the_custom_action_names_line_up() {
    assert_eq!(
        CUSTOM_ACTION_KEYS.len(),
        CUSTOM_ACTION_DEFAULTS.len(),
        "one label per action, in the same order"
    );
    let keys: Vec<&str> = CUSTOM_ACTION_KEYS.iter().map(|(key, _)| *key).collect();
    assert_eq!(
        keys,
        crate::config::CUSTOM_HOTKEY_ACTIONS,
        "the picker offers exactly the actions the dispatcher knows"
    );
}

/// The add-shortcut picker offers an experimental switch only while the
/// gate is open and that switch is on: the engine ignores the others, so a
/// shortcut for them would do nothing.
fn hotkey_action_choices_list_every_trial_switch_and_mark_the_locked_ones() {
    let ui = widgets();
    let base = Config::default();
    let macros = Macros::load();

    // Gate closed: the trial actions are not offered at all — the picker
    // lists what it can hand out, and a shut gate hands out none of them.
    ui.refresh(&base, &macros);
    let closed = pages::hotkeys::action_choices(&ui);
    assert_eq!(
        closed.len(),
        crate::config::CUSTOM_HOTKEY_ACTIONS.len(),
        "no trial action while the gate is shut: {closed:?}"
    );
    assert!(
        !closed
            .iter()
            .any(|(action, _)| crate::config::EXPERIMENTAL_HOTKEY_ACTIONS.contains(action)),
        "a trial action survived the shut gate"
    );

    // Gate open, every trial switch off: the whole list is back, marked,
    // and refused until its own switch is on.
    let mut gate_only = base.clone();
    gate_only.experimental_features = true;
    ui.refresh(&gate_only, &macros);
    assert_eq!(
        pages::hotkeys::action_choices(&ui).len(),
        crate::config::CUSTOM_HOTKEY_ACTIONS.len() + pages::hotkeys::assignable_trials().len()
    );
    assert_eq!(
        pages::hotkeys::locked_actions(&ui).len(),
        pages::hotkeys::assignable_trials().len()
    );

    // Two switches on: exactly those two lose the mark and become assignable.
    let mut two = gate_only.clone();
    two.suggest_words = true;
    two.keep_repeats_raw = true;
    ui.refresh(&two, &macros);
    assert_eq!(
        pages::hotkeys::locked_actions(&ui),
        vec!["macro_expand_valid_words", "flow_atomic_rewrite"]
    );
    let listed = pages::hotkeys::action_choices(&ui);
    let label = |action: &str| {
        listed
            .iter()
            .find(|(key, _)| *key == action)
            .map(|(_, label)| label.clone())
            .expect("the action is listed")
    };
    assert!(!label("suggest_words").contains("cần bật Thử nghiệm"));
    assert!(label("flow_atomic_rewrite").contains("cần bật Thử nghiệm"));
}

/// The new trial switch: the gate locks it, and with the gate on its value
/// survives a save (the experimental field list read()/save() carry is easy to
/// miss, and a missed one silently writes the default).
fn the_atomic_rewrite_row_is_saved_and_locked_by_the_gate() {
    // The new trial switch: the gate locks it, and with the gate on the row's
    // value survives a save (the list of experimental fields read()/save()
    // carry is easy to miss, and a missed one silently writes the default).
    let ui = widgets();
    let macros = Macros::load();
    let _page = pages::experimental::build(&ui);
    let saved = Config {
        experimental_features: true,
        flow_atomic_rewrite: true,
        ..Config::default()
    };
    saved.save().expect("seed config");
    ui.refresh(&Config::load(), &macros);
    assert!(ui.flow_atomic_rewrite.is_sensitive());
    assert!(
        ui.flow_atomic_rewrite.is_active(),
        "the saved value is shown"
    );
    let written = ui.read();
    assert!(written.flow_atomic_rewrite, "save keeps it on");
    let mut off = Config::load();
    off.experimental_features = false;
    off.save().expect("seed off");
    ui.refresh(&Config::load(), &macros);
    assert!(!ui.flow_atomic_rewrite.is_sensitive());
    // Leave the sandbox on the shipped defaults: a later scenario refreshes
    // with a default Config and `read()` starts from the file.
    Config::default().save().expect("reset sandbox config");
}

/// Closing the experimental gate keeps every experimental value the user
/// set: `read()` restores the file's values for the fields the gate locks,
/// and the suggestion and word-keeping switches were missing from that
/// list, so a single save with the gate off overwrote them with defaults.
fn experimental_gate_toggle_keeps_the_saved_values() {
    let ui = widgets();
    let macros = Macros::load();
    {
        let ui_for_save = Rc::clone(&ui);
        *ui.save_cb.borrow_mut() = Some(Rc::new(move || {
            ui_for_save.save_all().expect("scenario save");
        }));
    }
    let saved = Config {
        experimental_features: true,
        suggest_words: true,
        keep_repeats_raw: true,
        retone_committed: RetoneMode::Mark,
        echo_stale_enabled: true,
        echo_stale_ms: 250,
        ..Config::default()
    };
    saved.save().expect("seed config");
    let on = Config::load();
    ui.refresh(&on, &macros);
    assert!(ui.suggest_words.is_active());
    assert_eq!(ui.retone_choice.selected(), 1);

    // Gate off: the rows display the shipped defaults and save on every
    // swap, so one save here used to wipe the file.
    ui.experimental_features.set_active(false);
    ui.show_experimental_defaults();
    ui.fire_save();
    let closed = Config::load();
    assert!(!closed.experimental_features);
    assert!(closed.suggest_words, "off must not wipe suggest_words");
    assert!(closed.keep_repeats_raw, "off must not wipe keep_repeats");
    assert_eq!(
        closed.retone_committed,
        RetoneMode::Mark,
        "off must not wipe retone_committed"
    );
    assert_eq!(closed.echo_stale_ms, 250, "off must not wipe the ms");

    // Gate on again: the saved values come back on the rows and in the file.
    ui.restore_experimental_saved();
    ui.set_experimental_sensitive(true);
    ui.fire_save();
    assert!(ui.suggest_words.is_active(), "reopen restores the switch");
    assert_eq!(ui.echo_stale_spin.value(), 250.0, "reopen restores the ms");
    let reopened = Config::load();
    assert!(reopened.suggest_words && reopened.keep_repeats_raw);
    assert_eq!(
        reopened.retone_committed,
        RetoneMode::Mark,
        "reopen restores the retone row"
    );
    assert_eq!(reopened.echo_stale_ms, 250);
    Config::default().save().expect("reset sandbox config");
}

/// The preferred-backend combo round-trips through read()/refresh and joins
/// the gate's preserve/restore machinery: off locks the row and shows the
/// auto default, and a save with the gate off must not wipe the file's
/// choice. Item order: auto, uinput, xtest, wlr-virtual-keyboard, libei.
fn preferred_backend_combo_saves_loads_and_survives_the_gate() {
    let ui = widgets();
    let macros = Macros::load();
    {
        let ui_for_save = Rc::clone(&ui);
        *ui.save_cb.borrow_mut() = Some(Rc::new(move || {
            ui_for_save.save_all().expect("scenario save");
        }));
    }

    // Seed the sandbox file: the gate on, libei chosen.
    let saved = Config {
        experimental_features: true,
        preferred_backend: crate::config::PreferredBackendConfig::Libei,
        ..Config::default()
    };
    saved.save().expect("seed config");
    let on = Config::load();
    ui.refresh(&on, &macros);
    assert!(ui.preferred_backend.is_sensitive());
    assert_eq!(ui.preferred_backend.selected(), 4, "libei loads at index 4");

    // Widget to config: the selected item maps back to the same variant.
    ui.preferred_backend.set_selected(1);
    assert_eq!(
        ui.read().preferred_backend,
        crate::config::PreferredBackendConfig::Uinput
    );
    ui.preferred_backend.set_selected(2);
    assert_eq!(
        ui.read().preferred_backend,
        crate::config::PreferredBackendConfig::XTest
    );
    ui.preferred_backend.set_selected(4);

    // Gate off: locked, auto on display, save preserves the file's value.
    let mut off = on.clone();
    off.experimental_features = false;
    off.save().expect("seed off");
    let off = Config::load();
    ui.refresh(&off, &macros);
    assert!(!ui.preferred_backend.is_sensitive());
    assert_eq!(ui.preferred_backend.selected(), 0, "auto on display");
    ui.fire_save();
    let closed = Config::load();
    assert_eq!(
        closed.preferred_backend,
        crate::config::PreferredBackendConfig::Libei,
        "no wipe on save with the gate off"
    );

    // Reopen restores the saved choice; closing shows the default again.
    ui.experimental_features.set_active(true);
    ui.restore_experimental_saved();
    ui.set_experimental_sensitive(true);
    assert!(ui.preferred_backend.is_sensitive());
    assert_eq!(
        ui.preferred_backend.selected(),
        4,
        "reopening restores libei"
    );
    ui.experimental_features.set_active(false);
    ui.set_experimental_sensitive(false);
    ui.show_experimental_defaults();
    assert_eq!(ui.preferred_backend.selected(), 0, "auto on display");
    Config::default().save().expect("reset sandbox config");
}

/// The merged $TIME/$DATE row: a preset selects its preset index, a format
/// the old free-text rows saved comes back verbatim as its own appended
/// item (never rewritten to a preset), re-refreshing does not stack
/// duplicates, and the subtitle shows both formats rendered live.
fn format_combos_keep_presets_and_unknowns() {
    let ui = widgets();
    let macros = Macros::load();

    let config = Config {
        time_format: TIME_FORMATS[1].into(),
        date_format: DATE_FORMATS[2].into(),
        ..Config::default()
    };
    ui.refresh(&config, &macros);
    assert_eq!(ui.time_format.selected(), 1, "preset selects its index");
    assert_eq!(ui.date_format.selected(), 2);
    assert_eq!(ui.read().time_format, TIME_FORMATS[1]);
    assert_eq!(ui.read().date_format, DATE_FORMATS[2]);
    // The dropdowns show examples, never the strftime codes; the pattern
    // behind each label is the preset at that index.
    let item = |dd: &gtk4::DropDown, i: u32| {
        dd.model()
            .and_then(|m| m.item(i))
            .and_downcast::<gtk4::StringObject>()
            .map(|o| o.string().to_string())
            .unwrap_or_default()
    };
    // Built from the clock, so compare shapes: a time carries the two-minute
    // digits, a date its separators, and neither shows a strftime code.
    assert!(item(&ui.time_format, 0).contains(':'), "a time example");
    assert!(
        item(&ui.time_format, 2).contains('h'),
        "the Vietnamese shape"
    );
    let date = item(&ui.date_format, 0);
    assert_eq!(date.split('/').count(), 3, "a date example: {date}");
    assert!(date.ends_with(&chrono::Local::now().format("%Y").to_string()));
    assert!(
        !item(&ui.time_format, 0).contains('%'),
        "no strftime codes in the list"
    );

    // One row holds both dropdowns and one live line: time then date.
    let page = crate::gui::pages::macros::build(&ui);
    let win = gtk4::Window::new();
    win.set_child(Some(page.upcast_ref::<gtk4::Widget>()));
    win.present();
    for _ in 0..10 {
        gtk4::glib::MainContext::default().iteration(false);
    }
    let subtitle = ui.formats_row.subtitle().unwrap_or_default();
    let parts: Vec<&str> = subtitle.split(" · ").collect();
    assert_eq!(parts.len(), 2, "both formats render: {subtitle}");
    // Read the shape, not the clock: the exact time can tick over between
    // the refresh and this line.
    assert!(parts.iter().all(|part| !part.is_empty()), "{subtitle}");
    assert!(parts[0].contains(':'), "the time sits first: {subtitle}");
    assert_eq!(
        parts[1].split('.').count(),
        3,
        "the date follows in the picked %d.%m.%Y shape: {subtitle}"
    );

    let mut unknown = config.clone();
    unknown.time_format = "%Hh%M-%S".into();
    unknown.date_format = "%Y-%m".into();
    ui.refresh(&unknown, &macros);
    assert_eq!(ui.read().time_format, "%Hh%M-%S", "unknown stays saved");
    assert_eq!(ui.read().date_format, "%Y-%m");
    assert!(
        ui.time_format.selected() >= TIME_FORMATS.len() as u32,
        "the unknown sits beyond the presets"
    );

    // The appended items are temporary: a second refresh rebuilds the list
    // from the presets, so the unknown never stacks twice.
    let items = ui.time_format.model().map(|m| m.n_items());
    ui.refresh(&unknown, &macros);
    assert_eq!(
        ui.time_format.model().map(|m| m.n_items()),
        items,
        "no duplicate items after a re-refresh"
    );
}

/// The Language combo: the config's language selects the right item and
/// the pick reads back as "vi"/"en".
fn language_row_round_trips() {
    let ui = widgets();
    let macros = Macros::load();

    let config = Config {
        language: "en".into(),
        ..Config::default()
    };
    ui.refresh(&config, &macros);
    assert_eq!(ui.language.selected(), 1, "English selects index 1");
    assert_eq!(ui.read().language, "en");
    ui.refresh(&Config::default(), &macros);
    assert_eq!(
        ui.language.selected(),
        0,
        "Vietnamese (default) selects index 0"
    );
    assert_eq!(ui.read().language, "vi");
    // A hand-edited value behaves as Vietnamese, and the refresh round
    // trip must not trip the debug assert (read() normalizes to "vi").
    let config = Config {
        language: "fr".into(),
        ..Config::default()
    };
    ui.refresh(&config, &macros);
    assert_eq!(ui.language.selected(), 0, "an unknown value selects vi");
    assert_eq!(ui.read().language, "vi", "an unknown value behaves as vi");
}

/// The nav-key combo: the config value selects the item and the pick reads
/// back as the config value — a normal row now, no gate needed.
fn nav_key_row_round_trips() {
    let ui = widgets();
    let macros = Macros::load();

    ui.refresh(
        &Config {
            nav_key_while_preedit: "swallow".into(),
            ..Config::default()
        },
        &macros,
    );
    assert_eq!(
        ui.nav_key_while_preedit.selected(),
        1,
        "swallow selects index 1"
    );
    assert_eq!(ui.read().nav_key_while_preedit, "swallow");
    ui.refresh(&Config::default(), &macros);
    assert_eq!(
        ui.nav_key_while_preedit.selected(),
        0,
        "the default selects index 0"
    );
    assert_eq!(ui.read().nav_key_while_preedit, "forward");
    ui.refresh(
        &Config {
            nav_key_while_preedit: "replay".into(),
            ..Config::default()
        },
        &macros,
    );
    assert_eq!(
        ui.nav_key_while_preedit.selected(),
        2,
        "replay selects index 2"
    );
    assert_eq!(ui.read().nav_key_while_preedit, "replay");
    // A hand-edited value behaves as the default.
    ui.refresh(
        &Config {
            nav_key_while_preedit: "weird".into(),
            ..Config::default()
        },
        &macros,
    );
    assert_eq!(
        ui.nav_key_while_preedit.selected(),
        0,
        "an unknown value selects index 0"
    );
    assert_eq!(
        ui.read().nav_key_while_preedit,
        "forward",
        "an unknown value behaves as forward"
    );
}

/// The rebuild path behind the language pick: building the window again
/// after set_language re-resolves every text in the new language and lands
/// on the requested page. Runs LAST (global language + windows cleaned up
/// here). The row handler itself saves the user's config, so it is never
/// driven in tests — the owner verifies the live switch. The two
/// Gtk-CRITICALs about windows created outside GApplication::startup are
/// expected noise from building windows without the app having run.
fn language_switch_rebuilds_the_window() {
    let app = adw::Application::builder()
        .application_id("org.freedesktop.IBus.mangrs.test-lang")
        .build();
    let nav_tip = |w: &adw::ApplicationWindow, name: &str| {
        descendants::<gtk4::ListBoxRow>(w.upcast_ref())
            .into_iter()
            .find(|r| r.widget_name() == name)
            .expect("nav row")
            .tooltip_text()
            .map(|s| s.to_string())
            .expect("tooltip")
    };
    let win1 = crate::gui::content::build(&app, Some("typing"));
    assert_eq!(nav_tip(&win1, "other"), "Cài đặt nâng cao", "vi by default");
    let picked = |w: &adw::ApplicationWindow, name: &str| {
        descendants::<gtk4::ListBoxRow>(w.upcast_ref())
            .into_iter()
            .find(|r| r.widget_name() == name)
            .expect("nav row")
            .is_selected()
    };
    assert!(picked(&win1, "typing"), "the requested page is selected");
    // Rebuild in English: texts re-resolve, the requested page is honored.
    set_language("en");
    let win2 = crate::gui::content::build(&app, Some("other"));
    assert_eq!(
        nav_tip(&win2, "other"),
        "Advanced settings",
        "rebuild re-resolves texts"
    );
    assert!(
        picked(&win2, "other"),
        "the rebuild lands on the viewed page"
    );
    // Cleanup: the global language is process state, restore it.
    win1.close();
    win2.close();
    set_language("vi");
}

/// The live switch through the REAL row handler, both directions — the
/// owner's flow (config sandboxed, so the funnel's writes are safe). After
/// each pick the old window must be closed AND exactly one new window must
/// exist, in the picked language: the EN→VI pick once closed the window
/// without rebuilding (owner report).
fn language_handler_rebuilds_both_ways() {
    let pump = || {
        for _ in 0..60 {
            gtk4::glib::MainContext::default().iteration(false);
        }
    };
    let app_windows = || {
        gtk4::Window::list_toplevels()
            .into_iter()
            .filter_map(|w| w.downcast::<adw::ApplicationWindow>().ok())
            .collect::<Vec<_>>()
    };
    let nav_tip = |w: &adw::ApplicationWindow, name: &str| {
        descendants::<gtk4::ListBoxRow>(w.upcast_ref())
            .into_iter()
            .find(|r| r.widget_name() == name)
            .expect("nav row")
            .tooltip_text()
            .map(|s| s.to_string())
            .expect("tooltip")
    };
    let language_combo = |w: &adw::ApplicationWindow| {
        descendants::<adw::ComboRow>(w.upcast_ref())
            .into_iter()
            .find(|r| {
                r.model()
                    .and_downcast::<gtk4::StringList>()
                    .and_then(|m| m.string(0))
                    .map(|first| first == "Tiếng Việt")
                    .unwrap_or(false)
            })
            .expect("the language combo")
    };

    let app = adw::Application::builder()
        .application_id("org.freedesktop.IBus.mangrs.test-lang")
        .build();
    let win1 = crate::gui::content::build(&app, Some("typing"));
    assert_eq!(nav_tip(&win1, "other"), "Cài đặt nâng cao");

    // VI → EN through the real handler.
    language_combo(&win1).set_selected(1);
    pump();
    let en = app_windows();
    assert_eq!(en.len(), 1, "exactly one window after VI→EN: {en:?}");
    let win2 = en.first().expect("the EN window");
    assert_eq!(nav_tip(win2, "other"), "Advanced settings", "VI→EN rebuilt");

    // EN → VI through the same handler.
    language_combo(win2).set_selected(0);
    pump();
    let vi = app_windows();
    assert_eq!(vi.len(), 1, "exactly one window after EN→VI: {vi:?}");
    let win3 = vi.first().expect("the VI window");
    assert_eq!(nav_tip(win3, "other"), "Cài đặt nâng cao", "EN→VI rebuilt");

    win3.close();
    close_test_windows();
    set_language("vi");
}

/// The settings save round runs on every toggle: files the round did not
/// change must not be rewritten (the window's own mtime watch would reload
/// for nothing), and config.toml's self-write stamp must be recorded for
/// that skip. A real change still writes and moves the stamp.
fn save_round_skips_unchanged_files_and_stamps_self_writes() {
    let ui = widgets();
    let macros = Macros::load();
    ui.refresh(&Config::default(), &macros);
    {
        let ui_for_save = Rc::clone(&ui);
        *ui.save_cb.borrow_mut() = Some(Rc::new(move || {
            ui_for_save.save_all().expect("save");
        }));
    }
    ui.fire_save();
    assert!(
        ui.self_saved_mtime.get().is_some(),
        "a config write must record the self-save stamp"
    );
    let stamps = file_stamps();
    std::thread::sleep(std::time::Duration::from_millis(30));
    ui.fire_save();
    assert_eq!(
        file_stamps(),
        stamps,
        "an identical save round must not rewrite any file"
    );
    // A real change still writes, and the stamp follows the new write.
    // widgets() has no page wiring: the spin's own save hook lives in the
    // tune page build, so the funnel fires explicitly here.
    ui.flow_per_key_spin.set_value(123.0);
    ui.fire_save();
    let after_change = file_stamps();
    assert_ne!(
        after_change[0], stamps[0],
        "a changed config must be written"
    );
    assert!(ui.self_saved_mtime.get().is_some());
}

/// The mtimes of the three settings files, in config/macros/emoji order; a
/// missing file stamps as None.
fn file_stamps() -> Vec<Option<std::time::SystemTime>> {
    [
        crate::config::Config::path(),
        crate::macros::Macros::path(),
        crate::emoji::UserEmoji::path(),
    ]
    .into_iter()
    .map(|p| {
        p.and_then(|p| std::fs::metadata(p).ok())
            .and_then(|m| m.modified().ok())
    })
    .collect()
}

/// The live-reload poll: a self-written mtime must not reload (the widgets
/// already show it), an external write and a deleted file must.
fn poll_reloads_skips_self_writes() {
    use std::time::{Duration, SystemTime};
    let base = SystemTime::now();
    let later = base + Duration::from_secs(1);
    assert!(
        !crate::gui::content::poll_reloads(Some(base), Some(base)),
        "our own save must not reload"
    );
    assert!(
        crate::gui::content::poll_reloads(Some(later), Some(base)),
        "an external write must reload"
    );
    assert!(
        crate::gui::content::poll_reloads(None, Some(base)),
        "a deleted config must reload"
    );
    assert!(
        crate::gui::content::poll_reloads(Some(base), None),
        "no stamp (a failed save) must reload"
    );
}

#[test]
fn a_save_only_rewrites_the_list_that_changed() {
    // The window compares the raw editor text with what it last wrote, so a
    // knob change never re-parses (let alone rewrites) a list nobody touched.
    assert_eq!(
        parse_macros("gs = giờ sáng\n= hỏng\nxx =\n"),
        vec![("gs".to_string(), "giờ sáng".to_string())]
    );
}

/// An empty pane shows the status page, which unmaps the text view. Gating the
/// poll on the view therefore stopped it: after "Xoá log" the first line the
/// engine wrote never arrived, and a filter that matched nothing could never
/// fill again.
fn the_empty_log_pane_keeps_polling_for_new_lines() {
    let dir = crate::debug_log::TempLogDir::new("empty-log-poll");
    let path = dir.dir().join("debug.log");
    std::fs::write(&path, "").expect("an empty log");
    let ui = widgets();
    // The same guard as the live-log scenario: the override swap must not
    // race a parallel test's logging window.
    let guard = crate::debug_log::test_guard();
    *crate::debug_log::PATH_OVERRIDE.lock().unwrap() = Some(path.clone());
    let overlay = pages::debug::build(&ui);
    *crate::debug_log::PATH_OVERRIDE.lock().unwrap() = None;
    drop(guard);

    let win = gtk4::Window::builder()
        .default_width(1180)
        .default_height(740)
        .build();
    win.set_child(Some(&overlay));
    win.present();
    let pump = |ms: u64| {
        let end = std::time::Instant::now() + std::time::Duration::from_millis(ms);
        while std::time::Instant::now() < end {
            while gtk4::glib::MainContext::default().iteration(false) {}
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    };
    for _ in 0..300 {
        while gtk4::glib::MainContext::default().iteration(false) {}
        if win.width() > 1 && overlay.is_mapped() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    pump(600);
    {
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .expect("the log file");
        file.write_all(b"1795619563000 ctx appeared=1\n")
            .expect("a write");
    }
    // One poll every 400 ms: two of them, plus room for the redraw.
    pump(1100);
    let text = descendants::<gtk4::TextView>(overlay.upcast_ref())
        .first()
        .map(|view| {
            let buffer = view.buffer();
            buffer
                .text(&buffer.start_iter(), &buffer.end_iter(), false)
                .to_string()
        })
        .unwrap_or_default();
    assert!(
        text.contains("appeared=1"),
        "the first line after an empty pane reaches it: {text:?}"
    );
    win.close();
}

/// "Khôi phục từ không phải tiếng Việt" is one switch for one key now: what
/// the row shows is what the file and the engine read.
fn the_restore_switch_saves_its_key() {
    let ui = widgets();
    ui.auto_correct.set_active(false);
    assert!(!ui.read().auto_correct, "off lands in the file");
    ui.auto_correct.set_active(true);
    assert!(ui.read().auto_correct, "on lands in the file");
}

/// The committed-word retone row sits on the experimental page, offers five
/// choices, and lands both config keys through the same funnel as the other
/// combos.
fn the_retone_switch_saves_its_key() {
    let ui = widgets();
    let _page = crate::gui::pages::experimental::build(&ui);
    assert_eq!(ui.retone_choice.selected(), 0, "the feature ships off");
    // `read()` reports the file's experimental fields while the gate is off.
    ui.experimental_features.set_active(true);
    ui.retone_choice.set_selected(1);
    assert_eq!(ui.read().retone_committed, RetoneMode::Mark);
    assert_eq!(
        ui.read().retone_scope,
        crate::config::RetoneScope::WordEnd,
        "the in-place choice keeps the word-end scope"
    );
    ui.retone_choice.set_selected(2);
    assert_eq!(ui.read().retone_committed, RetoneMode::Mark);
    assert_eq!(
        ui.read().retone_scope,
        crate::config::RetoneScope::Anywhere,
        "the inside choice carries its own scope"
    );
    ui.retone_choice.set_selected(4);
    assert_eq!(ui.read().retone_committed, RetoneMode::MarkLineEnd);
    assert_eq!(ui.read().retone_scope, crate::config::RetoneScope::Anywhere);
    assert_eq!(ui.read().mode, ModeConfig::default(), "nothing else moved");
}

/// The pause toggle and the report's eye write `config.toml` themselves, so
/// the live-reload poll sees a fresh mtime half a second later and refreshes
/// every row — which rebuilt the mode dropdown's model by installing a new
/// one. That `set_model` on a realised row crashes inside GTK 4.24
/// (`gtk_list_view_set_model` unparents an item it no longer owns) and took
/// the whole window down while the user was only pausing a log. The model is
/// refilled in place now; this walks the exact path a click takes.
fn the_debug_toggles_survive_the_live_reload() {
    let app = adw::Application::builder()
        .application_id("org.freedesktop.IBus.mangrs.test-live-reload")
        .build();
    Config {
        debug_log: true,
        ..Config::default()
    }
    .save()
    .expect("debug on");
    let win = crate::gui::content::build(&app, Some("debugging"));
    win.present();
    // The poller runs on a 500 ms timeout, so the test has to let the loop
    // turn: emitting the signal alone never reaches the reload.
    let pump = |ms: u64| {
        let end = std::time::Instant::now() + std::time::Duration::from_millis(ms);
        while std::time::Instant::now() < end {
            while gtk4::glib::MainContext::default().iteration(false) {}
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    };
    pump(200);
    let toggles = descendants::<gtk4::ToggleButton>(win.upcast_ref());
    let pause = toggles
        .iter()
        .find(|btn| btn.icon_name().is_some_and(|icon| icon.contains("pause")))
        .expect("the log pause toggle")
        .clone();
    pause.emit_clicked();
    pump(1200);
    pause.emit_clicked();
    pump(1200);
    assert!(
        !pause.is_active(),
        "the toggle keeps the state it was given"
    );
    assert!(
        pause
            .icon_name()
            .is_some_and(|icon| icon.contains("media-playback-pause")),
        "a running log offers the pause sign again"
    );
    let eye = toggles
        .iter()
        .find(|btn| btn.icon_name().is_some_and(|icon| icon.contains("view-")))
        .expect("the report eye")
        .clone();
    let before = eye.is_active();
    eye.emit_clicked();
    pump(1200);
    eye.emit_clicked();
    pump(1200);
    assert_eq!(eye.is_active(), before, "the eye follows its own click");
    // The reload rebuilt both mode dropdowns: they still list every mode.
    let lists: Vec<u32> = descendants::<adw::ComboRow>(win.upcast_ref())
        .into_iter()
        .filter_map(|row| row.model().map(|model| model.n_items()))
        .collect();
    assert!(
        lists
            .iter()
            .any(|count| *count as usize == ModeConfig::ALL.len()),
        "the mode dropdown kept its choices: {lists:?}"
    );
    win.close();
    Config::default().save().expect("config back off");
}

/// "Kiểm tra ngay" with nothing to install has to answer in a dialog: the toast
/// it used to add landed on the rules page's overlay, which is not the page on
/// screen, so the button looked dead.
fn the_check_button_answers_in_a_dialog() {
    // The check reaches the network with no seam of its own; this variable pins
    // the answer to "you are current".
    std::env::set_var("MANGRS_UPDATE_VERSION", env!("CARGO_PKG_VERSION"));
    let app = adw::Application::builder()
        .application_id("org.freedesktop.IBus.mangrs.test-check-dialog")
        .build();
    Config::default().save().expect("config back off");
    let win = crate::gui::content::build(&app, Some("typing"));
    win.present();
    let pump = |ms: u64| {
        let end = std::time::Instant::now() + std::time::Duration::from_millis(ms);
        while std::time::Instant::now() < end {
            while gtk4::glib::MainContext::default().iteration(false) {}
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    };
    pump(200);
    let label = crate::gui::text::t("update.check_button", "Kiểm tra ngay");
    let button = descendants::<gtk4::Button>(win.upcast_ref())
        .into_iter()
        .find(|btn| btn.label().is_some_and(|text| text == label))
        .expect("the check button");
    button.emit_clicked();
    let heading = crate::gui::text::t("update.up_to_date", "Không có cập nhật phiên bản mới");
    // An AdwDialog is a widget in the window's dialog host, not a toplevel of
    // its own, so it turns up in the tree rather than in `list_toplevels`. The
    // answer travels through a worker thread and a poll, so the wait is sliced
    // and ends as soon as the dialog appears: one fixed timeout went red on a
    // loaded machine.
    let mut shown: Vec<adw::AlertDialog> = Vec::new();
    for _ in 0..40 {
        pump(150);
        shown = gtk4::Window::list_toplevels()
            .into_iter()
            .flat_map(|window| descendants::<adw::AlertDialog>(window.upcast_ref()))
            .filter(|dialog| {
                dialog.is_visible() && dialog.heading().as_deref() == Some(heading.as_str())
            })
            .collect();
        if !shown.is_empty() {
            break;
        }
    }
    std::env::remove_var("MANGRS_UPDATE_VERSION");
    assert!(!shown.is_empty(), "the answer is a dialog saying {heading}");
    for dialog in &shown {
        dialog.close();
    }
    win.close();
    Config::default().save().expect("config back off");
}

/// The strip's language picker sits under the switch and disappears with it:
/// three choices, the shipped both-languages one selected by default. Driven
/// through the real window, because the visibility rule lives in the wiring.
fn the_suggestion_language_row_follows_the_strip_switch() {
    let app = adw::Application::builder()
        .application_id("org.freedesktop.IBus.mangrs.test-suggest-language")
        .build();
    Config {
        experimental_features: true,
        suggest_words: true,
        ..Config::default()
    }
    .save()
    .expect("experimental on");
    let win = crate::gui::content::build(&app, Some("experimental"));
    let picker = descendants::<adw::ComboRow>(win.upcast_ref())
        .into_iter()
        .find(|row| row.title() == crate::gui::text::t("rows.suggest_language.title", ""))
        .expect("the suggestion language picker");
    let labels: Vec<String> = crate::gui::SUGGEST_LANGUAGE_CHOICES
        .iter()
        .map(|(vi, en)| {
            if crate::gui::text::is_english() {
                en
            } else {
                vi
            }
        })
        .map(|text| text.to_string())
        .collect();
    let model = picker.model().expect("the picker keeps a model");
    let shown: Vec<String> = (0..model.n_items())
        .filter_map(|at| model.item(at))
        .filter_map(|item| item.downcast::<gtk4::StringObject>().ok())
        .map(|text| text.string().to_string())
        .collect();
    assert_eq!(
        shown, labels,
        "three choices, in the order the window lists"
    );
    assert_eq!(
        picker.selected(),
        0,
        "both languages lead, the shipped answer"
    );
    assert!(
        picker.is_visible(),
        "the picker shows while the strip is on"
    );
    let switch = descendants::<adw::SwitchRow>(win.upcast_ref())
        .into_iter()
        .find(|row| row.title() == crate::gui::text::t("rows.suggest_words.title", ""))
        .expect("the strip switch");
    switch.set_active(false);
    assert!(
        !picker.is_visible(),
        "the picker hides with the switch: it answers nothing then"
    );
    switch.set_active(true);
    assert!(picker.is_visible(), "and comes back with it");
    win.close();
    Config::default().save().expect("config back off");
}

/// The shortcut picker groups the functions the way the window does, and every
/// function the flat list carries lands in exactly one section.
fn the_shortcut_picker_groups_every_function_once() {
    let ui = widgets();
    let macros = Macros::load();
    let with_gate = |gate: bool| {
        let config = Config {
            experimental_features: gate,
            ..Config::default()
        };
        ui.refresh(&config, &macros);
        pages::hotkeys::action_sections(&ui)
    };
    let shut = with_gate(false);
    let titles: Vec<&str> = shut.iter().map(|s| s.title.as_str()).collect();
    assert_eq!(
        titles,
        ["Chế độ & bảng mã", "Bật/tắt tính năng", "Mở trang"]
    );
    let open = with_gate(true);
    assert!(
        open.iter().any(|s| s.title == "Thử nghiệm"),
        "{:?}",
        open.iter().map(|s| &s.title).collect::<Vec<_>>()
    );
    let mut seen: Vec<String> = Vec::new();
    for section in &open {
        assert!(!section.items.is_empty(), "{} is empty", section.title);
        seen.extend(section.items.iter().map(|(action, _)| action.clone()));
    }
    let unique: std::collections::HashSet<&String> = seen.iter().collect();
    assert_eq!(unique.len(), seen.len(), "a function is offered twice");
    assert_eq!(
        unique.len(),
        crate::config::CUSTOM_HOTKEY_ACTIONS.len() + pages::hotkeys::assignable_trials().len(),
        "a function went missing from the sections: {seen:?}"
    );
}

/// Picking a function is a selection, and the list says which one — the same
/// shape a menu uses. The first shape nested a tick box inside a plain button
/// and pressing a row took the window down.
fn the_function_picker_marks_a_selected_row() {
    let ui = widgets();
    let macros = Macros::load();
    ui.refresh(
        &Config {
            experimental_features: true,
            ..Config::default()
        },
        &macros,
    );
    let (picker, chosen, actions) = pages::hotkeys::function_picker(&ui);
    let list = descendants::<gtk4::ListBox>(&picker)
        .into_iter()
        .next()
        .expect("the selection list");
    // Heading rows carry the sections, so only the selectable ones are
    // functions.
    let rows: Vec<gtk4::ListBoxRow> = descendants::<gtk4::ListBoxRow>(&picker)
        .into_iter()
        .filter(gtk4::prelude::ListBoxRowExt::is_selectable)
        .collect();
    assert_eq!(rows.len(), actions.len(), "one row per function");
    assert_eq!(chosen.get(), 0, "the first function starts chosen");
    assert!(
        list.selected_row().is_some_and(|r| r == rows[0]),
        "and the list shows it"
    );
    list.select_row(Some(&rows[3]));
    assert_eq!(chosen.get(), 3, "the selected row is the chosen one");
    // The search entry draws its own icons; only the ticks say "chosen".
    let ticks: Vec<gtk4::Image> = descendants::<gtk4::Image>(&picker)
        .into_iter()
        .filter(|image| image.icon_name().as_deref() == Some("object-select-symbolic"))
        .collect();
    assert_eq!(ticks.len(), rows.len(), "a tick on every row, shown on one");
    assert_eq!(
        ticks.iter().filter(|tick| tick.is_visible()).count(),
        1,
        "one tick, on the chosen row"
    );
    assert!(
        ticks[3].is_visible(),
        "the tick sits on the row the list selected"
    );

    // The search narrows the rows and drops a heading with nothing under it.
    let search = descendants::<gtk4::SearchEntry>(&picker)
        .into_iter()
        .next()
        .expect("the search box");
    search.set_text("moji");
    assert!(
        rows.iter().any(|row| row.is_visible()),
        "a search that matches something leaves those rows on screen"
    );
    search.set_text("không có chức năng nào tên thế này");
    assert!(
        rows.iter().all(|row| !row.is_visible()),
        "no match hides every row"
    );
    search.set_text("");
    assert!(
        rows.iter().all(|row| row.is_visible()),
        "clearing the box brings them back"
    );

    // The panel's add dialog sizes itself to this: a natural height taller
    // than a small window is what hid the bottom half of the frame.
    let (width, height) = picker.preferred_size();
    assert!(
        height.height() <= 320,
        "the picker stays short enough to fit: {height:?}"
    );
    assert!(
        width.width() <= 400,
        "and no wider than the dialog: {width:?}"
    );
}

/// The address-bar row must write the style it shows. The owner reported that
/// picking "Xoá thẳng" never reached config.toml.

fn the_dodge_row_saves_the_style_it_shows() {
    let ui = widgets();
    let mut c = Config::default();
    c.dodge_inline_autocomplete = true;
    c.autocomplete_fix = crate::config::AutocompleteFix::Marker;
    ui.refresh(&c, &crate::gui::Macros::load());
    assert_eq!(ui.dodge_fix.selected(), 2, "the row shows the marker style");

    ui.dodge_fix.set_selected(1);
    ui.save_all().expect("save");
    let saved = Config::load();
    assert_eq!(
        saved.autocomplete_fix,
        crate::config::AutocompleteFix::Raw,
        "picking Xoá thẳng must be what config.toml holds"
    );
    assert!(saved.dodge_inline_autocomplete, "and the fix stays on");

    ui.dodge_fix.set_selected(0);
    ui.save_all().expect("save");
    assert!(!Config::load().dodge_inline_autocomplete, "off is off");
}

/// Standing on "Giới thiệu" and narrowing the window used to send the user
/// back to "Chung": collapsing hides the sidebar page, and mapping it again
/// makes the main list select its first row while the pinned About row loses
/// its selection. The page and its row must both survive the round trip.
fn resizing_never_leaves_the_open_page() {
    let app = adw::Application::builder()
        .application_id("org.freedesktop.IBus.mangrs.test-about-resize")
        .build();
    Config::default().save().expect("config default");
    let win = crate::gui::content::build(&app, Some("typing"));
    win.set_default_size(1180, 740);
    win.present();
    let ctx = gtk4::glib::MainContext::default();
    let pump = || {
        for _ in 0..40 {
            while ctx.pending() {
                ctx.iteration(false);
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    };
    pump();
    let about_row = descendants::<gtk4::ListBoxRow>(win.upcast_ref())
        .into_iter()
        .find(|row| row.widget_name() == "about")
        .expect("the about row");
    let about_list = about_row.parent().and_downcast::<gtk4::ListBox>().unwrap();
    // A click, the way the user opens the page: the row activates, which is
    // what tells the window the user is now in the pinned list.
    about_row.activate();
    pump();
    let stack = descendants::<gtk4::Stack>(win.upcast_ref())
        .into_iter()
        .next()
        .expect("the page stack");
    assert_eq!(
        stack.visible_child_name().as_deref(),
        Some("about"),
        "selecting the row switches the page"
    );
    // A live drag, the way a pointer resizes: down through the collapse
    // width and back up, checking the page at every step.
    for w in (600..=1200).step_by(50) {
        win.set_default_size(w, 740);
        pump();
        assert_eq!(
            stack.visible_child_name().as_deref(),
            Some("about"),
            "the page changed while dragging the window to {w} px"
        );
    }
    let main_list = descendants::<gtk4::ListBox>(win.upcast_ref())
        .into_iter()
        .find(|l| !l.is_ancestor(&about_row))
        .expect("the main sidebar list");
    assert_eq!(
        about_list
            .selected_row()
            .map(|r| r.widget_name().to_string()),
        Some("about".to_string()),
        "the about row keeps its selection"
    );
    assert!(
        main_list.selected_row().is_none(),
        "the main list must not take the selection back"
    );
    win.close();
    Config::default().save().expect("config back off");
}

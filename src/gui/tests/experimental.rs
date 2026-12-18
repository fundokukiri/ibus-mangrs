// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! The experimental gate, trial switches and backend and format combos.

use super::*;

/// The tab's one CSS rule must parse: an unknown colour name drops the whole
/// rule and every switch silently stays the theme's blue.
pub(super) fn experimental_css_parses() {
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
pub(super) fn experimental_gate_locks_rows_and_preserves_values() {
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

/// The new trial switch: the gate locks it, and with the gate on its value
/// survives a save (the experimental field list read()/save() carry is easy to
/// miss, and a missed one silently writes the default).
pub(super) fn the_atomic_rewrite_row_is_saved_and_locked_by_the_gate() {
    // The new trial switch: the gate locks it, and with the gate on the row's
    // value survives a save (the list of experimental fields read()/save()
    // carry is easy to miss, and a missed one silently writes the default).
    let ui = widgets();
    let macros = Macros::load();
    let _page = pages::experimental::build(&ui);
    let saved = Config {
        experimental_features: true,
        flow_atomic_rewrite: true,
        flow_report_wait: true,
        forward_report_delete: true,
        ..Config::default()
    };
    saved.save().expect("seed config");
    ui.refresh(&Config::load(), &macros);
    assert!(ui.flow_atomic_rewrite.is_sensitive());
    assert!(ui.flow_report_wait.is_sensitive());
    assert!(ui.forward_report_delete.is_sensitive());
    assert!(
        ui.flow_atomic_rewrite.is_active(),
        "the saved value is shown"
    );
    assert!(
        ui.flow_report_wait.is_active(),
        "the saved report wait is shown"
    );
    assert!(
        ui.forward_report_delete.is_active(),
        "the saved Forward protocol route is shown"
    );
    let written = ui.read();
    assert!(written.flow_atomic_rewrite, "save keeps it on");
    assert!(written.flow_report_wait, "save keeps the report wait on");
    assert!(
        written.forward_report_delete,
        "save keeps the Forward protocol route on"
    );
    let mut off = Config::load();
    off.experimental_features = false;
    off.save().expect("seed off");
    ui.refresh(&Config::load(), &macros);
    assert!(!ui.flow_atomic_rewrite.is_sensitive());
    assert!(!ui.flow_report_wait.is_sensitive());
    assert!(!ui.forward_report_delete.is_sensitive());
    // Leave the sandbox on the shipped defaults: a later scenario refreshes
    // with a default Config and `read()` starts from the file.
    Config::default().save().expect("reset sandbox config");
}

/// Closing the experimental gate keeps every experimental value the user
/// set: `read()` restores the file's values for the fields the gate locks,
/// and the suggestion and word-keeping switches were missing from that
/// list, so a single save with the gate off overwrote them with defaults.
pub(super) fn experimental_gate_toggle_keeps_the_saved_values() {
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
        flow_report_wait: true,
        forward_report_delete: true,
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
    assert!(
        closed.flow_report_wait,
        "off must not wipe flow_report_wait"
    );
    assert!(
        closed.forward_report_delete,
        "off must not wipe forward_report_delete"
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
    assert!(reopened.flow_report_wait);
    assert!(reopened.forward_report_delete);
    Config::default().save().expect("reset sandbox config");
}

/// The preferred-backend combo round-trips through read()/refresh and joins
/// the gate's preserve/restore machinery: off locks the row and shows the
/// auto default, and a save with the gate off must not wipe the file's
/// choice. Item order: auto, uinput, xtest, wlr-virtual-keyboard, libei.
pub(super) fn preferred_backend_combo_saves_loads_and_survives_the_gate() {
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
pub(super) fn format_combos_keep_presets_and_unknowns() {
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

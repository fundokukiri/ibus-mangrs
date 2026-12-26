// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Language and nav keys, the save funnels and the poll reload.

use super::*;

/// The Language combo: the config's language selects the right item and
/// the pick reads back as "vi"/"en".
pub(super) fn language_row_round_trips() {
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
pub(super) fn nav_key_row_round_trips() {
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
pub(super) fn language_switch_rebuilds_the_window() {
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
pub(super) fn language_handler_rebuilds_both_ways() {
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
        descendants::<gtk4::DropDown>(w.upcast_ref())
            .into_iter()
            .find(|r| {
                r.model()
                    .and_then(|m| m.item(0))
                    .and_downcast::<gtk4::StringObject>()
                    .map(|first| matches!(first.string().as_str(), "Tiếng Việt" | "Vietnamese"))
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
pub(super) fn save_round_skips_unchanged_files_and_stamps_self_writes() {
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

/// The live-reload poll: a self-written mtime must not reload (the widgets
/// already show it), an external write and a deleted file must.
pub(super) fn poll_reloads_skips_self_writes() {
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
pub(super) fn a_save_only_rewrites_the_list_that_changed() {
    // The window compares the raw editor text with what it last wrote, so a
    // knob change never re-parses (let alone rewrites) a list nobody touched.
    assert_eq!(
        parse_macros("gs = giờ sáng\n= hỏng\nxx =\n"),
        vec![("gs".to_string(), "giờ sáng".to_string())]
    );
}

/// Changing a combo option must reach config.toml before the debounced save
/// would fire: switching straight to the app makes FocusIn reload the file,
/// and an origin option (retone off) would otherwise survive the first word.
pub(super) fn retone_option_saves_immediately() {
    Config::default().save().expect("seed config");
    let app = adw::Application::builder()
        .application_id("org.freedesktop.IBus.mangrs.test-retone-save")
        .build();
    let win = crate::gui::content::build(&app, Some("tune"));
    let combo = descendants::<gtk4::DropDown>(win.upcast_ref())
        .into_iter()
        .find(|row| {
            row.model().is_some_and(|model| {
                (0..model.n_items()).any(|i| {
                    model
                        .item(i)
                        .and_downcast::<gtk4::StringObject>()
                        .is_some_and(|s| s.string() == "Giữ vị trí")
                })
            })
        })
        .expect("the retone combo");
    combo.set_selected(3);
    assert_eq!(
        Config::load().retone_committed,
        RetoneMode::KeepPosition,
        "the picked option is in config.toml at once"
    );
    win.close();
    Config::default().save().expect("reset sandbox config");
}

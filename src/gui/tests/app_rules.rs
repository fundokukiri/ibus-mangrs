// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Per-app rules, the app tuning window and the picker request.

use super::*;

/// The merged add-rule form: the focused app surfaces only as the entry's
/// placeholder hint plus the copy/apply pair — never over typed text — and
/// the hint alone is enough to enable Thêm.
pub(super) fn rules_add_group_merges_the_focus_chip() {
    let ui = widgets();
    // Build time has no detection yet: copy/apply stay hidden, Thêm is
    // dead, and the placeholder is the fallback example.
    assert!(!ui.rule_copy_btn.is_visible());
    assert!(!ui.rule_apply_btn.is_visible());
    assert!(!ui.rule_add_btn.is_sensitive());
    assert_eq!(
        ui.rule_name_entry.placeholder_text().as_deref(),
        Some("ví dụ: firefox, org.gnome.Console")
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
pub(super) fn the_per_app_tuning_window_can_be_closed() {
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

pub(super) fn a_rule_row_offers_per_app_tuning() {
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
/// The overridden marker is on for that row and off for the rest, and a row with no
/// override shows the value in force, not the shipped default.
pub(super) fn the_app_dialog_marks_only_the_rows_that_differ() {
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
            .filter(|l| l.text() == "Đã chỉnh riêng" && l.is_visible())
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
pub(super) fn the_app_dialog_offers_every_per_app_setting() {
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
        "flow_report_wait",
        "forward_report_delete",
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
pub(super) fn the_tuning_dialog_writes_and_clears_an_app_block() {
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
pub(super) fn closing_the_tuning_popup_saves_the_number() {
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

/// The rebuilt rule rows: the empty list renders one dim row, and a loaded
/// rule reads back through `read()` unchanged.
pub(super) fn rule_rows_round_trip_through_read() {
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

/// The marker pause is only reachable while the address-bar style is the
/// `·` marker: the other two styles never press it.
pub(super) fn the_marker_pause_follows_the_address_bar_style() {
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
pub(super) fn a_picker_request_opens_the_app_tuning_window() {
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

pub(super) fn the_adaptive_switch_sits_on_the_tuning_page() {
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

pub(super) fn the_address_bar_row_maps_both_keys() {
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

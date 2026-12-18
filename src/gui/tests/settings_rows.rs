// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Typed and boolean setting rows, the import window and the reset.

use super::*;

/// A behaviour row is the mockup's switch: it shows the answer in force, a
/// flip writes the opposite for this app only, and the reset drops the
/// override so the row follows the global value again.
pub(super) fn the_behaviour_rows_write_and_drop_overrides() {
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
pub(super) fn the_trial_rows_follow_the_trial_gate() {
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
pub(super) fn the_retone_row_carries_one_choice_for_the_pair() {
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
            .is_some_and(|line| line.contains("Không sửa")),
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
pub(super) fn the_retone_row_never_resizes_itself() {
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

pub(super) fn the_choice_rows_carry_the_settings_windows_own_items() {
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
pub(super) fn the_reset_puts_the_rows_back_in_front_of_the_user() {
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
pub(super) fn the_import_window_offers_sources_and_lands_the_block() {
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

/// "Chế độ gỡ lỗi" is one switch: the two log tiers come from its dialog,
/// stay saved while it is off, and the row says what it is recording.
pub(super) fn debug_mode_switch_keeps_the_dialog_choice() {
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
            .is_some_and(|s| s.contains("chữ bạn đang gõ + từng phím")),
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
pub(super) fn group_descriptions_become_title_tooltips() {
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
pub(super) fn experimental_badge_sits_beside_the_title() {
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
pub(super) fn popover_list_buttons_read_from_the_left() {
    let btn = widgets::list_button("firefox");
    let label = btn.child().and_downcast::<gtk4::Label>().expect("a label");
    assert_eq!(label.xalign(), 0.0);
    assert_eq!(label.halign(), gtk4::Align::Start);
    assert!(btn.has_css_class("flat"));
}

/// Both row popovers (the panel menu's ⋮ and the rules' ⋮) build their
/// items through `list_button`: stock buttons centre the label, which made
/// the popover read as a column of loose words.
pub(super) fn row_popover_items_read_from_the_left() {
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

/// A row whose switch is off fades as a whole, but the switch itself stays
/// clickable — the feature can still come back.
pub(super) fn the_switch_rows_fade_with_their_switch() {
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

/// Adw rows parse Pango markup in title/subtitle by default; the URL
/// rule's subtitle carries a bare `&`, which failed to parse and rendered
/// as nothing. The row builders switch markup off — assert one row per
/// builder, plus the subtitle data of the reported row.
pub(super) fn row_texts_render_as_plain_text() {
    let ui = widgets();
    for markup_off in [!ui.bypass_url.uses_markup(), !ui.method.uses_markup()] {
        assert!(markup_off, "row titles and subtitles must be plain text");
    }
    assert_eq!(
        ui.bypass_url.subtitle().as_deref(),
        Some("URL giữ nguyên tới dấu cách")
    );
}

/// Every switch on a page ends on the same vertical edge (an expanded
/// suffix box packed its children from the left, leaving that switch short
/// of the others).
pub(super) fn every_switch_on_a_page_lands_on_the_same_edge() {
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
    let first = pick("Xoá phần cuối từ").expect("the X11 delete row");
    let second = pick("Preedit cho ứng dụng XIM").expect("the XIM row");
    assert_eq!(
        first, second,
        "every switch on the page must end on the same edge"
    );
    win.close();
    Config::default().save().expect("config back off");
}

/// Every switch wired by `wire_switch_saves` must fire the save funnel
/// when toggled — a row missing from that list edits on screen only and
/// never reaches `config.toml` (the "Ẩn gạch chân" switch). Each row
/// flips away from its current state, so the notify always fires.
pub(super) fn every_switch_triggers_save() {
    let ui = widgets();
    let saves = Rc::new(Cell::new(0u32));
    let counter = saves.clone();
    wire_switch_saves(&ui, Rc::new(move || counter.set(counter.get() + 1)));
    let rows: [&adw::SwitchRow; 22] = [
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
        &ui.flow_report_wait,
        &ui.forward_report_delete,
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

/// "Khôi phục từ không phải tiếng Việt" is one switch for one key now: what
/// the row shows is what the file and the engine read.
pub(super) fn the_restore_switch_saves_its_key() {
    let ui = widgets();
    ui.auto_correct.set_active(false);
    assert!(!ui.read().auto_correct, "off lands in the file");
    ui.auto_correct.set_active(true);
    assert!(ui.read().auto_correct, "on lands in the file");
}

/// The committed-word retone row sits on the experimental page, offers five
/// choices, and lands both config keys through the same funnel as the other
/// combos.
pub(super) fn the_retone_switch_saves_its_key() {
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

/// The extras group title carries an ampersand; AdwPreferencesGroup parses
/// markup, so an unescaped one makes GTK drop the whole title.
pub(super) fn the_extras_group_title_renders() {
    let ui = widgets();
    let page = crate::gui::pages::typing::build(&ui);
    let title = "Cập nhật & tiện ích";
    let found = descendants::<gtk4::Label>(page.upcast_ref())
        .into_iter()
        .any(|label| label.text() == title);
    assert!(
        found,
        "the extras group title must render, ampersand and all"
    );
}

/// "Kiểm tra ngay" with nothing to install has to answer in a dialog: the toast
/// it used to add landed on the rules page's overlay, which is not the page on
/// screen, so the button looked dead.
pub(super) fn the_check_button_answers_in_a_dialog() {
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
pub(super) fn the_suggestion_language_row_follows_the_strip_switch() {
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

/// The address-bar row must write the style it shows. The owner reported that
/// picking "Xoá thẳng" never reached config.toml.

pub(super) fn the_dodge_row_saves_the_style_it_shows() {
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

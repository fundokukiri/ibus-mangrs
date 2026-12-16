// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Combo boxes, dropdowns and popovers.

use super::*;

/// The widened combo value stays right-aligned after a pick: the value
/// view rebuilds the item widget for the new selection, so the align poke
/// must run on the selection change too — a one-time poke left the picked
/// value at the default alignment (the text jumped toward the center
/// until the window reopened).
pub(super) fn combo_value_stays_right_after_a_pick() {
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
pub(super) fn the_backspace_row_offers_six_behaviours() {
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
pub(super) fn popup_marks_the_selected_item() {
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
pub(super) fn combo_popups_do_not_select_on_hover() {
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

/// Every mode dropdown renders the five modes in `ModeConfig::ALL` order —
/// the same list the panel submenu, the rule pickers and the cycle walk.
pub(super) fn mode_dropdowns_list_every_mode() {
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
pub(super) fn cycle_subtitle_lists_the_five_modes() {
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

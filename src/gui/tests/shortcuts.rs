// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Shortcut helpers, the picker and the extension row.

use super::*;

/// The reworked "Phím tắt" helpers: the stored spec renders as keycaps with
/// the dim fallback for unassigned or unconvertible values, conflicts
/// compare on the engine parse, and the capture dialog offers only "Hủy".
pub(super) fn shortcut_helpers_render_and_capture() {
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

/// The extension row must name the real situation and offer only the action
/// that fixes it: a working extension has nothing left to press.
#[test]
pub(super) fn the_extension_row_offers_one_action_per_state() {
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
        let (heading, body, apply) = crate::gui::pages::typing::extension_dialog(request);
        assert!(!heading.is_empty() && !body.is_empty() && !apply.is_empty());
        assert!(!headings.contains(&heading), "{request:?} reuses a heading");
        headings.push(heading);
    }
    // A running extension asks nothing to fix and offers no button: turning it
    // off or removing it is GNOME's Extensions app job, not this window's.
    let running = extension_row_for(ExtensionState::Running);
    assert!(running.button.is_none());
}

/// The picker's two label tables are zipped by position, so a name left
/// behind after a feature is dropped renames every entry under it.
pub(super) fn the_custom_action_names_line_up() {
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
pub(super) fn hotkey_action_choices_list_every_trial_switch_and_mark_the_locked_ones() {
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

/// The shortcut picker groups the functions the way the window does, and every
/// function the flat list carries lands in exactly one section.
pub(super) fn the_shortcut_picker_groups_every_function_once() {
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
pub(super) fn the_function_picker_marks_a_selected_row() {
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

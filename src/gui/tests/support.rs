// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Shared helpers for the GUI widget scenarios.

use super::*;

/// True on GTK's virtual broadway display, where a presented window goes
/// nowhere the user can see. `MANGRS_GUI_TESTS=1` allows a deliberate run on
/// a real desktop; `=0` and an empty value count as off, so setting it to
/// "off" cannot open windows.
pub(super) fn virtual_display() -> bool {
    let allowed =
        std::env::var("MANGRS_GUI_TESTS").is_ok_and(|value| !value.is_empty() && value != "0");
    allowed
        || gtk4::gdk::Display::default()
            .is_some_and(|d| d.backend() == gtk4::gdk::Backend::Broadway)
}

/// Close every mapped toplevel. The scenarios present real windows only to
/// run map-time checks; left alive, they sit frozen on the desktop for the
/// rest of the run and the session offers a force-close when the test
/// process exits.
pub(super) fn close_test_windows() {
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
pub(super) fn descendants<T: IsA<gtk4::Widget>>(w: &gtk4::Widget) -> Vec<T> {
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

/// The editor card of a raw-table page: the page's only ScrolledWindow
/// with the card class.
pub(super) fn find_card_scroll(w: &gtk4::Widget) -> Option<gtk4::ScrolledWindow> {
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

/// The dialog the panel opened, if any.
pub(super) fn add_dialog() -> adw::Dialog {
    crate::gui::pages::key_value_editor::last_dialog().expect("the add dialog")
}

/// Fill the dialog and press Enter, the way its button does. (A detailed
/// `response::apply` handler cannot be fired from a test: emitting the plain
/// signal carries no detail.)
pub(super) fn add_through_the_dialog(page: &gtk4::Widget, key: &str, value: &str) {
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

/// The table's body: the list carrying the table class.
pub(super) fn table_rows(page: &gtk4::Widget) -> Vec<gtk4::ListBoxRow> {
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
pub(super) fn row_entries(row: &gtk4::ListBoxRow) -> Vec<gtk4::Entry> {
    descendants::<gtk4::Entry>(row.upcast_ref())
}

/// The first controller of one type a widget carries, for driving it by hand.
pub(super) fn controller<C: gtk4::prelude::IsA<gtk4::glib::Object>>(w: &gtk4::Widget) -> Option<C> {
    let model = w.observe_controllers();
    (0..model.n_items()).find_map(|i| model.item(i).and_downcast::<C>())
}

pub(super) fn labels_with_text(w: &gtk4::Widget, text: &str) -> usize {
    descendants::<gtk4::Label>(w)
        .into_iter()
        .filter(|l| l.text() == text)
        .count()
}

pub(super) fn find_widget_named(w: &gtk4::Widget, name: &str) -> Option<gtk4::Widget> {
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

/// The first scrolled card whose subtree holds `view`.
pub(super) fn find_scroll_holding(
    w: &gtk4::Widget,
    view: &gtk4::Widget,
) -> Option<gtk4::ScrolledWindow> {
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

pub(super) fn holds(w: &gtk4::Widget, view: &gtk4::Widget) -> bool {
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

/// The nearest `adw::ActionRow` above a widget — a timing row's spin sits
/// in suffixes, so no direct parent link leads to the row.
pub(super) fn owning_row(widget: &impl IsA<gtk4::Widget>) -> adw::ActionRow {
    let mut at = widget.parent();
    while let Some(w) = at {
        if let Ok(row) = w.clone().downcast::<adw::ActionRow>() {
            return row;
        }
        at = w.parent();
    }
    panic!("the widget sits in an action row");
}

/// The mtimes of the three settings files, in config/macros/emoji order; a
/// missing file stamps as None.
pub(super) fn file_stamps() -> Vec<Option<std::time::SystemTime>> {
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

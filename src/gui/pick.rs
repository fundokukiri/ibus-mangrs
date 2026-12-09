// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! The grouped, searchable choice list both pickers draw: the shortcut page
//! chooses one function from it, the panel menu's add list adds one item from
//! it. A menu's shape — a tick on the chosen row — because both replace a
//! dropdown.

use gtk4::prelude::*;
use gtk4::Orientation;

use super::text::t;
use super::PickSection;

pub(crate) struct Picker {
    pub root: gtk4::Widget,
    /// Id of each selectable row, in the order they appear.
    pub ids: Vec<String>,
    pub chosen: std::rc::Rc<std::cell::Cell<usize>>,
}

/// Build the list. `on_pick` runs when a row is activated (double click or
/// Enter); `selected` is the single choice the ticks mark.
pub(crate) fn build(
    sections: &[PickSection],
    placeholder: &str,
    on_pick: impl Fn(&str) + 'static,
) -> Picker {
    let chosen = std::rc::Rc::new(std::cell::Cell::new(0usize));
    let list = gtk4::ListBox::new();
    list.add_css_class("navigation-sidebar");
    list.set_selection_mode(gtk4::SelectionMode::Single);
    let mut ids: Vec<String> = Vec::new();
    let mut rows: Vec<gtk4::ListBoxRow> = Vec::new();
    let mut ticks: Vec<gtk4::Image> = Vec::new();
    // A heading is a row too, so a search hides it with the rows under it.
    let mut blocks: Vec<(gtk4::ListBoxRow, Vec<(gtk4::ListBoxRow, String)>)> = Vec::new();
    for (at, section) in sections.iter().enumerate() {
        let head = gtk4::Box::new(Orientation::Vertical, 0);
        if at > 0 {
            let rule = gtk4::Separator::new(Orientation::Horizontal);
            rule.set_margin_top(6);
            rule.set_margin_bottom(2);
            head.append(&rule);
        }
        let heading = gtk4::Label::new(Some(&section.title));
        heading.set_xalign(0.0);
        heading.set_margin_start(12);
        heading.set_margin_top(4);
        heading.add_css_class("dim-label");
        head.append(&heading);
        let head_row = gtk4::ListBoxRow::new();
        head_row.set_child(Some(&head));
        head_row.set_selectable(false);
        head_row.set_activatable(false);
        list.append(&head_row);
        let mut mine: Vec<(gtk4::ListBoxRow, String)> = Vec::new();
        for (id, label) in &section.items {
            ids.push(id.clone());
            let text = gtk4::Label::new(Some(label));
            text.set_xalign(0.0);
            text.set_hexpand(true);
            // One entry spells out its whole function: clipped, it stops
            // widening the dialog, and the row stays one line.
            text.set_ellipsize(gtk4::pango::EllipsizeMode::End);
            text.set_max_width_chars(38);
            text.set_tooltip_text(Some(label));
            let tick = gtk4::Image::from_icon_name("object-select-symbolic");
            tick.set_visible(false);
            let line = gtk4::Box::new(Orientation::Horizontal, 8);
            line.set_margin_start(12);
            line.set_margin_end(12);
            line.set_margin_top(4);
            line.set_margin_bottom(4);
            line.append(&text);
            line.append(&tick);
            let row = gtk4::ListBoxRow::new();
            row.set_child(Some(&line));
            list.append(&row);
            ticks.push(tick);
            rows.push(row.clone());
            mine.push((row, label.to_lowercase()));
        }
        blocks.push((head_row, mine));
    }
    {
        let chosen = chosen.clone();
        let rows = rows.clone();
        let ticks = ticks.clone();
        list.connect_row_selected(move |_, row| {
            let Some(row) = row else {
                return;
            };
            let Some(at) = rows.iter().position(|r| r == row) else {
                return;
            };
            chosen.set(at);
            for (i, tick) in ticks.iter().enumerate() {
                tick.set_visible(i == at);
            }
        });
    }
    {
        let ids_for_pick = ids.clone();
        let rows_for_pick = rows.clone();
        let on_pick = std::rc::Rc::new(on_pick);
        list.connect_row_activated(move |_, row| {
            if let Some(at) = rows_for_pick.iter().position(|r| r == row) {
                if let Some(id) = ids_for_pick.get(at) {
                    on_pick(id);
                }
            }
        });
    }
    if let Some(first) = rows.first() {
        list.select_row(Some(first));
        if let Some(tick) = ticks.first() {
            tick.set_visible(true);
        }
    }
    let search = gtk4::SearchEntry::new();
    search.set_placeholder_text(Some(placeholder));
    search.set_margin_start(6);
    search.set_margin_end(6);
    search.set_margin_bottom(6);
    {
        // `changed`, not `search-changed`: the latter is debounced, and a list
        // this short feels broken when it lags a beat behind the typing.
        search.connect_changed(move |entry| {
            let needle = entry.text().to_lowercase();
            for (head_row, mine) in &blocks {
                let mut any = false;
                for (row, label) in mine {
                    let hit = needle.is_empty() || label.contains(&needle);
                    row.set_visible(hit);
                    any |= hit;
                }
                head_row.set_visible(any);
            }
        });
    }
    let scroll = gtk4::ScrolledWindow::new();
    scroll.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);
    // One height whether the list is long or short: the shortcut picker and
    // the panel's add list open at the same size instead of each hugging its
    // own rows.
    scroll.set_min_content_height(212);
    scroll.set_max_content_height(212);
    scroll.set_child(Some(&list));
    let column = gtk4::Box::new(Orientation::Vertical, 0);
    // Same for the width: a fixed card keeps the two dialogs identical even
    // though their labels differ in length.
    column.set_size_request(320, -1);
    column.add_css_class("card");
    column.append(&search);
    column.append(&scroll);
    Picker {
        root: column.upcast::<gtk4::Widget>(),
        ids,
        chosen,
    }
}

/// The search box hint, shared by both pickers.
pub(crate) fn search_hint() -> String {
    t("misc.pick_search", "Tìm chức năng theo tên")
}

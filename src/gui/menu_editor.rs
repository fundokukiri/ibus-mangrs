// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Panel-menu label helpers, the design-vector path utilities and the
//! whole menu editor: row widgets, drag/reorder, add/remove/rename.

use super::*;

/// (kind id, key, display label, Vietnamese kind label) for one node.
fn menu_row(node: &MenuNode) -> (String, String, String, String) {
    match node {
        MenuNode::Toggle { key } => (
            "toggle".into(),
            key.clone(),
            menu_toggle_label(key),
            t("menu.kind_toggle", "Bật/tắt"),
        ),
        MenuNode::Radios { group, .. } => (
            "radios".into(),
            group.clone(),
            menu_radios_label(group),
            t("menu.kind_radios", "Nhóm chọn duy nhất"),
        ),
        MenuNode::Action { key } => (
            "action".into(),
            key.clone(),
            menu_action_label(key),
            t("menu.kind_action", "Chức năng"),
        ),
        MenuNode::Separator => (
            "sep".into(),
            String::new(),
            t("menu.sep_display", "— phân cách —"),
            t("menu.kind_sep", "Gạch ngang"),
        ),
        MenuNode::Folder { label, .. } => (
            "folder".into(),
            String::new(),
            // A shipped default folder label renders in the window's
            // language; a renamed folder shows its own stored text.
            crate::ibus_prop::folder_display_label(label, crate::gui::text::is_english())
                .to_string(),
            t("menu.kind_folder", "Thư mục"),
        ),
    }
}

/// The settings row each panel toggle stands for: the menu names a switch the
/// same way the window does, and the popup's terse label stays in the popup.
fn toggle_row_key(key: &str) -> Option<&'static str> {
    Some(match key {
        "enabled" => "rows.enabled",
        "macro" => "rows.macro_enabled",
        "auto_capitalize" => "rows.auto_capitalize",
        "abbrev" => "rows.abbrev",
        "auto_correct" => "rows.auto_correct",
        "bypass_url" => "rows.bypass_url",
        "double_space" => "rows.double_space",
        "em_dash" => "rows.em_dash",
        "free_tone" => "rows.free",
        "modern_tone" => "rows.modern",
        "hide_underline" => "rows.hide_underline",
        "emoji_shortcode" => "rows.emoji_enabled",
        "suggest_words" => "rows.suggest_words",
        "macro_expand_valid_words" => "rows.macro_valid_words",
        "echo_stale_enabled" => "rows.echo_stale",
        "idle_commit_enabled" => "rows.idle_commit",
        _ => return None,
    })
}

fn menu_toggle_label(key: &str) -> String {
    // The window's own title first: it is the name the user has to recognise.
    if let Some(row) = toggle_row_key(key) {
        let title = t(&format!("{row}.title"), "");
        if !title.is_empty() {
            return title;
        }
    }
    crate::ibus_prop::quick_toggle(key)
        .map(|tg| {
            // The GUI editor speaks the window's language.
            let en = crate::gui::text::is_english();
            if en { tg.label.1 } else { tg.label.0 }.to_string()
        })
        .unwrap_or_else(|| key.to_string())
}

fn menu_radios_label(group: &str) -> String {
    match group {
        "charset" => t("rows.charset.title", "Bảng mã"),
        "method" => t("rows.method.title", "Kiểu gõ"),
        "display" => t("rows.mode.title", "Chế độ gõ"),
        "retone" => t("rows.retone_committed.title", "Sửa dấu từ đã gõ"),
        "backend" => t("rows.preferred_backend.title", "Cách chèn phím"),
        other => other.into(),
    }
}

fn menu_action_label(key: &str) -> String {
    match key {
        "macro_editor" => t("actions.hotkey_macro_editor", "Mở trang Gõ tắt"),
        "settings" => t("actions.hotkey_settings", "Mở Cài đặt"),
        "about" => t("pages.about", "Giới thiệu"),
        other => other.into(),
    }
}

/// The display label of a radio-group entry ("vni" in charset → "VNI").
fn menu_entry_label(group: &str, key: &str) -> String {
    let en = crate::gui::text::is_english();
    let entries: &[(&str, &str, &str)] = match group {
        "charset" => crate::ibus_prop::CHARSETS,
        "method" => crate::ibus_prop::METHODS,
        "display" => crate::ibus_prop::MODES,
        _ => &[],
    };
    entries
        .iter()
        .find(|(k, ..)| *k == key)
        .map(|(_, vi, en_label)| if en { *en_label } else { *vi }.to_string())
        .unwrap_or_else(|| key.to_string())
}

/// Where a picked menu item lands: root end, or inside one root container
/// (a folder takes generic items, a radio group only its own entries).
#[derive(Clone)]
pub(crate) enum MenuScope {
    Root,
    Container(Vec<usize>),
}

/// "0.2.1"-style key so a drag payload carries the row's design position.
fn menu_path_key(path: &[usize]) -> String {
    path.iter()
        .map(|i| i.to_string())
        .collect::<Vec<_>>()
        .join(".")
}

/// Inverse of `menu_path_key`.
fn menu_parse_key(key: &str) -> Option<Vec<usize>> {
    key.split('.')
        .map(|p| p.parse().ok())
        .collect::<Option<Vec<_>>>()
}

/// The type icon for a menu item kind: one monochrome symbolic per kind;
/// radio-group entries and separators carry none (empty column).
fn menu_kind_icon(kind: &str) -> Option<&'static str> {
    match kind {
        "toggle" => Some("object-select-symbolic"),
        "radios" => Some("view-list-bullet-symbolic"),
        "action" => Some("system-run-symbolic"),
        "folder" => Some("folder-symbolic"),
        _ => None,
    }
}

/// The swap target for one reorder step, or None at the list ends.
fn menu_step(idx: usize, delta: isize, len: usize) -> Option<usize> {
    match delta.signum() {
        -1 => idx.checked_sub(1),
        _ => Some(idx + 1).filter(|&p| p < len),
    }
}

/// Rename a root folder through a small dialog. Only root-level folders
/// are renamable: entries inside keep their built-in labels, and children
/// of folders already sit where their parent design put them.
fn menu_rename_dialog(ui: &Rc<Ui>, path: &[usize], current: &str, parent: &gtk4::Widget) {
    let entry = Entry::builder()
        .text(current)
        .activates_default(true)
        .build();
    let dialog = adw::AlertDialog::builder()
        .heading(t("panel.rename_heading", "Đổi tên thư mục"))
        .body(t("panel.rename_body", "Nhập tên mới cho thư mục đang chọn"))
        .extra_child(&entry)
        .build();
    dialog.add_response("cancel", &t("panel.rename_cancel", "Hủy"));
    dialog.add_response("apply", &t("panel.rename_apply", "Đổi tên"));
    dialog.set_response_appearance("apply", adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some("apply"));
    dialog.set_close_response("cancel");
    {
        let ui = ui.clone();
        let path = path.to_vec();
        let entry = entry.clone();
        dialog.connect_response(Some("apply"), move |_, _| {
            if ui.menu_rename(&path, entry.text().trim()) {
                ui.fill_menu_list();
                ui.fire_save();
            }
        });
    }
    dialog.present(parent.root().and_downcast::<gtk4::Window>().as_ref());
}

/// Mirror of the old tree-store read: folders keep one level — a nested
/// folder or radio group survives as an empty node, which the engine
/// skips anyway — and root radio groups keep their entry keys.
pub(super) fn normalize_menu(nodes: &[MenuNode]) -> Vec<MenuNode> {
    nodes
        .iter()
        .map(|node| match node {
            MenuNode::Folder { label, children } => MenuNode::Folder {
                label: label.clone(),
                children: children
                    .iter()
                    .map(|child| match child {
                        MenuNode::Folder { label, .. } => MenuNode::Folder {
                            label: label.clone(),
                            children: Vec::new(),
                        },
                        MenuNode::Radios { group, .. } => MenuNode::Radios {
                            group: group.clone(),
                            children: Vec::new(),
                        },
                        other => other.clone(),
                    })
                    .collect(),
            },
            other => other.clone(),
        })
        .collect()
}

impl Ui {
    /// Expand/collapse one folder or radio group. The native ExpanderRow
    /// animates itself — only the design-path set updates, no rebuild.
    fn menu_toggle_expander(self: &Rc<Self>, path: Vec<usize>, now: bool) {
        if now {
            self.menu_open.borrow_mut().insert(path);
        } else {
            self.menu_open.borrow_mut().remove(&path);
        }
    }

    /// Rebuild the row list from the design vector. Also runs after every
    /// edit; the caller saves through the funnel.
    pub(super) fn fill_menu_list(self: &Rc<Self>) {
        while let Some(child) = self.menu_box.first_child() {
            self.menu_box.remove(&child);
        }
        let nodes = self.menu.borrow().clone();
        for (idx, node) in nodes.iter().enumerate() {
            for widget in self.menu_row_widget(vec![idx], node, 0) {
                self.menu_box.append(&widget);
            }
        }
    }

    /// One editor item's widgets: a leaf row, or a native ExpanderRow with
    /// its children (folders and radio groups) — an empty container shows
    /// a dim "Trống" child instead of pretending to be a leaf.
    fn menu_row_widget(
        self: &Rc<Self>,
        path: Vec<usize>,
        node: &MenuNode,
        depth: usize,
    ) -> Vec<gtk4::Widget> {
        let (kind, _key, label, kind_label) = menu_row(node);
        match node {
            MenuNode::Folder { children, .. } if depth == 0 => {
                let mut rows = Vec::new();
                for (i, child) in children.iter().enumerate() {
                    let mut child_path = path.clone();
                    child_path.push(i);
                    for widget in self.menu_row_widget(child_path, child, depth + 1) {
                        // Indented under the guide line, same card.
                        widget.add_css_class("menu-child");
                        widget.set_margin_start(24);
                        rows.push(widget);
                    }
                }
                if rows.is_empty() {
                    rows.push(self.menu_empty_row());
                }
                self.menu_expander_row(path, &kind, &label, &kind_label, rows)
            }
            MenuNode::Radios { group, children } if depth == 0 => {
                let mut rows = Vec::new();
                for (i, key) in children.iter().enumerate() {
                    let mut child_path = path.clone();
                    child_path.push(i);
                    let widget = self.menu_leaf_row(
                        child_path,
                        "entry",
                        &menu_entry_label(group, key),
                        &t("menu.kind_entry", "Một lựa chọn"),
                        false,
                        false,
                    );
                    // Indented under the guide line, same card.
                    widget.add_css_class("menu-child");
                    widget.set_margin_start(24);
                    rows.push(widget);
                }
                if rows.is_empty() {
                    rows.push(self.menu_empty_row());
                }
                self.menu_expander_row(path, &kind, &label, &kind_label, rows)
            }
            _ => vec![self.menu_leaf_row(
                path,
                &kind,
                &label,
                &kind_label,
                kind != "sep",
                kind == "sep",
            )],
        }
    }

    /// The empty-container placeholder: a dim row with no handle, menu or
    /// type — there is nothing to act on yet.
    fn menu_empty_row(&self) -> gtk4::Widget {
        let row = adw::ActionRow::new();
        row.set_use_markup(false);
        row.set_title(&t("panel.empty", "Trống"));
        row.set_activatable(false);
        row.set_focusable(false);
        row.add_css_class("dim-label");
        row.add_css_class("menu-child");
        row.set_margin_start(24);
        row.upcast::<gtk4::Widget>()
    }

    /// One leaf editor row (real leaves and radio-group entries share it):
    /// handle, type icon, title with the dim type UNDER it (the owner's
    /// preference over the end-of-row caption), row menu — plus the
    /// same-parent drop and the drag dim.
    fn menu_leaf_row(
        self: &Rc<Self>,
        path: Vec<usize>,
        kind: &str,
        title: &str,
        kind_label: &str,
        show_type: bool,
        dim_title: bool,
    ) -> gtk4::Widget {
        // Markup off before the title: titles are user-typed labels, a
        // bare & must show as itself.
        let row = adw::ActionRow::new();
        row.set_use_markup(false);
        row.set_title(title);
        if show_type {
            row.set_subtitle(kind_label);
        }
        row.set_activatable(false);
        // Rows never take keyboard focus: no initial focus ring on the
        // first row, and Tab walks the buttons directly.
        row.set_focusable(false);
        if dim_title {
            // A slim dim row: separators carry no title emphasis.
            if let Some(title) = row_title(&row) {
                title.add_css_class("dim-label");
            }
        }
        row.add_prefix(&self.menu_lead(path.clone(), kind, &row));
        row.add_suffix(&self.menu_more_button(path.clone(), kind));
        self.menu_drop_target(&row, path);
        row.update_property(&[gtk4::accessible::Property::Description(&format!(
            "{title}, {kind_label}"
        ))]);
        row.upcast::<gtk4::Widget>()
    }

    /// The leading box (handle, then the fixed-width type icon column) —
    /// one widget, so leaf rows and expander headers align their columns.
    fn menu_lead(&self, path: Vec<usize>, kind: &str, row: &impl IsA<gtk4::Widget>) -> gtk4::Box {
        let lead = gtk4::Box::new(Orientation::Horizontal, 6);
        lead.append(&self.menu_drag_handle(&path, row));
        // The empty image keeps the icon column's width for kinds without
        // one, so every title starts at the same x.
        let icon = gtk4::Image::new();
        if let Some(name) = menu_kind_icon(kind) {
            icon.set_icon_name(Some(name));
        }
        icon.add_css_class("menu-icon");
        icon.add_css_class("dim-label");
        lead.append(&icon);
        lead
    }

    /// A folder / radio group as a native ExpanderRow: the chevron renders
    /// rightmost (after the row menu), the children are plain rows on the
    /// same card, indented under a guide line.
    fn menu_expander_row(
        self: &Rc<Self>,
        path: Vec<usize>,
        kind: &str,
        title: &str,
        kind_label: &str,
        children: Vec<gtk4::Widget>,
    ) -> Vec<gtk4::Widget> {
        let header = adw::ExpanderRow::new();
        header.set_use_markup(false); // titles are user-typed labels
        header.set_title(title);
        header.set_subtitle(kind_label);
        header.set_focusable(false);
        header.add_prefix(&self.menu_lead(path.clone(), kind, &header));
        header.add_suffix(&self.menu_more_button(path.clone(), kind));
        header.update_property(&[gtk4::accessible::Property::Description(&format!(
            "{title}, {kind_label}"
        ))]);
        // The state lives in the design-path set, so a rebuild after a
        // move keeps blocks open; the widget animates on its own.
        let expanded = self.menu_open.borrow().contains(&path);
        header.set_expanded(expanded);
        {
            let ui = self.clone();
            let path = path.clone();
            header.connect_notify_local(Some("expanded"), move |row, _| {
                ui.menu_toggle_expander(path.clone(), row.is_expanded());
            });
        }
        for child in children {
            header.add_row(&child);
        }
        self.menu_drop_target(&header, path);
        vec![header.upcast::<gtk4::Widget>()]
    }

    /// Drop side of the drag handle: reorder same-parent siblings by the
    /// payload path (see `menu_drag`). While a drag hovers, the row shows
    /// a thin accent line at the insert position.
    fn menu_drop_target(self: &Rc<Self>, widget: &impl IsA<gtk4::Widget>, dst_path: Vec<usize>) {
        let drop =
            gtk4::DropTarget::new(gtk4::glib::types::Type::STRING, gtk4::gdk::DragAction::MOVE);
        {
            let target = widget.upcast_ref::<gtk4::Widget>().clone();
            drop.connect_enter({
                let target = target.clone();
                move |_, _, _| {
                    target.add_css_class("menu-drop-line");
                    gtk4::gdk::DragAction::MOVE
                }
            });
            drop.connect_motion({
                let target = target.clone();
                move |_, _, _| {
                    target.add_css_class("menu-drop-line");
                    gtk4::gdk::DragAction::MOVE
                }
            });
            drop.connect_leave(move |_| target.remove_css_class("menu-drop-line"));
        }
        {
            let ui = self.clone();
            let target = widget.upcast_ref::<gtk4::Widget>().clone();
            drop.connect_drop(move |_, value, _, _| {
                target.remove_css_class("menu-drop-line");
                let Ok(src_key) = value.get::<String>() else {
                    return false;
                };
                let Some(src_path) = menu_parse_key(&src_key) else {
                    return false;
                };
                let moved = ui.menu_drag(&src_path, &dst_path);
                if moved {
                    ui.fill_menu_list();
                    ui.fire_save();
                }
                moved
            });
        }
        widget.add_controller(drop);
    }

    /// The drag handle: a DragSource whose payload is the row's design
    /// path (see `menu_drag` for the receiving side). While the drag is
    /// alive the dragged row dims.
    fn menu_drag_handle(&self, path: &[usize], row: &impl IsA<gtk4::Widget>) -> gtk4::Image {
        let handle = gtk4::Image::from_icon_name("list-drag-handle-symbolic");
        handle.add_css_class("dim-label");
        let payload = menu_path_key(path).to_value();
        let src = gtk4::DragSource::new();
        src.set_actions(gtk4::gdk::DragAction::MOVE);
        src.connect_prepare(move |_, _, _| Some(gtk4::gdk::ContentProvider::for_value(&payload)));
        {
            let row = row.upcast_ref::<gtk4::Widget>().clone();
            src.connect_drag_begin(move |_, _| row.add_css_class("menu-dragging"));
        }
        {
            let row = row.upcast_ref::<gtk4::Widget>().clone();
            src.connect_drag_end(move |_, _, _| row.remove_css_class("menu-dragging"));
        }
        handle.add_controller(src);
        handle
    }

    /// The per-row menu: reorder, out, rename (root folders), add-into
    /// (root containers) and delete. Every action re-renders and saves
    /// through the funnel — row state exists only in the design vector.
    pub(super) fn menu_more_button(
        self: &Rc<Self>,
        path: Vec<usize>,
        kind: &str,
    ) -> gtk4::MenuButton {
        let more = gtk4::MenuButton::new();
        more.set_icon_name("view-more-symbolic");
        more.add_css_class("flat");
        more.set_tooltip_text(Some(&t("panel.row_menu_tooltip", "Thao tác với mục này")));
        more.update_property(&[gtk4::accessible::Property::Label(&t(
            "panel.row_menu_tooltip",
            "Thao tác với mục này",
        ))]);
        let popover = gtk4::Popover::new();
        let list = gtk4::Box::new(Orientation::Vertical, 0);
        // Sensitivity: the sibling position decides up/down, the kind
        // decides rename and add-into, and only folder children can leave.
        let (pos, len, parent_kind) = {
            let menu = self.menu.borrow();
            let siblings_len = match path.len() {
                1 => menu.len(),
                2 => match menu.get(path[0]) {
                    Some(MenuNode::Folder { children, .. }) => children.len(),
                    Some(MenuNode::Radios { children, .. }) => children.len(),
                    _ => 0,
                },
                _ => 0,
            };
            let parent_kind = match path.len() {
                2 => menu.get(path[0]).map(|n| menu_row(n).0).unwrap_or_default(),
                _ => "root".to_string(),
            };
            (path.last().copied().unwrap_or(0), siblings_len, parent_kind)
        };
        // One shared left-aligned shape: the stock button centres its
        // label, which made the popover read as a column of loose words.
        let item = |list: &gtk4::Box, label: &str, css: &str| -> gtk4::Button {
            let btn = list_button(label);
            if !css.is_empty() {
                btn.add_css_class(css);
            }
            list.append(&btn);
            btn
        };
        let up = item(&list, &t("panel.move_up", "Lên"), "");
        up.set_sensitive(pos > 0);
        {
            let ui = self.clone();
            let p = path.clone();
            let popover = popover.clone();
            up.connect_clicked(move |_| {
                if ui.menu_move(&p, -1) {
                    ui.fill_menu_list();
                    ui.fire_save();
                }
                popover.popdown();
            });
        }
        let down = item(&list, &t("panel.move_down", "Xuống"), "");
        down.set_sensitive(pos + 1 < len);
        {
            let ui = self.clone();
            let p = path.clone();
            let popover = popover.clone();
            down.connect_clicked(move |_| {
                if ui.menu_move(&p, 1) {
                    ui.fill_menu_list();
                    ui.fire_save();
                }
                popover.popdown();
            });
        }
        if parent_kind == "folder" {
            let out = item(&list, &t("panel.move_out", "Đưa ra khỏi thư mục"), "");
            {
                let ui = self.clone();
                let p = path.clone();
                let popover = popover.clone();
                out.connect_clicked(move |_| {
                    if ui.menu_out(&p) {
                        ui.fill_menu_list();
                        ui.fire_save();
                    }
                    popover.popdown();
                });
            }
        }
        if kind == "folder" && path.len() == 1 {
            let rename = item(&list, &t("panel.rename_apply", "Đổi tên"), "");
            let current = self
                .menu
                .borrow()
                .get(path[0])
                .and_then(|n| match n {
                    MenuNode::Folder { label, .. } => Some(label.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            {
                let ui = self.clone();
                let p = path.clone();
                let popover = popover.clone();
                rename.connect_clicked(move |btn| {
                    menu_rename_dialog(&ui, &p, &current, btn.upcast_ref());
                    popover.popdown();
                });
            }
        }
        if (kind == "folder" || kind == "radios") && path.len() == 1 {
            let add_here = widgets::list_button(&t("panel.add_here", "Thêm"));
            {
                let ui = self.clone();
                let scope = MenuScope::Container(vec![path[0]]);
                let popover = popover.clone();
                add_here.connect_clicked(move |btn| {
                    popover.popdown();
                    ui.menu_add_dialog(&scope, btn);
                });
            }
            list.append(&add_here);
        }
        let del = item(&list, &t("panel.item_delete", "Xóa"), "destructive-action");
        {
            let ui = self.clone();
            let p = path.clone();
            let popover = popover.clone();
            del.connect_clicked(move |_| {
                if ui.menu_delete(&p) {
                    ui.fill_menu_list();
                    ui.fire_save();
                    ui.fire_toast(&ui.menu_overlay, &t("panel.deleted_toast", "Đã xóa"));
                }
                popover.popdown();
            });
        }
        popover.set_child(Some(&list));
        more.set_popover(Some(&popover));
        // The row just added takes the keyboard focus (an idle, because
        // the row only maps once the rebuild finished).
        if *self.menu_focus_target.borrow() == Some(menu_path_key(&path)) {
            *self.menu_focus_target.borrow_mut() = None;
            let more = more.clone();
            gtk4::glib::idle_add_local_once(move || {
                more.grab_focus();
            });
        }
        more
    }

    /// The addable-item dialog for `scope` (root, or one root container):
    /// everything generic for root/folder, a radio group's own entries for
    /// that group — the old type picker's rule. The list is the one the
    /// shortcut picker draws (search, headings, a tick on the row); a row
    /// press appends, re-renders, saves, toasts and closes.
    pub(super) fn menu_add_dialog(
        self: &Rc<Self>,
        scope: &MenuScope,
        anchor: &impl IsA<gtk4::Widget>,
    ) {
        // The same chrome the shortcut picker uses — an alert dialog with the
        // list as its extra child — so both pickers read as one control.
        let dialog = adw::AlertDialog::builder()
            .heading(&t("panel.add_button", "Thêm mục"))
            .body(&t("panel.add_body", "Chọn một mục để thêm vào cuối menu."))
            .build();
        dialog.add_response("cancel", &t("misc.cancel", "Hủy"));
        dialog.set_close_response("cancel");
        let picker = crate::gui::pick::build(
            &self.menu_addable_items(scope),
            &crate::gui::pick::search_hint(),
            {
                let ui = self.clone();
                let scope = scope.clone();
                let dialog = dialog.clone();
                move |id| {
                    let Some((kind, key)) = id.split_once(':') else {
                        return;
                    };
                    if ui.menu_add(kind, key, &scope) {
                        // The next rebuild focuses the new row's menu, so
                        // keyboard users land right on it.
                        *ui.menu_focus_target.borrow_mut() =
                            ui.menu_last_path(&scope).map(|p| menu_path_key(&p));
                        ui.fill_menu_list();
                        ui.fire_save();
                        ui.fire_toast(&ui.menu_overlay, &t("panel.added_toast", "Đã thêm mục"));
                    }
                    dialog.close();
                }
            },
        );
        dialog.set_extra_child(Some(&picker.root));
        // The window, not the button: the row that opened this is rebuilt the
        // moment the item lands, and a dialog parented to it would lose its
        // parent mid-flight.
        let window = anchor.root().and_downcast::<gtk4::Window>();
        dialog.present(window.as_ref());
    }

    /// The design path the next append lands on in `scope` — the new row
    /// the add buttons just created.
    fn menu_last_path(&self, scope: &MenuScope) -> Option<Vec<usize>> {
        let menu = self.menu.borrow();
        Some(match scope {
            MenuScope::Root => vec![menu.len().checked_sub(1)?],
            MenuScope::Container(path) => match menu.get(path[0]) {
                Some(MenuNode::Folder { children, .. }) => {
                    vec![path[0], children.len().checked_sub(1)?]
                }
                Some(MenuNode::Radios { children, .. }) => {
                    vec![path[0], children.len().checked_sub(1)?]
                }
                _ => return None,
            },
        })
    }

    /// The items addable in `scope` (id "kind:key", display label), grouped
    /// under the headings the popup draws.
    fn menu_addable_items(&self, scope: &MenuScope) -> Vec<PickSection> {
        let group = match scope {
            MenuScope::Container(path) => {
                let menu = self.menu.borrow();
                match menu.get(path[0]) {
                    Some(MenuNode::Radios { group, .. }) => Some(group.clone()),
                    _ => None,
                }
            }
            MenuScope::Root => None,
        };
        add_sections(group.as_deref())
    }
}

/// The add list for a scope: the entries of one radio group when `group` names
/// one, otherwise every kind the root menu takes, under headings.
fn add_sections(group: Option<&str>) -> Vec<PickSection> {
    let mut out = Vec::new();
    if let Some(group) = group {
        let en = crate::gui::text::is_english();
        let entries: &[(&str, &str, &str)] = match group {
            "charset" => crate::ibus_prop::CHARSETS,
            "method" => crate::ibus_prop::METHODS,
            "display" => crate::ibus_prop::MODES,
            _ => &[],
        };
        let items: Vec<(String, String)> = entries
            .iter()
            .map(|(key, vi, en_label)| {
                (
                    format!("entry:{key}"),
                    if en { *en_label } else { *vi }.to_string(),
                )
            })
            .collect();
        return vec![PickSection {
            title: menu_radios_label(group),
            items,
        }];
    }
    let mut switches: Vec<(String, String)> = vec![(
        "toggle:enabled".to_string(),
        t("rows.enabled.title", "Bật tiếng Việt"),
    )];
    // A shut gate hides the trial switches here: the panel drops them too,
    // so an entry offered by this list would be a row that never shows.
    let gate = crate::config::Config::load().experimental_features;
    let mut trials: Vec<(String, String)> = Vec::new();
    for quick in crate::ibus_prop::QUICK_TOGGLES
        .iter()
        .chain(crate::ibus_prop::EXPERIMENTAL_TOGGLES)
    {
        let entry = (
            format!("toggle:{}", quick.key),
            menu_toggle_label(quick.key),
        );
        if crate::ibus_prop::is_trial(quick.key) {
            // A shut gate hides the trial switches here: the panel drops
            // them too, so an offered entry would be a row that never shows.
            if gate {
                trials.push(entry);
            }
            continue;
        }
        switches.push(entry);
    }
    out.push(PickSection {
        title: t("menu.add_switches", "Bật/tắt"),
        items: switches,
    });
    if !trials.is_empty() {
        out.push(PickSection {
            title: t("menu.add_trials", "Thử nghiệm"),
            items: trials,
        });
    }
    let mut groups: Vec<(String, String)> = ["charset", "method", "display"]
        .iter()
        .map(|key| (format!("radios:{key}"), menu_radios_label(key)))
        .collect();
    // Trial groups follow the trial switches: gone while the gate is shut.
    if gate {
        groups.extend(
            ["retone", "backend"]
                .iter()
                .map(|key| (format!("radios:{key}"), menu_radios_label(key))),
        );
    }
    out.push(PickSection {
        title: t("menu.add_groups", "Nhóm lựa chọn"),
        items: groups,
    });
    out.push(PickSection {
        title: t("menu.add_actions", "Hành động"),
        items: ["macro_editor", "settings", "about"]
            .iter()
            .map(|key| (format!("action:{key}"), menu_action_label(key)))
            .collect(),
    });
    out.push(PickSection {
        title: t("menu.add_other", "Khác"),
        items: vec![
            ("sep:".to_string(), t("menu.sep", "Gạch ngang")),
            // Last of the section, so the frequently used kinds keep their
            // default (first) spot like the old picker.
            ("folder:".to_string(), t("menu.folder", "Thư mục mới")),
        ],
    });
    out
}

impl Ui {
    /// Append the picked item to its scope (root end, or the container's
    /// end — the tree editor inserted at the container's end too). A radio
    /// group takes only its own entries.
    fn menu_add(&self, kind: &str, key: &str, scope: &MenuScope) -> bool {
        let node = match kind {
            "toggle" => MenuNode::Toggle {
                key: key.to_string(),
            },
            "radios" => MenuNode::Radios {
                group: key.to_string(),
                children: Vec::new(),
            },
            "action" => MenuNode::Action {
                key: key.to_string(),
            },
            "sep" => MenuNode::Separator,
            _ => MenuNode::Folder {
                label: t("menu.folder", "Thư mục mới"),
                children: Vec::new(),
            },
        };
        let mut menu = self.menu.borrow_mut();
        match scope {
            MenuScope::Root => {
                menu.push(node);
                true
            }
            MenuScope::Container(path) => match menu.get_mut(path[0]) {
                Some(MenuNode::Radios { children, .. }) if kind == "entry" => {
                    children.push(key.to_string());
                    true
                }
                Some(MenuNode::Folder { children, .. }) => {
                    children.push(node);
                    true
                }
                _ => false,
            },
        }
    }

    /// Reorder a sibling pair. `path` points at the moved row; delta -1 is
    /// up, 1 is down (a radios entry reorders the group's key list).
    fn menu_move(&self, path: &[usize], delta: isize) -> bool {
        let mut menu = self.menu.borrow_mut();
        let Some(&idx) = path.last() else {
            return false;
        };
        match path.len() {
            1 => match menu_step(idx, delta, menu.len()) {
                Some(target) => {
                    menu.swap(idx, target);
                    true
                }
                None => false,
            },
            2 => match menu.get_mut(path[0]) {
                Some(MenuNode::Folder { children, .. }) => {
                    match menu_step(idx, delta, children.len()) {
                        Some(target) => {
                            children.swap(idx, target);
                            true
                        }
                        None => false,
                    }
                }
                Some(MenuNode::Radios { children, .. }) => {
                    match menu_step(idx, delta, children.len()) {
                        Some(target) => {
                            children.swap(idx, target);
                            true
                        }
                        None => false,
                    }
                }
                _ => false,
            },
            _ => false,
        }
    }

    /// Drop side of the drag handle: move the source item before the
    /// target row within the same sibling list. Cross-parent drops are
    /// ignored — the popup nests one level and reparenting by drop is not
    /// worth the surprise.
    fn menu_drag(&self, src: &[usize], dst: &[usize]) -> bool {
        if src.len() != dst.len() || src == dst || src[..src.len() - 1] != dst[..dst.len() - 1] {
            return false;
        }
        let (Some(&s), Some(&d)) = (src.last(), dst.last()) else {
            return false;
        };
        let mut menu = self.menu.borrow_mut();
        match src.len() {
            1 => {
                let item = menu.remove(s);
                let d = if s < d { d - 1 } else { d };
                menu.insert(d, item);
                true
            }
            2 => match menu.get_mut(src[0]) {
                Some(MenuNode::Folder { children, .. }) => {
                    if s >= children.len() || d >= children.len() {
                        return false;
                    }
                    let item = children.remove(s);
                    let d = if s < d { d - 1 } else { d };
                    children.insert(d, item);
                    true
                }
                Some(MenuNode::Radios { children, .. }) => {
                    if s >= children.len() || d >= children.len() {
                        return false;
                    }
                    let key = children.remove(s);
                    let d = if s < d { d - 1 } else { d };
                    children.insert(d, key);
                    true
                }
                _ => false,
            },
            _ => false,
        }
    }

    /// Move a folder child up to the root (appended at the end, like the
    /// tree editor appended it). Radio-group entries cannot exist at the
    /// root, so they stay put.
    fn menu_out(&self, path: &[usize]) -> bool {
        let mut menu = self.menu.borrow_mut();
        if path.len() != 2 {
            return false;
        }
        let item = match menu.get_mut(path[0]) {
            Some(MenuNode::Folder { children, .. }) if path[1] < children.len() => {
                Some(children.remove(path[1]))
            }
            _ => None,
        };
        let Some(item) = item else {
            return false;
        };
        // An emptied folder goes away with its last child.
        let emptied = matches!(
            menu.get(path[0]),
            Some(MenuNode::Folder { children, .. }) if children.is_empty()
        );
        if emptied {
            menu.remove(path[0]);
        }
        menu.push(item);
        true
    }

    /// Rename a root folder. Entries inside keep their built-in labels,
    /// and only root folders are renamable.
    fn menu_rename(&self, path: &[usize], label: &str) -> bool {
        let label = label.trim();
        if label.is_empty() || path.len() != 1 {
            return false;
        }
        let mut menu = self.menu.borrow_mut();
        match menu.get_mut(path[0]) {
            Some(MenuNode::Folder { label: l, .. }) => {
                *l = label.to_string();
                true
            }
            _ => false,
        }
    }

    /// Remove one item. The popup must never end up empty (the last
    /// top-level entry refuses), and an emptied container goes away with
    /// its last child — both as the tree editor did.
    fn menu_delete(&self, path: &[usize]) -> bool {
        let mut menu = self.menu.borrow_mut();
        let Some(&idx) = path.last() else {
            return false;
        };
        match path.len() {
            1 if menu.len() <= 1 => false,
            1 => {
                menu.remove(idx);
                true
            }
            2 => match menu.get_mut(path[0]) {
                Some(MenuNode::Folder { children, .. }) if idx < children.len() => {
                    children.remove(idx);
                    if children.is_empty() {
                        menu.remove(path[0]);
                    }
                    true
                }
                Some(MenuNode::Radios { children, .. }) if idx < children.len() => {
                    children.remove(idx);
                    if children.is_empty() {
                        menu.remove(path[0]);
                    }
                    true
                }
                _ => false,
            },
            _ => false,
        }
    }

    /// Throw the design away and go back to the shipped shape.
    pub(super) fn menu_reset(&self) {
        let default = Config::load().default_menu();
        *self.menu.borrow_mut() = normalize_menu(&default);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The add list is grouped, and every kind still has exactly one home:
    /// the headings are what a reader scans instead of twenty flat rows.
    #[test]
    fn the_add_list_groups_every_kind_under_a_heading() {
        let gate_shut = Config {
            experimental_features: false,
            ..Config::default()
        };
        gate_shut.save().expect("gate off");
        let sections = add_sections(None);
        let titles: Vec<&str> = sections.iter().map(|s| s.title.as_str()).collect();
        assert_eq!(titles, ["Bật/tắt", "Nhóm lựa chọn", "Hành động", "Khác"]);
        let mut ids: Vec<String> = Vec::new();
        for section in &sections {
            assert!(!section.items.is_empty(), "{} is empty", section.title);
            ids.extend(section.items.iter().map(|(id, _)| id.clone()));
        }
        let unique: std::collections::HashSet<&String> = ids.iter().collect();
        assert_eq!(unique.len(), ids.len(), "a kind is offered twice: {ids:?}");
        assert!(ids.contains(&"toggle:enabled".to_string()));
        assert!(ids.contains(&"folder:".to_string()));
        assert!(
            ids.iter().any(|id| id == "toggle:suggest_words"),
            "an official switch is listed with the gate shut"
        );
        assert!(
            !ids.iter().any(|id| id == "toggle:echo_stale_enabled"),
            "a trial switch is listed while the gate is shut"
        );

        let gate_open = Config {
            experimental_features: true,
            ..Config::default()
        };
        gate_open.save().expect("gate on");
        let sections = add_sections(None);
        let trials = sections
            .iter()
            .find(|s| s.title == "Thử nghiệm")
            .expect("the trial heading");
        assert!(
            trials
                .items
                .iter()
                .any(|(id, _)| id == "toggle:echo_stale_enabled"),
            "{:?}",
            trials.items
        );

        Config::default().save().expect("config back off");
    }
}

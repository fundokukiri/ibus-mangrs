// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Page "Emoji": the switch, the picker shortcut and the user's own shortcode
//! table. The table is the shared `key_value_editor`, so it carries the same
//! two views, count and file button as the other two tables.

use super::*;

/// One key of the picker shortcut, drawn as a keycap.
fn keycap(text: &str) -> gtk4::Label {
    let label = gtk4::Label::new(Some(text));
    label.add_css_class("keycap");
    label.set_valign(gtk4::Align::Center);
    label
}

pub(crate) fn build(ui: &Rc<Ui>) -> adw::PreferencesPage {
    let page = adw::PreferencesPage::new();

    let settings = adw::PreferencesGroup::new();
    settings.add(&ui.emoji_enabled);

    // The picker shortcut: the same stored combo the Phím tắt page assigns,
    // drawn as keys, with the go arrow that leads there.
    let shortcut = adw::ActionRow::builder()
        .title(t("rows.hotkey_emoji.title", "Mở bảng emoji"))
        .subtitle(t("groups.emoji.shortcut.subtitle", "Gán ở trang Phím tắt"))
        .activatable(true)
        .build();
    let keys = gtk4::Box::new(Orientation::Horizontal, 4);
    keys.set_valign(gtk4::Align::Center);
    keys.append(&keycap("Ctrl"));
    let plus = gtk4::Label::new(Some("+"));
    plus.add_css_class("dim-label");
    keys.append(&plus);
    keys.append(&keycap("`"));
    shortcut.add_suffix(&keys);
    shortcut.add_suffix(&gtk4::Image::from_icon_name("go-next-symbolic"));
    {
        // The combo is stored as an accelerator; the keycaps above show the
        // shipped default, so the row re-renders on map once the value is known.
        let ui = ui.clone();
        let render = move |row: &adw::ActionRow| {
            let value = ui.emoji_hotkey_value.borrow().clone();
            let label = if value.is_empty() {
                t("misc.a11y_unassigned", "chưa gán")
            } else {
                accelerator_label(&value).unwrap_or_else(|| value.clone())
            };
            row.set_subtitle(&t("groups.emoji.shortcut.subtitle", "Gán ở trang Phím tắt"));
            row.update_property(&[gtk4::accessible::Property::Description(&format!(
                "{}, {}",
                t("rows.hotkey_emoji.title", "Mở bảng emoji"),
                label
            ))]);
        };
        render(&shortcut);
        let row_for_map = shortcut.clone();
        shortcut.connect_map(move |_| render(&row_for_map));
    }
    shortcut.connect_activated(|row| {
        // page-9: the hotkeys page's window action (content.rs numbers the
        // pages 1-based in their sidebar order).
        let _ = row.activate_action("page-9", None);
    });
    settings.add(&shortcut);
    page.add(&settings);

    let raw = adw::PreferencesGroup::new();
    let editor = key_value_editor::section(
        &ui.emoji_text,
        key_value_editor::Spec {
            title: t("groups.emoji.raw.title", "Bảng emoji riêng"),
            single: false,
            placeholder: "vui = 😄\ntim = ❤️",
            hint: t(
                "groups.emoji.raw.hint_line",
                "Mỗi dòng một mục, dạng khoá = nội dung.",
            ),
            open_tooltip: t("groups.emoji.raw.open_tooltip", "Mở emoji.toml"),
            open_path: crate::emoji::UserEmoji::path(),
            empty_hint: t("editor.empty.emoji", "Thêm khóa và emoji, ví dụ vui → 😄."),
        },
        Some(&ui.emoji_enabled),
        {
            let ui = ui.clone();
            Rc::new(move || ui.fire_save())
        },
    );
    raw.add(&editor);
    page.add(&raw);

    page
}

// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Page "Gõ tắt": the switches, the live $TIME/$DATE preview and the macro
//! table, which is the shared `key_value_editor` in its two-column mode.

use super::*;

pub(crate) fn preview(pattern: &str) -> Option<String> {
    use chrono::format::{strftime::StrftimeItems, Item};
    if StrftimeItems::new(pattern).any(|it| matches!(it, Item::Error)) {
        return None;
    }
    Some(chrono::Local::now().format(pattern).to_string())
}

/// The merged row's subtitle: both patterns rendered the way the engine
/// formats them, joined by the same dot the row's widgets carry. An
/// unusable pattern contributes nothing instead of a wrong example.
pub(crate) fn formats_line(
    time: &gtk4::DropDown,
    time_presets: &[&str],
    date: &gtk4::DropDown,
    date_presets: &[&str],
) -> String {
    [(time, time_presets), (date, date_presets)]
        .iter()
        .filter_map(|(dd, presets)| preview(&crate::gui::format_selected(dd, presets)))
        .collect::<Vec<_>>()
        .join(" · ")
}

pub(crate) fn build(ui: &Rc<Ui>) -> adw::PreferencesPage {
    let page = adw::PreferencesPage::new();

    let settings = adw::PreferencesGroup::builder()
        .title(t("groups.macros.settings.title", "Gõ tắt"))
        .build();
    settings.add(&ui.macro_enabled);
    settings.add(&ui.capitalize_macro);
    settings.add(&ui.macro_in_off_mode);
    settings.add(&ui.macro_valid_words);
    settings.add(&ui.formats_row);
    // The preview shows the current moment, so it has to keep time: one tick a
    // second while the row is on screen, and it stops with the window.
    {
        let row = ui.formats_row.clone();
        // The two format dropdowns live on `Ui`; the page only reads them.
        let time = ui.time_format.clone();
        let date = ui.date_format.clone();
        let tick = move || {
            if row.root().is_none() {
                return gtk4::glib::ControlFlow::Break;
            }
            row.set_subtitle(&formats_line(&time, TIME_FORMATS, &date, DATE_FORMATS));
            gtk4::glib::ControlFlow::Continue
        };
        tick();
        gtk4::glib::timeout_add_seconds_local(1, tick);
    }
    page.add(&settings);

    let suggest = adw::PreferencesGroup::builder()
        .title(t("groups.macros.suggest.title", "Gợi ý"))
        .build();
    suggest.add(&ui.suggest_words);
    suggest.add(&ui.suggest_language);
    page.add(&suggest);

    let raw = adw::PreferencesGroup::new();
    let editor = key_value_editor::section(
        &ui.macros_text,
        key_value_editor::Spec {
            title: t("groups.macros.raw.title", "Nội dung gõ tắt"),
            single: false,
            placeholder: "tks = cảm ơn bạn\nbrb = tôi quay lại ngay",
            hint: t(
                "groups.macros.raw.hint_line",
                "Mỗi dòng một mục, dạng khoá = nội dung.",
            ),
            open_tooltip: t(
                "groups.macros.raw.open_tooltip",
                "Mở macros.toml bằng ứng dụng mặc định",
            ),
            empty_hint: t(
                "editor.empty.macros",
                "Thêm khóa và cụm từ, ví dụ tks → cảm ơn bạn.",
            ),
        },
        Some(&ui.macro_enabled),
        {
            let ui = ui.clone();
            Rc::new(move || ui.fire_save())
        },
    );
    raw.add(&editor);
    page.add(&raw);

    page
}

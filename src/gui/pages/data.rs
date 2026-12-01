//! Page "Từ điển": the switch and the word list. The list itself is the shared
//! `key_value_editor` in its one-column mode, so the table view, the text view,
//! the count and the file button behave exactly like the other two tables.

use super::*;

pub(crate) fn build(ui: &Rc<Ui>) -> adw::PreferencesPage {
    let page = adw::PreferencesPage::new();

    let settings = adw::PreferencesGroup::builder()
        .title(t("groups.data.dictionary.title", "Từ điển của tôi"))
        .description(t(
            "groups.data.dictionary.description",
            "Từ trong từ điển không bị khôi phục về chuỗi phím.",
        ))
        .build();
    ui.dictionary_enabled.set_subtitle(&t(
        "rows.dictionary_enabled.subtitle",
        "Dùng từ điển cá nhân",
    ));
    settings.add(&ui.dictionary_enabled);
    page.add(&settings);

    let words = adw::PreferencesGroup::new();
    let editor = key_value_editor::section(
        &ui.dictionary_text,
        key_value_editor::Spec {
            title: t("groups.data.words.title", "Danh sách từ"),
            single: true,
            placeholder: "github\nlinux\nrust",
            hint: t("groups.data.words.hint_line", "Mỗi dòng một từ."),
            open_tooltip: t(
                "groups.data.words.open_tooltip",
                "Mở tệp từ điển trong trình soạn thảo",
            ),
            empty_hint: t(
                "editor.empty.dictionary",
                "Thêm từ để bộ gõ không sửa chúng.",
            ),
        },
        Some(&ui.dictionary_enabled),
        {
            let ui = ui.clone();
            Rc::new(move || ui.fire_save())
        },
    );
    words.add(&editor);
    page.add(&words);

    page
}

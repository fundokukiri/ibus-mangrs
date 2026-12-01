//! Page "Gõ tắt": the macro switches, the $TIME/$DATE formats and the
//! raw macro table (one `khóa=nội dung` line per pair — the single
//! editor, a row list would duplicate it). The editor is a bounded card
//! (240..420px) with a top-left example hint, a live entry count and an
//! informational error line for lines the parser drops; saving stays
//! focus-leave through the shared funnel.

use super::*;

/// A "Bảng | Văn bản" switch: the table for scanning, the raw text for pasting
/// a whole list. Both edit the same buffer, so there is no second copy of the
/// data to keep in step.
fn view_stack<W: IsA<gtk4::Widget>>(table: gtk4::Widget, raw: &W, page: &str) -> gtk4::Stack {
    let stack = gtk4::Stack::new();
    stack.set_transition_type(gtk4::StackTransitionType::Crossfade);
    stack.add_titled(
        &table,
        Some("table"),
        &t(&format!("{page}.view_table"), "Bảng"),
    );
    stack.add_titled(raw, Some("raw"), &t(&format!("{page}.view_raw"), "Văn bản"));
    stack
}

fn view_switcher(stack: &gtk4::Stack) -> gtk4::StackSwitcher {
    let switcher = gtk4::StackSwitcher::new();
    switcher.set_stack(Some(stack));
    switcher.set_halign(gtk4::Align::Start);
    switcher.set_margin_bottom(6);
    switcher
}

/// The current time/date as the engine formats it — chrono's strftime, the
/// very call inside `Macros::expand`. A pattern chrono rejects (Item::Error)
/// renders nothing instead of a wrong preview.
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
        .description(t(
            "groups.macros.settings.description",
            "Mở rộng cụm tắt thành câu đầy đủ",
        ))
        .build();
    settings.add(&ui.macro_enabled);
    settings.add(&ui.capitalize_macro);
    settings.add(&ui.macro_in_off_mode);
    // macro_valid_words moved to the dedicated "Thử nghiệm" tab.
    // One merged row: both formats and their live examples together.
    settings.add(&ui.formats_row);
    page.add(&settings);

    // The raw table, dictionary-style: one `khóa=nội dung` line per pair,
    // saved straight through the funnel on focus-out. Bulk edits —
    // pasting a whole table — happen here.
    let raw = adw::PreferencesGroup::builder()
        .title(t("groups.macros.raw.title", "Nội dung gõ tắt"))
        // Markup description: the $TIME/$DATE tokens read as code, like
        // the monospace paths on "Cài đặt nâng cao".
        .description(t(
            "groups.macros.raw.description",
            "Mỗi dòng một cặp khóa=nội dung. Dùng <tt>$TIME</tt> và <tt>$DATE</tt> để chèn giờ và ngày.",
        ))
        .build();

    // Header suffix: the live entry count and the file button, like the
    // dictionary page.
    let count = gtk4::Label::new(None);
    count.add_css_class("dim-label");
    count.add_css_class("caption");
    count.set_valign(gtk4::Align::Center);
    let open_btn = gtk4::Button::with_label(&t("groups.macros.raw.open_button", "Mở tệp"));
    open_btn.add_css_class("flat");
    open_btn.set_valign(gtk4::Align::Center);
    open_btn.set_tooltip_text(Some(&t(
        "groups.macros.raw.open_tooltip",
        "Mở macros.toml bằng ứng dụng mặc định",
    )));
    let header = gtk4::Box::new(Orientation::Horizontal, 12);
    header.append(&count);
    header.append(&open_btn);
    raw.set_header_suffix(Some(&header));
    open_btn.connect_clicked(move |_| {
        if let Some(path) = crate::macros::Macros::path() {
            gtk4::FileLauncher::new(Some(&gtk4::gio::File::for_path(path))).launch(
                None::<&gtk4::Window>,
                None::<&gtk4::gio::Cancellable>,
                |_| {},
            );
        }
    });

    // The error line under the editor: informational only, never blocks
    // the save.
    let error_line = gtk4::Label::new(None);
    error_line.add_css_class("error");
    error_line.add_css_class("caption");
    error_line.set_xalign(0.0);
    error_line.set_margin_top(6);
    error_line.set_visible(false);

    let scroll = bounded_card_editor(
        &ui.macros_text,
        &t(
            "groups.macros.raw.hint",
            "vn=Việt Nam\ntphcm=Thành phố Hồ Chí Minh\ngio=$TIME",
        ),
        &t("groups.macros.raw.title", "Nội dung gõ tắt"),
    );
    let table = pair_table::build(
        &ui.macros_text.buffer(),
        true,
        &t("groups.macros.raw.title", "Nội dung gõ tắt"),
    );
    let stack = view_stack(table.upcast(), &scroll, "groups.macros.raw");
    raw.add(&view_switcher(&stack));
    raw.add(&stack);
    raw.add(&error_line);
    page.add(&raw);

    // With Gõ tắt off the table is dead weight: it visibly disables with
    // the switch, like the dictionary editor.
    gate_editor(&ui.macro_enabled, &stack);

    // The count and the error line follow the buffer; the save stays on
    // focus-leave (content.rs), untouched.
    {
        let count_into = count.clone();
        let error_into = error_line.clone();
        ui.macros_text.buffer().connect_changed(move |buf| {
            let text = buf.text(&buf.start_iter(), &buf.end_iter(), false);
            let (valid, error) = line_stats(text.as_str(), "groups.macros.raw");
            count_into.set_text(
                &t("groups.macros.raw.count", "{n} mục").replace("{n}", &valid.to_string()),
            );
            error_into.set_text(error.as_deref().unwrap_or(""));
            error_into.set_visible(error.is_some());
        });
        let (valid, error) = line_stats(&text_of(&ui.macros_text), "groups.macros.raw");
        count.set_text(&t("groups.macros.raw.count", "{n} mục").replace("{n}", &valid.to_string()));
        error_line.set_text(error.as_deref().unwrap_or(""));
        error_line.set_visible(error.is_some());
    }

    page
}

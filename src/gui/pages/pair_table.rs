//! The table view shared by the three pair tables — Gõ tắt, bảng emoji riêng
//! and the personal dictionary. They all keep their data in one text buffer
//! (`key=value` lines, or one word per line for the dictionary), so the table
//! is a view over that buffer: a row edit, an added row and a deleted row write
//! the buffer, and the buffer stays the single source the page already saves.
//!
//! The look is the page's own: a PreferencesGroup of boxed ActionRows, the
//! search field and the duplicate filter in the group's header, and the add row
//! as the list's last line.

use super::*;

/// The rebuild closure, held in a cell so the add row can call it without the
/// list builder taking a second borrow of itself.
type Rebuild = Rc<RefCell<Option<Rc<dyn Fn()>>>>;

/// The key and value of one `key=value` line; `None` for blanks and comments,
/// which the table neither shows nor touches.
pub(crate) fn split_pair(line: &str) -> Option<(&str, &str)> {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return None;
    }
    Some(match trimmed.split_once('=') {
        Some((key, value)) => (key.trim(), value.trim()),
        None => (trimmed, ""),
    })
}

/// One table row, described without GTK so the parsing stays testable.
pub(crate) struct Row {
    /// Buffer line index; edits land on this line, so comments above it keep
    /// their place.
    pub line: i32,
    pub key: String,
    pub value: String,
}

/// Every row the table shows, in buffer order.
pub(crate) fn rows(buffer: &gtk4::TextBuffer) -> Vec<Row> {
    let count = buffer.line_count();
    (0..count)
        .filter_map(|line| {
            let start = buffer.iter_at_line(line)?;
            let mut end = start;
            end.forward_to_line_end();
            let text = buffer.text(&start, &end, false).to_string();
            split_pair(&text).map(|(key, value)| Row {
                line,
                key: key.to_string(),
                value: value.to_string(),
            })
        })
        .collect()
}

/// Replace one line's text, leaving the rest of the buffer alone.
fn write_line(buffer: &gtk4::TextBuffer, line: i32, text: &str) {
    let Some(start) = buffer.iter_at_line(line) else {
        return;
    };
    let mut end = start;
    end.forward_to_line_end();
    let mut from = start;
    buffer.delete(&mut from, &mut end);
    let mut at = start;
    buffer.insert(&mut at, text);
}

/// Build the table for `buffer` as a card, so it sits in the page like every
/// other group. `with_values` off means one word per line (the dictionary); on
/// means `key=value` pairs (Gõ tắt and the emoji table).
pub(crate) fn build(
    buffer: &gtk4::TextBuffer,
    with_values: bool,
    title: &str,
) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder().title(title).build();

    // The controls live in the group's header, where a preferences page puts
    // them: a compact search field and one filter toggle.
    let header = gtk4::Box::new(Orientation::Horizontal, 8);
    header.set_valign(gtk4::Align::Center);
    let search = gtk4::SearchEntry::new();
    search.set_placeholder_text(Some(&t("table.search", "Tìm dòng…")));
    search.set_width_chars(12);
    search.set_max_width_chars(20);
    header.append(&search);
    let dup = gtk4::ToggleButton::with_label(&t("table.dups", "Trùng"));
    dup.add_css_class("flat");
    dup.set_tooltip_text(Some(&t("table.dups_hint", "Chỉ hiện khoá bị lặp lại")));
    header.append(&dup);
    group.set_header_suffix(Some(&header));

    let list = gtk4::ListBox::new();
    list.add_css_class("boxed-list");
    list.set_selection_mode(gtk4::SelectionMode::None);
    group.add(&list);

    // Set while the table itself writes the buffer: a rebuild mid-keystroke
    // would recreate the entry under the caret.
    let suppress = Rc::new(std::cell::Cell::new(false));
    let state = Rc::new(RefCell::new((String::new(), false)));
    let this: Rebuild = Rc::new(RefCell::new(None));
    let rebuild: Rc<dyn Fn()> = {
        let list = list.clone();
        let buffer = buffer.clone();
        let state = state.clone();
        let this = this.clone();
        let suppress = suppress.clone();
        Rc::new(move || {
            while let Some(child) = list.first_child() {
                list.remove(&child);
            }
            let (query, only_dups) = state.borrow().clone();
            let all_rows = rows(&buffer);
            let mut seen: std::collections::HashMap<String, usize> =
                std::collections::HashMap::new();
            for row in &all_rows {
                *seen.entry(row.key.to_lowercase()).or_insert(0) += 1;
            }
            for row in &all_rows {
                let duplicated = seen.get(&row.key.to_lowercase()).copied().unwrap_or(0) > 1;
                if only_dups && !duplicated {
                    continue;
                }
                if !query.is_empty()
                    && !row.key.to_lowercase().contains(&query)
                    && !row.value.to_lowercase().contains(&query)
                {
                    continue;
                }
                let entry = gtk4::Entry::new();
                entry.set_text(&row.value);
                entry.set_width_chars(16);
                entry.set_valign(gtk4::Align::Center);
                if with_values {
                    entry.set_placeholder_text(Some(&t("table.value", "nội dung")));
                    // Typed text lands on the row's own buffer line, so the
                    // page's existing save-on-focus-out funnel picks it up.
                    let buffer = buffer.clone();
                    let line = row.line;
                    let key = row.key.clone();
                    let suppress = suppress.clone();
                    entry.connect_changed(move |entry| {
                        let text = format!("{}={}", key.trim(), entry.text().trim());
                        suppress.set(true);
                        write_line(&buffer, line, &text);
                        suppress.set(false);
                    });
                }
                add_row(&list, row, duplicated, entry, &buffer, with_values);
            }
            let me = this.borrow().clone();
            if let Some(me) = me {
                add_new_row(&list, &buffer, with_values, &me);
            }
        })
    };
    *this.borrow_mut() = Some(rebuild.clone());
    rebuild();

    {
        let state = state.clone();
        let rebuild = rebuild.clone();
        search.connect_search_changed(move |entry| {
            state.borrow_mut().0 = entry.text().to_lowercase();
            rebuild();
        });
    }
    {
        let state = state.clone();
        let rebuild = rebuild.clone();
        dup.connect_toggled(move |dup| {
            state.borrow_mut().1 = dup.is_active();
            rebuild();
        });
    }
    // A buffer change from outside (the raw editor, a file reload) rebuilds
    // the rows. Our own value writes are flagged, so the entry under the caret
    // is never recreated mid-keystroke.
    {
        let rebuild = rebuild.clone();
        let suppress = suppress.clone();
        buffer.connect_changed(move |_| {
            if suppress.get() {
                return;
            }
            rebuild();
        });
    }

    group
}

/// One row: the key (and a "trùng" mark), the editable value, the delete
/// button.
fn add_row(
    list: &gtk4::ListBox,
    row: &Row,
    duplicated: bool,
    entry: gtk4::Entry,
    buffer: &gtk4::TextBuffer,
    with_values: bool,
) {
    // The key reads as code: it is what the engine matches, and mixing it with
    // prose hides the difference between a typo and a macro.
    let widget = adw::ActionRow::builder()
        .title(format!(
            "<tt>{}</tt>",
            gtk4::glib::markup_escape_text(&row.key)
        ))
        .use_markup(true)
        .build();
    if duplicated {
        widget.set_subtitle(&t("table.duplicate", "trùng khoá — dòng dưới thắng"));
    }
    if with_values {
        widget.add_suffix(&entry);
    }
    let remove = gtk4::Button::from_icon_name("user-trash-symbolic");
    remove.add_css_class("flat");
    remove.set_valign(gtk4::Align::Center);
    remove.set_tooltip_text(Some(&t("table.delete", "Xoá dòng này")));
    {
        let buffer = buffer.clone();
        let line = row.line;
        remove.connect_clicked(move |_| {
            if let Some(start) = buffer.iter_at_line(line) {
                let mut end = start;
                if !end.forward_line() {
                    end.forward_to_line_end();
                }
                let mut from = start;
                buffer.delete(&mut from, &mut end);
            }
        });
    }
    widget.add_suffix(&remove);
    list.append(&widget);
}

/// The add row: a key field, a value field for the pair tables, and a button.
/// Enter in either field adds, and the caret goes back to the key so a list can
/// be typed in one run.
fn add_new_row(
    list: &gtk4::ListBox,
    buffer: &gtk4::TextBuffer,
    with_values: bool,
    rebuild: &Rc<dyn Fn()>,
) {
    let row = adw::ActionRow::builder()
        .title(t("table.add_title", "Thêm dòng"))
        .build();
    let key = gtk4::Entry::new();
    key.set_placeholder_text(Some(&t("table.new_key", "khoá")));
    key.set_width_chars(10);
    key.set_valign(gtk4::Align::Center);
    row.add_prefix(&key);
    let value = gtk4::Entry::new();
    if with_values {
        value.set_placeholder_text(Some(&t("table.new_value", "nội dung")));
        value.set_width_chars(16);
        value.set_valign(gtk4::Align::Center);
        row.add_suffix(&value);
    }
    let add = gtk4::Button::with_label(&t("table.add", "Thêm"));
    add.add_css_class("flat");
    add.set_valign(gtk4::Align::Center);
    row.add_suffix(&add);

    let body = buffer.clone();
    let rebuild = rebuild.clone();
    let key_in = key.clone();
    let value_in = value.clone();
    let commit = move || {
        let name = key_in.text().trim().to_string();
        if name.is_empty() {
            return;
        }
        let line = if with_values {
            format!("{}={}", name, value_in.text().trim())
        } else {
            name
        };
        let mut at = body.end_iter();
        let empty = body.text(&body.start_iter(), &at, false).is_empty();
        let text = if empty { line } else { format!("\n{line}") };
        body.insert(&mut at, &text);
        key_in.set_text("");
        value_in.set_text("");
        key_in.grab_focus();
        rebuild();
    };
    {
        let commit = commit.clone();
        add.connect_clicked(move |_| commit());
    }
    {
        let commit = commit.clone();
        key.connect_activate(move |_| commit());
    }
    value.connect_activate(move |_| commit());
    list.append(&row);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pair_line_splits_into_key_and_value() {
        assert_eq!(split_pair("vn=Việt Nam"), Some(("vn", "Việt Nam")));
        assert_eq!(split_pair("  ok = 👌  "), Some(("ok", "👌")));
        // A word with no value is its own key: the dictionary's shape.
        assert_eq!(split_pair("github"), Some(("github", "")));
        // Blanks and comments are not rows.
        assert_eq!(split_pair("   "), None);
        assert_eq!(split_pair("# ghi chú"), None);
        // Only the first `=` separates: a value may contain more.
        assert_eq!(split_pair("a=b=c"), Some(("a", "b=c")));
    }
}

//! The table view shared by the three pair tables — Gõ tắt, bảng emoji riêng
//! and the personal dictionary. They all keep their data in one text buffer
//! (`key=value` lines, or one word per line for the dictionary), so the table
//! is a view over that buffer: a row edit, an added row and a deleted row write
//! the buffer, and the buffer stays the single source the page already saves.

use super::*;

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

/// Build the table for `buffer`. `with_values` off means one word per line (the
/// dictionary); on means `key=value` pairs (Gõ tắt and the emoji table).
pub(crate) fn build(buffer: &gtk4::TextBuffer, with_values: bool) -> gtk4::Widget {
    let root = gtk4::Box::new(Orientation::Vertical, 0);

    let search = gtk4::SearchEntry::new();
    search.set_placeholder_text(Some(&t("table.search", "Tìm dòng…")));
    search.set_margin_bottom(6);
    root.append(&search);

    let chips = gtk4::Box::new(Orientation::Horizontal, 6);
    chips.set_margin_bottom(6);
    let all = gtk4::ToggleButton::with_label(&t("table.all", "Tất cả"));
    let dup = gtk4::ToggleButton::with_label(&t("table.dups", "Trùng"));
    dup.set_group(Some(&all));
    all.set_active(true);
    chips.append(&all);
    chips.append(&dup);
    root.append(&chips);

    // The row list is rebuilt wholesale: a few hundred rows is cheap, and it
    // keeps the widget tree an exact picture of the buffer.
    let holder = gtk4::Box::new(Orientation::Vertical, 0);
    holder.add_css_class("boxed-list");
    root.append(&holder);

    let add_row = gtk4::Box::new(Orientation::Horizontal, 6);
    add_row.set_margin_top(8);
    let key_entry = gtk4::Entry::new();
    key_entry.set_placeholder_text(Some(&t("table.new_key", "khoá mới…")));
    key_entry.set_hexpand(true);
    add_row.append(&key_entry);
    let value_entry = gtk4::Entry::new();
    if with_values {
        value_entry.set_placeholder_text(Some(&t("table.new_value", "nội dung…")));
        value_entry.set_hexpand(true);
        add_row.append(&value_entry);
    }
    let add = gtk4::Button::with_label(&t("table.add", "Thêm"));
    add.add_css_class("flat");
    add_row.append(&add);
    root.append(&add_row);

    let state = Rc::new(RefCell::new((String::new(), false)));
    let rebuild: Rc<dyn Fn()> = {
        let holder = holder.clone();
        let buffer = buffer.clone();
        let state = state.clone();
        Rc::new(move || {
            while let Some(child) = holder.first_child() {
                holder.remove(&child);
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
                    // Typed text lands on the row's own buffer line, so the
                    // page's existing save-on-focus-out funnel picks it up.
                    let buffer = buffer.clone();
                    let line = row.line;
                    let key = row.key.clone();
                    entry.connect_changed(move |entry| {
                        let text = format!("{}={}", key.trim(), entry.text().trim());
                        write_line(&buffer, line, &text);
                    });
                }
                // A comment line has no value to edit; the number keeps the
                // column aligned with the rest.
                add_row_for(&holder, row, duplicated, entry, &buffer, with_values);
            }
        })
    };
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
        let all = all.clone();
        dup.connect_toggled(move |dup| {
            state.borrow_mut().1 = dup.is_active();
            if !dup.is_active() {
                all.set_active(true);
            }
            rebuild();
        });
    }
    {
        let buffer = buffer.clone();
        let rebuild = rebuild.clone();
        let key_entry = key_entry.clone();
        let value_entry = value_entry.clone();
        let entry_for_focus = key_entry.clone();
        let key_for_enter = key_entry.clone();
        let value_for_enter = value_entry.clone();
        let add_line = move || {
            let key = key_entry.text().trim().to_string();
            if key.is_empty() {
                return;
            }
            let text = if with_values {
                format!("{}={}", key, value_entry.text().trim())
            } else {
                key
            };
            // Appended at the end so no existing line moves.
            let mut end = buffer.end_iter();
            let needs_newline = buffer.line_count() > 1
                || !buffer.text(&buffer.start_iter(), &end, false).is_empty();
            let line = if needs_newline {
                format!("\n{text}")
            } else {
                text
            };
            buffer.insert(&mut end, &line);
            entry_for_focus.set_text("");
            entry_for_focus.grab_focus();
            rebuild();
        };
        let add_line = Rc::new(add_line);
        {
            let add_line = add_line.clone();
            add.connect_clicked(move |_| add_line());
        }
        {
            let add_line = add_line.clone();
            value_for_enter.connect_activate(move |_| add_line());
        }
        {
            let add_line = add_line.clone();
            key_for_enter.connect_activate(move |_| add_line());
        }
    }
    // A buffer change from elsewhere (the raw editor, a file reload) rebuilds
    // the rows; our own writes land on rows the table already shows.
    {
        let rebuild = rebuild.clone();
        buffer.connect_changed(move |_| rebuild());
    }

    root.upcast()
}

/// One row: the key (and a "trùng" mark), the editable value, the delete
/// button.
fn add_row_for(
    holder: &gtk4::Box,
    row: &Row,
    duplicated: bool,
    entry: gtk4::Entry,
    buffer: &gtk4::TextBuffer,
    with_values: bool,
) {
    let widget = adw::ActionRow::builder()
        .title(gtk4::glib::markup_escape_text(&row.key).to_string())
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
    holder.append(&widget);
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

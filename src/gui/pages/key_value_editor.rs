//! The one editor shared by the three tables — Từ điển, Bảng emoji riêng and
//! Nội dung gõ tắt.
//!
//! Two views of one buffer: a card of rows for reading and small edits, and the
//! plain text for pasting a whole list. Both parse and write the same lines, so
//! they can never disagree, and the page's existing save-on-focus-out funnel
//! keeps working because the buffer is the storage.

use super::*;

#[cfg(test)]
thread_local! {
    /// The last dialog built: `AdwDialog` is not a toplevel window, so a test
    /// cannot find it by walking the window list.
    static LAST_DIALOG: std::cell::RefCell<Option<adw::Dialog>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
pub(crate) fn last_dialog() -> Option<adw::Dialog> {
    LAST_DIALOG.with(|dialog| dialog.borrow().clone())
}

/// The table's own CSS: one caption row, striped single-line rows, and the
/// delete button that only shows on the row the pointer is over.
pub(crate) const TABLE_CSS: &str = "
.table-caption { padding: 4px 12px 8px; border-bottom: 1px solid alpha(currentColor, 0.12); }
.table-caption label { font-size: 0.82em; font-weight: 700; letter-spacing: 0.03em; color: alpha(currentColor, 0.82); }
.table-rows { background: none; }
.table-rows > row { min-height: 38px; border-bottom: 1px solid alpha(currentColor, 0.14); }
.table-rows > row:nth-child(even) { background-color: alpha(currentColor, 0.04); }
.table-rows > row:hover { background-color: alpha(currentColor, 0.08); }
.table-rows > row:last-child { border-bottom: none; }
.key-cell { min-width: 104px; }
.key-chip { border-radius: 6px; padding: 0 7px; min-height: 24px; background-color: alpha(currentColor, 0.07); border: 1px solid alpha(currentColor, 0.14); }
.key-chip label { font-family: monospace; font-size: 0.92em; font-weight: 600; }
.dup-badge { border-radius: 6px; padding: 0 7px; min-height: 22px; background-color: alpha(currentColor, 0.10); }
.dup-badge label { font-size: 0.82em; font-weight: 700; color: @warning_color; }
.add-entry { border-radius: 999px; padding: 3px 12px; background-color: alpha(currentColor, 0.09); }
.add-entry:hover { background-color: alpha(currentColor, 0.15); }
.row-delete { opacity: 0; }
.table-rows > row:hover .row-delete { opacity: 1; }
";

/// The caption above the rows: one label per column, measured the way the row
/// measures its cells, so the two stay on one line however the window resizes.
fn caption(single: bool) -> gtk4::Box {
    let bar = gtk4::Box::new(Orientation::Horizontal, 12);
    bar.add_css_class("table-caption");
    let dim = |text: &str| {
        let label = gtk4::Label::new(Some(&text.to_uppercase()));
        label.add_css_class("dim-label");
        label.add_css_class("caption");
        label.set_xalign(0.0);
        label
    };
    if single {
        let value = dim(&t("editor.value_title", "Nội dung"));
        value.set_hexpand(true);
        bar.append(&value);
        return bar;
    }
    // The same cell the rows use, so the caption cannot drift off its column.
    let cell = gtk4::Box::new(Orientation::Horizontal, 0);
    cell.add_css_class("key-cell");
    cell.append(&dim(&t("editor.key_title", "Khoá")));
    bar.append(&cell);
    let value = dim(&t("editor.value_title", "Nội dung"));
    value.set_hexpand(true);
    bar.append(&value);
    bar
}

/// Which field the caret belongs in when a row opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Focus {
    Key,
    Value,
}

/// The key cell asks for the key field, the value cell for the value field;
/// a single-field table has no key field to give it to.
fn editor_focus(want_key: bool, single: bool) -> Focus {
    if want_key && !single {
        Focus::Key
    } else {
        Focus::Value
    }
}

/// How many characters the key column shows before it ellipsizes.
const KEY_COLUMN: i32 = 12;

/// The commit a row would run on Enter, kept in a slot so the outside-click
/// filter on the editor's column can end that same edit.
type CommitSlot = Rc<RefCell<Option<Rc<dyn Fn()>>>>;
/// The row being edited and the commit that closes it.
type EditorRef = Rc<RefCell<Option<(gtk4::Widget, CommitSlot)>>>;

/// What the caller supplies: the section title, whether a row is one word or a
/// `key = value` pair, and the words the text view shows when empty.
pub(crate) struct Spec {
    pub title: String,
    /// One column: a plain list. Off: two columns.
    pub single: bool,
    /// Shown inside the empty text view.
    pub placeholder: &'static str,
    /// The hint under the text view.
    pub hint: String,
    /// Mono tooltip/title for the "Mở tệp" button.
    pub open_tooltip: String,
    /// Shown when the list has no rows at all.
    pub empty_hint: String,
}

/// One line of the buffer, already split.
struct Entry {
    line: i32,
    key: String,
    value: String,
}

/// Parse what the buffer holds. Blank lines and `#` comments are skipped; only
/// the first `=` separates, because a value may contain more.
fn entries(buffer: &gtk4::TextBuffer) -> Vec<Entry> {
    (0..buffer.line_count())
        .filter_map(|line| {
            let start = buffer.iter_at_line(line)?;
            let mut end = start;
            end.forward_to_line_end();
            let text = buffer.text(&start, &end, false).to_string();
            let trimmed = text.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                return None;
            }
            let (key, value) = match trimmed.split_once('=') {
                Some((key, value)) => (key.trim(), value.trim()),
                None => (trimmed, ""),
            };
            Some(Entry {
                line,
                key: key.to_string(),
                value: value.to_string(),
            })
        })
        .collect()
}

/// Build the editor for `view`'s buffer.
pub(crate) fn section(
    view: &gtk4::TextView,
    spec: Spec,
    gate: Option<&adw::SwitchRow>,
    // The page's save funnel: a row added or deleted here never touches the
    // text view, so its focus-leave save would never fire.
    save: Rc<dyn Fn()>,
) -> gtk4::Widget {
    let buffer = view.buffer();
    let toasts = adw::ToastOverlay::new();
    let column = gtk4::Box::new(Orientation::Vertical, 0);

    // --- A. the header: title, count, open-file button -----------------------
    let header = gtk4::Box::new(Orientation::Horizontal, 12);
    header.set_margin_bottom(10);
    let heading = gtk4::Label::new(Some(&spec.title));
    heading.add_css_class("heading");
    heading.set_xalign(0.0);
    heading.set_hexpand(true);
    header.append(&heading);
    let count = gtk4::Label::new(None);
    count.add_css_class("dim-label");
    count.add_css_class("caption");
    count.set_valign(gtk4::Align::Center);
    header.append(&count);
    let open = gtk4::Button::with_label(&t("editor.open_file", "Mở tệp"));
    open.add_css_class("flat");
    open.set_valign(gtk4::Align::Center);
    open.set_icon_name("folder-open-symbolic");
    open.set_tooltip_text(Some(&spec.open_tooltip));
    header.append(&open);
    column.append(&header);

    // --- B. the mode switch -------------------------------------------------
    let modes = gtk4::Box::new(Orientation::Horizontal, 0);
    modes.add_css_class("linked");
    modes.set_halign(gtk4::Align::Start);
    modes.set_margin_bottom(12);
    let table_btn = gtk4::ToggleButton::with_label(&t("editor.table", "Bảng"));
    let text_btn = gtk4::ToggleButton::with_label(&t("editor.text", "Văn bản"));
    text_btn.set_group(Some(&table_btn));
    table_btn.set_active(true);
    modes.append(&table_btn);
    modes.append(&text_btn);
    column.append(&modes);

    let stack = gtk4::Stack::new();
    stack.set_transition_type(gtk4::StackTransitionType::Crossfade);
    column.append(&stack);

    // --- C. the table -------------------------------------------------------
    // One card around the controls and the rows: without it the toolbar, the
    // add bar and the list read as three loose pieces on an empty page.
    let table_frame = gtk4::Box::new(Orientation::Vertical, 0);
    table_frame.add_css_class("card");
    table_frame.set_margin_top(2);
    let table_box = gtk4::Box::new(Orientation::Vertical, 0);
    table_box.set_margin_top(12);
    table_box.set_margin_bottom(12);
    table_box.set_margin_start(12);
    table_box.set_margin_end(12);
    table_frame.append(&table_box);
    // The row being edited, if any: a click anywhere else in this editor ends
    // it, because a click on the card's empty space never moves focus and the
    // fields would otherwise sit open forever.
    let editing: EditorRef = Rc::new(RefCell::new(None));
    let toolbar = gtk4::Box::new(Orientation::Horizontal, 8);
    toolbar.set_margin_bottom(10);
    let search = gtk4::SearchEntry::new();
    search.set_placeholder_text(Some(&t("editor.search", "Tìm dòng…")));
    search.set_hexpand(true);
    toolbar.append(&search);
    // The bar is out of the way until it is asked for: a row is added now and
    // then, while the list is what the page is open for.
    let reveal = gtk4::Button::new();
    reveal.set_widget_name("add-reveal");
    reveal.add_css_class("add-entry");
    let reveal_box = gtk4::Box::new(Orientation::Horizontal, 6);
    reveal_box.append(&gtk4::Image::from_icon_name("list-add-symbolic"));
    let reveal_label = gtk4::Label::new(Some(&t("editor.add", "Thêm")));
    reveal_label.add_css_class("caption-heading");
    reveal_box.append(&reveal_label);
    reveal.set_child(Some(&reveal_box));
    reveal.set_tooltip_text(Some(&t("editor.add_tooltip", "Thêm một mục mới")));
    toolbar.append(&reveal);
    table_box.append(&toolbar);

    // Adding gets its own small window: the list is what the page is for, so
    // the two fields only exist while something is being added.
    // The same popup the "Khôi phục mặc định?" button opens, so it is exactly
    // as wide: an alert with the fields as its extra child and the pair of
    // buttons along its bottom.
    let key_in = adw::EntryRow::builder()
        .title(t("editor.key_title", "Khoá"))
        .build();
    key_in.set_widget_name("add-key");
    let value_in = adw::EntryRow::builder()
        .title(t("editor.value_title", "Nội dung"))
        .build();
    value_in.set_widget_name("add-value");
    value_in.set_visible(!spec.single);
    let error = gtk4::Label::new(None);
    error.set_widget_name("add-error");
    error.add_css_class("error");
    error.add_css_class("caption");
    error.set_xalign(0.0);
    error.set_visible(false);
    let dlg_group = adw::PreferencesGroup::new();
    dlg_group.add(&key_in);
    dlg_group.add(&value_in);
    let dlg_column = gtk4::Box::new(Orientation::Vertical, 8);
    // Roughly a fifth wider than the alert lays itself out: the extra child is
    // what the dialog is allowed to grow around.
    dlg_column.set_widget_name("add-fields");
    dlg_column.set_width_request(480);
    dlg_column.append(&dlg_group);
    // One line saying what the two fields are for: the entry rows only show
    // their title as a placeholder until something is typed.
    let add_hint = gtk4::Label::new(Some(&t(
        "editor.add_hint",
        "Khoá là chữ bạn gõ, ví dụ vn → Việt Nam.",
    )));
    add_hint.add_css_class("dim-label");
    add_hint.add_css_class("caption");
    add_hint.set_xalign(0.0);
    add_hint.set_wrap(true);
    dlg_column.append(&add_hint);
    dlg_column.append(&error);
    let add_dialog = adw::AlertDialog::builder()
        .heading(t("editor.add_title", "Thêm mục mới"))
        .extra_child(&dlg_column)
        .build();
    add_dialog.set_widget_name("add-dialog");
    add_dialog.add_response("cancel", &t("editor.cancel", "Huỷ"));
    add_dialog.add_response("apply", &t("editor.add", "Thêm"));
    add_dialog.set_response_appearance("apply", adw::ResponseAppearance::Suggested);
    add_dialog.set_default_response(Some("apply"));
    add_dialog.set_close_response("cancel");
    #[cfg(test)]
    LAST_DIALOG.with(|last| *last.borrow_mut() = Some(add_dialog.clone().upcast()));
    {
        // The button stays on screen: the dialog needs a widget inside the
        // window to present itself on, and a hidden one leaves it with no host
        // at all — that is what produced an empty popup.
        let dialog = add_dialog.clone();
        reveal.connect_clicked(move |button| {
            button.set_sensitive(false);
            dialog.present(Some(button));
        });
    }
    {
        // Coming back to the panel is what makes the button usable again.
        let reveal = reveal.clone();
        add_dialog.connect_closed(move |_| reveal.set_sensitive(true));
    }

    // The caption carries the column names; the list below is the table body.
    let caption_bar = caption(spec.single);
    table_box.append(&caption_bar);
    let list = gtk4::ListBox::new();
    list.add_css_class("table-rows");
    list.set_selection_mode(gtk4::SelectionMode::None);
    table_box.append(&list);
    {
        let provider = gtk4::CssProvider::new();
        provider.load_from_data(TABLE_CSS);
        gtk4::style_context_add_provider_for_display(
            &gtk4::gdk::Display::default().expect("a display"),
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }

    let empty = adw::StatusPage::builder()
        .title(t("editor.empty_title", "Chưa có mục nào"))
        .description(&spec.empty_hint)
        .build();
    empty.add_css_class("compact");
    empty.set_visible(false);
    table_box.append(&empty);
    stack.add_titled(&table_frame, Some("table"), &t("editor.table", "Bảng"));

    // --- D. the text view: the very card the page had before -----------------
    let text_box = gtk4::Box::new(Orientation::Vertical, 0);
    text_box.append(&super::super::widgets::bounded_card_editor(
        view,
        spec.placeholder,
        &spec.title,
    ));
    let hint = gtk4::Label::new(Some(&spec.hint));
    hint.add_css_class("dim-label");
    hint.add_css_class("caption");
    hint.set_xalign(0.0);
    hint.set_margin_top(8);
    text_box.append(&hint);
    stack.add_titled(&text_box, Some("text"), &t("editor.text", "Văn bản"));
    stack.set_visible_child_name("table");

    // --- E. one set of rows, rebuilt from the buffer -------------------------
    let suppress = Rc::new(std::cell::Cell::new(false));
    let filter = Rc::new(RefCell::new(String::new()));
    let rebuild: Rc<dyn Fn()> = {
        let list = list.clone();
        let buffer = buffer.clone();
        let filter = filter.clone();
        let empty = empty.clone();
        let count = count.clone();
        let single = spec.single;
        let empty_hint = spec.empty_hint.clone();
        let caption_bar = caption_bar.clone();
        let editing = editing.clone();
        let save = save.clone();
        Rc::new(move || {
            while let Some(child) = list.first_child() {
                list.remove(&child);
            }
            let all = entries(&buffer);
            count.set_text(&t("editor.count", "{n} mục").replace("{n}", &all.len().to_string()));
            let mut seen: std::collections::HashMap<String, usize> =
                std::collections::HashMap::new();
            for entry in &all {
                *seen.entry(entry.key.to_lowercase()).or_insert(0) += 1;
            }
            let query = filter.borrow().clone();
            let mut shown = 0;
            for entry in &all {
                let duplicated = seen.get(&entry.key.to_lowercase()).copied().unwrap_or(0) > 1;
                if !query.is_empty()
                    && !entry.key.to_lowercase().contains(&query)
                    && !entry.value.to_lowercase().contains(&query)
                {
                    continue;
                }
                shown += 1;
                add_row(&list, entry, duplicated, &buffer, single, &save, &editing);
            }
            // An empty card looks broken: say what to do instead.
            let nothing = all.is_empty();
            empty.set_title(&t("editor.empty_title", "Chưa có mục nào"));
            let text = if nothing {
                empty_hint.clone()
            } else {
                t("editor.no_match", "Không có dòng khớp. Thử từ khóa khác.")
            };
            empty.set_description(Some(&text));
            empty.set_visible(shown == 0);
            list.set_visible(shown > 0);
            caption_bar.set_visible(shown > 0);
        })
    };
    rebuild();

    // One line at a time, from the dialog; the dialog closes on success so the
    // panel is back in front of the user.
    {
        let buffer = buffer.clone();
        let rebuild = rebuild.clone();
        let suppress = suppress.clone();
        let save = save.clone();
        let key_row = key_in.clone();
        let value_row = value_in.clone();
        let error_label = error.clone();
        let error_text = t("editor.exists", "Khoá này đã có rồi");
        let single = spec.single;
        // Returns false when nothing was written, so the caller can put the
        // alert back on screen with the complaint filled in.
        let commit = move || -> bool {
            let key = key_row.text().trim().to_string();
            if key.is_empty() {
                key_row.grab_focus();
                return false;
            }
            // Two rows with one key never both reach the engine: say so here
            // instead of appending a row the list will mark as unused.
            if entries(&buffer)
                .iter()
                .any(|entry| entry.key.eq_ignore_ascii_case(&key))
            {
                error_label.set_text(&error_text);
                error_label.set_visible(true);
                key_row.grab_focus();
                return false;
            }
            let line = if single {
                key.clone()
            } else {
                format!("{} = {}", key, value_row.text().trim())
            };
            let mut at = buffer.end_iter();
            let empty_buffer = buffer.text(&buffer.start_iter(), &at, false).is_empty();
            let text = if empty_buffer {
                line
            } else {
                format!("\n{line}")
            };
            suppress.set(true);
            buffer.insert(&mut at, &text);
            suppress.set(false);
            key_row.set_text("");
            value_row.set_text("");
            error_label.set_visible(false);
            error_label.set_text("");
            rebuild();
            // The buffer is what the page saves, but its save trigger is the
            // text view's focus-leave — which this dialog never touches.
            save();
            true
        };
        let commit = std::rc::Rc::new(commit);
        {
            let commit = commit.clone();
            let dialog = add_dialog.clone();
            let host = reveal.clone();
            add_dialog.connect_response(Some("apply"), move |_, _| {
                if !commit() {
                    // Any response closes the alert; a refusal puts it back so
                    // the user can fix the key instead of losing the draft.
                    dialog.present(host.root().as_ref());
                }
            });
        }
        {
            let key_row = key_in.clone();
            let value_row = value_in.clone();
            let error_label = error.clone();
            add_dialog.connect_response(Some("cancel"), move |_, _| {
                key_row.set_text("");
                value_row.set_text("");
                error_label.set_visible(false);
            });
        }
        {
            let commit = commit.clone();
            let dialog = add_dialog.clone();
            let host = reveal.clone();
            let on_enter = std::rc::Rc::new(move || {
                if !commit() {
                    dialog.present(host.root().as_ref());
                }
            });
            let run = on_enter.clone();
            key_in.connect_apply(move |_| run());
            let run = on_enter.clone();
            value_in.connect_apply(move |_| run());
        }
        // Typing again is the answer to the complaint, so it clears it.
        let error_for_key = error.clone();
        key_in.connect_changed(move |_| error_for_key.set_visible(false));
    }
    {
        let filter = filter.clone();
        let rebuild = rebuild.clone();
        search.connect_search_changed(move |entry| {
            *filter.borrow_mut() = entry.text().to_lowercase();
            rebuild();
        });
    }
    {
        // The old card shows its own hint, so this handler only keeps the rows
        // and the count in step with the text.
        let rebuild = rebuild.clone();
        let suppress = suppress.clone();
        buffer.connect_changed(move |_| {
            if !suppress.get() {
                rebuild();
            }
        });
    }

    {
        let stack_for_table = stack.clone();
        table_btn.connect_toggled(move |button| {
            if button.is_active() {
                stack_for_table.set_visible_child_name("table");
            }
        });
        let stack_for_text = stack.clone();
        text_btn.connect_toggled(move |button| {
            if button.is_active() {
                stack_for_text.set_visible_child_name("text");
            }
        });
    }

    // --- F. the open-file button --------------------------------------------
    {
        let buffer = buffer.clone();
        let toasts = toasts.clone();
        let name = t("editor.open_dialog", "Mở danh sách");
        open.connect_clicked(move |button| {
            let dialog = gtk4::FileDialog::builder().title(&name).modal(true).build();
            let window = button.root().and_downcast::<gtk4::Window>();
            let buffer = buffer.clone();
            let overlay = toasts.clone();
            dialog.open(
                window.as_ref(),
                gtk4::gio::Cancellable::NONE,
                move |result| {
                    let Ok(file) = result else {
                        return;
                    };
                    let Some(path) = file.path() else {
                        return;
                    };
                    let Ok(text) = std::fs::read_to_string(&path) else {
                        return;
                    };
                    buffer.set_text(&text);
                    let label = path
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_default();
                    overlay.add_toast(adw::Toast::new(
                        &t("editor.opened", "Đã mở {file}").replace("{file}", &label),
                    ));
                },
            );
        });
    }

    // Off means the whole editor reads as dead, like the switch it belongs
    // to: a live table under a switched-off feature reads as a bug.
    if let Some(switch) = gate {
        let column = column.clone();
        switch
            .bind_property("active", &column, "sensitive")
            .sync_create()
            .build();
    }
    {
        let editing = editing.clone();
        let column_for_pick = column.clone();
        let click = gtk4::GestureClick::new();
        click.set_button(gtk4::gdk::BUTTON_PRIMARY);
        click.set_propagation_phase(gtk4::PropagationPhase::Capture);
        click.connect_pressed(move |_, _, x, y| {
            let Some((row, commit)) = editing.borrow().clone() else {
                return;
            };
            // A click inside the row being edited is the user aiming at its
            // own fields; anything else ends that edit first.
            let inside = column_for_pick
                .pick(x, y, gtk4::PickFlags::DEFAULT)
                .is_some_and(|picked| {
                    let mut at = Some(picked);
                    while let Some(w) = at {
                        if w == row {
                            return true;
                        }
                        at = w.parent();
                    }
                    false
                });
            if !inside {
                let commit = commit.borrow().clone();
                if let Some(commit) = commit {
                    commit();
                }
            }
        });
        column.add_controller(click);
    }
    toasts.set_child(Some(&column));
    toasts.upcast()
}

/// One row of the table: the key in monospace at a fixed column, the value
/// beside it, a "Trùng" mark and the delete button. Clicking either cell turns
/// the row into its own editor — the buffer is the storage, so a save is one
/// line rewritten and the page's own save funnel writes the file.
fn add_row(
    list: &gtk4::ListBox,
    entry: &Entry,
    duplicated: bool,
    buffer: &gtk4::TextBuffer,
    single: bool,
    save: &Rc<dyn Fn()>,
    editing: &EditorRef,
) {
    let row = gtk4::ListBoxRow::new();
    row.set_activatable(false);
    row.set_selectable(false);
    let body = gtk4::Box::new(Orientation::Horizontal, 12);
    body.set_margin_start(12);
    body.set_margin_end(12);
    body.set_margin_top(4);
    body.set_margin_bottom(4);

    let key_label = gtk4::Label::new(Some(&entry.key));
    key_label.set_xalign(0.0);
    key_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    // The chip hugs its text; the column keeps its width through the cell
    // around it, so short keys do not leave a half-empty box.
    key_label.set_max_width_chars(KEY_COLUMN + 2);
    key_label.set_width_chars(-1);
    // The key reads as an identifier only when it looks like one: a chip in a
    // column of its own, not grey text drifting in front of the value.
    let chip = gtk4::Box::new(Orientation::Vertical, 0);
    chip.add_css_class("key-chip");
    chip.set_valign(gtk4::Align::Center);
    chip.append(&key_label);
    chip.set_halign(gtk4::Align::Start);
    let cell = gtk4::Box::new(Orientation::Horizontal, 0);
    cell.add_css_class("key-cell");
    cell.set_valign(gtk4::Align::Center);
    cell.append(&chip);
    if single {
        cell.set_visible(false);
    } else {
        body.append(&cell);
    }
    let value_label = gtk4::Label::new(Some(&entry.value));
    value_label.set_xalign(0.0);
    value_label.set_hexpand(true);
    value_label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    value_label.set_lines(1);
    body.append(&value_label);

    let key_in = gtk4::Entry::new();
    key_in.set_text(&entry.key);
    key_in.set_width_chars(KEY_COLUMN);
    key_in.set_visible(false);
    let value_in = gtk4::Entry::new();
    value_in.set_text(&entry.value);
    value_in.set_hexpand(true);
    value_in.set_visible(false);
    body.append(&key_in);
    body.append(&value_in);
    if single {
        key_in.set_visible(false);
    }

    if duplicated {
        let badge = gtk4::Box::new(Orientation::Vertical, 0);
        badge.add_css_class("dup-badge");
        badge.set_valign(gtk4::Align::Center);
        let mark = gtk4::Label::new(Some(&t("table.dup", "Trùng")));
        mark.set_valign(gtk4::Align::Center);
        badge.append(&mark);
        body.append(&badge);
    }
    let remove = gtk4::Button::from_icon_name("user-trash-symbolic");
    remove.add_css_class("flat");
    remove.add_css_class("circular");
    remove.add_css_class("row-delete");
    remove.set_valign(gtk4::Align::Center);
    remove.set_tooltip_text(Some(&t("editor.delete", "Xóa")));
    {
        let buffer = buffer.clone();
        let line = entry.line;
        let save = save.clone();
        remove.connect_clicked(move |_| {
            if let Some(start) = buffer.iter_at_line(line) {
                let mut end = start;
                if !end.forward_line() {
                    end.forward_to_line_end();
                }
                let mut from = start;
                buffer.delete(&mut from, &mut end);
                save();
            }
        });
    }
    body.append(&remove);
    row.set_child(Some(&body));
    list.append(&row);

    // --- the same row, as an editor -------------------------------------
    let open = Rc::new(std::cell::Cell::new(false));
    let commit_slot: CommitSlot = Rc::new(RefCell::new(None));
    let single_field = single;
    // `true` means the click landed on the key column, so the caret belongs in
    // the key field; the key cell used to focus the value field every time.
    let begin: Rc<dyn Fn(bool)> = {
        let open = open.clone();
        let editing = editing.clone();
        let commit_slot = commit_slot.clone();
        let row_for_slot = row.clone();
        let chip = chip.clone();
        let value_label = value_label.clone();
        let key_in = key_in.clone();
        let value_in = value_in.clone();
        Rc::new(move |want_key: bool| {
            if open.replace(true) {
                return;
            }
            *editing.borrow_mut() = Some((row_for_slot.clone().upcast(), commit_slot.clone()));
            chip.set_visible(false);
            value_label.set_visible(false);
            if !single_field {
                key_in.set_visible(true);
            }
            value_in.set_visible(true);
            let focus = match editor_focus(want_key, single_field) {
                Focus::Key => key_in.upcast_ref::<gtk4::Widget>(),
                Focus::Value => value_in.upcast_ref::<gtk4::Widget>(),
            };
            focus.grab_focus();
            if let Some(entry) = focus.downcast_ref::<gtk4::Entry>() {
                entry.select_region(0, -1);
            }
        })
    };
    // Back to two cells. Separate from the `open` guard because a commit has
    // already cleared the flag by the time it needs to put the row back.
    let restore: Rc<dyn Fn()> = {
        let editing = editing.clone();
        let chip = chip.clone();
        let value_label = value_label.clone();
        let key_in = key_in.clone();
        let value_in = value_in.clone();
        let key = entry.key.clone();
        let value = entry.value.clone();
        Rc::new(move || {
            editing.borrow_mut().take();
            key_in.set_text(&key);
            value_in.set_text(&value);
            key_in.set_visible(false);
            value_in.set_visible(false);
            chip.set_visible(!single_field);
            value_label.set_visible(true);
        })
    };
    let cancel: Rc<dyn Fn()> = {
        let open = open.clone();
        let restore = restore.clone();
        Rc::new(move || {
            if !open.replace(false) {
                return;
            }
            restore();
        })
    };
    let commits = {
        let open = open.clone();
        let restore = restore.clone();
        let buffer = buffer.clone();
        let save = save.clone();
        let key_in = key_in.clone();
        let value_in = value_in.clone();
        let line = entry.line;
        let key0 = entry.key.clone();
        let value0 = entry.value.clone();
        Rc::new(move || {
            if !open.replace(false) {
                return;
            }
            let key = key_in.text().to_string();
            let value = value_in.text().to_string();
            restore();
            // A row the table can no longer read would vanish on the next
            // rebuild, so an emptied cell keeps the old line instead.
            let ok = if single_field {
                !value.trim().is_empty()
            } else {
                !key.trim().is_empty() && !value.trim().is_empty()
            };
            if !ok || (key == key0 && value == value0) {
                return;
            }
            let text = if single_field {
                value
            } else {
                format!("{} = {}", key.trim(), value)
            };
            // Offsets, not iters: deleting the old text invalidates the iter
            // that pointed at its start, and inserting through it wrote
            // nothing at all.
            if let Some((from_at, to_at)) = buffer.iter_at_line(line).map(|start| {
                let mut end = start;
                end.forward_to_line_end();
                (start.offset(), end.offset())
            }) {
                let mut from = buffer.iter_at_offset(from_at);
                let mut to = buffer.iter_at_offset(to_at);
                buffer.delete(&mut from, &mut to);
                let mut at = buffer.iter_at_offset(from_at);
                buffer.insert(&mut at, &text);
                save();
            }
        })
    };
    // The outside-click filter reads this slot: the row hands it the commit it
    // would run on Enter, so a click anywhere else ends the edit the same way.
    *commit_slot.borrow_mut() = Some(commits.clone());
    {
        let run = begin.clone();
        let click = gtk4::GestureClick::new();
        click.set_button(gtk4::gdk::BUTTON_PRIMARY);
        click.connect_released(move |_, _, _, _| run(true));
        cell.add_controller(click);
        let run = begin.clone();
        let click = gtk4::GestureClick::new();
        click.set_button(gtk4::gdk::BUTTON_PRIMARY);
        click.connect_released(move |_, _, _, _| run(false));
        value_label.add_controller(click);
    }
    for (field, is_key) in [(&key_in, true), (&value_in, false)] {
        let commit = commits.clone();
        field.connect_activate(move |_| commit());
        let cancel = cancel.clone();
        let keys = gtk4::EventControllerKey::new();
        keys.connect_key_pressed(move |_, key, _, _| match key {
            gtk4::gdk::Key::Escape => {
                cancel();
                gtk4::glib::Propagation::Stop
            }
            _ => gtk4::glib::Propagation::Proceed,
        });
        field.add_controller(keys);
        if !is_key || !single {
            let commit = commits.clone();
            let focus = gtk4::EventControllerFocus::new();
            focus.connect_leave(move |_| commit());
            field.add_controller(focus);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{editor_focus, Focus};

    /// The caret follows the cell that was clicked: the key column opens the
    /// row with the key field focused, not with the caret down in the value.
    #[test]
    fn the_clicked_cell_owns_the_caret() {
        assert_eq!(editor_focus(true, false), Focus::Key);
        assert_eq!(editor_focus(false, false), Focus::Value);
        assert_eq!(
            editor_focus(true, true),
            Focus::Value,
            "a single-field table has no key field"
        );
    }
}

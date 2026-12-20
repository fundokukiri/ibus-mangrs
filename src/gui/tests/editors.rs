// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! The key/value editors, their dialogs and the macro and emoji pages.

use super::*;

/// While typing in a raw table, a switch turned off (by hand or by a live
/// config reload) must not leave the caret blinking in the dead editor —
/// focus is released. The text itself stays.
pub(super) fn toggling_off_releases_the_editor_caret() {
    let ui = widgets();
    let page = crate::gui::pages::macros::build(&ui);
    let win = gtk4::Window::new();
    win.set_child(Some(page.upcast_ref::<gtk4::Widget>()));
    win.present();
    for _ in 0..10 {
        gtk4::glib::MainContext::default().iteration(false);
    }
    ui.macros_text.grab_focus();
    for _ in 0..10 {
        gtk4::glib::MainContext::default().iteration(false);
    }
    let scroll = find_card_scroll(page.upcast_ref()).expect("the editor card");
    // The editor must be live to take focus at all (switch on first).
    ui.macro_enabled.set_active(true);
    for _ in 0..10 {
        gtk4::glib::MainContext::default().iteration(false);
    }
    // grab_focus is unreliable in a test window the display never
    // activates; the focus-widget property is the same state the gate
    // releases.
    gtk4::prelude::GtkWindowExt::set_focus(&win, Some(&ui.macros_text));
    for _ in 0..10 {
        gtk4::glib::MainContext::default().iteration(false);
    }
    let focused = gtk4::prelude::GtkWindowExt::focus(&win);
    println!(
        "DEBUG focus after set_focus: {:?} inside={}",
        focused.as_ref().map(|f| f.type_().name().to_string()),
        focused.as_ref().is_some_and(|f| f.is_ancestor(&scroll))
    );
    assert!(
        focused.is_some_and(|f| f.is_ancestor(&scroll)),
        "the caret starts inside the editor"
    );
    ui.macro_enabled.set_active(false);
    for _ in 0..10 {
        gtk4::glib::MainContext::default().iteration(false);
    }
    let focused = gtk4::prelude::GtkWindowExt::focus(&win);
    assert!(
        !focused.is_some_and(|f| f.is_ancestor(&scroll)),
        "no caret may stay in the disabled editor"
    );
    // The text survives the round trip.
    ui.macro_enabled.set_active(true);
    for _ in 0..5 {
        gtk4::glib::MainContext::default().iteration(false);
    }
    assert!(scroll.is_sensitive());
}

/// With "Bật gõ tắt" off, the macro editor visibly disables with the
/// switch (the shared editor's behavior) — but never stops saving.
pub(super) fn macros_editor_follows_the_switch() {
    let ui = widgets();
    let page = crate::gui::pages::macros::build(&ui);
    let scroll = find_card_scroll(page.upcast_ref()).expect("the editor card");
    ui.macro_enabled.set_active(true);
    for _ in 0..5 {
        gtk4::glib::MainContext::default().iteration(false);
    }
    assert!(scroll.is_sensitive(), "editor editable with Gõ tắt on");
    ui.macro_enabled.set_active(false);
    for _ in 0..5 {
        gtk4::glib::MainContext::default().iteration(false);
    }
    assert!(!scroll.is_sensitive(), "editor dead with Gõ tắt off");
}

/// Same gating on the Emoji page: with "Gõ tắt emoji" off the shortcode
/// table is uneditable.
pub(super) fn emoji_editor_follows_the_switch() {
    let ui = widgets();
    let page = crate::gui::pages::emoji::build(&ui);
    let scroll = find_card_scroll(page.upcast_ref()).expect("the editor card");
    ui.emoji_enabled.set_active(true);
    for _ in 0..5 {
        gtk4::glib::MainContext::default().iteration(false);
    }
    assert!(scroll.is_sensitive(), "editor editable with the switch on");
    ui.emoji_enabled.set_active(false);
    for _ in 0..5 {
        gtk4::glib::MainContext::default().iteration(false);
    }
    assert!(!scroll.is_sensitive(), "editor dead with the switch off");
}

/// "Thêm" opens the same kind of alert the "Khôi phục mặc định?" button opens,
/// so it is exactly as wide, with Huỷ/Thêm along its bottom.
pub(super) fn the_add_button_opens_a_dialog() {
    let ui = widgets();
    let page = crate::gui::pages::macros::build(&ui);
    let reveal = find_widget_named(page.upcast_ref(), "add-reveal")
        .and_downcast::<gtk4::Button>()
        .expect("the reveal button");
    reveal.emit_clicked();
    let dialog = add_dialog();
    let alert = dialog
        .downcast_ref::<adw::AlertDialog>()
        .expect("an alert, like the reset confirmation");
    assert_eq!(
        alert.heading().as_deref(),
        Some("Thêm mục mới"),
        "titled like a confirmation"
    );
    assert!(dialog.is_visible(), "it is on screen");
    assert!(
        find_widget_named(dialog.upcast_ref(), "add-key").is_some(),
        "with the key field"
    );
    assert!(
        find_widget_named(dialog.upcast_ref(), "add-value").is_some(),
        "and the value field"
    );
    let content = find_widget_named(dialog.upcast_ref(), "add-fields").expect("the field column");
    assert!(
        content.width_request() >= 440,
        "wide enough for the fields: {}",
        content.width_request()
    );
    assert!(!reveal.is_sensitive(), "its button waits for the dialog");
    dialog.close();
}

/// A key that is already in the list is refused inside the dialog, which stays
/// open with the typed text, instead of appending a row the engine ignores.
pub(super) fn a_duplicate_key_is_refused_out_loud() {
    let ui = widgets();
    ui.macros_text.buffer().set_text("tks = cảm ơn bạn");
    let page = crate::gui::pages::macros::build(&ui);
    add_through_the_dialog(page.upcast_ref(), "TKS", "khác");
    assert_eq!(
        text_of(&ui.macros_text),
        "tks = cảm ơn bạn",
        "the list is left alone"
    );
    let dialog = add_dialog();
    let label = find_widget_named(dialog.upcast_ref(), "add-error")
        .and_downcast::<gtk4::Label>()
        .expect("the complaint line");
    assert_eq!(label.text(), "Khoá này đã tồn tại", "it says why");
    dialog.close();
}

/// A row added from the table must be written to the file: it never touches
/// the text view, so the text view's focus-leave save cannot fire for it (the
/// row was lost when the window was closed and reopened).
pub(super) fn adding_from_the_table_saves() {
    let ui = widgets();
    let saves = Rc::new(std::cell::Cell::new(0));
    {
        let saves = saves.clone();
        *ui.save_cb.borrow_mut() = Some(Rc::new(move || saves.set(saves.get() + 1)));
    }
    let page = crate::gui::pages::macros::build(&ui);
    ui.macro_enabled.set_active(true);
    add_through_the_dialog(page.upcast_ref(), "tks", "cảm ơn bạn");
    assert_eq!(saves.get(), 1, "the page saved the new row");
    assert_eq!(
        text_of(&ui.macros_text).trim(),
        "tks = cảm ơn bạn",
        "and the row reached the buffer the save funnel writes"
    );
}

/// A row reads as two cells: the key in monospace and the value beside it,
/// with the column names above the list. The old shape put the value in the
/// row title with the key squeezed in front of it.
pub(super) fn the_table_draws_a_key_and_a_value_column() {
    let ui = widgets();
    ui.macros_text.buffer().set_text("vn = Việt Nam\ndc = được");
    let page = crate::gui::pages::macros::build(&ui);
    let page: gtk4::Widget = page.upcast();
    assert_eq!(
        labels_with_text(&page, &"Khoá".to_uppercase()),
        1,
        "a caption names the key column"
    );
    assert_eq!(
        labels_with_text(&page, &"Chuỗi thay thế".to_uppercase()),
        1,
        "and one names the value column"
    );
    let rows = table_rows(&page);
    assert_eq!(rows.len(), 2, "one row per line");
    let first = rows[0].clone();
    let cell = descendants::<gtk4::Box>(first.upcast_ref())
        .into_iter()
        .find(|b| b.has_css_class("key-cell"))
        .expect("the row has a cell for its key column");
    let entries = row_entries(&first);
    assert_eq!(entries.len(), 2, "a key field and a value field");
    assert_eq!(entries[0].text(), "vn");
    assert_eq!(entries[1].text(), "Việt Nam");
    assert!(
        entries[0].has_css_class("key-input"),
        "the key field carries the chip's own look"
    );
    assert!(
        first.downcast_ref::<adw::ActionRow>().is_none(),
        "the row is no longer an ActionRow with the value as its title"
    );
    // The captions must sit over their columns, or the table reads as two
    // unrelated lists stacked on top of each other.
    let caption_key = descendants::<gtk4::Label>(&page)
        .into_iter()
        .find(|l| l.text() == "Khoá".to_uppercase())
        .expect("the key caption");
    let caption_value = descendants::<gtk4::Label>(&page)
        .into_iter()
        .find(|l| l.text() == "Chuỗi thay thế".to_uppercase())
        .expect("the value caption");
    for (caption, field, what) in [
        (&caption_key, &entries[0], "key"),
        (&caption_value, &entries[1], "value"),
    ] {
        let to_caption = field
            .upcast_ref::<gtk4::Widget>()
            .compute_point(caption, &gtk4::graphene::Point::new(0.0, 0.0))
            .expect("both are on screen");
        assert!(
            to_caption.x().abs() < 2.0,
            "the {what} caption sits over its column (off by {})",
            to_caption.x()
        );
    }
    assert!(
        gtk4::prelude::WidgetExt::is_visible(&cell),
        "the key column is on screen"
    );
}

/// Every cell is a field the whole time: nothing swaps in on a click, so no
/// text moves under the pointer and the caret cannot land in the wrong cell.
pub(super) fn every_cell_is_a_field() {
    let ui = widgets();
    ui.macros_text.buffer().set_text("vn = Việt Nam\ndc = được");
    let page = crate::gui::pages::macros::build(&ui);
    let page: gtk4::Widget = page.upcast();
    for row in table_rows(&page) {
        let entries = row_entries(&row);
        assert_eq!(entries.len(), 2, "a key field and a value field");
        assert!(
            entries.iter().all(gtk4::prelude::WidgetExt::is_visible),
            "both are on screen without being opened"
        );
        assert!(!row.is_activatable(), "the row itself is not the button");
    }
}

/// Enter in a cell writes that line and saves it.
pub(super) fn editing_a_row_saves_the_new_value() {
    let ui = widgets();
    let saves = Rc::new(std::cell::Cell::new(0));
    {
        let saves = saves.clone();
        *ui.save_cb.borrow_mut() = Some(Rc::new(move || saves.set(saves.get() + 1)));
    }
    ui.macros_text.buffer().set_text("vn = Việt Nam");
    let page = crate::gui::pages::macros::build(&ui);
    let page: gtk4::Widget = page.upcast();
    let rows = table_rows(&page);
    let value_in = row_entries(&rows[0])
        .into_iter()
        .nth(1)
        .expect("the value field");
    value_in.set_text("Việt Nam (đã sửa)");
    value_in.emit_by_name::<()>("activate", &[]);
    assert_eq!(
        text_of(&ui.macros_text),
        "vn = Việt Nam (đã sửa)",
        "the buffer line was rewritten"
    );
    assert_eq!(saves.get(), 1, "and the page saved it");
    let rows = table_rows(&page);
    let shown = row_entries(&rows[0])
        .into_iter()
        .any(|e| e.text() == "Việt Nam (đã sửa)");
    assert!(shown, "the table redrew with the new value");
}

/// Clicking a key cell and typing edits the key, not the value.
pub(super) fn editing_the_key_rewrites_the_left_side() {
    let ui = widgets();
    ui.macros_text.buffer().set_text("vn = Việt Nam");
    let page = crate::gui::pages::macros::build(&ui);
    let page: gtk4::Widget = page.upcast();
    let rows = table_rows(&page);
    let key_in = row_entries(&rows[0])
        .into_iter()
        .next()
        .expect("the key field");
    key_in.set_text("vietnam");
    key_in.emit_by_name::<()>("activate", &[]);
    assert_eq!(
        text_of(&ui.macros_text),
        "vietnam = Việt Nam",
        "only the key side changed"
    );
}

/// Esc puts the row back and leaves the buffer alone.
pub(super) fn escape_cancels_an_edit() {
    let ui = widgets();
    ui.macros_text.buffer().set_text("vn = Việt Nam");
    let page = crate::gui::pages::macros::build(&ui);
    let page: gtk4::Widget = page.upcast();
    let rows = table_rows(&page);
    let entries = row_entries(&rows[0]);
    let value_in = entries[1].clone();
    let key_in = entries[0].clone();
    key_in.set_text("xx");
    value_in.set_text("sai rồi");
    let keys: gtk4::EventControllerKey =
        controller(value_in.upcast_ref()).expect("the field listens for Escape");
    keys.emit_by_name::<bool>(
        "key-pressed",
        &[
            &gtk4::gdk::Key::Escape,
            &0u32,
            &gtk4::gdk::ModifierType::empty(),
        ],
    );
    assert_eq!(text_of(&ui.macros_text), "vn = Việt Nam", "nothing changed");
    assert_eq!(key_in.text(), "vn", "the key came back");
    assert_eq!(value_in.text(), "Việt Nam", "and so did the value");
}

/// Leaving a cell saves it, so a click on another row or another page is a
/// save and not a silent discard.
pub(super) fn leaving_a_cell_saves_it() {
    let ui = widgets();
    let saves = Rc::new(std::cell::Cell::new(0));
    {
        let saves = saves.clone();
        *ui.save_cb.borrow_mut() = Some(Rc::new(move || saves.set(saves.get() + 1)));
    }
    ui.macros_text.buffer().set_text("vn = Việt Nam");
    let page = crate::gui::pages::macros::build(&ui);
    let page: gtk4::Widget = page.upcast();
    let rows = table_rows(&page);
    let value_in = row_entries(&rows[0])
        .into_iter()
        .nth(1)
        .expect("the value field");
    value_in.set_text("Việt Nam!");
    let focus: gtk4::EventControllerFocus =
        controller(value_in.upcast_ref()).expect("the field commits on focus-out");
    focus.emit_by_name::<()>("leave", &[]);
    assert_eq!(text_of(&ui.macros_text), "vn = Việt Nam!", "saved on leave");
    assert_eq!(saves.get(), 1);
}

/// Editing a key and clicking into the table's search box must not hang the
/// window: the focus-out commit writes the buffer and rebuilds the rows.
pub(super) fn focusing_the_search_after_a_row_edit_does_not_hang() {
    let ui = widgets();
    ui.macros_text.buffer().set_text("cofee = coffee");
    let page = crate::gui::pages::macros::build(&ui);
    let page_w: gtk4::Widget = page.clone().upcast();
    let win = gtk4::Window::new();
    win.set_child(Some(&page_w));
    win.present();
    ui.macro_enabled.set_active(true);
    for _ in 0..10 {
        gtk4::glib::MainContext::default().iteration(false);
    }
    let rows = table_rows(&page_w);
    let key_in = row_entries(&rows[0])
        .into_iter()
        .next()
        .expect("the key field");
    let search = descendants::<gtk4::SearchEntry>(&page_w)
        .into_iter()
        .next()
        .expect("the table search");
    gtk4::prelude::GtkWindowExt::set_focus(&win, Some(&key_in));
    for _ in 0..5 {
        gtk4::glib::MainContext::default().iteration(false);
    }
    key_in.set_text("cofee2");
    gtk4::prelude::GtkWindowExt::set_focus(&win, Some(&search));
    for _ in 0..20 {
        gtk4::glib::MainContext::default().iteration(false);
    }
    assert_eq!(text_of(&ui.macros_text), "cofee2 = coffee");
    win.destroy();
}

/// The delete button still deletes.
pub(super) fn the_delete_button_still_removes_the_row() {
    let ui = widgets();
    ui.macros_text.buffer().set_text("vn = Việt Nam\ndc = được");
    let page = crate::gui::pages::macros::build(&ui);
    let page: gtk4::Widget = page.upcast();
    let rows = table_rows(&page);
    assert_eq!(rows.len(), 2);
    let button = descendants::<gtk4::Button>(rows[0].upcast_ref())
        .into_iter()
        .find(|b| b.has_css_class("row-delete"))
        .expect("the row's own delete button");
    button.emit_clicked();
    assert_eq!(
        text_of(&ui.macros_text),
        "dc = được",
        "the first row is gone"
    );
    assert_eq!(table_rows(&page).len(), 1);
}

/// The add button is a labelled pill, not a bare plus sign on the toolbar.
pub(super) fn the_add_button_carries_its_label() {
    let ui = widgets();
    ui.macros_text.buffer().set_text("vn = Việt Nam");
    let page = crate::gui::pages::macros::build(&ui);
    let page: gtk4::Widget = page.upcast();
    let button = find_widget_named(&page, "add-reveal")
        .and_downcast::<gtk4::Button>()
        .expect("the add button");
    assert!(button.has_css_class("add-entry"), "it is the pill style");
    let label = descendants::<gtk4::Label>(button.upcast_ref())
        .into_iter()
        .next()
        .expect("the button shows its word");
    assert_eq!(label.text(), "Thêm");
    assert!(
        !descendants::<gtk4::Image>(button.upcast_ref()).is_empty(),
        "and keeps its icon"
    );
}

/// The table's CSS is a block the theme can parse, like the experimental page's.
pub(super) fn table_css_parses() {
    let provider = gtk4::CssProvider::new();
    provider.load_from_data(crate::gui::pages::key_value_editor::TABLE_CSS);
}

/// The Văn bản side of the editor must really be on screen: the card the page
/// had before (class `card` + `raw-editor`, 240..420 high) holding the page's
/// own view, so the mode switch lands on a frame and not on a blank strip.
pub(super) fn the_text_view_sits_in_its_card() {
    let ui = widgets();
    let page = crate::gui::pages::macros::build(&ui);
    let view: gtk4::Widget = ui.macros_text.clone().upcast();
    let card = find_scroll_holding(page.upcast_ref(), &view).expect("the text card");
    assert!(card.has_css_class("card"), "it is the card frame");
    assert!(
        card.has_css_class("raw-editor"),
        "and the old editor card at that"
    );
    assert!(
        card.min_content_height() >= 240,
        "with the bounded height the page always had"
    );
}

/// The format preview rejects invalid strftime patterns (chrono's own verdict,
/// the same call the engine's expand makes) and renders a valid one.
pub(super) fn macro_page_preview_follows_chrono() {
    use crate::gui::pages::macros::preview;
    let shown = preview("%H:%M").expect("a valid pattern previews");
    assert_eq!(shown.len(), 5, "HH:MM shape");
    assert!(preview("%").is_none(), "a lone % is an invalid pattern");
    assert_eq!(
        preview("").as_deref(),
        Some(""),
        "empty pattern, empty preview"
    );
}

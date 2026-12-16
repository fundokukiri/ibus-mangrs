// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! The debug page, log pane, about page and update rows.

use super::*;

/// A window the user is looking at picks up what the engine writes: the pane
/// used to need a tab switch, because the writer rewrote the newline of the
/// line above and the reader never saw the bytes that moved behind it.
pub(super) fn the_open_log_pane_picks_up_what_is_written() {
    let dir = crate::debug_log::TempLogDir::new("live-log");
    let path = dir.dir().join("debug.log");
    std::fs::write(&path, "1795619563000 ctx start uinput=1\n").expect("a log");
    let ui = widgets();
    // The page captures the log path when it is built; nothing else in this
    // binary shares the file afterwards. The guard keeps the override swap
    // off every other test's logging window: a parallel scenario's engine
    // (configs with debug_log on) would otherwise write into this file while
    // the page is being built against it.
    let guard = crate::debug_log::test_guard();
    *crate::debug_log::PATH_OVERRIDE.lock().unwrap() = Some(path.clone());
    let overlay = pages::debug::build(&ui);
    *crate::debug_log::PATH_OVERRIDE.lock().unwrap() = None;
    drop(guard);

    let win = gtk4::Window::builder()
        .default_width(1180)
        .default_height(740)
        .build();
    win.set_child(Some(&overlay));
    win.present();
    let pump = |ms: u64| {
        let end = std::time::Instant::now() + std::time::Duration::from_millis(ms);
        while std::time::Instant::now() < end {
            while gtk4::glib::MainContext::default().iteration(false) {}
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    };
    for _ in 0..300 {
        while gtk4::glib::MainContext::default().iteration(false) {}
        if win.width() > 1 && overlay.is_mapped() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    pump(700);

    // Append-only, the way the engine writes: two lines in one write, then a
    // repeat run and the line that ends it.
    {
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .expect("the log file");
        file.write_all(b"1795619563100 ctx step=7\n1795619563200 ctx step=7 rep=3\n")
            .expect("a write");
        // Enough to overflow the box, so following has to keep the newest
        // line in view.
        for i in 0..40 {
            file.write_all(format!("1795619563300 ctx fill={i}\n").as_bytes())
                .expect("a write");
        }
    }
    // The log's own scroller keeps the newest line in view: no pause unless
    // the button says so.
    let log_scroller = descendants::<gtk4::ScrolledWindow>(overlay.upcast_ref())
        .into_iter()
        .find(|sc| {
            sc.child()
                .is_some_and(|child| child.downcast_ref::<gtk4::TextView>().is_some())
        })
        .expect("the log's scroller");
    let adj = log_scroller.vadjustment();
    let buffer = descendants::<gtk4::TextView>(overlay.upcast_ref())
        .first()
        .map(|view| view.buffer())
        .expect("the log's view");
    let arrived = |buffer: &gtk4::TextBuffer| {
        buffer
            .text(&buffer.start_iter(), &buffer.end_iter(), false)
            .contains("ctx fill=39")
    };
    let at_bottom = |adj: &gtk4::Adjustment| adj.value() >= adj.upper() - adj.page_size() - 2.0;
    // The pane reads the file on its own timer, so wait for the lines and the
    // follow instead of a fixed pause: a fixed one left the view at the top on
    // a slow host (1 run in 10 on the virtual display).
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while std::time::Instant::now() < deadline && !(arrived(&buffer) && at_bottom(&adj)) {
        pump(20);
    }
    assert!(
        at_bottom(&adj),
        "the newest line is the one in view: value={} upper={} page={}",
        adj.value(),
        adj.upper(),
        adj.page_size()
    );
    let view = descendants::<gtk4::TextView>(overlay.upcast_ref());
    let text = view
        .first()
        .map(|v| {
            let buffer = v.buffer();
            buffer
                .text(&buffer.start_iter(), &buffer.end_iter(), false)
                .to_string()
        })
        .unwrap_or_default();
    assert!(text.contains("ctx step=7"), "the line arrived: {text}");
    assert!(text.contains("ctx step=7 rep=3"), "its count too: {text}");
    assert!(
        text.lines().all(|line| line.contains("ctx ")),
        "no fragment lines: {text}"
    );
    win.close();
}

/// The about page keeps its links outside and the detail dialog holds only
/// what the page cannot: the author and the homepage. The version label is the
/// page's, the icon name is the one install.sh ships (`mangrs`).
pub(super) fn the_about_page_and_its_detail_dialog_split_the_facts() {
    let page = pages::about::build();
    let titles: Vec<String> = descendants::<adw::ActionRow>(page.upcast_ref())
        .into_iter()
        .map(|row| row.title().to_string())
        .collect();
    let expected = [
        "Mã nguồn GitHub",
        "Giấy phép",
        "Ghi công",
        "Báo cáo lỗi",
        "Giới thiệu chi tiết",
    ];
    assert_eq!(titles, expected, "the rows, in this order");
    for home in ["Tác giả", "Trang chủ"] {
        assert!(
            !titles.iter().any(|title| title == home),
            "{home} belongs to the dialog"
        );
    }
    let credits = descendants::<adw::ActionRow>(page.upcast_ref())
        .into_iter()
        .find(|row| row.title() == "Ghi công")
        .expect("the credit row");
    let credits_text = credits.subtitle().unwrap_or_default().to_string();
    assert_eq!(credits_text.lines().count(), 4, "one line per project");
    assert!(credits_text.contains("Dao Trong Nguyen"), "{credits_text}");
    assert!(credits_text.contains("fcitx5-lotus"), "{credits_text}");
    let version = descendants::<gtk4::Label>(page.upcast_ref())
        .into_iter()
        .find(|label| label.has_css_class("about-version"))
        .expect("the version label");
    assert_eq!(
        version.text(),
        format!("Phiên bản {}", env!("CARGO_PKG_VERSION"))
    );

    let dialog = pages::about::detail_dialog();
    assert_eq!(dialog.application_icon(), "mangrs", "the installed icon");
    assert_eq!(
        dialog.website(),
        "https://mangrs.fundoku.io.vn",
        "the homepage, not the repository"
    );
    assert!(
        dialog.version().is_empty(),
        "the version lives on the page now"
    );
    assert!(
        dialog.issue_url().is_empty(),
        "the issue tracker lives on the page now"
    );
    let developers: Vec<String> = dialog.developers().iter().map(|d| d.to_string()).collect();
    assert_eq!(developers.len(), 1, "one line, not two");
    assert!(developers[0].contains("fundoku.io.vn"), "{developers:?}");
}

pub(super) fn the_debug_page_shows_the_log_the_two_tabs_and_the_facts() {
    let ui = widgets();
    let overlay = pages::debug::build(&ui);
    // One kind dropdown beside the search box.
    let menus = descendants::<gtk4::DropDown>(overlay.upcast_ref());
    assert_eq!(menus.len(), 1, "one kind dropdown");
    let kinds = &menus[0];
    assert_eq!(
        kinds.model().map(|m| m.n_items()),
        Some(6),
        "every kind and the rest"
    );
    assert_eq!(kinds.selected(), 0, "every kind is the default");
    let row = kinds.parent().expect("the toolbar holding the dropdown");
    let mut siblings = Vec::new();
    let mut child = row.first_child();
    while let Some(widget) = child {
        siblings.push(widget.type_().name().to_string());
        child = widget.next_sibling();
    }
    let at = |name: &str| siblings.iter().position(|kind| kind == name);
    let menu_at = at("GtkDropDown").expect("the dropdown");
    assert!(
        at("GtkSearchEntry").is_some_and(|box_| box_ < menu_at),
        "the dropdown sits to the right of the search box: {siblings:?}"
    );
    // The pause toggle carries an icon, not a word, and the clear button keeps
    // the far edge.
    let pause = descendants::<gtk4::ToggleButton>(overlay.upcast_ref())
        .into_iter()
        .find(|btn| btn.icon_name().is_some_and(|icon| icon.contains("pause")))
        .expect("the log pause toggle");
    assert!(!pause.is_active(), "the engine writes by default");
    assert!(
        pause.tooltip_text().is_some_and(|tip| !tip.is_empty()),
        "an icon-only button needs a tooltip"
    );
    assert!(
        at("GtkToggleButton").is_some_and(|toggle| toggle > menu_at),
        "the buttons stay right of the filter: {siblings:?}"
    );
    assert!(
        descendants::<gtk4::ToggleButton>(overlay.upcast_ref())
            .iter()
            .all(|btn| btn.label().is_none()),
        "no labelled toggle is left"
    );
    // Two tabs over one column of groups, with the checks on the facts tab in
    // reading order. The insert and file groups carry no header: their rows say
    // what they are, and a title over them only repeated it.
    let titles: Vec<String> = descendants::<adw::PreferencesGroup>(overlay.upcast_ref())
        .into_iter()
        .map(|group| group.title().to_string())
        .collect();
    for banner in ["Cách chèn", "Tệp"] {
        assert!(
            !titles.iter().any(|title| title == banner),
            "{banner} still heads a group: {titles:?}"
        );
    }
    // The rows are still there: the headers went, the content did not.
    let rows: Vec<String> = descendants::<adw::ActionRow>(overlay.upcast_ref())
        .into_iter()
        .map(|row| row.title().to_string())
        .collect();
    let model_row = crate::gui::text::t("misc.debug_model_title", "Model gợi ý từ");
    assert!(
        rows.iter().any(|row| row == &model_row),
        "{model_row} vanished with its header: {rows:?}"
    );
    assert!(
        titles.iter().any(|title| title == "Kiểm tra nhanh"),
        "the check group keeps its header: {titles:?}"
    );
    // Both columns must start at the same height, so neither of their first
    // groups may carry a header: a title sits above the card and pushes that
    // card down.
    let columns = descendants::<gtk4::Box>(overlay.upcast_ref())
        .into_iter()
        .find(|box_| box_.is_homogeneous() && box_.orientation() == Orientation::Horizontal)
        .expect("the two columns");
    for (side, column) in [
        ("left", columns.first_child()),
        ("right", columns.last_child()),
    ] {
        let first = column
            .and_then(|c| c.first_child())
            .and_then(|c| c.downcast::<adw::PreferencesGroup>().ok())
            .unwrap_or_else(|| panic!("{side} column starts with a group"));
        assert_eq!(
            first.title(),
            "",
            "the {side} column starts under a header, which misaligns the two cards"
        );
    }
    let mut order = titles.iter();
    let mut last = 0;
    for expected in ["Kiểm tra nhanh"] {
        let at = order
            .by_ref()
            .position(|title| title == expected)
            .map(|step| last + step)
            .unwrap_or_else(|| panic!("{expected} is out of order in {titles:?}"));
        last = at;
    }
    // The facts tab is two equal columns, the log tab is one.
    let columns = descendants::<gtk4::Box>(overlay.upcast_ref())
        .into_iter()
        .find(|box_| box_.is_homogeneous())
        .expect("the two-column box");
    assert_eq!(columns.orientation(), Orientation::Horizontal);
    assert!(
        descendants::<adw::StatusPage>(overlay.upcast_ref()).len() == 1,
        "an empty log says so instead of showing a blank pane"
    );
    // The download button belongs to a model that is missing: with the file in
    // place it would read as "update me" while fetching the same version.
    let model_title = crate::gui::text::t("misc.debug_model_title", "Model gợi ý từ");
    let model_row = |overlay: &adw::ToastOverlay| {
        descendants::<adw::ActionRow>(overlay.upcast_ref())
            .into_iter()
            .find(|row| row.title() == model_title)
            .expect("the model row")
    };
    let has_button =
        |row: &adw::ActionRow| !descendants::<gtk4::Button>(row.upcast_ref()).is_empty();
    assert!(
        has_button(&model_row(&overlay)),
        "no model installed, so the row offers the download"
    );
    // Install one (a stand-in file: only its presence is read here) and rebuild.
    let config = std::path::PathBuf::from(std::env::var("XDG_CONFIG_HOME").expect("sandbox"));
    let model_dir = config.join("ibus-mangrs").join("model");
    std::fs::create_dir_all(&model_dir).unwrap();
    let stand_in = model_dir.join("mangrs-ngram-v1.1.bin");
    std::fs::write(&stand_in, b"x").unwrap();
    let installed = pages::debug::build(&ui);
    let row = model_row(&installed);
    assert!(
        !has_button(&row),
        "an installed model keeps its row but offers no download"
    );
    std::fs::remove_file(&stand_in).unwrap();
}

/// The general tab's last row is the only on-demand check: the sidebar badge
/// appears a day late by design, so the window needs one place that asks now.
pub(super) fn the_general_tab_offers_an_update_check() {
    let ui = widgets();
    let page = pages::typing::build(&ui);
    let title = crate::gui::text::t("update.check_title", "Kiểm tra phiên bản mới");
    let row = descendants::<adw::ActionRow>(page.upcast_ref())
        .into_iter()
        .find(|row| row.title() == title)
        .expect("the check row");
    assert!(
        row.subtitle().is_some_and(|text| !text.is_empty()),
        "the row says what it asks and where"
    );
    let button = descendants::<gtk4::Button>(row.upcast_ref())
        .into_iter()
        .next()
        .expect("the check button");
    assert_eq!(
        button.label().unwrap_or_default(),
        crate::gui::text::t("update.check_button", "Kiểm tra ngay")
    );
    assert!(
        button.tooltip_text().is_some(),
        "the button explains itself"
    );
    assert!(button.is_sensitive());
    assert!(
        !button.has_css_class("flat") && !button.has_css_class("suggested-action"),
        "the button wears the window's own button background, not an accent colour"
    );
}

/// An empty pane shows the status page, which unmaps the text view. Gating the
/// poll on the view therefore stopped it: after "Xoá log" the first line the
/// engine wrote never arrived, and a filter that matched nothing could never
/// fill again.
pub(super) fn the_empty_log_pane_keeps_polling_for_new_lines() {
    let dir = crate::debug_log::TempLogDir::new("empty-log-poll");
    let path = dir.dir().join("debug.log");
    std::fs::write(&path, "").expect("an empty log");
    let ui = widgets();
    // The same guard as the live-log scenario: the override swap must not
    // race a parallel test's logging window.
    let guard = crate::debug_log::test_guard();
    *crate::debug_log::PATH_OVERRIDE.lock().unwrap() = Some(path.clone());
    let overlay = pages::debug::build(&ui);
    *crate::debug_log::PATH_OVERRIDE.lock().unwrap() = None;
    drop(guard);

    let win = gtk4::Window::builder()
        .default_width(1180)
        .default_height(740)
        .build();
    win.set_child(Some(&overlay));
    win.present();
    let pump = |ms: u64| {
        let end = std::time::Instant::now() + std::time::Duration::from_millis(ms);
        while std::time::Instant::now() < end {
            while gtk4::glib::MainContext::default().iteration(false) {}
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    };
    for _ in 0..300 {
        while gtk4::glib::MainContext::default().iteration(false) {}
        if win.width() > 1 && overlay.is_mapped() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    pump(600);
    {
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .expect("the log file");
        file.write_all(b"1795619563000 ctx appeared=1\n")
            .expect("a write");
    }
    // One poll every 400 ms: two of them, plus room for the redraw.
    pump(1100);
    let text = descendants::<gtk4::TextView>(overlay.upcast_ref())
        .first()
        .map(|view| {
            let buffer = view.buffer();
            buffer
                .text(&buffer.start_iter(), &buffer.end_iter(), false)
                .to_string()
        })
        .unwrap_or_default();
    assert!(
        text.contains("appeared=1"),
        "the first line after an empty pane reaches it: {text:?}"
    );
    win.close();
}

/// The pause toggle and the report's eye write `config.toml` themselves, so
/// the live-reload poll sees a fresh mtime half a second later and refreshes
/// every row — which rebuilt the mode dropdown's model by installing a new
/// one. That `set_model` on a realised row crashes inside GTK 4.24
/// (`gtk_list_view_set_model` unparents an item it no longer owns) and took
/// the whole window down while the user was only pausing a log. The model is
/// refilled in place now; this walks the exact path a click takes.
pub(super) fn the_debug_toggles_survive_the_live_reload() {
    let app = adw::Application::builder()
        .application_id("org.freedesktop.IBus.mangrs.test-live-reload")
        .build();
    Config {
        debug_log: true,
        ..Config::default()
    }
    .save()
    .expect("debug on");
    let win = crate::gui::content::build(&app, Some("debugging"));
    win.present();
    // The poller runs on a 500 ms timeout, so the test has to let the loop
    // turn: emitting the signal alone never reaches the reload.
    let pump = |ms: u64| {
        let end = std::time::Instant::now() + std::time::Duration::from_millis(ms);
        while std::time::Instant::now() < end {
            while gtk4::glib::MainContext::default().iteration(false) {}
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    };
    pump(200);
    let toggles = descendants::<gtk4::ToggleButton>(win.upcast_ref());
    let pause = toggles
        .iter()
        .find(|btn| btn.icon_name().is_some_and(|icon| icon.contains("pause")))
        .expect("the log pause toggle")
        .clone();
    pause.emit_clicked();
    pump(1200);
    pause.emit_clicked();
    pump(1200);
    assert!(
        !pause.is_active(),
        "the toggle keeps the state it was given"
    );
    assert!(
        pause
            .icon_name()
            .is_some_and(|icon| icon.contains("media-playback-pause")),
        "a running log offers the pause sign again"
    );
    let eye = toggles
        .iter()
        .find(|btn| btn.icon_name().is_some_and(|icon| icon.contains("view-")))
        .expect("the report eye")
        .clone();
    let before = eye.is_active();
    eye.emit_clicked();
    pump(1200);
    eye.emit_clicked();
    pump(1200);
    assert_eq!(eye.is_active(), before, "the eye follows its own click");
    // The reload rebuilt both mode dropdowns: they still list every mode.
    let lists: Vec<u32> = descendants::<adw::ComboRow>(win.upcast_ref())
        .into_iter()
        .filter_map(|row| row.model().map(|model| model.n_items()))
        .collect();
    assert!(
        lists
            .iter()
            .any(|count| *count as usize == ModeConfig::ALL.len()),
        "the mode dropdown kept its choices: {lists:?}"
    );
    win.close();
    Config::default().save().expect("config back off");
}

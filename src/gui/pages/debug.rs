// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Page "Gỡ lỗi": one screen of tools that only exist while debug mode is on.
//! One centred column of preference groups, the shape every other tab has: the
//! status card, the log it writes, the box that makes it write, then the facts
//! a maintainer asks for and the two actions that end a report. The page is a
//! plain vertical scroller — no column has to be stacked or sized by hand.
//!
//! The switch that turns the log on stays in "Cài đặt nâng cao": this page is
//! the consequence of that switch, not a second place to set it.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use super::*;
use crate::gui::debug_report::{
    adaptive_from_log, backend_from_log, backend_why_from_log, sections, Facts, Section,
};
use crate::gui::engine_probe;
use crate::gui::latency::{self, SPARK};
use crate::gui::log_decode::{composing, mask_private, parse, Kind, Line};
use crate::gui::log_tail::{size_label, tail, Reader, TAIL_BYTES};

/// Lines the viewer keeps. Beyond this the file is history, and holding more
/// only makes the page heavy.
const VIEW_LINES: usize = 5_000;

/// The lines the copied report carries.
const REPORT_LINES: usize = 100;

/// The column stops growing here and centres itself, like every other tab: a
/// settings page reads best at one comfortable measure, and the log is wide
/// enough at 640 px for a timestamp, a kind and a sentence.
const PAGE_MAX_WIDTH: i32 = 640;

/// Under this width the facts tab folds back into one column. In sp, so a
/// scaled desktop folds at the same physical width.
const FACTS_ONE_COLUMN_SP: i32 = 720;

/// The log pane's own height. Fixed, not a share of the window: the log is one
/// group among six, and a pane that grows with the window pushes the rows the
/// reader came for past the fold.
const LOG_HEIGHT: i32 = 260;

/// The log kinds the filter dropdown offers, in the order it lists them: every
/// kind first, then the rest in the decoder's order, so no line is out of
/// reach. A line that fits none of them shows only under "Tất cả các loại".
const FILTERS: [Option<Kind>; 6] = [
    None,
    Some(Kind::Key),
    Some(Kind::Insert),
    Some(Kind::Delete),
    Some(Kind::Flush),
    Some(Kind::Error),
];

/// Tallest bar of the header's sparkline, in pixels.
const SPARK_HEIGHT: i32 = 18;

/// The facts that read another process, kept together so one worker thread
/// updates them all.
#[derive(Clone, Default)]
struct Slow {
    engine: Option<engine_probe::EngineStatus>,
    extension: ExtensionState,
    machine: crate::gui::machine::Machine,
}

pub(crate) fn build(ui: &Rc<Ui>) -> adw::ToastOverlay {
    let path = crate::debug_log::log_path();
    let toast_overlay = adw::ToastOverlay::new();
    {
        let provider = gtk4::CssProvider::new();
        provider.load_from_data(super::debug_tools::TOOLS_CSS);
        if let Some(display) = gtk4::gdk::Display::default() {
            gtk4::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }
    }

    // The log reader (it only reads what was appended), the decoded lines, and
    // which filter they were drawn under.
    let reader = Rc::new(RefCell::new(Reader::new(path.clone(), VIEW_LINES)));
    // The decoded log, kept between polls: re-decoding five thousand lines a
    // second cost about 9 ms, and redrawing all of them about 105 ms.
    let parsed: Rc<RefCell<Vec<Line>>> = Rc::new(RefCell::new(Vec::new()));
    // How many of the shown lines are already in the buffer, and under which
    // filter they were drawn.
    let drawn_seq = Rc::new(Cell::new(0u64));
    let drawn_key: Rc<RefCell<(Option<Kind>, String)>> =
        Rc::new(RefCell::new((None, String::new())));
    let kind_filter: Rc<RefCell<Option<Kind>>> = Rc::new(RefCell::new(None));
    let query: Rc<RefCell<String>> = Rc::new(RefCell::new(String::new()));

    // --- Status card ------------------------------------------------------
    let head_tile = gtk4::Image::from_icon_name("utilities-system-monitor-symbolic");
    head_tile.add_css_class("diag-head-icon");
    let tile_holder = gtk4::Box::new(Orientation::Horizontal, 0);
    tile_holder.set_valign(gtk4::Align::Center);
    tile_holder.append(&head_tile);
    let state = gtk4::Label::new(None);
    state.add_css_class("heading");
    state.set_xalign(0.0);
    let detail = gtk4::Label::new(None);
    detail.add_css_class("caption");
    detail.add_css_class("dim-label");
    detail.set_xalign(0.0);
    detail.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    let state_text = gtk4::Box::new(Orientation::Vertical, 1);
    state_text.set_valign(gtk4::Align::Center);
    state_text.set_hexpand(true);
    state_text.append(&state);
    state_text.append(&detail);

    let latency_caption = gtk4::Label::new(Some(&t("misc.metric_pair", "Trễ TB / tối đa")));
    latency_caption.add_css_class("caption");
    latency_caption.add_css_class("dim-label");
    latency_caption.set_xalign(1.0);
    let latency_value = gtk4::Label::new(None);
    latency_value.add_css_class("monospace");
    latency_value.add_css_class("diag-value");
    latency_value.set_xalign(1.0);
    let latency_text = gtk4::Box::new(Orientation::Vertical, 1);
    latency_text.append(&latency_caption);
    latency_text.append(&latency_value);
    // Eight bars, oldest first: only the engine's own log says how long a
    // keystroke took, so this is a picture of the same numbers beside it.
    let spark = gtk4::Box::new(Orientation::Horizontal, 2);
    spark.set_valign(gtk4::Align::End);
    let mut bars = Vec::with_capacity(SPARK);
    for _ in 0..SPARK {
        let bar = gtk4::Box::new(Orientation::Vertical, 0);
        bar.add_css_class("diag-bar");
        bar.set_valign(gtk4::Align::End);
        bar.set_size_request(4, 2);
        spark.append(&bar);
        bars.push(bar);
    }
    spark.set_visible(false);
    let latency_box = gtk4::Box::new(Orientation::Horizontal, 10);
    latency_box.set_valign(gtk4::Align::Center);
    latency_box.append(&latency_text);
    latency_box.append(&spark);

    let head = gtk4::Box::new(Orientation::Horizontal, 12);
    head.add_css_class("card");
    head.add_css_class("diag-card");
    head.append(&tile_holder);
    head.append(&state_text);
    head.append(&latency_box);
    // The one action the status card can offer, in the corner where a window
    // puts its own controls: restarting IBus is about the engine this card
    // reports on, not about the log under it.
    let restart_btn = icon_button(
        "view-refresh-symbolic",
        &t("misc.restart_button", "Khởi động lại IBus"),
    );
    restart_btn.add_css_class("flat");
    restart_btn.add_css_class("circular");
    restart_btn.set_valign(gtk4::Align::Center);
    restart_btn.set_tooltip_text(Some(&t(
        "tips.restart_engine",
        "Khởi động lại IBus, bộ gõ sẽ ngắt trong giây lát ở mọi ứng dụng.",
    )));
    head.append(&restart_btn);

    // --- The log card -----------------------------------------------------
    let filter_entry = gtk4::SearchEntry::new();
    filter_entry.set_placeholder_text(Some(&t("misc.debug_filter_placeholder", "Lọc dòng")));
    // The filter takes whatever space the kind list and the two buttons leave:
    // an entry sized to its own text leaves a dead gap in the middle of the
    // bar, and a log line is long.
    filter_entry.set_hexpand(true);
    filter_entry.set_tooltip_text(Some(&t(
        "tips.debug_filter",
        "Gõ một phần của dòng để lọc, không phân biệt hoa thường.",
    )));
    let clear_btn = icon_button(
        "user-trash-symbolic",
        &t("misc.debug_clear_log", "Xoá nhật ký"),
    );
    let toolbar = gtk4::Box::new(Orientation::Horizontal, 8);
    toolbar.set_margin_top(10);
    toolbar.set_margin_start(10);
    toolbar.set_margin_end(10);
    toolbar.set_margin_bottom(8);

    // A dropdown beside the search box: six chips of bare nouns took the
    // page's minimum width and still said too little, and the search box was
    // the one place a reader looks for "show me only these".
    let kind_labels: Vec<String> = FILTERS
        .iter()
        .map(|kind| match kind {
            Some(kind) => kind_label(*kind),
            None => t("misc.chip_all", "Tất cả các loại"),
        })
        .collect();
    let kind_names: Vec<&str> = kind_labels.iter().map(String::as_str).collect();
    let kind_choice = gtk4::DropDown::from_strings(&kind_names);
    ellipsize_dropdown(&kind_choice);
    kind_choice.set_valign(gtk4::Align::Center);
    kind_choice.set_tooltip_text(Some(&t(
        "tips.debug_kind",
        "Chỉ hiện một loại dòng. Dòng không thuộc loại nào chỉ hiện khi chọn Tất cả các loại.",
    )));
    toolbar.append(&kind_choice);
    toolbar.append(&filter_entry);

    // Stops the ENGINE writing, not the pane: whoever is chasing a bug keeps
    // the lines already collected, and the file stops growing (or can be
    // cleared without the next keystroke filling it again). A button with a
    // word on it, not a switch: this is an action on the log, and while it is
    // on the page has to look like it is doing something unusual.
    let log_pause = gtk4::ToggleButton::new();
    log_pause.set_active(crate::config::Config::load().debug_log_paused);
    log_pause.set_valign(gtk4::Align::Center);
    refresh_pause_button(&log_pause);
    toolbar.append(&log_pause);

    clear_btn.set_valign(gtk4::Align::Center);
    toolbar.append(&clear_btn);

    let view = gtk4::TextView::new();
    view.set_editable(false);
    view.set_cursor_visible(false);
    view.set_monospace(true);
    // Wrapped, not clipped: a line cut mid-word at the pane's edge reads as a
    // broken window, and that value is what the reader opened the page for.
    view.set_wrap_mode(gtk4::WrapMode::WordChar);
    view.add_css_class("log-view");
    view.set_left_margin(6);
    view.set_right_margin(6);
    view.set_top_margin(2);
    view.set_bottom_margin(2);
    make_tags(&view.buffer(), &view);
    let scroller = gtk4::ScrolledWindow::builder()
        .min_content_height(110)
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .vexpand(true)
        .child(&view)
        .build();
    scroller.set_margin_bottom(8);
    scroller.set_margin_start(4);
    scroller.set_margin_end(4);

    // Nothing to show is a state of its own: a blank pane reads as a broken
    // page, and a paused one has to say so.
    let empty = adw::StatusPage::builder()
        .icon_name("utilities-terminal-symbolic")
        .title(t("misc.debug_empty_title", "Chưa có log"))
        .build();
    empty.set_vexpand(true);
    let stack = gtk4::Stack::new();
    stack.set_vexpand(true);
    stack.add_named(&scroller, Some("log"));
    stack.add_named(&empty, Some("empty"));

    // The whole log — search, filter, lines — sits in one frame, and that frame
    // is the rounded pane the page used before it was rebuilt, not an Adwaita
    // card: a card here read as a settings card with a terminal dropped in it.
    let log_pane = gtk4::Box::new(Orientation::Vertical, 0);
    log_pane.add_css_class("log-pane");
    log_pane.add_css_class("diag-log");
    log_pane.set_height_request(LOG_HEIGHT);
    log_pane.set_vexpand(true);
    log_pane.append(&toolbar);

    // --- The facts the rows and the report read ---------------------------
    // Two of them come from other processes (`ibus engine`, `gsettings get`)
    // and take tens of milliseconds each: they are read on a worker thread, so
    // none of that ever blocks a keystroke. The rows read the last answer.
    // Start empty: the first probe runs on the worker below. Building the
    // window used to spawn ibus/gsettings/gnome-shell synchronously here
    // (measured: two hung 10-second helpers turned one build from
    // 389 ms into 20.4 s); the rows read unknown until the worker answers.
    let slow = Arc::new(Mutex::new(Slow::default()));
    let busy = Arc::new(AtomicBool::new(false));
    let read_slow: Rc<dyn Fn() -> Slow> = {
        let slow = Arc::clone(&slow);
        Rc::new(move || {
            slow.lock()
                .map(|slot| slot.clone())
                .unwrap_or_else(|poisoned| poisoned.into_inner().clone())
        })
    };
    // A worker only fills the slot; the page redraws when the number moves, so
    // a probe that finishes a moment after the request still reaches the rows
    // instead of waiting for the next keystroke.
    let slow_seq = Arc::new(AtomicU64::new(0));
    let refresh_slow: Rc<dyn Fn()> = {
        let slow = Arc::clone(&slow);
        let busy = Arc::clone(&busy);
        let slow_seq = Arc::clone(&slow_seq);
        Rc::new(move || {
            if busy.swap(true, Ordering::Relaxed) {
                return;
            }
            let slot = Arc::clone(&slow);
            let busy = Arc::clone(&busy);
            let slow_seq = Arc::clone(&slow_seq);
            std::thread::spawn(move || {
                let fresh = Slow {
                    engine: engine_probe::probe(),
                    extension: extension_state(),
                    // Read once: what the machine is does not change while
                    // the page is open — collect only when the slot still
                    // holds the empty startup value.
                    machine: {
                        let cached = match slot.lock() {
                            Ok(held) => held.machine.clone(),
                            Err(poisoned) => poisoned.into_inner().machine.clone(),
                        };
                        if cached.os.is_empty() {
                            crate::gui::machine::collect()
                        } else {
                            cached
                        }
                    },
                };
                if let Ok(mut held) = slot.lock() {
                    *held = fresh;
                }
                slow_seq.fetch_add(1, Ordering::Relaxed);
                busy.store(false, Ordering::Relaxed);
            });
        })
    };

    // One read, two answers: the rows the page draws and the five checks it
    // reports. Keeping them in one closure is what stops the screen and the
    // copied report from disagreeing.
    let gather: Rc<dyn Fn() -> (Vec<Section>, Vec<super::debug_checks::Check>)> = {
        let ui = ui.clone();
        let path = path.clone();
        let reader = Rc::clone(&reader);
        let read_slow = Rc::clone(&read_slow);
        Rc::new(move || {
            let config = ui.read();
            let Slow {
                engine,
                extension,
                machine,
            } = read_slow();
            let (key, fallback) = extension_row_for(extension).subtitle;
            let log_lines = reader.borrow().recent(200);
            let backend = backend_from_log(&log_lines);
            let backend_why = backend_why_from_log(&log_lines);
            let adaptive = adaptive_from_log(&log_lines);
            let config_path = Config::path();
            let facts = Facts {
                preferred: config.preferred_backend,
                mode: config.mode,
                extension: (key, fallback, extension == ExtensionState::Running),
                config_path: config_path.as_deref(),
                log_path: path.as_deref(),
                engine: engine.as_ref(),
                backend: backend.as_deref(),
                backend_why: backend_why.as_deref(),
                adaptive: adaptive.as_deref(),
                machine: &machine,
            };
            let sections = sections(&facts);
            (sections, super::debug_checks::checks(&facts))
        })
    };
    let facts: Rc<dyn Fn() -> Vec<Section>> = {
        let gather = Rc::clone(&gather);
        Rc::new(move || gather().0)
    };
    let checks_now: Rc<dyn Fn() -> Vec<super::debug_checks::Check>> = {
        let gather = Rc::clone(&gather);
        Rc::new(move || gather().1)
    };

    // --- Groups ------------------------------------------------------------
    // One column of Adwaita preference groups, in the order the page is read:
    // what the engine is doing, the log it is writing, the box that makes it
    // write, then the facts a maintainer asks for, then what to do next.
    let tools = super::debug_tools::build(ui, &toast_overlay, Rc::clone(&facts));
    // The builder also lays out a grid of fact tiles; the preference groups
    // below show the same facts as rows, so the grid stays unparented until the
    // two are reconciled.
    let _old_tiles = tools.body.clone();

    // The eye decides what the copied report carries, not what the screen
    // shows: it sits beside the button that copies the report, one gesture
    // away from the clipboard.
    let hide_row = gtk4::ToggleButton::new();
    hide_row.set_active(crate::config::Config::load().debug_hide_text);
    hide_row.add_css_class("circular");
    hide_row.set_valign(gtk4::Align::Center);
    refresh_hide_button(&hide_row);

    let copy_btn = icon_button(
        "edit-copy-symbolic",
        &t("misc.debug_copy_report", "Sao chép báo cáo"),
    );
    copy_btn.set_tooltip_text(Some(&t(
        "tips.debug_copy_report",
        "Sao chép báo cáo chẩn đoán để gửi kèm báo lỗi.",
    )));
    copy_btn.add_css_class("suggested-action");
    copy_btn.set_valign(gtk4::Align::Center);
    let copy_box = gtk4::Box::new(Orientation::Horizontal, 6);
    copy_box.add_css_class("log-actions");
    copy_box.set_halign(gtk4::Align::End);
    copy_box.set_valign(gtk4::Align::End);
    copy_box.set_margin_end(12);
    copy_box.set_margin_bottom(12);
    copy_box.append(&hide_row);
    copy_box.append(&copy_btn);
    let log_overlay = gtk4::Overlay::new();
    log_overlay.set_child(Some(&stack));
    log_overlay.add_overlay(&copy_box);
    log_pane.append(&log_overlay);

    // Untitled: the box below the log needs no heading to say what it is, and
    // a title over four rows of one entry reads heavier than the entry itself.
    let try_group = adw::PreferencesGroup::new();
    try_group.add(&tools.try_box);

    // Untitled: the tab above it carries the name, and the same words twice in
    // a row read as a mistake.
    let log_group = adw::PreferencesGroup::new();
    log_group.add(&log_pane);

    // One report, two doors to it: the button under the typing test and the
    // link on the check group's header both call this.
    let copy_report: Rc<dyn Fn()> = {
        let ui = ui.clone();
        let overlay = toast_overlay.clone();
        let path = path.clone();
        let hide = hide_row.clone();
        let gather = Rc::clone(&gather);
        Rc::new(move || {
            let hiding = hide.is_active();
            let last = report_log_lines(path.as_deref(), hiding);
            let mut config = config_lines(&ui);
            config.extend(macro_lines(hiding));
            let (sections, checks) = gather();
            let text = format!(
                "{}{}",
                super::debug_checks::report_lines(&checks),
                crate::gui::debug_report::report(&sections, &config, &last)
            );
            overlay.clipboard().set_text(&text);
            ui.fire_toast(&overlay, &t("debug_report.copied", "Đã sao chép báo cáo"));
        })
    };
    let checks_host = gtk4::Box::new(Orientation::Vertical, 0);
    let system_group = adw::PreferencesGroup::new();
    let right_group = adw::PreferencesGroup::new();
    let system_rows: Rc<RefCell<Vec<adw::ActionRow>>> = Rc::new(RefCell::new(Vec::new()));
    let insert_rows: Rc<RefCell<Vec<adw::ActionRow>>> = Rc::new(RefCell::new(Vec::new()));
    let files_rows: Rc<RefCell<Vec<adw::ActionRow>>> = Rc::new(RefCell::new(Vec::new()));

    // The three fact groups are rebuilt in place on every refresh: a value can
    // change (the extension starts answering, the backend appears in the log)
    // and a row can appear (the adaptive wait) or vanish with it.
    let refresh_rows: Rc<dyn Fn()> = {
        let facts = Rc::clone(&facts);
        let checks_now = Rc::clone(&checks_now);
        let checks_host = checks_host.clone();
        let system_group = system_group.clone();
        let right_group = right_group.clone();
        let system_rows = Rc::clone(&system_rows);
        let insert_rows = Rc::clone(&insert_rows);
        let files_rows = Rc::clone(&files_rows);
        let overlay = toast_overlay.clone();
        Rc::new(move || {
            while let Some(child) = checks_host.first_child() {
                checks_host.remove(&child);
            }
            checks_host.append(&super::debug_checks::group(&checks_now()));
            let all = facts();
            // The engine's name and version ride in the status card above; a
            // second copy in the list would be the same fact twice.
            fill_facts(
                &system_group,
                all.first(),
                &["engine", "extension"],
                &system_rows,
            );
            for row in insert_rows.borrow_mut().drain(..) {
                right_group.remove(&row);
            }
            for row in files_rows.borrow_mut().drain(..) {
                right_group.remove(&row);
            }
            fill_facts(&right_group, all.get(1), &["backend", "mode"], &insert_rows);
            fill_files(&right_group, all.get(2), &files_rows, &overlay);
        })
    };
    refresh_rows();
    let refresh_all: Rc<dyn Fn()> = {
        let tools_refresh = Rc::clone(&tools.refresh);
        let rows = Rc::clone(&refresh_rows);
        Rc::new(move || {
            tools_refresh();
            rows();
        })
    };

    // --- The page ---------------------------------------------------------
    let page = gtk4::Box::new(Orientation::Vertical, 18);
    page.add_css_class("diag-page");
    // The same breathing room every other tab gets: their preferences page
    // centres a column and keeps it off the window edges, and a page that runs
    // edge to edge reads as a different application.
    page.set_margin_top(14);
    page.set_margin_bottom(18);
    page.set_margin_start(18);
    page.set_margin_end(18);
    page.set_valign(gtk4::Align::Fill);
    // Two views of one page: what the engine is writing right now, and what
    // this machine is. Both are answers to "why is it typing like that", but
    // nobody reads them at the same time.
    let log_page = gtk4::Box::new(Orientation::Vertical, 18);
    log_page.set_vexpand(true);
    log_group.set_vexpand(true);
    log_page.append(&log_group);
    let copy_hint = gtk4::Label::new(Some(&t(
        "misc.debug_copy_hint",
        "Báo lỗi? Nhấn nút sao chép ở góc dưới phải.",
    )));
    copy_hint.add_css_class("caption");
    copy_hint.add_css_class("dim-label");
    copy_hint.set_xalign(1.0);
    copy_hint.set_margin_end(6);
    copy_hint.set_margin_top(-8);
    log_page.append(&copy_hint);
    log_page.append(&try_group);
    let facts_page = gtk4::Box::new(Orientation::Vertical, 12);
    facts_page.append(&checks_host);
    // Two columns of equal width, both top-aligned: the system facts on the
    // left, the insertion path with the two files under it on the right.
    let left_column = gtk4::Box::new(Orientation::Vertical, 0);
    left_column.set_valign(gtk4::Align::Start);
    left_column.append(&system_group);
    let right_column = gtk4::Box::new(Orientation::Vertical, 10);
    right_column.set_valign(gtk4::Align::Start);
    right_column.append(&right_group);
    let columns = gtk4::Box::new(Orientation::Horizontal, 10);
    columns.set_homogeneous(true);
    columns.set_valign(gtk4::Align::Fill);
    // Both columns share one height so the tab never ends with one side
    // hanging lower than the other.
    let column_sizes = gtk4::SizeGroup::new(gtk4::SizeGroupMode::Vertical);
    column_sizes.add_widget(&left_column);
    column_sizes.add_widget(&right_column);
    columns.append(&left_column);
    columns.append(&right_column);
    facts_page.append(&columns);
    // One column again below 720 sp, in the reading order: system, insertion,
    // files. A breakpoint rather than a width handler, so the fold goes
    // through libadwaita's own condition machinery.
    {
        let columns = columns.clone();
        let installed = Rc::new(Cell::new(false));
        facts_page.connect_map(move |page| {
            if installed.replace(true) {
                return;
            }
            let Some(window) = page.root().and_downcast::<adw::Window>() else {
                return;
            };
            let Ok(condition) =
                adw::BreakpointCondition::parse(&format!("max-width: {FACTS_ONE_COLUMN_SP}sp"))
            else {
                return;
            };
            let breakpoint = adw::Breakpoint::new(condition);
            breakpoint.add_setter(
                &columns,
                "orientation",
                Some(&gtk4::Orientation::Vertical.to_value()),
            );
            window.add_breakpoint(breakpoint);
        });
    }
    let views = gtk4::Stack::new();
    views.set_vexpand(true);
    views.set_transition_type(gtk4::StackTransitionType::Crossfade);
    // Each tab keeps its own height: a stack is homogeneous by default, so the
    // long facts tab was stretching the log tab to match it.
    views.set_vhomogeneous(false);
    views.add_titled(
        &centred(&log_page, PAGE_MAX_WIDTH),
        Some("log"),
        &t("misc.tab_log", "Nhật ký"),
    );
    views.add_titled(
        &centred(&facts_page, PAGE_MAX_WIDTH),
        Some("facts"),
        &t("misc.tab_system", "Thông tin hệ thống"),
    );
    let switcher = gtk4::StackSwitcher::builder()
        .stack(&views)
        .halign(gtk4::Align::Center)
        .build();
    fn shrink_tab_labels(widget: &gtk4::Widget) {
        if let Some(label) = widget.downcast_ref::<gtk4::Label>() {
            label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
            label.set_max_width_chars(14);
        }
        let mut child = widget.first_child();
        while let Some(c) = child {
            shrink_tab_labels(&c);
            child = c.next_sibling();
        }
    }
    shrink_tab_labels(switcher.upcast_ref());

    // Each part carries its own measure: the status card and the log keep the
    // comfortable one, the facts tab is wider because it holds two columns.
    page.append(&centred(&head, PAGE_MAX_WIDTH));
    page.append(&switcher);
    page.append(&views);

    let outer = gtk4::ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .vscrollbar_policy(gtk4::PolicyType::Automatic)
        .child(&page)
        .vexpand(true)
        .build();

    // --- Rendering --------------------------------------------------------
    let render: Rc<dyn Fn()> = {
        let parsed = Rc::clone(&parsed);
        let drawn_seq = Rc::clone(&drawn_seq);
        let drawn_key = Rc::clone(&drawn_key);
        let kind_filter = Rc::clone(&kind_filter);
        let query = Rc::clone(&query);
        let view = view.clone();
        let scroller = scroller.clone();
        let stack = stack.clone();
        let empty = empty.clone();
        let log_pause = log_pause.clone();
        let latency_value = latency_value.clone();
        let spark = spark.clone();
        let bars = bars.clone();
        let composing_label = tools.composing.clone();
        let clear_btn = clear_btn.clone();
        let path = path.clone();
        Rc::new(move || {
            let cache = parsed.borrow();
            let kind = *kind_filter.borrow();
            let needle = query.borrow().to_lowercase();
            let shown: Vec<&Line> = cache
                .iter()
                .filter(|line| kind.is_none_or(|k| line.kind == k))
                .filter(|line| needle.is_empty() || line.plain().to_lowercase().contains(&needle))
                .collect();
            // Appending the handful of new lines keeps this in the microsecond
            // range; anything else (a new filter, a cleared log) starts over.
            let same_filter = *drawn_key.borrow() == (kind, needle.clone());
            let fresh = undrawn_count(&shown, drawn_seq.get());
            if !same_filter || fresh >= shown.len() {
                draw_all(&view, &shown);
                *drawn_key.borrow_mut() = (kind, needle.clone());
            } else if fresh > 0 {
                draw_more(&view, &shown[shown.len() - fresh..]);
            }
            // The newest sequence seen, not a count: a cache at its cap drops
            // its oldest lines every poll, so a count never moves and the pane
            // would stop drawing for good.
            drawn_seq.set(cache.last().map(|line| line.seq).unwrap_or(0));
            // An empty log is a state, not a blank card.
            if shown.is_empty() {
                if log_pause.is_active() {
                    empty.set_title(&t("misc.debug_paused_title", "Đã tạm dừng"));
                    empty.set_description(Some(&t(
                        "misc.debug_paused_body",
                        "Bật lại công tắc để bộ gõ ghi tiếp.",
                    )));
                } else {
                    empty.set_title(&t("misc.debug_empty_title", "Chưa có log"));
                    empty.set_description(Some(&t(
                        "misc.debug_empty_body",
                        "Gõ vào ô Gõ thử bên phải để bộ gõ ghi dòng đầu tiên.",
                    )));
                }
                stack.set_visible_child_name("empty");
            } else {
                stack.set_visible_child_name("log");
                // Always the newest line: the pane is a live view of a file the
                // engine is writing, and a log that stops moving reads as a
                // frozen engine.
                let adj = scroller.vadjustment();
                adj.set_value(adj.upper() - adj.page_size());
            }
            // The two latency numbers and the bars behind them come from the
            // same walk over the log.
            let stats = latency::measure(&cache);
            let pair = match &stats {
                Some(stats) => format!("{} ms / {} ms", stats.avg_ms, stats.max_ms),
                None => "—".to_string(),
            };
            set_if_changed(&latency_value, &pair);
            let recent = stats.map(|stats| stats.recent).unwrap_or_default();
            let top = recent.iter().copied().max().unwrap_or(1).max(1);
            for (index, bar) in bars.iter().enumerate() {
                match recent.get(index) {
                    Some(ms) => {
                        let height = ((ms * SPARK_HEIGHT as u64) / top).max(2) as i32;
                        bar.set_size_request(4, height.min(SPARK_HEIGHT));
                        bar.set_visible(true);
                    }
                    None => bar.set_visible(false),
                }
            }
            spark.set_visible(!recent.is_empty());
            let composing_text = match composing(&cache) {
                Some(true) => t("misc.buffer_composing", "đang soạn"),
                Some(false) => t("misc.buffer_empty", "rỗng"),
                None => String::new(),
            };
            set_if_changed(&composing_label, &composing_text);
            // How big the file has grown: the one number the card has no room
            // for, on the button that deletes it.
            let size = path
                .as_deref()
                .and_then(|p| std::fs::metadata(p).ok())
                .map(|meta| size_label(meta.len()))
                .unwrap_or_else(|| "—".to_string());
            clear_btn.set_tooltip_text(Some(&format!(
                "{} ({size})",
                t("misc.debug_clear_log", "Xoá nhật ký")
            )));
        })
    };

    // --- Engine state in the status card ----------------------------------
    let status_refresh: Rc<dyn Fn()> = {
        let head_tile = head_tile.clone();
        let state = state.clone();
        let detail = detail.clone();
        let read_slow = Rc::clone(&read_slow);
        Rc::new(move || match read_slow().engine {
            Some(engine) => {
                let selected = engine.selected.as_deref().unwrap_or("?");
                if selected != engine_probe::ENGINE_NAME {
                    set_head_state(&head_tile, false);
                    set_if_changed(
                        &state,
                        &t("misc.status_other_engine", "Bộ gõ khác đang chạy"),
                    );
                    set_if_changed(
                        &detail,
                        &t(
                            "misc.status_other_engine_detail",
                            "{name} đang được chọn. Chọn MăngRS trong menu bộ gõ.",
                        )
                        .replace("{name}", selected),
                    );
                } else {
                    set_head_state(&head_tile, true);
                    set_if_changed(&state, &t("misc.status_running", "Bộ gõ đang chạy"));
                    let uptime = engine
                        .started
                        .and_then(|began| std::time::SystemTime::now().duration_since(began).ok())
                        .map(|age| uptime_label(age.as_secs()))
                        .unwrap_or_else(|| "?".to_string());
                    // With the version row gone from the column, the sentence that
                    // tells the user to restart IBus lives here.
                    let stale = if engine.stale {
                        format!(
                            " · {}",
                            t("misc.status_stale", "bản cài mới hơn, khởi động lại IBus")
                        )
                    } else {
                        String::new()
                    };
                    set_if_changed(
                        &detail,
                        &format!(
                            "PID {} · {uptime} · {}{stale}",
                            engine.pid,
                            env!("CARGO_PKG_VERSION")
                        ),
                    );
                }
            }
            None => {
                set_head_state(&head_tile, false);
                set_if_changed(&state, &t("misc.status_stopped", "Engine không chạy"));
                set_if_changed(
                    &detail,
                    &format!(
                        "{} · {}",
                        t(
                            "misc.status_stopped_hint",
                            "IBus chỉ khởi động bộ gõ khi bạn nhấn phím"
                        ),
                        env!("CARGO_PKG_VERSION")
                    ),
                );
            }
        })
    };
    status_refresh();

    // --- Wiring -----------------------------------------------------------
    {
        let render = Rc::clone(&render);
        let query = Rc::clone(&query);
        filter_entry.connect_search_changed(move |entry| {
            *query.borrow_mut() = entry.text().to_string();
            render();
        });
    }
    {
        let render = Rc::clone(&render);
        let kind_filter = Rc::clone(&kind_filter);
        kind_choice.connect_selected_notify(move |choice| {
            *kind_filter.borrow_mut() = FILTERS.get(choice.selected() as usize).copied().flatten();
            render();
        });
    }
    {
        let render = Rc::clone(&render);
        log_pause.connect_toggled(move |btn| {
            refresh_pause_button(btn);
            let mut config = crate::config::Config::load();
            config.debug_log_paused = btn.is_active();
            let _ = config.save();
            render();
        });
    }
    {
        // Re-pin when the text view grows: at the moment render() appends, the
        // adjustment still reports the old height, so one scroll inside
        // render() lands above the newest line and the log looks frozen.
        let adj = scroller.vadjustment();
        adj.connect_changed(move |adj| {
            adj.set_value(adj.upper() - adj.page_size());
        });
    }
    {
        let render = Rc::clone(&render);
        hide_row.connect_toggled(move |btn| {
            refresh_hide_button(btn);
            let mut config = crate::config::Config::load();
            config.debug_hide_text = btn.is_active();
            let _ = config.save();
            render();
        });
    }
    {
        let path = path.clone();
        let render = Rc::clone(&render);
        let reader_clear = Rc::clone(&reader);
        let parsed_clear = Rc::clone(&parsed);
        clear_btn.connect_clicked(move |btn| {
            let Some(path) = path.clone() else {
                return;
            };
            let dialog = adw::AlertDialog::builder()
                .heading(t("debug_clear.heading", "Xoá nhật ký gỡ lỗi?"))
                .body(t(
                    "debug_clear.body",
                    "Tệp log bị xoá hẳn. Engine ghi lại từ đầu nếu chế độ gỡ lỗi vẫn bật.",
                ))
                .build();
            dialog.add_response("cancel", &t("debug_clear.cancel", "Huỷ"));
            dialog.set_default_response(Some("cancel"));
            dialog.set_close_response("cancel");
            dialog.add_response("delete", &t("debug_clear.delete", "Xoá"));
            dialog.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
            {
                let render = Rc::clone(&render);
                let path = path.clone();
                let reader = Rc::clone(&reader_clear);
                let parsed = Rc::clone(&parsed_clear);
                dialog.connect_response(Some("delete"), move |_, _| {
                    clear_log(&path, &reader, &parsed, &render);
                });
            }
            dialog.present(btn.root().and_downcast::<gtk4::Window>().as_ref());
        });
    }
    // --- Report and restart -----------------------------------------------
    {
        let copy_report = Rc::clone(&copy_report);
        copy_btn.connect_clicked(move |_| copy_report());
    }
    {
        let ui_clone = ui.clone();
        let overlay = toast_overlay.clone();
        let status_refresh = Rc::clone(&status_refresh);
        let tools_refresh = Rc::clone(&refresh_all);
        restart_btn.connect_clicked(move |btn| {
            let dialog = adw::AlertDialog::builder()
                .heading(t("debug_restart.heading", "Khởi động lại IBus?"))
                .body(t(
                    "debug_restart.body",
                    "Bộ gõ tạm dừng trong giây lát ở mọi ứng dụng, chữ bạn đang gõ còn dang dở sẽ mất.",
                ))
                .build();
            dialog.add_response("cancel", &t("debug_clear.cancel", "Huỷ"));
            dialog.add_response("restart", &t("misc.restart_button", "Khởi động lại IBus"));
            dialog.set_response_appearance("restart", adw::ResponseAppearance::Suggested);
            dialog.set_default_response(Some("cancel"));
            dialog.set_close_response("cancel");
            {
                let ui = ui_clone.clone();
                let overlay = overlay.clone();
                let status_refresh = Rc::clone(&status_refresh);
                let tools_refresh = Rc::clone(&tools_refresh);
                let btn = btn.clone();
                dialog.connect_response(Some("restart"), move |_, _| {
                    if let Err(e) = super::other::restart_ibus() {
                        ui.fire_toast(
                            &overlay,
                            &format!("{}: {e}", t("debug_restart.failed", "Không chạy được")),
                        );
                        return;
                    }
                    btn.set_sensitive(false);
                    ui.fire_toast(
                        &overlay,
                        &t("debug_restart.started", "Đang khởi động lại IBus…"),
                    );
                    // The daemon needs a moment; report what actually happened
                    // instead of assuming the restart worked.
                    let ticks = Rc::new(Cell::new(0u32));
                    let ui = ui.clone();
                    let overlay = overlay.clone();
                    let status_refresh = Rc::clone(&status_refresh);
                    let tools_refresh = Rc::clone(&tools_refresh);
                    let btn = btn.clone();
                    gtk4::glib::timeout_add_local(
                        std::time::Duration::from_millis(500),
                        move || {
                            ticks.set(ticks.get() + 1);
                            let back = engine_probe::probe().is_some();
                            if back || ticks.get() >= 20 {
                                btn.set_sensitive(true);
                                status_refresh();
                                tools_refresh();
                                let text = if back {
                                    t("debug_restart.done", "IBus đã chạy lại")
                                } else {
                                    t("debug_restart.timeout", "Chưa thấy IBus chạy lại")
                                };
                                ui.fire_toast(&overlay, &text);
                                return gtk4::glib::ControlFlow::Break;
                            }
                            gtk4::glib::ControlFlow::Continue
                        },
                    );
                });
            }
            dialog.present(btn.root().and_downcast::<gtk4::Window>().as_ref());
        });
    }

    // --- Following the file -----------------------------------------------
    {
        // One poll reads only what the engine appended, and the view keeps the
        // newest line in sight.
        let poll: Rc<dyn Fn(bool)> = {
            let reader = Rc::clone(&reader);
            let parsed = Rc::clone(&parsed);
            let render = Rc::clone(&render);
            let status_refresh = Rc::clone(&status_refresh);
            let tools_refresh = Rc::clone(&refresh_all);
            let last_probe = Rc::new(Cell::new(std::time::Instant::now()));
            let refresh_slow = Rc::clone(&refresh_slow);
            Rc::new(move |first: bool| {
                let added = reader.borrow_mut().poll();
                extend_tail(&mut parsed.borrow_mut(), &added, VIEW_LINES);
                if first {
                    render();
                    status_refresh();
                    tools_refresh();
                    return;
                }
                if added.is_empty() {
                    return;
                }
                render();
                // Typing in the test box is exactly what starts the engine, so
                // a status that said "not running" has to be re-read. Twice a
                // second at most: the probe walks /proc.
                if last_probe.get().elapsed() > std::time::Duration::from_millis(900) {
                    last_probe.set(std::time::Instant::now());
                    // The subprocesses run on the worker; this only applies
                    // what it last answered, and the cards rebuild only if a
                    // value changed.
                    refresh_slow();
                    status_refresh();
                    tools_refresh();
                }
            })
        };
        {
            let poll = Rc::clone(&poll);
            page.connect_map(move |_| poll(true));
        }
        {
            let poll = Rc::clone(&poll);
            // The STACK, never the text view: an empty or paused log shows the
            // status page instead, which leaves the view unmapped — and a poll
            // gated on the view stopped there, so the first line written after a
            // clear (or after a filter matched nothing) never reached the pane.
            let stack = stack.clone();
            let page_ref = page.clone();
            let refresh_slow = Rc::clone(&refresh_slow);
            let status_refresh = Rc::clone(&status_refresh);
            let refresh_all = Rc::clone(&refresh_all);
            let applied = Rc::new(Cell::new(0u64));
            let asked = Rc::new(Cell::new(std::time::Instant::now()));
            // Four times a second: a poll is a stat plus the bytes that
            // arrived, and a whole second of lag reads as a frozen log.
            gtk4::glib::timeout_add_local(std::time::Duration::from_millis(400), move || {
                if !page_ref.is_mapped() {
                    return gtk4::glib::ControlFlow::Continue;
                }
                if stack.is_mapped() {
                    poll(false);
                }
                // The facts read another process, so they are re-probed on
                // their own clock, not only when the log moves: an engine that
                // was restarted from a terminal has to show up here too.
                if asked.get().elapsed() > std::time::Duration::from_secs(3) {
                    asked.set(std::time::Instant::now());
                    refresh_slow();
                }
                // A worker that has since answered is drawn at once, instead
                // of the reader waiting for the next line of log.
                let seq = slow_seq.load(Ordering::Relaxed);
                if seq != applied.get() {
                    applied.set(seq);
                    status_refresh();
                    refresh_all();
                }
                gtk4::glib::ControlFlow::Continue
            });
        }
    }

    // One draw before the window appears, so the status card is never blank.
    render();
    toast_overlay.set_child(Some(&outer));
    toast_overlay
}

/// A part of the page at one comfortable measure, centred: the same clamp every
/// preferences page uses, applied per part so two of them can differ.
fn centred<W: IsA<gtk4::Widget>>(child: &W, max_width: i32) -> adw::Clamp {
    let clamp = adw::Clamp::new();
    clamp.set_maximum_size(max_width);
    clamp.set_tightening_threshold(max_width - 120);
    clamp.set_child(Some(child));
    clamp
}

/// One fact as a settings row: the name on the left, the value in monospace on
/// the right. Read-only on purpose — this tab is what the engine is doing, not
/// a report to hand in, and the copied report keeps its own copy of every value.
fn fact_row(cell: &crate::gui::debug_report::Cell) -> adw::ActionRow {
    let row = adw::ActionRow::builder().title(cell.label.as_str()).build();
    let value = gtk4::Label::new(Some(&cell.value));
    value.add_css_class("monospace");
    value.add_css_class("dim-label");
    value.set_xalign(1.0);
    value.set_ellipsize(gtk4::pango::EllipsizeMode::Middle);
    value.set_max_width_chars(28);
    value.set_valign(gtk4::Align::Center);
    value.set_selectable(true);
    value.set_tooltip_text(Some(cell.hint.as_deref().unwrap_or(&cell.value)));
    row.set_tooltip_text(Some(cell.hint.as_deref().unwrap_or(&cell.value)));
    row.add_suffix(&value);
    row
}

/// Replace one group's rows with a section of facts. `skip` leaves out the
/// facts the status card already shows.
fn fill_facts(
    group: &adw::PreferencesGroup,
    section: Option<&Section>,
    skip: &[&str],
    added: &RefCell<Vec<adw::ActionRow>>,
) {
    let mut added = added.borrow_mut();
    for row in added.drain(..) {
        group.remove(&row);
    }
    let Some(section) = section else {
        return;
    };
    // No header on any of the three: a title sits above its card, so one titled
    // group beside the untitled ones starts a line lower and the two columns
    // come out misaligned at the top. The tab names the tab; the rows name
    // themselves.
    group.set_title("");
    for cell in section
        .rows
        .iter()
        .filter(|cell| cell.screen && !skip.contains(&cell.id))
    {
        let row = fact_row(cell);
        group.add(&row);
        added.push(row);
    }
}

/// The CPU architecture this build runs on.
fn arch_row(group: &adw::PreferencesGroup, added: &mut Vec<adw::ActionRow>) {
    let value = gtk4::Label::new(Some(std::env::consts::ARCH));
    value.add_css_class("dim-label");
    value.set_valign(gtk4::Align::Center);
    let row = adw::ActionRow::builder()
        .title(t("rows.debug_machine.arch", "Kiến trúc"))
        .build();
    row.set_tooltip_text(Some("Kiến trúc CPU mà bản MăngRS đang chạy"));
    row.add_suffix(&value);
    group.add(&row);
    added.push(row);
}

/// The environment variables that decide where input methods meet the
/// toolkit; missing values read as a dash.
fn env_row(group: &adw::PreferencesGroup, added: &mut Vec<adw::ActionRow>) {
    let value_text = super::super::debug_report::environment_variables();
    let value = gtk4::Label::new(Some(&value_text));
    value.add_css_class("dim-label");
    value.set_valign(gtk4::Align::Center);
    value.set_ellipsize(gtk4::pango::EllipsizeMode::End);
    value.set_max_width_chars(28);
    value.set_tooltip_text(Some(&value_text));
    let row = adw::ActionRow::builder()
        .title(t("rows.debug_info.env", "Biến môi trường"))
        .build();
    row.set_tooltip_text(Some(&value_text));
    row.add_suffix(&value);
    group.add(&row);
    added.push(row);
}

fn fill_files(
    group: &adw::PreferencesGroup,
    section: Option<&Section>,
    added: &RefCell<Vec<adw::ActionRow>>,
    _overlay: &adw::ToastOverlay,
) {
    let mut added = added.borrow_mut();
    for row in added.drain(..) {
        group.remove(&row);
    }
    let Some(section) = section else {
        return;
    };
    // No header: the model row and the two file rows read as one list.
    group.set_title("");
    arch_row(group, &mut added);
    env_row(group, &mut added);
    for cell in &section.rows {
        let row = fact_row(cell);
        if let Some(folder) = cell.open_dir.clone() {
            let open = gtk4::Button::from_icon_name("folder-open-symbolic");
            open.add_css_class("flat");
            open.set_valign(gtk4::Align::Center);
            let label = format!(
                "{}: {}",
                t("misc.debug_open_folder", "Mở thư mục chứa"),
                folder.display()
            );
            open.set_tooltip_text(Some(&label));
            open.update_property(&[gtk4::accessible::Property::Label(&label)]);
            open.connect_clicked(move |_| {
                let uri = gtk4::gio::File::for_path(&folder).uri();
                let _ = gtk4::gio::AppInfo::launch_default_for_uri(
                    &uri,
                    gtk4::gio::AppLaunchContext::NONE,
                );
            });
            row.add_suffix(&open);
        }
        group.add(&row);
        added.push(row);
    }
}

/// An open eye while the report carries what was typed, a crossed eye while it
/// is masked — the state the switch holds, drawn the way every GNOME password
/// field draws it.
fn refresh_hide_button(btn: &gtk4::ToggleButton) {
    let hiding = btn.is_active();
    btn.set_icon_name(if hiding {
        "view-conceal-symbolic"
    } else {
        "view-reveal-symbolic"
    });
    let label = if hiding {
        t(
            "misc.debug_hide_on",
            "Đang ẩn chữ bạn đã gõ và các mục gõ tắt khi sao chép",
        )
    } else {
        t(
            "misc.debug_hide_off",
            "Báo cáo mang cả chữ bạn đã gõ và các mục gõ tắt",
        )
    };
    btn.set_tooltip_text(Some(&label));
    btn.update_property(&[gtk4::accessible::Property::Label(&label)]);
}

/// A pause sign, and a play sign while the log is stopped — with the accent,
/// because a stopped log looks exactly like a silent engine.
fn refresh_pause_button(btn: &gtk4::ToggleButton) {
    let paused = btn.is_active();
    btn.set_icon_name(if paused {
        "media-playback-start-symbolic"
    } else {
        "media-playback-pause-symbolic"
    });
    let label = if paused {
        t("misc.debug_resume", "Tiếp tục ghi nhật ký")
    } else {
        t("misc.debug_pause_log", "Tạm dừng ghi nhật ký")
    };
    if paused {
        btn.add_css_class("suggested-action");
    } else {
        btn.remove_css_class("suggested-action");
    }
    btn.set_tooltip_text(Some(&t(
        "tips.debug_log_pause",
        "Tạm dừng việc ghi nhật ký, bộ gõ không thêm dòng nào cho tới khi bạn bật lại.",
    )));
    btn.update_property(&[gtk4::accessible::Property::Label(&label)]);
}

/// The status square says running or not with its colour and its icon, the same
/// way the word beside it does.
fn set_head_state(tile: &gtk4::Image, running: bool) {
    tile.set_icon_name(Some(if running {
        "utilities-system-monitor-symbolic"
    } else {
        "dialog-error-symbolic"
    }));
    if running {
        tile.remove_css_class("diag-head-icon-off");
    } else {
        tile.add_css_class("diag-head-icon-off");
    }
}

/// "2 giờ 14 phút": an uptime short enough for a status bar.
fn uptime_label(secs: u64) -> String {
    let minutes = secs / 60;
    let hours = minutes / 60;
    let days = hours / 24;
    if days > 0 {
        t("misc.uptime_days", "{days} ngày {hours}")
            .replace("{days}", &days.to_string())
            .replace("{hours}", &(hours % 24).to_string())
    } else if hours > 0 {
        t("misc.uptime_hours", "{hours} giờ {minutes}")
            .replace("{hours}", &hours.to_string())
            .replace("{minutes}", &(minutes % 60).to_string())
    } else if minutes > 0 {
        t("misc.uptime_minutes", "{minutes} phút").replace("{minutes}", &minutes.to_string())
    } else {
        t("misc.uptime_seconds", "{secs} giây").replace("{secs}", &secs.to_string())
    }
}

fn kind_label(kind: Kind) -> String {
    match kind {
        Kind::Key => t("misc.chip_key", "Lần nhấn phím"),
        Kind::Insert => t("misc.chip_insert", "Dòng chèn chữ"),
        Kind::Delete => t("misc.chip_delete", "Dòng xoá chữ"),
        Kind::Flush => t("misc.chip_flush", "Dòng bộ đệm"),
        Kind::Error => t("misc.chip_error", "Dòng báo lỗi"),
        Kind::Other => t("misc.chip_other", "Loại khác"),
    }
}

/// The log tail the report carries. With hiding on, the two fields that hold
/// what the user typed (`text=` and `tail=`) lose their content: the report
/// travels to issue trackers, and a chat window may be a password field.
fn report_log_lines(path: Option<&std::path::Path>, hide_text: bool) -> Vec<String> {
    let lines = path
        .map(|p| tail(p, REPORT_LINES, TAIL_BYTES))
        .unwrap_or_default();
    if hide_text {
        lines.iter().map(|line| mask_private(line)).collect()
    } else {
        lines
    }
}

/// The settings a maintainer can act on. A typing bug is explained by the
/// method, the modes and their switches, the timings and the transport — not by
/// which keys the user picked for shortcuts, which page the window was left on,
/// or whether the log is paused. Everything outside this list is left out of the
/// report; app rules stay, because a rule decides how one app is typed in.
const REPORT_CONFIG_KEYS: &[&str] = &[
    "enabled",
    "method",
    "mode",
    "charset",
    "modern_tone_style",
    "free_tone_marking",
    "auto_correct",
    "extended_finals",
    "extended_onsets",
    "keep_repeats_raw",
    "flow_atomic_rewrite",
    "flow_report_wait",
    "forward_report_delete",
    "retone_committed",
    "suggest_words",
    "dodge_inline_autocomplete",
    "autocomplete_fix",
    "preferred_backend",
    "backspace_tone",
    "backspace_tone_follow_style",
    "bypass_url",
    "w2u",
    "bracket",
    "em_dash",
    "auto_capitalize",
    "double_space_period",
    "macro_enabled",
    "capitalize_macro",
    "macro_in_off_mode",
    "macro_expand_valid_words",
    "abbreviations",
    "emoji_enabled",
    "hide_underline",
    "backspace_interval_ms",
    "post_delay_ms",
    "unicode_channel",
    "echo_stale_enabled",
    "echo_stale_ms",
    "idle_commit_enabled",
    "idle_commit_ms",
    "flow_per_key_delay_ms",
    "flow_backspace_restore_delay_ms",
    "experimental_features",
    "x11_delete_without_report",
    "preedit_for_xim",
    "nav_key_while_preedit",
    "app_rules",
];

/// What `config.toml` held, minus everything that is already the default: the
/// report quotes the file the engine actually loaded rather than what the
/// widgets show, and a pasted dump of sixty unchanged keys buries the three
/// that explain the bug.
fn config_lines(ui: &Rc<Ui>) -> Vec<String> {
    let text = Config::path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .or_else(|| toml::to_string_pretty(&ui.read()).ok())
        .unwrap_or_default();
    let defaults = toml::to_string_pretty(&Config::default()).unwrap_or_default();
    reportable_config_lines(&text, &defaults)
}

/// The kept keys, parsed as TOML so a section (the app rules) travels whole
/// instead of losing its inner lines to a key filter.
fn reportable_config_lines(text: &str, defaults: &str) -> Vec<String> {
    let Ok(parsed) = text.parse::<toml::Table>() else {
        // A hand-edited file that no longer parses is still worth quoting.
        return changed_config_lines(text, defaults);
    };
    let default: toml::Table = defaults.parse().unwrap_or_default();
    let mut kept = toml::Table::new();
    for (key, value) in parsed {
        if !REPORT_CONFIG_KEYS.contains(&key.as_str()) {
            continue;
        }
        if default.get(&key) == Some(&value) {
            continue;
        }
        kept.insert(key, value);
    }
    toml::to_string_pretty(&kept)
        .map(|text| text.lines().map(str::to_string).collect())
        .unwrap_or_default()
}

/// The lines of `text` whose key is missing from `defaults` or holds a different
/// value. Comments and blank lines go: they say nothing about this install.
fn changed_config_lines(text: &str, defaults: &str) -> Vec<String> {
    let by_key: std::collections::HashMap<&str, &str> = defaults
        .lines()
        .filter_map(|line| line.split_once(" = "))
        .map(|(key, value)| (key.trim(), value.trim()))
        .collect();
    text.lines()
        .filter(|line| {
            let line = line.trim();
            !line.is_empty() && !line.starts_with('#')
        })
        .filter(|line| match line.split_once(" = ") {
            Some((key, value)) => by_key.get(key.trim()) != Some(&value.trim()),
            None => true,
        })
        .map(|line| line.trim_end().to_string())
        .collect()
}

/// The macro table as the report carries it.
fn macro_lines(hide: bool) -> Vec<String> {
    let entries: Vec<(String, String)> = crate::macros::Macros::load()
        .entries()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect();
    macro_block(hide, entries)
}

/// Hiding keeps the count and drops every key and expansion: a shortcut can
/// hold a password.
fn macro_block(hide: bool, entries: Vec<(String, String)>) -> Vec<String> {
    if entries.is_empty() {
        return Vec::new();
    }
    if hide {
        return vec![format!(
            "[macro] {} {}",
            entries.len(),
            t("debug_report.macro_hidden", "mục, đã ẩn chữ đã gõ")
        )];
    }
    let mut out = vec![format!("[macro] {}", entries.len())];
    for (key, value) in entries {
        out.push(format!("{key} = {value:?}"));
    }
    out
}

/// Decode what the engine appended and keep the tail at `cap` lines. Line
/// times stay relative to the line before them, so the gap is taken from the
/// cache rather than from the batch.
fn extend_tail(cache: &mut Vec<Line>, fresh: &[String], cap: usize) {
    let mut prev = cache.last().and_then(|line| line.abs_ms);
    let mut seq = cache.last().map(|line| line.seq + 1).unwrap_or(1);
    for raw in fresh {
        let Some(mut line) = parse(raw, prev) else {
            continue;
        };
        line.seq = seq;
        seq += 1;
        prev = line.abs_ms.or(prev);
        cache.push(line);
    }
    let over = cache.len().saturating_sub(cap);
    if over > 0 {
        cache.drain(..over);
    }
}

/// How many of the lines the filter keeps have not been drawn yet: everything
/// newer than `drawn_seq`. `shown` keeps the cache's order, so the undrawn
/// lines are always a suffix of it.
fn undrawn_count(shown: &[&Line], drawn_seq: u64) -> usize {
    shown.iter().filter(|line| line.seq > drawn_seq).count()
}

/// The clear button's work: the file goes, and so does the cache the pane draws
/// from. Emptying the file alone left the lines on screen, because the pane
/// never reads the file twice.
fn clear_log(
    path: &std::path::Path,
    reader: &Rc<RefCell<crate::gui::log_tail::Reader>>,
    parsed: &Rc<RefCell<Vec<Line>>>,
    render: &Rc<dyn Fn()>,
) {
    let _ = std::fs::remove_file(path);
    reader.borrow_mut().reset();
    parsed.borrow_mut().clear();
    render();
}

fn draw_all(view: &gtk4::TextView, lines: &[&Line]) {
    let buffer = view.buffer();
    buffer.set_text("");
    let mut iter = buffer.start_iter();
    write(&buffer, &mut iter, lines);
}

/// Append the lines that arrived since the last draw and drop the oldest ones
/// the cap no longer keeps.
fn draw_more(view: &gtk4::TextView, lines: &[&Line]) {
    if lines.is_empty() {
        return;
    }
    let buffer = view.buffer();
    let mut iter = buffer.end_iter();
    write(&buffer, &mut iter, lines);
    let over = buffer.line_count() - VIEW_LINES as i32;
    if over > 0 {
        let mut start = buffer.start_iter();
        let mut end = buffer.start_iter();
        end.forward_lines(over);
        buffer.delete(&mut start, &mut end);
    }
}

/// One line: a coloured band for the kind, the gap since the line before, then
/// the decoded body. The band is one mono glyph rather than 3 px of padding: a
/// text view has no per-line box, and the glyph keeps every line's height.
fn write(buffer: &gtk4::TextBuffer, iter: &mut gtk4::TextIter, lines: &[&Line]) {
    let press = t("misc.key_press", "nhấn");
    let release = t("misc.key_release", "thả");
    for line in lines {
        buffer.insert_with_tags_by_name(iter, "▌", &[tag_for(line.kind)]);
        let when = match line.rel_ms {
            Some(ms) => format!("+{ms}ms"),
            None => String::new(),
        };
        buffer.insert_with_tags_by_name(iter, &format!("{when:>8} "), &["log-time"]);
        buffer.insert(iter, &line.body.text(&press, &release));
        buffer.insert(iter, "\n");
    }
}

fn tag_for(kind: Kind) -> &'static str {
    match kind {
        Kind::Key => "log-key",
        Kind::Insert => "log-insert",
        Kind::Delete => "log-delete",
        Kind::Flush => "log-flush",
        Kind::Error => "log-error",
        Kind::Other => "log-other",
    }
}

/// The tag colours come from the theme, so the page follows light and dark.
fn make_tags(buffer: &gtk4::TextBuffer, view: &gtk4::TextView) {
    #[allow(deprecated)]
    let color = |name: &str, alpha: f32| {
        let rgba = view
            .style_context()
            .lookup_color(name)
            .unwrap_or(gtk4::gdk::RGBA::new(0.5, 0.5, 0.5, 1.0));
        gtk4::gdk::RGBA::new(rgba.red(), rgba.green(), rgba.blue(), alpha)
    };
    for (tag, name, alpha) in [
        ("log-key", "accent_color", 1.0),
        ("log-insert", "success_color", 1.0),
        ("log-delete", "warning_color", 1.0),
        ("log-flush", "view_fg_color", 0.6),
        ("log-error", "error_color", 1.0),
        ("log-other", "view_fg_color", 0.45),
        ("log-time", "view_fg_color", 0.45),
    ] {
        if let Some(created) = buffer.create_tag(Some(tag), &[]) {
            created.set_foreground_rgba(Some(&color(name, alpha)));
        }
    }
}

/// A label whose text did not change keeps its layout: writing the same string
/// twice still costs a relayout of everything around it.
fn set_if_changed(label: &gtk4::Label, text: &str) {
    if label.text() != text {
        label.set_text(text);
    }
}

/// An icon-only toolbar button: tooltip and accessible label carry the words
/// the button does not show.
fn icon_button(icon: &str, label: &str) -> gtk4::Button {
    let btn = gtk4::Button::from_icon_name(icon);
    btn.add_css_class("flat");
    set_button_label(&btn, label, label);
    btn
}

fn set_button_label<W: IsA<gtk4::Widget> + IsA<gtk4::Accessible>>(btn: &W, label: &str, tip: &str) {
    btn.set_tooltip_text(Some(tip));
    btn.update_property(&[gtk4::accessible::Property::Label(label)]);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw() -> Vec<String> {
        vec![
            "1795619563084 key keyval=0x69 state=0x0".to_string(),
            "1795619563090 key keyval=0xff08 state=0x40000000".to_string(),
            "1795619563154 buf flush=per_key".to_string(),
            "1795619563158 st cur=3 len=3 comp=0".to_string(),
            "1795619563160 del ok=0 mode=protocol why=inject_failed n=1".to_string(),
            "1795619563164 ctx mode=preedit".to_string(),
        ]
    }

    #[test]
    fn every_kind_the_filter_bar_offers_has_a_label() {
        for kind in [
            Kind::Key,
            Kind::Insert,
            Kind::Delete,
            Kind::Flush,
            Kind::Error,
            Kind::Other,
        ] {
            assert!(!kind_label(kind).is_empty(), "{kind:?}");
        }
        assert_eq!(kind_label(Kind::Key), "Phím");
        assert_eq!(kind_label(Kind::Error), "Báo lỗi");
    }

    #[test]
    fn the_filter_bar_opens_on_every_kind() {
        assert_eq!(FILTERS.len(), 6);
        assert_eq!(
            FILTERS[0], None,
            "the first entry is every kind, and it is the one selected"
        );
        assert!(FILTERS[1..].iter().all(|kind| kind.is_some()));
    }

    #[test]
    fn hiding_keeps_the_typed_text_out_of_the_report() {
        let dir = crate::test_support::TempDir::new("mangrs-report-hide");
        let path = dir.path().join("debug.log");
        std::fs::write(
            &path,
            "1795619563158 surrounding cursor=3 tail=\"Gia\" text=\"Gia\"\n\
             1795619563160 key keyval=0x69 state=0x0\n",
        )
        .expect("write log");

        let hidden = report_log_lines(Some(&path), true);
        let joined = hidden.join("\n");
        assert!(!joined.contains("Gia"), "the typed text is gone: {joined}");
        assert!(joined.contains("cursor=3"), "the shape is kept: {joined}");
        assert!(
            joined.contains("key keyval=0x69"),
            "keys are not private: {joined}"
        );

        let plain = report_log_lines(Some(&path), false);
        assert!(plain.join("\n").contains("Gia"), "off means the text stays");
    }

    /// The pane stopped updating once the log filled the cache: it decided
    /// what to draw by comparing line counts, and a cache at its cap drops the
    /// same number of lines it gains, so the counts never moved again.
    #[test]
    fn a_full_cache_still_offers_its_newest_lines() {
        let mut cache = Vec::new();
        let first: Vec<String> = (0..VIEW_LINES + 2)
            .map(|i| format!("1795619563000 del ok=1 n={i}"))
            .collect();
        extend_tail(&mut cache, &first, VIEW_LINES);
        assert_eq!(cache.len(), VIEW_LINES, "the cache keeps its cap");
        let drawn_seq = cache.last().expect("a line").seq;
        let shown: Vec<&Line> = cache.iter().collect();
        assert_eq!(undrawn_count(&shown, drawn_seq), 0, "nothing is new yet");

        extend_tail(
            &mut cache,
            &[
                "1795619564000 del ok=1 n=x".to_string(),
                "1795619564000 del ok=1 n=y".to_string(),
            ],
            VIEW_LINES,
        );
        assert_eq!(cache.len(), VIEW_LINES, "the cap still holds");
        let shown: Vec<&Line> = cache.iter().collect();
        assert_eq!(
            undrawn_count(&shown, drawn_seq),
            2,
            "the two newest lines are new even though the count did not move"
        );
        assert_eq!(shown[shown.len() - 1].seq, drawn_seq + 2);
        // The rule that replaced this compared line counts: at the cap the
        // count is unchanged, so its slice was empty and nothing was drawn.
        let old_drawn_count = VIEW_LINES;
        assert_eq!(shown.len(), old_drawn_count, "counts stay equal at the cap");
        assert!(
            shown[old_drawn_count..].is_empty(),
            "the old rule saw no new lines"
        );
    }

    #[test]
    fn the_tail_parses_into_one_line_per_raw_line() {
        let mut parsed = Vec::new();
        extend_tail(&mut parsed, &raw(), VIEW_LINES);
        assert_eq!(parsed.len(), 6);
        assert_eq!(parsed[1].kind, Kind::Key);
        assert_eq!(parsed[4].kind, Kind::Error);
        assert_eq!(parsed[3].kind, Kind::Insert);
    }

    #[test]
    fn clearing_the_log_empties_what_the_pane_draws_from() {
        let dir = crate::debug_log::TempLogDir::new("debug-clear");
        let path = dir.dir().join("debug.log");
        std::fs::write(&path, "1795619563000 ctx start uinput=1\n").expect("a log");
        let reader = Rc::new(RefCell::new(crate::gui::log_tail::Reader::new(
            Some(path.clone()),
            VIEW_LINES,
        )));
        reader.borrow_mut().poll();
        let parsed = Rc::new(RefCell::new(vec![parse(
            "1795619563000 ctx start uinput=1",
            None,
        )
        .expect("a line")]));
        let rendered = Rc::new(Cell::new(0));
        let count = Rc::clone(&rendered);
        let render: Rc<dyn Fn()> = Rc::new(move || count.set(count.get() + 1));
        clear_log(&path, &reader, &parsed, &render);
        assert!(!path.exists(), "the file is gone");
        assert!(parsed.borrow().is_empty(), "the cache is gone");
        assert_eq!(rendered.get(), 1, "the pane redraws once");
    }

    #[test]
    fn the_cache_grows_by_what_arrived_and_keeps_its_cap() {
        let mut cache = Vec::new();
        extend_tail(&mut cache, &raw()[..3], VIEW_LINES);
        assert_eq!(cache.len(), 3);
        // The next batch keeps the gap relative to the last line it saw.
        extend_tail(&mut cache, &raw()[3..], VIEW_LINES);
        assert_eq!(cache.len(), 6);
        assert_eq!(cache[3].rel_ms, Some(4), "4 ms after the line before it");

        let mut small = Vec::new();
        extend_tail(&mut small, &raw(), 2);
        assert_eq!(small.len(), 2, "the cap drops the oldest lines");
        assert_eq!(
            small[1].body.text("nhấn", "thả"),
            "ctx mode=preedit",
            "the newest line survives"
        );

        let mut junk = Vec::new();
        extend_tail(
            &mut junk,
            &["not a log line at all".to_string()],
            VIEW_LINES,
        );
        assert_eq!(junk.len(), 1, "a line without a timestamp still shows");
        assert_eq!(junk[0].rel_ms, None, "it just has no gap to report");
    }

    #[test]
    fn the_report_carries_only_the_settings_that_matter_and_differ() {
        let defaults = "method = \"telex\"\nlanguage = \"vi\"\ncycle_mode_hotkey = \"\"\n";
        let file = "method = \"vni\"\nlanguage = \"en\"\ncycle_mode_hotkey = \"a\"\n\
                    mode = \"surrounding\"\n[[app_rules]]\npattern = \"firefox\"\n";
        let lines = reportable_config_lines(file, defaults);
        let joined = lines.join("\n");
        assert!(
            joined.contains("method"),
            "a changed method travels: {joined}"
        );
        assert!(joined.contains("mode"), "so does a changed mode: {joined}");
        assert!(
            joined.contains("app_rules") && joined.contains("firefox"),
            "an app rule travels whole: {joined}"
        );
        assert!(
            !joined.contains("language") && !joined.contains("cycle_mode_hotkey"),
            "the interface language and the user's own keys stay home: {joined}"
        );
    }

    #[test]
    fn the_report_carries_only_the_settings_that_differ() {
        let defaults = "mode = \"preedit\"\nlanguage = \"vi\"\n";
        let file = "# a comment\n\nmode = \"preedit\"\nlanguage = \"en\"\nspell_check = true\n";
        let kept = changed_config_lines(file, defaults);
        assert_eq!(
            kept,
            vec![
                "language = \"en\"".to_string(),
                "spell_check = true".to_string()
            ],
            "the unchanged key and the comment are dropped: {kept:?}"
        );
    }

    #[test]
    fn an_uptime_reads_the_way_a_person_says_it() {
        assert_eq!(uptime_label(5), "5 giây");
        assert_eq!(uptime_label(90), "1 phút");
        assert_eq!(uptime_label(3600 + 14 * 60), "1 giờ 14");
        assert_eq!(uptime_label(86400 * 2 + 3600 * 3), "2 ngày 3");
    }
}

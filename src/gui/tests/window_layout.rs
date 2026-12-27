// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Window layout, sidebar, header bars, reload and resize.

use super::*;

/// B3 regression: the import path pushes a config into every widget through
/// `refresh`, so a widget `refresh` forgets keeps its old value and the next
/// save writes that stale value back over the imported settings.
pub(super) fn refresh_round_trips_every_widget() {
    let ui = widgets();
    let mut macros = Macros::load();
    macros.set_entries([("gs".to_string(), "giờ sáng".to_string())].into_iter());

    // `read()` starts from the file, and two fields pass through it
    // untouched now: `quick_menu` (its checkbox list was replaced by the
    // menu editor; the list is only the design default) and anything
    // else without a widget.
    let baseline = ui.read();
    let config = Config {
        debug_log_paused: false,
        debug_hide_text: true,
        suggest_language: crate::config::SuggestLanguageConfig::English,
        enabled: false,
        method: MethodConfig::Vni,
        mode: ModeConfig::ForwardBackspace,
        charset: CharsetConfig::Tcvn3,
        modern_tone_style: false,
        free_tone_marking: true,
        auto_correct: false,
        extended_finals: true,
        extended_onsets: crate::config::ExtendedOnsetsConfig::All,
        keep_repeats_raw: true,
        backspace_tone_follow_style: true,
        flow_atomic_rewrite: false,
        flow_report_wait: true,
        forward_report_delete: true,
        reopen_last_committed: true,
        retone_committed: RetoneMode::Mark,
        suggest_words: true,
        forward_repeat_delete: true,
        dodge_inline_autocomplete: true,
        autocomplete_fix: crate::config::AutocompleteFix::Raw,
        preferred_backend: crate::config::PreferredBackendConfig::WlrVirtualKeyboard,
        bypass_url: false,
        w2u: W2uConfig::NonStart,
        backspace_tone: BackspaceToneConfig::ToneFirst,
        bracket: BracketConfig::Everywhere,
        em_dash: true,
        auto_capitalize: true,
        double_space_period: true,
        macro_timing: crate::config::MacroTimingConfig::Instant,
        macro_enabled: false,
        capitalize_macro: false,
        macro_in_off_mode: true,
        macro_expand_valid_words: true,
        time_format: "%H".into(),
        date_format: "%Y".into(),
        language: "vi".into(),
        abbreviations: false,
        cycle_mode_hotkey: "Control+Alt+v".into(),
        enabled_hotkey: "Control+Alt+space".into(),
        app_rule_hotkey: String::new(),
        app_tuning_hotkey: "Control+Alt+n".into(),
        emoji_hotkey: "Control+Alt+e".into(),
        emoji_enabled: true,
        hide_underline: true,
        backspace_interval_ms: 7,
        post_delay_ms: 12,
        unicode_channel: crate::config::UnicodeChannel::Commit,
        echo_stale_enabled: true,
        echo_stale_ms: 250,
        idle_commit_enabled: true,
        idle_commit_ms: 800,
        flow_per_key_delay_ms: 80,
        flow_backspace_restore_delay_ms: 40,
        echo_apply_grace_ms: 45,
        key_delete_grace_ms: 25,
        focus_bounce_ms: 120,
        marker_wait_ms: 5,
        experimental_features: true,
        show_toasts: false,
        debug_log: true,
        debug_log_text: true,
        debug_log_keys: true,
        x11_delete_without_report: true,
        preedit_for_xim: true,
        nav_key_while_preedit: "forward".into(),
        app_rules: vec![crate::config::AppRule {
            pattern: "kate".into(),
            mode: ModeConfig::Preedit,
        }],
        app_tuning: baseline.app_tuning,
        adaptive_wait_enabled: baseline.adaptive_wait_enabled,
        // One custom shortcut: the round-trip must carry it through
        // refresh/read like the menu design does.
        custom_hotkeys: vec![crate::config::CustomHotkey {
            spec: "Control+Shift".into(),
            action: "emoji".into(),
        }],
        // Passes through read() untouched (see baseline above).
        quick_menu: baseline.quick_menu,
        menu_modes: baseline.menu_modes,
        // The editor always produces a design, and refresh normalizes an
        // absent/empty one to the shipped shape; here a small tree that
        // must survive the store round-trip unchanged.
        menu: Some(vec![
            MenuNode::Toggle {
                key: "enabled".into(),
            },
            MenuNode::Folder {
                label: "Cá nhân".into(),
                children: vec![
                    MenuNode::Toggle {
                        key: "em_dash".into(),
                    },
                    MenuNode::Separator,
                    MenuNode::Action {
                        key: "settings".into(),
                    },
                ],
            },
            MenuNode::Radios {
                group: "display".into(),
                children: vec!["preedit".into(), "flow".into()],
            },
        ]),
    };
    ui.refresh(&config, &macros);

    // The mode combo must render the config's mode under the right label:
    // labels are looked up by mode value now, so a hidden mode leaves no
    // positional hole to drift into.
    assert_eq!(
        crate::gui::mode_label(ModeConfig::Preedit),
        crate::gui::t("choices.mode.preedit", ""),
        "the table must lead with the first display mode"
    );
    for m in [
        ModeConfig::Preedit,
        ModeConfig::Surrounding,
        ModeConfig::Flow,
        ModeConfig::ForwardBackspace,
        ModeConfig::Off,
    ] {
        let label = crate::gui::mode_label(m);
        assert!(
            label != "Tự động" && label != "Gõ mặc định",
            "removed modes must not linger in the table"
        );
    }
    let all_modes = vec![
        ModeConfig::Preedit,
        ModeConfig::Surrounding,
        ModeConfig::Flow,
        ModeConfig::ForwardBackspace,
        ModeConfig::Off,
    ];
    for m in &all_modes {
        let i = mode_index(&all_modes, *m) as usize;
        assert!(i < all_modes.len(), "{m:?} index {i} outside the list");
        assert_eq!(
            mode_at(&all_modes, i as u32),
            *m,
            "index round-trip for {m:?}"
        );
    }
    // Flow sits between Surrounding and Forward Backspace in the fixed
    // table — by neighbors, so removing a row does not shift the claim.
    let flow = MODE_LABELS
        .iter()
        .position(|(m, ..)| *m == ModeConfig::Flow)
        .expect("Flow row");
    assert_eq!(MODE_LABELS[flow - 1].0, ModeConfig::Surrounding);
    assert_eq!(MODE_LABELS[flow + 1].0, ModeConfig::ForwardBackspace);
    assert_eq!(
        ui.mode.selected(),
        mode_index(&all_modes, ModeConfig::ForwardBackspace),
        "refresh must place the config's mode at the right list position"
    );

    assert_eq!(ui.read(), config);
    assert_eq!(
        ui.read().app_rules,
        vec![crate::config::AppRule {
            pattern: "kate".into(),
            mode: ModeConfig::Preedit,
        }]
    );
    assert_eq!(
        super::parse_macros(&super::text_of(&ui.macros_text)),
        vec![("gs".to_string(), "giờ sáng".to_string())]
    );
}

/// The live-reload path pushes fresh file contents through the same change
/// handlers a user edit fires; none of them may reach the save funnel.
pub(super) fn external_reload_refreshes_without_saving() {
    let ui = widgets();
    let calls = Rc::new(Cell::new(0u32));
    {
        let calls = calls.clone();
        *ui.save_cb.borrow_mut() = Some(Rc::new(move || calls.set(calls.get() + 1)));
    }
    ui.fire_save();
    assert_eq!(calls.get(), 1, "the funnel saves when not suppressed");
    ui.external_reload();
    assert_eq!(calls.get(), 1, "external_reload must not save");
    assert!(!ui.suppress_save.get(), "the flag must be cleared after");
}

/// A save that lands before the live-reload poll must not write stale
/// widget values over an external change: fields the user moved win,
/// fields they did not touch keep the file's newer values.
pub(super) fn save_before_poll_keeps_external_change() {
    let path = Config::path().expect("config path");
    let original = std::fs::read_to_string(&path).ok();
    let ui = widgets();
    let macros = Macros::load();
    // Baseline: file and widgets agree on Preedit, hide_underline off.
    let base = Config {
        mode: ModeConfig::Preedit,
        hide_underline: false,
        ..Config::default()
    };
    base.save().expect("baseline save");
    ui.suppress_save.set(true);
    ui.refresh(&base, &macros);
    ui.suppress_save.set(false);
    // An external writer (the engine's hotkey) changes the mode.
    let mut ext = Config::load();
    ext.mode = ModeConfig::Flow;
    ext.save().expect("external save");
    assert_eq!(Config::load().mode, ModeConfig::Flow);
    // The user flips an unrelated switch; the save funnel runs before the
    // 500 ms poll would refresh the widgets.
    let ui_for_save = Rc::clone(&ui);
    *ui.save_cb.borrow_mut() = Some(Rc::new(move || {
        ui_for_save.save_all().expect("save_all before poll");
    }));
    ui.hide_underline.set_active(true);
    ui.fire_save();
    let after = Config::load();
    assert_eq!(
        after.mode,
        ModeConfig::Flow,
        "the external change survives a save that beat the poll"
    );
    assert!(after.hide_underline, "the user's own move still lands");
    match &original {
        Some(text) => {
            let _ = std::fs::write(&path, text);
        }
        None => {
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// The tooltip's three catalogue lines follow the window's language: an
/// English window that kept Vietnamese tooltips was the report.
#[test]
pub(super) fn the_table_tooltip_speaks_the_window_language() {
    let _g = crate::gui::text::LANG_TEST_LOCK
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    let tip = |lang: &str| {
        super::text::set_language(lang);
        let mut text = String::new();
        for key in [
            "backspace_interval_ms",
            "echo_apply_grace_ms",
            "key_delete_grace_ms",
            "flow_per_key_delay_ms",
            "focus_bounce_ms",
            "marker_wait_ms",
        ] {
            let line = |field: &str| super::t(&format!("nhip.{key}.{field}"), "THIẾU");
            text.push_str(&line("purpose"));
            text.push_str(&line("scope"));
            text.push_str(&line("effect"));
        }
        text
    };
    let vi = tip("vi");
    let en = tip("en");
    super::text::set_language("vi");
    assert!(!vi.is_empty() && !en.is_empty());
    assert_eq!(
        en.matches("THIẾU").count(),
        0,
        "every tooltip line needs an English entry"
    );
    assert!(
        en.contains("Higher:") && !en.contains("Tăng:"),
        "the English tooltip must not fall back to Vietnamese"
    );
}

/// The "Gỡ lỗi" tab is the one conditional page: its row is in the sidebar
/// only while debug mode is on, and the switch that turns it on lives on
/// another page, so the removal has to happen without a rebuild.
pub(super) fn the_debug_tab_follows_the_switch() {
    let ui = widgets();
    let seen = Rc::new(RefCell::new(Vec::new()));
    {
        let seen = seen.clone();
        *ui.debug_tab.borrow_mut() = Some(Rc::new(move |visible: bool| {
            seen.borrow_mut().push(visible)
        }));
    }
    crate::gui::content::wire_debug_tab(&ui);
    ui.debug_log.set_active(true);
    ui.debug_log.set_active(false);
    assert_eq!(
        *seen.borrow(),
        vec![true, false],
        "the row follows the switch"
    );
}

/// A window built while debug mode is on carries the row, one built while it
/// is off does not.
pub(super) fn the_debug_tab_row_appears_only_with_debug_mode() {
    let app = adw::Application::builder()
        .application_id("org.freedesktop.IBus.mangrs.test-debug-tab")
        .build();
    let nav = |w: &adw::ApplicationWindow, name: &str| {
        descendants::<gtk4::ListBoxRow>(w.upcast_ref())
            .into_iter()
            .find(|r| r.widget_name() == name)
    };
    Config::default().save().expect("config off");
    let win = crate::gui::content::build(&app, Some("typing"));
    assert!(
        nav(&win, "debugging").is_none(),
        "no debug tab while debug mode is off"
    );
    win.close();
    Config {
        debug_log: true,
        ..Config::default()
    }
    .save()
    .expect("config on");
    let win = crate::gui::content::build(&app, Some("debugging"));
    assert!(
        nav(&win, "debugging").is_some(),
        "the tab is there with debug mode on"
    );
    win.close();
    Config::default().save().expect("config back off");
    // The same rebuild, twice in a row on a bare Ui — the import path does
    // exactly that, and the second `set_model` is the one GTK crashed on.
    let ui = widgets();
    ui.rebuild_mode_choices(None);
    ui.rebuild_mode_choices(None);
    let modes = ui.mode.model().expect("the mode dropdown keeps a model");
    assert_eq!(
        modes.n_items() as usize,
        ModeConfig::ALL.len(),
        "the rebuild leaves every visible mode in the list"
    );
    // A language switch rewrites every label, so the reload has to install a
    // new model on a row that is on screen: the change the guard cannot skip.
    crate::gui::text::set_language("en");
    ui.rebuild_mode_choices(None);
    crate::gui::text::set_language("vi");
    ui.rebuild_mode_choices(None);
    // A real change does install a new list, and lands on the row.
    *ui.mode_choices.borrow_mut() = ModeConfig::ALL[..2].to_vec();
    ui.rebuild_mode_choices(Some(ModeConfig::ALL[0]));
    assert_eq!(
        ui.mode
            .model()
            .expect("the mode dropdown keeps a model")
            .n_items(),
        2,
        "hiding three modes leaves two in the list"
    );
}

/// Every sidebar row must point at a page that exists. A row left behind by
/// a removed page shows an empty label and still takes clicks (a removed
/// dictionary entry did), so the stack is the only authority: the row's own
/// name has to be one of its children.
pub(super) fn every_sidebar_row_names_a_page() {
    let app = adw::Application::builder()
        .application_id("org.freedesktop.IBus.mangrs.test-sidebar-rows")
        .build();
    Config::default().save().expect("config on");
    let win = crate::gui::content::build(&app, Some("typing"));
    let stack = descendants::<gtk4::Stack>(win.upcast_ref())
        .into_iter()
        .next()
        .expect("the shell holds a stack");
    let names: Vec<String> = descendants::<gtk4::ListBox>(win.upcast_ref())
        .into_iter()
        .filter(|list| list.has_css_class("navigation-sidebar"))
        .flat_map(|list| descendants::<gtk4::ListBoxRow>(list.upcast_ref()))
        .filter(|row| row.is_selectable())
        .map(|row| row.widget_name().to_string())
        .collect();
    assert!(!names.is_empty(), "the sidebar has rows");
    // The update icon rides on the About row and stays hidden until a check
    // finds a release: an offer on every launch would be noise.
    let update = descendants::<gtk4::Button>(win.upcast_ref())
        .into_iter()
        .find(|button| button.has_css_class("update-badge"))
        .expect("the update icon on the About row");
    assert!(!update.is_visible(), "no release, no icon");
    // Reported once, from a window that said "Cập nhật 1.4.0": a label on this
    // button replaces the circle, so the child has to stay the icon.
    assert!(
        update
            .child()
            .is_some_and(|child| child.is::<gtk4::Image>()),
        "the badge carries an icon, never text"
    );
    let about = descendants::<gtk4::ListBoxRow>(win.upcast_ref())
        .into_iter()
        .find(|row| row.widget_name() == "about")
        .expect("the About row");
    assert!(
        update.is_ancestor(&about),
        "the update icon belongs to the About row, not a row of its own"
    );
    for name in names {
        assert!(!name.is_empty(), "a sidebar row carries no page name");
        assert!(
            stack.child_by_name(&name).is_some(),
            "sidebar row {name:?} has no page in the stack"
        );
    }
}

/// Both split-view pages carry a header bar. A collapsed split view shows the
/// sidebar as the root page, so a sidebar without one loses the window controls
/// — the close button disappeared as soon as the window got narrow.
pub(super) fn each_column_carries_its_own_header_bar() {
    let app = adw::Application::builder()
        .application_id("org.freedesktop.IBus.mangrs.test-sidebar-header")
        .build();
    Config::default().save().expect("config on");
    let win = crate::gui::content::build(&app, Some("typing"));
    let split = descendants::<adw::NavigationSplitView>(win.upcast_ref())
        .into_iter()
        .next()
        .expect("the shell is a split view");
    // Both columns start at the top of the window: a bar on each, so neither
    // leaves an empty strip above its first row.
    for page in [split.sidebar(), split.content()] {
        let page = page.expect("both pages exist");
        assert_eq!(
            descendants::<adw::HeaderBar>(page.upcast_ref()).len(),
            1,
            "each column carries exactly one header bar"
        );
    }
    // The search button lives in the sidebar's bar, not in a row of its own.
    let sidebar_bar = descendants::<adw::HeaderBar>(split.sidebar().unwrap().upcast_ref())
        .into_iter()
        .next()
        .expect("the sidebar bar");
    assert!(
        descendants::<gtk4::Button>(sidebar_bar.upcast_ref())
            .into_iter()
            .any(|b| b.icon_name().is_some_and(|i| i.contains("search"))),
        "the search button sits in the sidebar's bar"
    );
    // The window controls live in the content column's bar.
    let content_bar = descendants::<adw::HeaderBar>(split.content().unwrap().upcast_ref())
        .into_iter()
        .next()
        .expect("the content bar");
    assert!(
        descendants::<gtk4::WindowControls>(content_bar.upcast_ref())
            .into_iter()
            .any(|c| c.side() == gtk4::PackType::End),
        "the window controls live in the content bar"
    );
    // The window holds the split view directly: nothing above either column.
    assert!(
        win.content()
            .and_downcast::<adw::NavigationSplitView>()
            .is_some(),
        "the split view is the window's own content"
    );
    win.close();
    Config::default().save().expect("config back off");
}

/// The window's own minimum width has to stay under what a small screen
/// allows: a content wider than its window also makes the header bar wider
/// than the window, and the close button at its right end falls outside.
/// Measured at 1030 px while the footer kept its four labels on one row.
pub(super) fn the_window_can_shrink_to_fit_a_small_screen() {
    let app = adw::Application::builder()
        .application_id("org.freedesktop.IBus.mangrs.test-window-min")
        .build();
    Config {
        debug_log: true,
        ..Config::default()
    }
    .save()
    .expect("config on");
    let win = crate::gui::content::build(&app, Some("debugging"));
    let split = descendants::<adw::NavigationSplitView>(win.upcast_ref())
        .into_iter()
        .next()
        .expect("the shell is a split view");
    let (min, _, _, _) = split.measure(gtk4::Orientation::Horizontal, -1);
    assert!(
        min <= 600,
        "the window cannot shrink below {min} px, so a narrower screen clips its close button"
    );
    win.close();
    Config::default().save().expect("config back off");
}

/// The close button must survive a resized window: at 700 px the header bar
/// (window level, outside the split view) still holds the window controls and
/// the sidebar has collapsed. This is the case that used to push the controls
/// past the window edge, because each page carried its own header bar at the
/// page's minimum width.
pub(super) fn the_window_controls_survive_a_narrow_window() {
    let app = adw::Application::builder()
        .application_id("org.freedesktop.IBus.mangrs.test-narrow-window")
        .build();
    Config {
        debug_log: true,
        ..Config::default()
    }
    .save()
    .expect("config on");
    let win = crate::gui::content::build(&app, Some("debugging"));
    win.set_default_size(700, 700);
    win.present();
    let ctx = gtk4::glib::MainContext::default();
    for _ in 0..40 {
        while ctx.pending() {
            ctx.iteration(false);
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    // Whichever pane is shown, one bar inside the window carries the controls.
    let end = descendants::<gtk4::WindowControls>(win.upcast_ref())
        .into_iter()
        .filter(|c| c.side() == gtk4::PackType::End)
        .find(|c| c.is_mapped() && c.allocation().x() >= 0 && c.width() > 0)
        .expect("a visible set of window controls");
    assert!(
        end.allocation().x() + end.width() <= win.width(),
        "the window controls end at {} px, past the window's {} px",
        end.allocation().x() + end.width(),
        win.width()
    );
    let split = descendants::<adw::NavigationSplitView>(win.upcast_ref())
        .into_iter()
        .next()
        .expect("the shell is a split view");
    assert!(
        split.is_collapsed(),
        "900 px is the collapse width, so 700 px is collapsed"
    );
    // The pages' own minimum (623 px) must not reach the window: a horizontal
    // scroller under the header bar keeps the bar at the window's width even
    // when the window is narrower than every page.
    let content_min = win
        .content()
        .map(|c| c.measure(gtk4::Orientation::Horizontal, -1).0)
        .unwrap_or(-1);
    assert!(
        content_min <= 480,
        "the window content asks for {content_min} px, so the window cannot be narrowed to its own minimum"
    );
    win.close();
    Config::default().save().expect("config back off");
}

/// The search button sits in the sidebar's header bar now, and pressing it has
/// to open the entry: the row it lives in starts hidden, and an entry inside a
/// hidden row is neither mapped nor focusable.
pub(super) fn the_search_button_opens_the_entry() {
    let app = adw::Application::builder()
        .application_id("org.freedesktop.IBus.mangrs.test-search-button")
        .build();
    Config::default().save().expect("config on");
    let win = crate::gui::content::build(&app, Some("typing"));
    win.set_default_size(1000, 700);
    win.present();
    let ctx = gtk4::glib::MainContext::default();
    let pump = |ticks: usize| {
        for _ in 0..ticks {
            while ctx.pending() {
                ctx.iteration(false);
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    };
    pump(60);
    let split = descendants::<adw::NavigationSplitView>(win.upcast_ref())
        .into_iter()
        .next()
        .expect("the shell is a split view");
    let sidebar = split.sidebar().expect("the sidebar page");
    let btn = descendants::<gtk4::Button>(sidebar.upcast_ref())
        .into_iter()
        .find(|b| {
            b.tooltip_text()
                .is_some_and(|t| t.contains("Tìm chức năng"))
        })
        .expect("the search button");
    let entry = descendants::<gtk4::SearchEntry>(sidebar.upcast_ref())
        .into_iter()
        .next()
        .expect("the search entry");
    assert!(!entry.is_visible(), "the entry starts hidden");
    btn.emit_clicked();
    pump(30);
    assert!(entry.is_visible(), "pressing the button opens the entry");
    assert!(
        entry.is_mapped(),
        "the entry is on screen, not just visible"
    );
    entry.set_text("ứng");
    pump(40);
    let content = split.content().expect("the content page");
    assert!(
        descendants::<gtk4::Label>(content.upcast_ref())
            .into_iter()
            .any(|l| l.text().contains("Ứng")),
        "typing in the entry lists matching rows over the page"
    );
    win.close();
    Config::default().save().expect("config back off");
}

pub(super) fn the_debug_page_opens_as_one_centred_column() {
    let app = adw::Application::builder()
        .application_id("org.freedesktop.IBus.mangrs.test-open-width")
        .build();
    let saved = Config::load();
    Config {
        debug_log: true,
        ..saved
    }
    .save()
    .expect("config on");
    let win = crate::gui::content::build(&app, Some("debugging"));
    win.present();
    for _ in 0..300 {
        while gtk4::glib::MainContext::default().iteration(false) {}
        if win.width() > 1 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    std::thread::sleep(std::time::Duration::from_millis(250));
    while gtk4::glib::MainContext::default().iteration(false) {}

    let split_view = descendants::<adw::NavigationSplitView>(win.upcast_ref());
    assert!(
        split_view.iter().all(|view| !view.is_collapsed()),
        "the sidebar stays open at the default size"
    );
    // No two-column body is left: the page is one centred column of groups,
    // the shape every other tab has.
    assert!(
        descendants::<gtk4::Box>(win.upcast_ref())
            .iter()
            .all(|box_| !box_.has_css_class("diag-body")),
        "the log and the tools are no longer side by side"
    );
    let pane = descendants::<gtk4::Box>(win.upcast_ref())
        .into_iter()
        .find(|box_| box_.has_css_class("log-pane"))
        .expect("the log pane");
    let mut node = pane.parent();
    let mut in_group = false;
    while let Some(ancestor) = node {
        if ancestor.is::<adw::PreferencesGroup>() {
            in_group = true;
            break;
        }
        node = ancestor.parent();
    }
    assert!(in_group, "the log pane sits in a preference group");
    win.close();
    Config::default().save().expect("config back off");
}

/// The merged rows share one title column sized from the window: a fixed
/// request kept every page wider than a narrowed window, and the value
/// controls ended up cut in half instead of sliding left.
pub(super) fn the_merged_rows_fit_the_window_width() {
    for (window, expected) in [
        (1180, 260),
        (900, 260),
        (700, 260),
        (600, 240),
        (400, 160),
        (300, 150),
    ] {
        assert_eq!(
            widgets::title_width_for(window),
            expected,
            "a {window}px window"
        );
    }
}

/// Standing on "Giới thiệu" and narrowing the window used to send the user
/// back to "Chung": collapsing hides the sidebar page, and mapping it again
/// makes the main list select its first row while the pinned About row loses
/// its selection. The page and its row must both survive the round trip.
pub(super) fn resizing_never_leaves_the_open_page() {
    let app = adw::Application::builder()
        .application_id("org.freedesktop.IBus.mangrs.test-about-resize")
        .build();
    Config::default().save().expect("config default");
    let win = crate::gui::content::build(&app, Some("typing"));
    win.set_default_size(1180, 740);
    win.present();
    let ctx = gtk4::glib::MainContext::default();
    let pump = || {
        for _ in 0..40 {
            while ctx.pending() {
                ctx.iteration(false);
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    };
    pump();
    let about_row = descendants::<gtk4::ListBoxRow>(win.upcast_ref())
        .into_iter()
        .find(|row| row.widget_name() == "about")
        .expect("the about row");
    let about_list = about_row.parent().and_downcast::<gtk4::ListBox>().unwrap();
    // A click, the way the user opens the page: the row activates, which is
    // what tells the window the user is now in the pinned list.
    about_row.activate();
    pump();
    let stack = descendants::<gtk4::Stack>(win.upcast_ref())
        .into_iter()
        .next()
        .expect("the page stack");
    assert_eq!(
        stack.visible_child_name().as_deref(),
        Some("about"),
        "selecting the row switches the page"
    );
    // A live drag, the way a pointer resizes: down through the collapse
    // width and back up, checking the page at every step.
    for w in (600..=1200).step_by(50) {
        win.set_default_size(w, 740);
        pump();
        assert_eq!(
            stack.visible_child_name().as_deref(),
            Some("about"),
            "the page changed while dragging the window to {w} px"
        );
    }
    let main_list = descendants::<gtk4::ListBox>(win.upcast_ref())
        .into_iter()
        .find(|l| !l.is_ancestor(&about_row))
        .expect("the main sidebar list");
    assert_eq!(
        about_list
            .selected_row()
            .map(|r| r.widget_name().to_string()),
        Some("about".to_string()),
        "the about row keeps its selection"
    );
    assert!(
        main_list.selected_row().is_none(),
        "the main list must not take the selection back"
    );
    win.close();
    Config::default().save().expect("config back off");
}

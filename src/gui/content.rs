// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! The window shell: the Adwaita navigation split view (sidebar + content),
//! page accelerators, and the wiring between every control and the save
//! funnel. The page contents themselves still live here and move to
//! `pages/*.rs` one commit at a time.

use super::*;

/// One settings save per burst of widget notifications: long enough to
/// swallow a spin button's steps, short enough that the engine's hot-reload
/// poll sees the value within its own second.
const SAVE_DEBOUNCE: std::time::Duration = std::time::Duration::from_millis(300);

// Per-process rebuild bookkeeping. Each `build()` installs a live-reload
// poller holding its own `Ui` — the rebuild removes the previous one or it
// would poll forever behind the closed window. `PENDING_REBUILD` keeps at
// most one language-rebuild idle: rapid double-picks replace the pending
// one instead of queueing a second window.
thread_local! {
    static PENDING_REBUILD: RefCell<Option<gtk4::glib::SourceId>> =
        const { RefCell::new(None) };
    /// The per-app popup this process opened, if any. A dialog-only process
    /// holds no settings window, so a second launch (the user opening the
    /// settings window) must know a popup is on screen instead of quitting.
    static POPUP: RefCell<Option<gtk4::Window>> = const { RefCell::new(None) };
}

/// True while this process shows the per-app popup.
pub(super) fn popup_is_open() -> bool {
    POPUP.with(|popup| popup.borrow().as_ref().is_some_and(|w| w.is_visible()))
}

pub(super) fn present_popup() -> bool {
    POPUP.with(|popup| {
        if let Some(window) = popup.borrow().as_ref() {
            window.present();
            true
        } else {
            false
        }
    })
}

/// Build the whole settings window (pages, shell, wiring) and present it.
/// Returns the window so the language rebuild and tests hold it directly —
/// GTK's own `app.windows()` proved unreliable to depend on.
#[allow(deprecated)]
pub(super) fn build(app: &adw::Application, initial_page: Option<&str>) -> adw::ApplicationWindow {
    build_inner(app, initial_page, true).0
}

/// Only the per-app timing window, never the settings window: a hotkey asked
/// for one app and nothing else may appear. `None` when no request was
/// waiting (nothing to show, nothing to keep the process alive).
pub(super) fn build_dialog_only(app: &adw::Application) -> Option<gtk4::Window> {
    build_inner(app, Some("rules"), false).2
}

fn build_inner(
    app: &adw::Application,
    initial_page: Option<&str>,
    present: bool,
) -> (adw::ApplicationWindow, Rc<Ui>, Option<gtk4::Window>) {
    let config = Config::load();
    let macros = Macros::load();
    let ui = widgets();
    ui.refresh(&config, &macros);

    // --- pages: grouped-card settings style (section header + cards) ---

    // There is no restart button: every settings change reaches the panel
    // menu and the engine live (the config hot-reload on the engine's run
    // loop re-emits per-item panel updates within a second), so a restart
    // is never part of using this window. Only a new engine BINARY or
    // component XML needs one — the installer performs it.

    // ===== Page 1: Chung — the everyday page, on its own preferences file.
    let typing_page = pages::typing::build(&ui);

    // ===== Page 2: Dấu & tự động — tone style and automatic behaviour.
    let tone_page = pages::tone::build(&ui);

    // ===== Page 3: Gõ tắt — switches, formats and the macro editor.
    let macro_page = pages::macros::build(&ui);

    // ===== Page 3b: Emoji — shortcode typing and the user's own table.
    let emoji_page = pages::emoji::build(&ui);

    // ===== Page 5: Luật — chip, quick-add, list editor, preview.
    let rules_page = pages::rules::build(&ui);

    // ===== Page 6: Cài đặt nâng cao — icon, backup, reset.
    let other_page = pages::other::build(&ui);

    // ===== Page 7: Thử nghiệm — every gated feature on one tab.
    let experimental_page = pages::experimental::build(&ui);

    // ===== Page 7: Tinh chỉnh — uinput pacing + X11/XIM workarounds.
    let tune_page = pages::tune::build(&ui);

    // ===== Page: Gỡ lỗi — log tools and diagnostics, reachable only while
    // debug mode is on (its sidebar row is inserted on demand).
    let debug_page = pages::debug::build(&ui);

    // ===== Page 8: Giới thiệu — feature highlights + the about dialog.
    let about_page = pages::about::build();

    // ===== Page 6: Menu panel — the popup designer.
    let panel_page = pages::panel::build(&ui);
    let hotkeys_page = pages::hotkeys::build(&ui);

    // Content: one page per section, crossfading. Stack names are stable —
    // the engine opens pages with `--page=<name>`.
    // (stack name, sidebar label, symbolic icon from the icon theme)
    let pages: [(&str, String, &str); 12] = [
        (
            "typing",
            t("pages.typing", "Chung"),
            "input-keyboard-symbolic",
        ),
        (
            "tone",
            t("pages.tone", "Dấu & Chính tả"),
            "accessories-character-map-symbolic",
        ),
        (
            "tune",
            t("pages.tune", "Tùy chỉnh gõ"),
            "applications-engineering-symbolic",
        ),
        (
            "macros",
            t("pages.macros", "Gõ tắt & Gợi ý"),
            "edit-find-replace-symbolic",
        ),
        ("emoji", t("pages.emoji", "Emoji"), "face-smile-symbolic"),
        (
            "rules",
            t("pages.rules", "Ứng dụng"),
            "focus-windows-symbolic",
        ),
        (
            "panel",
            t("pages.panel", "Menu panel"),
            "view-list-symbolic",
        ),
        (
            "hotkeys",
            t("pages.hotkeys", "Phím tắt"),
            "preferences-desktop-keyboard-shortcuts-symbolic",
        ),
        (
            "experimental",
            t("pages.experimental", "Thử nghiệm"),
            "applications-science-symbolic",
        ),
        (
            "other",
            t("pages.other", "Cài đặt nâng cao"),
            "emblem-system-symbolic",
        ),
        (
            "debugging",
            t("pages.debugging", "Gỡ lỗi"),
            "utilities-terminal-symbolic",
        ),
        (
            "about",
            t("pages.about", "Giới thiệu"),
            "help-about-symbolic",
        ),
    ];
    let pages_refs: [(&str, &str, &str); 12] = std::array::from_fn(|i| {
        let (name, title, icon) = &pages[i];
        (*name, title.as_str(), *icon)
    });
    let page_boxes: [&gtk4::Widget; 12] = [
        typing_page.upcast_ref(),
        tone_page.upcast_ref(),
        tune_page.upcast_ref(),
        macro_page.upcast_ref(),
        emoji_page.upcast_ref(),
        rules_page.upcast_ref(),
        panel_page.upcast_ref(),
        hotkeys_page.upcast_ref(),
        experimental_page.upcast_ref(),
        other_page.upcast_ref(),
        debug_page.upcast_ref(),
        about_page.upcast_ref(),
    ];
    let stack = gtk4::Stack::new();
    stack.set_transition_type(gtk4::StackTransitionType::Crossfade);
    stack.set_vexpand(true);
    stack.set_hexpand(true);
    for ((name, title, _icon), content) in pages_refs.iter().zip(page_boxes) {
        stack.add_titled(content, Some(name), title);
    }
    // The page the user is viewing, kept current for the language rebuild —
    // the new window must reopen exactly where they were. The stack's own
    // notify covers every jump (sidebar picks, the experimental gate's
    // landing), not just the pick handler.
    let current_page = Rc::new(RefCell::new("typing".to_string()));
    {
        let current_page = current_page.clone();
        stack.connect_visible_child_name_notify(move |stack| {
            if let Some(name) = stack.visible_child_name() {
                *current_page.borrow_mut() = name.to_string();
            }
        });
    }

    // --- Adwaita shell: sidebar + content -----------------------------------
    // GNOME Settings layout: a navigation sidebar picks the page, the
    // content toolbar view holds the header (dynamic title) and the stack.
    let split_view = adw::NavigationSplitView::new();
    split_view.set_sidebar_width_fraction(0.24);

    let title_label = gtk4::Label::new(Some("Chung"));
    title_label.add_css_class("title");
    let sidebar_btn = gtk4::Button::from_icon_name("sidebar-show-symbolic");
    sidebar_btn.set_visible(false);

    // Sidebar rows in GNOME Settings groups: the everyday pages, the
    // feature targets, the advanced ones — one thin separator between
    // groups — and About pinned below an expanding spacer.
    let sidebar_list = gtk4::ListBox::new();
    sidebar_list.add_css_class("navigation-sidebar");
    let about_list = gtk4::ListBox::new();
    about_list.add_css_class("navigation-sidebar");
    let mut page_rows: Vec<(String, gtk4::ListBoxRow)> = Vec::new();
    /// One navigation row: icon + label, the accessible label and tooltip
    /// carry the full text, long labels ellipsize at the end. `warn` tints
    /// the label with the theme's warning amber (the "Thử nghiệm" tab).
    fn nav_row(title: &str, icon: &str, name: &str, warn: bool) -> gtk4::ListBoxRow {
        let row = gtk4::ListBoxRow::new();
        let h = gtk4::Box::new(Orientation::Horizontal, 12);
        // A little breathing room: navigation-sidebar's padding alone leaves
        // the icon glued to the window edge.
        h.set_margin_start(6);
        h.append(&gtk4::Image::from_icon_name(icon));
        let label = gtk4::Label::new(Some(title));
        // Tab names read as headings, the way GNOME Settings letter its list.
        label.add_css_class("heading");
        if warn {
            label.add_css_class("warning");
        }
        label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        label.set_hexpand(true);
        label.set_xalign(0.0);
        h.append(&label);
        row.set_child(Some(&h));
        // The row carries its stack name; the selection handler reads it.
        row.set_widget_name(name);
        row.set_tooltip_text(Some(title));
        row.update_property(&[gtk4::accessible::Property::Label(title)]);
        row
    }
    /// One thin group separator: not selectable, not focusable, identical
    /// margins above and below.
    fn separator_row() -> gtk4::ListBoxRow {
        let row = gtk4::ListBoxRow::new();
        row.set_selectable(false);
        row.set_activatable(false);
        row.set_focusable(false);
        row.set_can_target(false);
        let sep = gtk4::Box::new(Orientation::Vertical, 0);
        sep.set_margin_top(3);
        sep.set_margin_bottom(3);
        sep.append(&gtk4::Separator::new(Orientation::Horizontal));
        row.set_child(Some(&sep));
        row
    }
    let label_of = |name: &str| {
        pages_refs
            .iter()
            .find(|(n, _, _)| *n == name)
            .map(|(_, title, _)| title.as_ref())
            .unwrap_or("")
    };
    let icon_of = |name: &str| {
        pages_refs
            .iter()
            .find(|(n, _, _)| *n == name)
            .map(|(_, _, icon)| *icon)
            .unwrap_or("")
    };
    let groups: [&[&str]; 3] = [
        &["typing", "tone", "tune", "macros", "emoji"],
        &["rules", "panel", "hotkeys"],
        &["experimental", "other"],
    ];
    for (gi, group) in groups.iter().copied().enumerate() {
        if gi > 0 {
            sidebar_list.append(&separator_row());
        }
        for name in group {
            // A name with no page in the stack would build a blank row that
            // still takes clicks; the stack is the only authority.
            debug_assert!(
                pages_refs.iter().any(|(n, _, _)| n == name),
                "sidebar group names a page that does not exist: {name}"
            );
            let row = nav_row(label_of(name), icon_of(name), name, *name == "experimental");
            sidebar_list.append(&row);
            page_rows.push((name.to_string(), row.clone()));
        }
    }
    // The one conditional row: "Gỡ lỗi" exists in the sidebar only while
    // debug mode is on. Its page is always in the stack, so toggling the
    // switch never rebuilds or loses anything.
    let debug_row = nav_row(
        label_of("debugging"),
        icon_of("debugging"),
        "debugging",
        false,
    );
    page_rows.push(("debugging".to_string(), debug_row.clone()));
    let about_row = nav_row(label_of("about"), icon_of("about"), "about", false);
    // The pinned About group keeps the same separator style above it.
    about_list.append(&separator_row());
    about_list.append(&about_row);
    // The download icon rides at the right edge of the About row, so a release
    // is offered where a release is looked for, without a row of its own.
    {
        let badge = crate::gui::update_check::badge();
        if let Some(row_box) = about_row.child().and_downcast::<gtk4::Box>() {
            row_box.append(&badge);
        }
        let badge_for_watch = badge.clone();
        gtk4::glib::idle_add_local_once(move || {
            crate::gui::update_check::watch(&badge_for_watch);
        });
        // A click on the badge belongs to it: the row would otherwise also
        // open the About page and hide the browser launch.
        badge.connect_clicked(|_| {});
    }
    page_rows.push(("about".to_string(), about_row.clone()));
    // refresh() ran before the sidebar existed: apply the gate presentation
    // once more now that every page row is in place (lock/defaults only —
    // the tab never hides).
    ui.set_experimental_sensitive(config.experimental_features);
    if !config.experimental_features {
        ui.show_experimental_defaults();
    }
    // Owned copies for the 'static signal handlers (the const PAGES they
    // replaced lives only in the content file now).
    let app_name = t("app.name", "MăngRS");
    let page_titles: Vec<(String, String)> = pages
        .iter()
        .map(|(name, title, _)| (name.to_string(), title.clone()))
        .collect();
    // One pick handler for both lists: switch the stack, set the header
    // title, reveal the content when collapsed — and keep exactly one
    // selected row across the two lists.
    type PagePick = Rc<dyn Fn(Option<&gtk4::ListBoxRow>)>;
    let page_titles_for_initial = page_titles.clone();
    let pick: PagePick = {
        let stack = stack.clone();
        let title_label = title_label.clone();
        let split_view = split_view.clone();
        let app_name = app_name.clone();
        Rc::new(move |some_row| {
            let Some(row) = some_row else {
                return;
            };
            let name = row.widget_name().to_string();
            let title = page_titles
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, title)| title.as_str())
                .unwrap_or(&app_name);
            stack.set_visible_child_name(&name);
            title_label.set_text(title);
            // Picking a page while collapsed shows the content again, like
            // GNOME Settings on a phone-shaped window.
            if split_view.is_collapsed() {
                split_view.set_show_content(true);
            }
        })
    };
    // Which list the user is actually in. Hiding and mapping the sidebar again
    // (a resize across the collapse width) makes GtkListBox select its first
    // row on its own, with no click and no focus, which carried the user off
    // the pinned About page and back to "Chung". A selection counts as a pick
    // only when its list holds focus or the user last activated that list; the
    // stray one is dropped so the sidebar keeps one highlighted row.
    let about_owns = Rc::new(std::cell::Cell::new(false));
    {
        let pick_rows = pick.clone();
        let about_list = about_list.clone();
        let about_after_pick = about_list.clone();
        let owner = about_owns.clone();
        sidebar_list.connect_row_selected(move |list, some_row| {
            if !list.is_mapped() {
                return;
            }
            if !(list.has_focus() || !owner.get()) {
                if some_row.is_some() {
                    list.select_row(None::<&gtk4::ListBoxRow>);
                }
                return;
            }
            pick_rows(some_row);
            if some_row.is_some() {
                // One selection at a time across the two lists.
                about_list.select_row(None::<&gtk4::ListBoxRow>);
            }
        });
        let owner = about_owns.clone();
        let pick_activated = pick.clone();
        sidebar_list.connect_row_activated(move |_, row| {
            owner.set(false);
            about_after_pick.select_row(None::<&gtk4::ListBoxRow>);
            pick_activated(Some(row));
        });
    }
    {
        let pick_about = pick.clone();
        let main_list = sidebar_list.clone();
        let owner = about_owns.clone();
        about_list.connect_row_selected(move |list, some_row| {
            if !list.is_mapped() {
                return;
            }
            if !(list.has_focus() || owner.get()) {
                if some_row.is_some() {
                    list.select_row(None::<&gtk4::ListBoxRow>);
                }
                return;
            }
            pick_about(some_row);
            if some_row.is_some() {
                main_list.select_row(None::<&gtk4::ListBoxRow>);
            }
        });
        let owner = about_owns.clone();
        let pick_about_activated = pick.clone();
        let main_list = sidebar_list.clone();
        about_list.connect_row_activated(move |_, row| {
            owner.set(true);
            // A real pick leaves one highlight: the click that opened the
            // pinned page must drop the sidebar's own, whether or not the
            // sidebar is remapped later.
            main_list.select_row(None::<&gtk4::ListBoxRow>);
            pick_about_activated(Some(row));
        });
        // The grab above can also land after the page was put back, leaving
        // the main list holding a second highlight while the user is on the
        // pinned page. Every time the sidebar appears, only the owning list
        // may hold a selection.
        let main_list = sidebar_list.clone();
        let owner = about_owns.clone();
        sidebar_list.connect_map(move |list| {
            let main_list = main_list.clone();
            let owner = owner.clone();
            gtk4::glib::idle_add_local_once(move || {
                if owner.get() && !main_list.has_focus() {
                    main_list.select_row(None::<&gtk4::ListBoxRow>);
                }
                let _ = list;
            });
        });
    }

    // Programmatic page jump for the non-widget code paths: the experimental
    // gate closes its tab while the user may be standing on it and lands
    // them on "Cài đặt nâng cao". select_row drives the same row_selected
    // handler the clicks use, so the stack, the title and the single
    // selection all stay in sync.
    {
        let list = sidebar_list.clone();
        // GObject clones are new references, so the shared list stays cheap
        // and the search jump below keeps its own copy of page_rows.
        let page_rows = page_rows.clone();
        let owner = about_owns.clone();
        *ui.sidebar_select.borrow_mut() = Some(Rc::new(move |name: &str| {
            for (n, row) in &page_rows {
                if n == name {
                    owner.set(false);
                    list.select_row(Some(row));
                    break;
                }
            }
        }));
    }

    // Show or remove the debug row, and land on "Cài đặt nâng cao" when the
    // page the user is standing on is the one that just went away (the
    // switch that removes it lives there).
    {
        let list = sidebar_list.clone();
        let row = debug_row.clone();
        let select = ui.sidebar_select.borrow().clone();
        let hook: Rc<dyn Fn(bool)> = Rc::new(move |visible: bool| {
            if visible {
                if row.parent().is_none() {
                    list.append(&row);
                }
                return;
            }
            let here = row.is_selected();
            if row.parent().is_some() {
                list.remove(&row);
            }
            if here {
                if let Some(select) = &select {
                    select("other");
                }
            }
        });
        hook(config.debug_log);
        *ui.debug_tab.borrow_mut() = Some(hook);
    }

    // Search lives in the sidebar: the magnifier button stays visible and
    // TOGGLES the entry beside it — the second press hides it again (Esc
    // and jumping to a result do the same). Typing overlays the matching
    // rows over the content.
    let search_btn = gtk4::Button::from_icon_name("system-search-symbolic");
    search_btn.add_css_class("flat");
    search_btn.set_tooltip_text(Some(&t("search.tooltip", "Tìm chức năng trong mọi trang")));
    let search_entry = gtk4::SearchEntry::new();
    search_entry.set_placeholder_text(Some(&t("search.placeholder", "Tìm chức năng…")));
    search_entry.set_hexpand(true);
    search_entry.set_visible(false);
    // The entry lives in its own row under the header bar and only exists
    // while it is open: the button that opens it sits in the sidebar's own
    // bar, so a closed search leaves no empty strip there.
    let search_box = gtk4::Box::new(Orientation::Horizontal, 6);
    search_box.set_margin_top(6);
    search_box.set_margin_bottom(6);
    search_box.set_margin_start(6);
    search_box.set_margin_end(6);
    search_box.append(&search_entry);
    search_box.set_visible(false);
    search_entry.connect_visible_notify(|entry| {
        // `get_visible`, not `is_visible`: the notify fires before the row is
        // shown, so the ancestor-aware check is still false here and the row
        // would never appear. Closing the entry (Esc, a jump to a result) goes
        // through here too, and takes the row with it.
        if let Some(row) = entry.parent() {
            row.set_visible(entry.get_visible());
        }
    });
    {
        let entry = search_entry.clone();
        let row = search_box.clone();
        search_btn.connect_clicked(move |_| {
            let show = !entry.is_visible();
            // The row first: an entry inside a hidden row is not mapped, and an
            // unmapped widget cannot take focus.
            row.set_visible(show);
            entry.set_visible(show);
            if show {
                // The split view moves focus back to the page when the row
                // appears, so focus lands one frame later.
                let entry = entry.clone();
                gtk4::glib::timeout_add_local_once(
                    std::time::Duration::from_millis(50),
                    move || {
                        entry.grab_focus();
                    },
                );
            } else {
                entry.set_text("");
            }
        });
    }
    let sidebar_box = gtk4::Box::new(Orientation::Vertical, 0);
    sidebar_box.append(&search_box);
    // The main list keeps its natural height; an expanding spacer pins the
    // About group to the bottom of the sidebar.
    sidebar_box.append(&sidebar_list);
    let spacer = gtk4::Box::new(Orientation::Vertical, 0);
    spacer.set_vexpand(true);
    sidebar_box.append(&spacer);
    sidebar_box.append(&about_list);
    // Each column carries its own bar, so both start at the top of the window
    // and neither leaves an empty strip above its first row. The search button
    // sits in the sidebar's bar; the title and the window controls in the
    // content's.
    let sidebar_bar = adw::HeaderBar::new();
    sidebar_bar.pack_start(&search_btn);
    let sidebar_toolbar = adw::ToolbarView::new();
    sidebar_toolbar.add_top_bar(&sidebar_bar);
    sidebar_toolbar.set_content(Some(&sidebar_box));
    let sidebar_page = adw::NavigationPage::builder()
        .title(&app_name)
        .child(&sidebar_toolbar)
        .build();

    let page_overlay = gtk4::Overlay::new();
    page_overlay.set_child(Some(&stack));

    // --- search: the sidebar entry, results over every page -----------------
    // Typing in the sidebar entry shows a flat list of matching rows across
    // ALL pages, and activating a result jumps to that page through the
    // sidebar (title and selection stay in sync). The index is built once
    // from the finished page trees.
    let results_list = gtk4::ListBox::new();
    results_list.add_css_class("boxed-list");
    results_list.set_selection_mode(gtk4::SelectionMode::None);
    let no_results = gtk4::Label::new(Some(&t("search.none", "Không có kết quả")));
    no_results.add_css_class("dim-label");
    let results_box = gtk4::Box::new(Orientation::Vertical, 12);
    // Opaque page background so the results cover the stack underneath.
    results_box.add_css_class("background");
    results_box.set_margin_start(12);
    results_box.set_margin_end(12);
    results_box.set_margin_top(12);
    results_box.set_margin_bottom(12);
    results_box.append(&results_list);
    results_box.append(&no_results);
    let results_scroll = gtk4::ScrolledWindow::new();
    results_scroll.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Automatic);
    results_scroll.set_child(Some(&results_box));
    results_scroll.set_visible(false);
    page_overlay.add_overlay(&results_scroll);

    // One hit per page (jump target) plus every named row inside it.
    struct SearchHit {
        page_name: &'static str,
        page_title: String,
        title: String,
        subtitle: String,
    }
    fn collect_rows(
        w: &gtk4::Widget,
        page_name: &'static str,
        page_title: &str,
        out: &mut Vec<SearchHit>,
    ) {
        if let Some(row) = w.downcast_ref::<adw::PreferencesRow>() {
            let title = row.title().to_string();
            if !title.is_empty() {
                let subtitle = w
                    .downcast_ref::<adw::ActionRow>()
                    .and_then(|r| r.subtitle())
                    .map(|s| s.to_string())
                    .unwrap_or_default();
                out.push(SearchHit {
                    page_name,
                    page_title: page_title.to_string(),
                    title,
                    subtitle,
                });
            }
        }
        let mut child = w.first_child();
        while let Some(c) = child {
            collect_rows(&c, page_name, page_title, out);
            child = c.next_sibling();
        }
    }
    let mut index: Vec<SearchHit> = Vec::new();
    for ((name, title, _), content) in pages_refs.iter().zip(&page_boxes) {
        index.push(SearchHit {
            page_name: name,
            page_title: (*title).to_string(),
            title: (*title).to_string(),
            subtitle: t("search.page_kind", "Trang"),
        });
        collect_rows(content, name, title, &mut index);
    }

    {
        let results_list = results_list.clone();
        let no_results = no_results.clone();
        let results_scroll = results_scroll.clone();
        search_entry.connect_changed(move |entry| {
            let query = entry.text().trim().to_lowercase();
            if query.is_empty() {
                results_scroll.set_visible(false);
                return;
            }
            let hits: Vec<&SearchHit> = index
                .iter()
                .filter(|h| {
                    h.title.to_lowercase().contains(&query)
                        || h.subtitle.to_lowercase().contains(&query)
                })
                .collect();
            while let Some(row) = results_list.row_at_index(0) {
                results_list.remove(&row);
            }
            for hit in &hits {
                let row = gtk4::ListBoxRow::new();
                let b = gtk4::Box::new(Orientation::Horizontal, 12);
                b.set_margin_start(10);
                b.set_margin_end(10);
                b.set_margin_top(6);
                b.set_margin_bottom(6);
                let title = gtk4::Label::new(Some(&hit.title));
                title.set_halign(gtk4::Align::Start);
                title.set_hexpand(true);
                title.set_ellipsize(gtk4::pango::EllipsizeMode::End);
                let page = gtk4::Label::new(Some(hit.page_title.as_str()));
                page.add_css_class("dim-label");
                b.append(&title);
                b.append(&page);
                row.set_child(Some(&b));
                // The row carries the page's stack name for the jump.
                row.set_widget_name(hit.page_name);
                results_list.append(&row);
            }
            results_list.set_visible(!hits.is_empty());
            no_results.set_visible(hits.is_empty());
            results_scroll.set_visible(true);
        });
    }
    {
        let entry = search_entry.clone();
        search_entry.connect_stop_search(move |_| {
            // Esc: collapse the entry with the query cleared; the
            // magnifier stays and toggles it back.
            entry.set_text("");
            entry.set_visible(false);
        });
    }
    {
        let entry = search_entry.clone();
        let page_rows = page_rows.clone();
        results_list.connect_row_activated(move |_, row| {
            let name = row.widget_name().to_string();
            // Selecting the sidebar row drives stack + title, exactly like a
            // manual page pick — the row may live in the main list or the
            // pinned About list.
            let target = page_rows
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, r)| r.clone());
            if let Some(row) = target {
                if let Some(list) = row.parent().and_downcast::<gtk4::ListBox>() {
                    list.select_row(Some(&row));
                }
            }
            entry.set_text("");
            // The jump found the page: collapse the entry.
            entry.set_visible(false);
        });
    }

    let window_bar = adw::HeaderBar::new();
    window_bar.set_title_widget(Some(&title_label));
    window_bar.pack_start(&sidebar_btn);
    // The bar must keep its width at every window size, and a toolbar view is
    // never narrower than its content's minimum — which is the widest page
    // (623 px). A horizontal scroller does not propagate that minimum, so the
    // page slides sideways below it instead of widening the bar past the
    // window and taking the close button with them.
    let pane_scroller = gtk4::ScrolledWindow::new();
    // Never horizontally: with a scrollbar the page kept its natural width and
    // slid under the window's edge, so a narrowed window showed the right half
    // of every row cut off. Given the viewport's width instead, the rows
    // reflow — which is what shrinking a window is supposed to do.
    pane_scroller.set_policy(gtk4::PolicyType::Never, gtk4::PolicyType::Never);
    pane_scroller.set_propagate_natural_width(false);
    pane_scroller.set_child(Some(&page_overlay));
    let content_toolbar = adw::ToolbarView::new();
    content_toolbar.add_top_bar(&window_bar);
    content_toolbar.set_content(Some(&pane_scroller));
    let content_page = adw::NavigationPage::builder()
        .title(&app_name)
        .child(&content_toolbar)
        .build();

    split_view.set_sidebar(Some(&sidebar_page));
    split_view.set_content(Some(&content_page));

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title(&app_name)
        .default_width(1180)
        .default_height(740)
        .content(&split_view)
        .build();
    // X11/XWayland reads the icon from the window; Wayland derives it from
    // the app id and the installed desktop file instead.
    window.set_icon_name(Some("mangrs"));

    // The merged rows share one title column, sized from the window: a fixed
    // request made every page wider than a narrowed window, and the value
    // controls were cut in half instead of sliding left.
    {
        let window = window.clone();
        window.connect_notify_local(Some("width"), move |window, _| {
            crate::gui::widgets::sync_row_title_widths(window.width());
        });
    }

    // Collapse the sidebar into an overlay pattern on narrow widths: the
    // toggle button (visible only while collapsed) flips between the page
    // and the sidebar list. NavigationSplitView has no manual show-sidebar —
    // collapsed mode is managed through show-content. The width has to stay
    // above the window's own minimum (the sidebar plus the widest page), or
    // the window can never be narrowed into the breakpoint and the sidebar
    // never collapses at all.
    let bp = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
        adw::BreakpointConditionLengthType::MaxWidth,
        900.0,
        adw::LengthUnit::Px,
    ));
    bp.add_setter(&split_view, "collapsed", Some(&true.to_value()));
    bp.add_setter(&split_view, "show-content", Some(&true.to_value()));
    bp.add_setter(&sidebar_btn, "visible", Some(&true.to_value()));
    window.add_breakpoint(bp);
    {
        let split_view = split_view.clone();
        sidebar_btn.connect_clicked(move |_| {
            split_view.set_show_content(!split_view.shows_content());
        });
    }
    {
        // Collapsing hides the sidebar page and uncollapsing maps it again,
        // and on that re-map the main list selects its first row by itself.
        // The pinned About row loses its selection at the same moment, so the
        // user standing on "Giới thiệu" was carried back to "Chung" by a
        // resize. The page open before the change is put back once the re-map
        // has run, which re-selects its row and the stack together.
        let stack = stack.clone();
        let page_rows = page_rows.clone();
        split_view.connect_notify_local(Some("collapsed"), move |_, _| {
            let Some(name) = stack.visible_child_name().map(|n| n.to_string()) else {
                return;
            };
            let stack = stack.clone();
            let page_rows = page_rows.clone();
            gtk4::glib::idle_add_local_once(move || {
                if let Some((_, row)) = page_rows.iter().find(|(n, _)| *n == name) {
                    if let Some(list) = row.parent().and_downcast::<gtk4::ListBox>() {
                        list.select_row(Some(row));
                    }
                }
                stack.set_visible_child_name(&name);
            });
        });
    }

    // Keyboard: close and quit, Ctrl+F for the sidebar search, plus
    // Alt+0..9 to jump straight to a page (an accelerator takes one
    // character after Alt, so the 11th page has none — installing
    // "<Alt>10" only warned and did nothing).
    app.set_accels_for_action("window.close", &["<Control>w"]);
    let quit = gtk4::gio::SimpleAction::new("quit", None);
    {
        let app = app.clone();
        quit.connect_activate(move |_, _| app.quit());
    }
    app.add_action(&quit);
    app.set_accels_for_action("app.quit", &["<Control>q"]);
    let search_action = gtk4::gio::SimpleAction::new("search", None);
    {
        let entry = search_entry.clone();
        search_action.connect_activate(move |_, _| {
            entry.set_visible(true);
            entry.grab_focus();
        });
    }
    window.add_action(&search_action);
    app.set_accels_for_action("win.search", &["<Control>f"]);
    for (i, (_, row)) in page_rows.iter().enumerate() {
        let action = gtk4::gio::SimpleAction::new(&format!("page-{}", i + 1), None);
        {
            // The row's own parent list — the main pages or the pinned
            // About list — selects it and drives the stack.
            let row = row.clone();
            let owner = about_owns.clone();
            action.connect_activate(move |_, _| {
                if let Some(list) = row.parent().and_downcast::<gtk4::ListBox>() {
                    owner.set(row.widget_name() == "about");
                    list.select_row(Some(&row));
                }
            });
        }
        window.add_action(&action);
        if i < 10 {
            app.set_accels_for_action(&format!("win.page-{}", i + 1), &[&format!("<Alt>{i}")]);
        }
    }

    // The focused-app chip refreshes when the window loses focus: at that
    // moment the app the user switched to becomes focused, and that is the
    // app they came here to target. No refresh at startup — the settings
    // window itself is the focused window then, which names nothing useful.
    {
        let ui = ui.clone();
        let controller = gtk4::EventControllerFocus::new();
        controller.connect_leave(move |_| {
            ui.refresh_rule_focus();
        });
        window.add_controller(controller);
    }

    // Open a specific page when spawned with `--page=<name>` (menu items).
    // Old page names from earlier layouts are mapped onto the current ones.
    let wanted = match initial_page {
        Some("general") | None => "typing",
        // The technical page's own name, for completeness.
        Some("tune") => "tune",
        Some("hotkeys") | Some("shortcuts") => "hotkeys",
        Some("backup") => "other",
        // The old "apps" page was the app rules page.
        Some("apps") => "rules",
        Some("menupanel") => "panel",
        Some(other) => other,
    };
    let (_, wanted_row) = page_rows
        .iter()
        .find(|(n, _)| n == wanted)
        .unwrap_or(&page_rows[0]);
    let wanted_title = page_titles_for_initial
        .iter()
        .find(|(n, _)| n == wanted)
        .map(|(_, title)| title.clone())
        .unwrap_or_default();
    // The row's own list selects it — the main pages or the pinned About —
    // and the page is shown here rather than through the selection handler,
    // which ignores a selection made before the sidebar is mapped.
    if let Some(list) = wanted_row.parent().and_downcast::<gtk4::ListBox>() {
        list.select_row(Some(wanted_row));
    }
    stack.set_visible_child_name(wanted);
    let wanted_title = if wanted_title.is_empty() {
        app_name.clone()
    } else {
        wanted_title
    };
    title_label.set_text(&wanted_title);

    // The write the debounced funnel ends in, and the immediate one the
    // language rebuild needs: it re-reads config.toml as soon as it runs, so
    // a deferred save would hand it the old language.
    let write_now: Rc<dyn Fn()> = {
        let window_for_save = window.clone();
        let ui_for_save = ui.clone();
        Rc::new(move || match ui_for_save.save_all() {
            // The change is live: the engine's run-loop hot-reload applies it
            // and refreshes the panel menu within a second.
            Ok(()) => {}
            Err(e) => alert(&window_for_save, &e.to_string()),
        })
    };
    let save_now: Rc<dyn Fn()> = {
        let ui_for_save = ui.clone();
        let write_now = Rc::clone(&write_now);
        Rc::new(move || {
            if !ui_for_save.suppress_save.get() {
                write_now();
            }
        })
    };
    {
        let write = Rc::clone(&write_now);
        // One save per burst: a spin button reports every step and a typed
        // range reports every digit, so saving inline stalled the main loop.
        // The engine polls the file, so the coalesced write loses nothing.
        let pending = Rc::new(Cell::new(false));
        // A save still waiting on the debounce must not die with the window:
        // the last knob turn before a close is the user's.
        {
            let write = Rc::clone(&write);
            let pending = Rc::clone(&pending);
            window.connect_close_request(move |_| {
                if pending.replace(false) {
                    write();
                }
                gtk4::glib::Propagation::Proceed
            });
        }
        let ui_for_save = ui.clone();
        let save = move || {
            // Programmatic widget updates (external_reload) fire the same
            // handlers; saving then would write back what we just read.
            if ui_for_save.suppress_save.get() || pending.get() {
                return;
            }
            pending.set(true);
            let write_later = Rc::clone(&write);
            let pending_later = Rc::clone(&pending);
            gtk4::glib::timeout_add_local_once(SAVE_DEBOUNCE, move || {
                pending_later.set(false);
                write_later();
            });
        };
        // The rule rows are created by `refresh`, so they save through this
        // handle instead of a closure captured at build time.
        *ui.save_cb.borrow_mut() = Some(Rc::new(save.clone()));
        *ui.save_now_cb.borrow_mut() = Some(Rc::clone(&save_now));
        wire_switch_saves(&ui, Rc::new(save.clone()));
        wire_debug_mode(&ui);
        wire_debug_tab(&ui);
        {
            let s = Rc::clone(&save_now);
            ui.retone_choice.connect_selected_notify(move |_| s());
        }
        {
            let s = Rc::clone(&save_now);
            ui.suggest_language.connect_selected_notify(move |_| s());
        }
        {
            let s = Rc::clone(&save_now);
            ui.dodge_fix.connect_selected_notify(move |_| s());
        }
        {
            let s = Rc::clone(&save_now);
            ui.method.connect_selected_notify(move |_| s());
        }
        {
            let s = Rc::clone(&save_now);
            ui.mode.connect_selected_notify(move |_| s());
        }
        {
            let s = Rc::clone(&save_now);
            ui.charset.connect_selected_notify(move |_| s());
        }
        {
            let s = Rc::clone(&save_now);
            ui.preferred_backend.connect_selected_notify(move |_| s());
        }
        {
            let s = Rc::clone(&save_now);
            ui.w2u.connect_selected_notify(move |_| s());
        }
        {
            let s = Rc::clone(&save_now);
            ui.extended_onsets.connect_selected_notify(move |_| s());
        }
        {
            let s = Rc::clone(&save_now);
            ui.macro_timing.connect_selected_notify(move |_| s());
        }
        {
            let s = Rc::clone(&save_now);
            ui.backspace_tone.connect_selected_notify(move |_| s());
        }
        {
            let s = Rc::clone(&save_now);
            ui.nav_key_while_preedit
                .connect_selected_notify(move |_| s());
        }
        {
            let s = Rc::clone(&save_now);
            ui.bracket.connect_selected_notify(move |_| s());
        }
        {
            let s = Rc::clone(&save_now);
            ui.time_format.connect_selected_notify(move |_| s());
        }
        {
            let s = Rc::clone(&save_now);
            ui.date_format.connect_selected_notify(move |_| s());
        }
        // Picking a language saves through the funnel, then rebuilds the
        // window in place: every text re-resolves through t() in the new
        // language, landing on the page being viewed. The idle defers the
        // teardown out of this signal handler; the old window comes from the
        // row's own root — GTK's app.windows() bookkeeping is not dependable.
        // Only a pick that changes the window's language rebuilds: import,
        // reset and external reload set the row programmatically, and their
        // refreshes run with the funnel suppressed — a rebuild here would
        // tear the window down mid-refresh.
        {
            let write_now = Rc::clone(&write_now);
            let app_for_lang = app.clone();
            let page_for_lang = current_page.clone();
            let built_en = crate::gui::text::is_english();
            ui.language.connect_selected_notify(move |row| {
                if (row.selected() == 1) != built_en {
                    // Immediate: the idle below reads the file.
                    write_now();
                    let window = row.root().and_downcast::<gtk4::Window>();
                    let page = page_for_lang.borrow().clone();
                    let app = app_for_lang.clone();
                    let pending = gtk4::glib::idle_add_local_once(move || {
                        // Self-clear BEFORE anything else: a fired idle's
                        // source no longer exists in GLib, and removing one
                        // panics (SourceId::remove unwraps) — which, inside
                        // a signal callback, aborts the whole process. This
                        // is exactly how the EN→VI switch killed the window.
                        PENDING_REBUILD.with(|c| *c.borrow_mut() = None);
                        crate::gui::text::set_language(&Config::load().language);
                        if let Some(old) = window {
                            old.close();
                        }
                        build(&app, Some(&page));
                        // No IBus restart here: the run-loop hot-reload picks
                        // up the saved language and refreshes the panel menu
                        // within a second (supersedes the 03:17 decision).
                    });
                    PENDING_REBUILD.with(|c| {
                        // Only a still-pending idle reaches remove(); a fired
                        // one cleared its own slot above.
                        if let Some(old) = c.borrow_mut().replace(pending) {
                            old.remove();
                        }
                    });
                }
            });
        }
        // Text views save when focus leaves the window's text area. The
        // raw macro editor additionally rebuilds the row list from its
        // lines.
        {
            let s = save.clone();
            let controller = gtk4::EventControllerFocus::new();
            controller.connect_leave(move |_| s());
        }
        {
            let s = save.clone();
            let view = ui.macros_text.clone();
            let controller = gtk4::EventControllerFocus::new();
            controller.connect_leave(move |_| s());
            view.add_controller(controller);
        }
        {
            let s = save.clone();
            let view = ui.emoji_text.clone();
            let controller = gtk4::EventControllerFocus::new();
            controller.connect_leave(move |_| s());
            view.add_controller(controller);
        }
    }

    // Live reload: the engine's hotkeys (and any other writer) change the
    // files under this window. Poll the mtime cheaply and re-read into the
    // widgets; without it the next user edit would save the stale values
    // over the change. The engine does the same from its key path.
    // The poller stops once the window is closed: a surviving watcher keeps
    // the closed window's Ui alive, and its external_reload then flips the
    // dead window's language row — the dead window's handler fires and
    // closes/builds windows on its own (the EN→VI report). The window is
    // held strongly by the closure; after close GTK hides it and the poller
    // quits on the next tick.
    {
        let watch_window = window.clone();
        let watch_ui = ui.clone();
        let watch_mtime = Cell::new(config_mtime());
        gtk4::glib::timeout_add_local(std::time::Duration::from_millis(500), move || {
            if !watch_window.is_visible() {
                return gtk4::glib::ControlFlow::Break;
            }
            // A hotkey asked for one app's timing window while this window was
            // already open: the request file is the only channel, since a
            // second launch hands its arguments to nobody.
            if let Some(pattern) = crate::config::take_app_tuning_request() {
                open_app_tuning(&watch_ui, watch_window.upcast_ref(), &pattern);
            }
            let m = config_mtime();
            if m != watch_mtime.get() {
                watch_mtime.set(m);
                // The window's own save wrote this stamp: the widgets
                // already show it. External writers still reload.
                if poll_reloads(m, watch_ui.self_saved_mtime.get()) {
                    watch_ui.external_reload();
                }
            }
            gtk4::glib::ControlFlow::Continue
        });
    }

    descriptions_into_tooltips(&window);
    if present {
        window.present();
    }
    // The hotkey's request may have been waiting for this window to exist.
    let dialog = crate::config::take_app_tuning_request()
        .map(|pattern| open_app_tuning(&ui, window.upcast_ref(), &pattern));
    (window, ui, dialog)
}

/// Open the per-app timing window for `pattern` over `parent`.
fn open_app_tuning(ui: &Rc<Ui>, parent: &gtk4::Window, pattern: &str) -> gtk4::Window {
    let readable = crate::appname::display_name(pattern);
    let window = crate::gui::pages::app_tuning_dialog::open(ui, parent, pattern, &readable).0;
    POPUP.with(|popup| *popup.borrow_mut() = Some(window.clone()));
    let closed = window.clone();
    window.connect_close_request(move |_| {
        POPUP.with(|popup| {
            if popup.borrow().as_ref() == Some(&closed) {
                *popup.borrow_mut() = None;
            }
        });
        gtk4::glib::Propagation::Proceed
    });
    // While only the popup is on screen (no settings window), a second hotkey
    // still writes the request file; this watcher picks it up and replaces the
    // popup just like the settings window's own poller does.
    let watch_window = window.clone();
    let watch_ui = ui.clone();
    gtk4::glib::timeout_add_local(std::time::Duration::from_millis(500), move || {
        if !watch_window.is_visible() {
            return gtk4::glib::ControlFlow::Break;
        }
        if let Some(pattern) = crate::config::take_app_tuning_request() {
            open_app_tuning(&watch_ui, watch_window.upcast_ref(), &pattern);
        }
        gtk4::glib::ControlFlow::Continue
    });
    window
}

/// Wire every boolean row the window owns to the save funnel — one
/// `on_change!` per switch field. A switch missing here still toggles on
/// screen but never reaches `config.toml` (the "Ẩn gạch chân" bug), so
/// the gui tests flip this whole list and assert each one saves.
/// `desktop_icon` is wired on its page instead: it carries a loading
/// guard for its filesystem side effect, not a plain config save.
pub(super) fn wire_switch_saves(ui: &Ui, save: Rc<dyn Fn()>) {
    macro_rules! on_change {
        ($w:expr) => {{
            let s = Rc::clone(&save);
            $w.connect_active_notify(move |_| s());
        }};
    }
    on_change!(ui.enabled);
    on_change!(ui.modern);
    on_change!(ui.free);
    on_change!(ui.auto_correct);
    on_change!(ui.extended_finals);
    on_change!(ui.abbrev);
    on_change!(ui.bypass_url);
    on_change!(ui.em_dash);
    on_change!(ui.auto_capitalize);
    on_change!(ui.experimental_features);
    on_change!(ui.show_toasts);
    on_change!(ui.double_space);
    on_change!(ui.macro_enabled);
    on_change!(ui.capitalize_macro);
    on_change!(ui.macro_in_off_mode);
    on_change!(ui.macro_valid_words);
    on_change!(ui.keep_repeats_raw);
    on_change!(ui.flow_report_wait);
    on_change!(ui.forward_report_delete);
    on_change!(ui.reopen_last_committed);
    {
        // Suggestions are useless without the model file, and the engine prefers
        // the copy in the user's config directory, so the switch offers to fetch
        // it when none is installed.
        let s = Rc::clone(&save);
        let row_anchor = ui.suggest_words.clone();
        let overlay = ui.rules_overlay.clone();
        let picker = ui.suggest_language.clone();
        let switch = ui.suggest_words_switch.clone();
        // Cancelling or declining the download puts the choice back off:
        // word suggestions cannot run without the model.
        let picker_back = picker.clone();
        let revert: Rc<dyn Fn()> = Rc::new(move || picker_back.set_selected(0));
        let switch_for_select = switch.clone();
        picker.connect_selected_notify(move |dd| {
            let on = dd.selected() != 0;
            if switch_for_select.is_active() != on {
                switch_for_select.set_active(on);
            }
            s();
            if on {
                crate::gui::pages::model_install::offer(&row_anchor, &overlay, Rc::clone(&revert));
            }
        });
    }
    on_change!(ui.emoji_enabled);
    on_change!(ui.hide_underline);
    on_change!(ui.x11_delete);
    on_change!(ui.preedit_xim);
}

/// "Chế độ gỡ lỗi": turning it on asks first — the dialog carries the two
/// optional log tiers (typed text, per-key), remembered between sessions.
/// Off is immediate: the switch is a kill switch, and the tiers stay saved
/// so the next dialog opens with the last choice.
pub(super) fn wire_debug_mode(ui: &Rc<Ui>) {
    let ui_for_switch = ui.clone();
    ui.debug_log.connect_active_notify(move |switch| {
        if ui_for_switch.debug_log_loading.get() {
            return;
        }
        if !switch.is_active() {
            ui_for_switch.update_debug_subtitle();
            ui_for_switch.fire_save();
            return;
        }
        // No parent window (a widget test): nothing to show the dialog on,
        // so the saved choice applies.
        let Some(window) = switch.root().and_downcast::<gtk4::Window>() else {
            let (text, keys) = *ui_for_switch.debug_tiers.borrow();
            debug_choice(&ui_for_switch, text, keys);
            return;
        };
        ask_debug_mode(&ui_for_switch, &window);
    });
}

/// The "Gỡ lỗi" sidebar row follows the switch: the page exists either way.
pub(super) fn wire_debug_tab(ui: &Rc<Ui>) {
    let ui_for_tab = ui.clone();
    ui.debug_log.connect_active_notify(move |switch| {
        let hook = ui_for_tab.debug_tab.borrow().clone();
        if let Some(hook) = hook {
            hook(switch.is_active());
        }
    });
}

/// The dialog's verdict: store the picked tiers, refresh the row, save.
pub(super) fn debug_choice(ui: &Rc<Ui>, text: bool, keys: bool) {
    *ui.debug_tiers.borrow_mut() = (text, keys);
    ui.update_debug_subtitle();
    ui.fire_save();
}

/// The enable confirmation: what the log holds, plus the two tier
/// checkboxes prefilled with the saved choice.
fn ask_debug_mode(ui: &Rc<Ui>, window: &gtk4::Window) {
    let text_check =
        gtk4::CheckButton::with_label(&t("other.debug_text_check", "Ghi chữ đã gõ vào nhật ký"));
    let keys_check = gtk4::CheckButton::with_label(&t("other.debug_keys_check", "Keyloger"));
    let (text, keys) = *ui.debug_tiers.borrow();
    text_check.set_active(text);
    keys_check.set_active(keys);
    let extra = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
    extra.append(&text_check);
    extra.append(&keys_check);
    let dialog = adw::AlertDialog::builder()
        .heading(t("other.debug_heading", "Bật chế độ gỡ lỗi?"))
        .body(t(
            "other.debug_body",
            "Bộ gõ ghi quyết định vào ~/.cache/ibus-mangrs/debug.log. Hai mục tùy chọn ghi cả chữ riêng tư của bạn, xem lại nhật ký trước khi đính kèm vào báo cáo lỗi.",
        ))
        .extra_child(&extra)
        .build();
    dialog.add_response("cancel", &t("panel.rename_cancel", "Hủy"));
    dialog.add_response("apply", &t("other.debug_apply", "Bật gỡ lỗi"));
    // Red, not the accent colour: the dialog turns on logging, and the
    // click should read as a warning rather than the obvious next step.
    dialog.set_response_appearance("apply", adw::ResponseAppearance::Destructive);
    dialog.set_default_response(Some("apply"));
    dialog.set_close_response("cancel");
    {
        let ui = ui.clone();
        let switch = ui.debug_log.clone();
        dialog.connect_response(None, move |_, response| {
            if response == "apply" {
                debug_choice(&ui, text_check.is_active(), keys_check.is_active());
                return;
            }
            // Cancelled: the switch goes back to off without saving.
            ui.debug_log_loading.set(true);
            switch.set_active(false);
            ui.debug_log_loading.set(false);
            ui.update_debug_subtitle();
        });
    }
    dialog.present(Some(window));
}

/// mtime of config.toml, `None` while it does not exist yet — the watch
/// baseline for the live-reload poll.
fn config_mtime() -> Option<std::time::SystemTime> {
    Config::path()
        .and_then(|p| std::fs::metadata(p).ok())
        .and_then(|m| m.modified().ok())
}

/// The live-reload poll decision: a config.toml mtime change reloads the
/// widgets unless this window wrote it — reloading our own save would
/// churn every row for nothing. External writers (the engine's hotkey
/// toggles) still reload.
pub(super) fn poll_reloads(
    m: Option<std::time::SystemTime>,
    self_saved: Option<std::time::SystemTime>,
) -> bool {
    m != self_saved
}

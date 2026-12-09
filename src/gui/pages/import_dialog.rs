// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! "Lấy bộ cài từ app khác": the per-app window's import action. The rules
//! table grows past the screen once it fills up, so this is its own window
//! with a search box (only when the list is long enough to need one), a
//! scrolling list, and a footer that says what will be copied over.
//!
//! Direction: the app being edited is the target; the chosen rule is the
//! source. Its block replaces this app's block, and the caller's row steps put
//! the new answers on screen at once.

use super::*;
use crate::gui::pages::app_tuning_dialog::{copy_block, Resets};

/// One candidate source: a rule that actually carries a block of its own, and
/// the app it seems to belong to.
pub(crate) struct Source {
    pub pattern: String,
    /// The app name guessed from the pattern; `None` means "no group".
    pub stem: Option<String>,
}

/// Words that identify a vendor or a path, never an app: grouping by them
/// would put every GNOME app in one pile.
const NOISE: &[&str] = &[
    "org", "com", "net", "io", "www", "gnome", "kde", "usr", "bin", "opt", "share",
];

/// The app a pattern seems to belong to: its first meaningful word. Guessing
/// keeps the grouping free of a config field and a migration; a wrong guess
/// only costs one extra header, never a lost setting.
pub(crate) fn stem(pattern: &str) -> Option<String> {
    let lowered = pattern.to_lowercase();
    let first = lowered
        .split(|c: char| !c.is_ascii_alphanumeric())
        .find(|word| word.len() >= 3 && !NOISE.contains(word))?;
    Some(first.to_string())
}

/// Every rule except this one that has something to give, ordered so a group's
/// members sit together. A rule with no block is left out entirely: copying
/// from it would wipe this app instead of filling it.
pub(crate) fn plan(ui: &Rc<Ui>, target: &str) -> Vec<Source> {
    let read = ui.read();
    let mut sources: Vec<Source> = read
        .app_tuning
        .iter()
        .filter(|(_, block)| !block.is_empty())
        .map(|(pattern, _)| pattern.clone())
        .filter(|pattern| pattern != target)
        .map(|pattern| Source {
            stem: stem(&pattern),
            pattern,
        })
        .collect();
    sources.sort_by(|a, b| a.stem.cmp(&b.stem).then_with(|| a.pattern.cmp(&b.pattern)));
    sources
}

/// Take the source's block as this app's own. Each row step then moves the
/// widgets, and their handlers keep the model true, so nothing can drift.
pub(crate) fn apply(ui: &Rc<Ui>, source: &str, target: &str, steps: &Resets) {
    let block = ui
        .read()
        .app_tuning
        .get(source)
        .cloned()
        .unwrap_or_default();
    copy_block(ui, source, target);
    for (_, step) in steps {
        step(&block);
    }
}

/// Build and present the window; `done` receives the summary line the caller
/// shows once it closes.
pub(crate) fn open(
    ui: &Rc<Ui>,
    parent: &impl IsA<gtk4::Widget>,
    target: &str,
    readable: &str,
    steps: Resets,
    done: Rc<dyn Fn(String)>,
) -> adw::Window {
    let sources = plan(ui, target);

    let window = adw::Window::builder()
        .modal(true)
        .default_width(460)
        .default_height(520)
        .build();
    let title = adw::WindowTitle::new(
        &t("app_tuning.import.window", "Lấy bộ cài từ app khác"),
        &t("app_tuning.import.into", "Áp dụng vào {app}").replace("{app}", readable),
    );
    let header = adw::HeaderBar::new();
    header.set_title_widget(Some(&title));

    let body = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    let list = gtk4::ListBox::new();
    list.add_css_class("boxed-list");
    list.set_selection_mode(gtk4::SelectionMode::None);

    // (row, searchable text) so the search box can filter without a walk over
    // the widget tree.
    let mut searchable: Vec<(gtk4::ListBoxRow, String)> = Vec::new();
    let mut index = 0;
    let radios = Rc::new(RefCell::new(Vec::<(String, gtk4::CheckButton)>::new()));
    while index < sources.len() {
        let stem = sources[index].stem.clone();
        let end = match &stem {
            Some(stem) => sources[index..]
                .iter()
                .position(|s| s.stem.as_deref() != Some(stem.as_str()))
                .map_or(sources.len(), |offset| index + offset),
            None => index + 1,
        };
        let members = &sources[index..end];
        if let Some(stem) = stem.as_deref().filter(|_| members.len() > 1) {
            let row = adw::ActionRow::builder()
                .title(stem)
                .subtitle(
                    t("app_tuning.import.group", "{n} luật cùng một app")
                        .replace("{n}", &members.len().to_string()),
                )
                .build();
            list.append(&row);
            if let Some(list_row) = row.parent().and_downcast::<gtk4::ListBoxRow>() {
                searchable.push((list_row, stem.to_string()));
            }
        }
        let grouped = stem.is_some() && members.len() > 1;
        for source in members {
            let radio = gtk4::CheckButton::new();
            // One source only: taking two blocks at once would leave whichever
            // was copied last, with no way to tell which.
            radios
                .borrow_mut()
                .push((source.pattern.clone(), radio.clone()));
            let row = adw::ActionRow::builder()
                .title(source.pattern.as_str())
                .activatable_widget(&radio)
                .build();
            if grouped {
                row.set_margin_start(18);
            }
            row.add_prefix(&radio);
            list.append(&row);
            if let Some(list_row) = row.parent().and_downcast::<gtk4::ListBoxRow>() {
                searchable.push((list_row, source.pattern.clone()));
            }
        }
        index = end;
    }

    let count = gtk4::Label::new(Some(&t("app_tuning.import.none", "Chưa chọn app nguồn")));
    count.set_hexpand(true);
    count.set_xalign(0.0);
    count.add_css_class("dim-label");
    let run = gtk4::Button::with_label(&t("app_tuning.import.apply", "Áp dụng"));
    run.add_css_class("suggested-action");
    run.set_sensitive(false);
    let cancel = gtk4::Button::with_label(&t("app_tuning.import.cancel", "Huỷ"));

    {
        let radios = radios.clone();
        let count = count.clone();
        for (pattern, radio) in radios.borrow().iter() {
            let pattern = pattern.clone();
            let radios = radios.clone();
            let count = count.clone();
            let run = run.clone();
            radio.connect_toggled(move |radio| {
                if !radio.is_active() {
                    return;
                }
                // Radio behaviour out of plain ticks: the newest pick wins.
                for (other, check) in radios.borrow().iter() {
                    if other != &pattern {
                        check.set_active(false);
                    }
                }
                count.set_label(
                    &t("app_tuning.import.picked", "Sẽ lấy bộ cài của {app}")
                        .replace("{app}", &pattern),
                );
                run.set_sensitive(true);
            });
        }
    }
    // A short list needs no search field; a long one cannot be scanned without.
    if sources.len() > 8 {
        let search = gtk4::SearchEntry::new();
        search.set_placeholder_text(Some(&t("app_tuning.import.search", "Tìm app hoặc luật…")));
        search.add_css_class("search");
        search.set_margin_bottom(6);
        body.append(&search);
        let searchable = Rc::new(searchable.clone());
        search.connect_search_changed(move |entry| {
            let query = entry.text().to_lowercase();
            for (row, text) in searchable.iter() {
                row.set_visible(query.is_empty() || text.to_lowercase().contains(&query));
            }
        });
    }

    let scroll = gtk4::ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .vexpand(true)
        .child(&list)
        .build();
    body.append(&scroll);

    let footer = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    footer.set_margin_top(8);
    footer.set_margin_bottom(8);
    footer.set_margin_start(12);
    footer.set_margin_end(12);
    footer.append(&count);
    footer.append(&run);
    footer.append(&cancel);
    body.append(&footer);

    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.set_content(Some(&body));
    window.set_content(Some(&view));

    if let Some(root) = parent.root().and_downcast::<gtk4::Window>() {
        window.set_transient_for(Some(&root));
    }

    {
        let window = window.clone();
        cancel.connect_clicked(move |_| window.close());
    }
    {
        let ui = ui.clone();
        let window = window.clone();
        let target = target.to_string();
        let radios = radios.clone();
        run.connect_clicked(move |_| {
            let Some((source, _)) = radios
                .borrow()
                .iter()
                .find(|(_, check)| check.is_active())
                .cloned()
            else {
                return;
            };
            apply(&ui, &source, &target, &steps);
            done(t("app_tuning.import.done", "Đã lấy bộ cài của {app}").replace("{app}", &source));
            window.close();
        });
    }

    window.present();
    window
}

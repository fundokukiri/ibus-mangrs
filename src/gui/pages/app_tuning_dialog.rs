// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Per-app settings: the rules tab's ⋮ menu (and the picker's tune row) opens
//! this — the typing switches this app needs different, then the "Nhịp gõ"
//! timings. Each row opts into an override: off means the global value, so a
//! cleared row leaves no key behind in config.toml.

use super::*;
use crate::gui::pages::nhip::catalogue;

/// One row of the window: a switch, or a choice with its own options written
/// the way `config.toml` spells them. `text` is the settings window's own row
/// key, so every title and subtitle reads exactly as it does there.
pub(crate) enum Row {
    Bool {
        key: &'static str,
        text: &'static str,
        title: &'static str,
    },
    Pick {
        key: &'static str,
        text: &'static str,
        title: &'static str,
        /// The settings window's own item table, so both windows read the
        /// same words in the same order.
        pairs: &'static [&'static str],
        values: &'static [&'static str],
    },
    /// One list behind two config keys: the retone fix and its scope are a
    /// single answer, so the dialog offers the settings window's own five
    /// choices and writes both keys.
    PickPair {
        keys: (&'static str, &'static str),
        title: &'static str,
        pairs: &'static [&'static str],
        values: &'static [(&'static str, &'static str)],
    },
}

/// A group of rows, named and ordered like the settings window's own groups.
/// No description: the per-app window is a list to scan, not a page to read.
pub(crate) struct Group {
    /// The settings window's own group key, so the two never drift apart.
    pub key: &'static str,
    pub title: &'static str,
    /// Behind the trial gate: uneditable while it is off.
    pub experimental: bool,
    pub rows: &'static [Row],
}

pub(crate) const GROUPS: &[Group] = &[
    Group {
        key: "groups.typing.style",
        title: "Cách gõ",
        experimental: false,
        rows: &[
            Row::Pick {
                key: "method",
                text: "method",
                title: "Kiểu gõ",
                pairs: crate::gui::METHODS,
                values: crate::gui::METHOD_VALUES,
            },
            Row::Pick {
                key: "charset",
                text: "charset",
                title: "Bảng mã",
                pairs: crate::gui::CHARSETS,
                values: crate::gui::CHARSET_VALUES,
            },
        ],
    },
    Group {
        key: "groups.macros",
        title: "Gõ tắt",
        experimental: false,
        rows: &[
            Row::Bool {
                key: "macro_enabled",
                text: "macro_enabled",
                title: "Gõ tắt",
            },
            Row::Bool {
                key: "emoji_enabled",
                text: "emoji_enabled",
                title: "Bảng biểu tượng",
            },
            Row::Bool {
                key: "capitalize_macro",
                text: "capitalize_macro",
                title: "Viết hoa gõ tắt",
            },
            Row::Bool {
                key: "macro_in_off_mode",
                text: "macro_in_off_mode",
                title: "Gõ tắt khi tắt tiếng Việt",
            },
            Row::Bool {
                key: "macro_expand_valid_words",
                text: "macro_valid_words",
                title: "Gõ tắt thắng từ tiếng Việt",
            },
            Row::Pick {
                key: "macro_timing",
                text: "macro_timing",
                title: "Hiện gõ tắt",
                pairs: crate::gui::MACRO_TIMING_CHOICES,
                values: crate::gui::MACRO_TIMING_VALUES,
            },
            Row::Bool {
                key: "suggest_words",
                text: "suggest_words",
                title: "Gợi ý từ khi gõ",
            },
            Row::Pick {
                key: "suggest_language",
                text: "suggest_language",
                title: "Ngôn ngữ gợi ý",
                pairs: crate::gui::SUGGEST_LANGUAGE_CHOICES,
                values: crate::gui::SUGGEST_LANGUAGE_VALUES,
            },
        ],
    },
    Group {
        key: "pages.tone",
        title: "Dấu, Chính tả &amp; điều hướng",
        experimental: false,
        rows: &[
            Row::Bool {
                key: "auto_capitalize",
                text: "auto_capitalize",
                title: "Tự viết hoa đầu câu",
            },
            Row::Bool {
                key: "double_space_period",
                text: "double_space",
                title: "Hai dấu cách thành dấu chấm",
            },
            Row::Bool {
                key: "em_dash",
                text: "em_dash",
                title: "Gạch ngang dài",
            },
            Row::Bool {
                key: "auto_correct",
                text: "auto_correct",
                title: "Từ không phải tiếng Việt giữ nguyên ký tự đã gõ",
            },
            Row::Bool {
                key: "bypass_url",
                text: "bypass_url",
                title: "Không gõ dấu sau URL",
            },
            Row::Bool {
                key: "abbreviations",
                text: "abbrev",
                title: "Giữ đ trong từ viết tắt",
            },
            Row::Bool {
                key: "free_tone_marking",
                text: "free",
                title: "Dấu tự do",
            },
            Row::Bool {
                key: "modern_tone_style",
                text: "modern",
                title: "Kiểu dấu mới",
            },
            Row::Bool {
                key: "preedit_for_xim",
                text: "preedit_xim",
                title: "Gạch chân cho ứng dụng XIM",
            },
            Row::Bool {
                key: "hide_underline",
                text: "hide_underline",
                title: "Ẩn gạch chân",
            },
            Row::Bool {
                key: "extended_finals",
                text: "extended_finals",
                title: "Âm cuối mở rộng",
            },
            Row::Pick {
                key: "extended_onsets",
                text: "extended_onsets",
                title: "Âm đầu mở rộng",
                pairs: crate::gui::ONSET_CHOICES,
                values: crate::gui::ONSET_VALUES,
            },
            Row::Pick {
                key: "bracket",
                text: "bracket",
                title: "[ ] thành ơ ư",
                pairs: crate::gui::ON_OFF_MODES,
                values: crate::gui::ON_OFF_VALUES,
            },
            Row::Pick {
                key: "w2u",
                text: "w2u",
                title: "W thành ư",
                pairs: crate::gui::ON_OFF_MODES,
                values: crate::gui::ON_OFF_VALUES,
            },
            Row::PickPair {
                keys: ("backspace_tone", "backspace_tone_follow_style"),
                title: "Xóa dấu bằng Backspace",
                pairs: crate::gui::BACKSPACE_TONE_CHOICES,
                values: crate::gui::BACKSPACE_TONE_CHOICE_PAIRS,
            },
            Row::Pick {
                key: "nav_key_while_preedit",
                text: "nav_key_while_preedit",
                title: "Điều hướng khi còn từ",
                pairs: crate::gui::NAV_KEY_MODES,
                values: crate::gui::NAV_KEY_VALUES,
            },
            Row::PickPair {
                keys: ("dodge_inline_autocomplete", "autocomplete_fix"),
                title: "Sửa lỗi gõ trong ô địa chỉ",
                pairs: crate::gui::DODGE_CHOICES,
                values: crate::gui::DODGE_VALUES,
            },
            Row::Pick {
                key: "retone_committed",
                text: "retone_committed",
                title: "Sửa dấu từ đã gõ",
                pairs: crate::gui::RETONE_CHOICES,
                values: crate::gui::RETONE_CHOICE_VALUES,
            },
        ],
    },
    Group {
        key: "pages.experimental",
        title: "Thử nghiệm",
        experimental: true,
        rows: &[
            Row::Bool {
                key: "flow_report_wait",
                text: "flow_report_wait",
                title: "Chờ ứng dụng xoá xong (Flow)",
            },
            Row::Bool {
                key: "forward_report_delete",
                text: "forward_report_delete",
                title: "Forward xoá bằng lệnh",
            },
        ],
    },
];

/// A row's way back to the shared answer, keyed by its config key.
pub(crate) type Resets = Vec<(&'static str, Rc<dyn Fn(&crate::app_tuning::Tuning)>)>;

/// What `build` hands back: the window, its timing rows, its switch/choice
/// rows, and the per-row reset steps.
pub(crate) type Built = (adw::Window, Vec<TuningRow>, Vec<ChoiceRow>, Resets);

/// One row of the dialog, kept so tests can drive it; the window itself only
/// needs the widgets, which it already holds.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) struct TuningRow {
    pub key: &'static str,
    pub switch: gtk4::Switch,
    pub spin: gtk4::SpinButton,
}

/// A three-way row: "theo chung" (no key at all), "bật" or "tắt". A plain
/// switch could not express the case that matters most — the global answer is
/// on and this app wants it off.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) struct ChoiceRow {
    pub key: &'static str,
    /// The dropdown of a choice row, or the switch of a switch row.
    pub choice: Option<gtk4::DropDown>,
    pub switch: Option<gtk4::Switch>,
}

/// Place one tile into the four-column grid.
fn add_cell_4<W: IsA<gtk4::Widget>>(grid: &gtk4::Grid, widget: &W, col: &mut i32, row: &mut i32) {
    grid.attach(widget, *col, *row, 1, 1);
    *col += 1;
    if *col >= 2 {
        *col = 0;
        *row += 1;
    }
}

/// Write one override and save, dropping the block when it ends up empty.
fn write(ui: &Rc<Ui>, pattern: &str, edit: impl FnOnce(&mut crate::app_tuning::Tuning)) {
    let mut map = ui.app_tuning.borrow_mut();
    let entry = map.entry(pattern.to_string()).or_default();
    edit(entry);
    if entry.is_empty() {
        map.remove(pattern);
    }
    drop(map);
    ui.fire_save_now();
}

fn row_tooltip(text: &str, fallback: &str) -> String {
    let tip = t(&format!("tips.{text}"), fallback);
    if tip.is_empty() {
        fallback.to_string()
    } else {
        tip
    }
}

/// Every label in a row ellipsizes at the end: a long title in one language
/// must not widen the tile or wrap under the switch.
fn ellipsize_labels<W: IsA<gtk4::Widget>>(w: &W) {
    fn walk(w: &gtk4::Widget) {
        if let Some(l) = w.downcast_ref::<gtk4::Label>() {
            l.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        }
        let mut c = w.first_child();
        while let Some(ch) = c {
            walk(&ch);
            c = ch.next_sibling();
        }
    }
    walk(w.upcast_ref());
}

/// One switch row: the window's shape (title, subtitle, an overridden badge and
/// the switch), writing the per-app override and clearing it again when the
/// answer matches the shared one. Used by the switch groups and by the two
/// timings that carry an on/off switch in the window.
#[allow(clippy::too_many_arguments)]
fn bool_row(
    card: &gtk4::Box,
    choices: &mut Vec<ChoiceRow>,
    resets: &mut Resets,
    ui: &Rc<Ui>,
    pattern: &str,
    key: &'static str,
    text: &str,
    title: &str,
    current: &crate::app_tuning::Tuning,
    globals: &crate::app_tuning::Tuning,
) {
    let row = adw::ActionRow::new();
    row.set_title(&t(&format!("rows.{text}.title"), title));
    row.set_title_lines(1);
    row.set_subtitle_lines(1);
    let row_subtitle = t(&format!("rows.{text}.subtitle"), "");
    if !row_subtitle.is_empty() {
        row.set_subtitle(&row_subtitle);
    }
    ellipsize_labels(&row);
    let tip = row_tooltip(text, &row.title());
    row.set_tooltip_text(Some(&tip));
    let set = current.bool_of(key);
    let global = globals.bool_of(key).unwrap_or(false);
    let badge = OverrideMarker::new(card);
    badge.set_visible(set.is_some_and(|value| value != global));
    let switch = gtk4::Switch::new();
    switch.set_valign(gtk4::Align::Center);
    switch.set_active(set.unwrap_or(global));
    switch.set_tooltip_text(Some(&tip));
    {
        let ui = ui.clone();
        let pattern = pattern.to_string();
        let badge = badge.clone();
        switch.connect_active_notify(move |sw| {
            let on = sw.is_active();
            let value = (on != global).then_some(on);
            write(&ui, &pattern, |t| {
                t.set_bool(key, value);
            });
            badge.set_visible(value.is_some());
        });
    }
    {
        let switch = switch.clone();
        resets.push((
            key,
            Rc::new(move |block: &crate::app_tuning::Tuning| {
                switch.set_active(block.bool_of(key).unwrap_or(global))
            }),
        ));
    }
    row.add_suffix(&switch);
    card.append(&row);
    choices.push(ChoiceRow {
        key,
        choice: None,
        switch: Some(switch),
    });
}

/// Copy one app's block onto another rule's pattern; an empty source clears
/// the target instead of writing an empty table.
pub(crate) fn copy_block(ui: &Rc<Ui>, from: &str, to: &str) {
    let block = ui.app_tuning.borrow().get(from).cloned();
    let mut map = ui.app_tuning.borrow_mut();
    match block {
        Some(t) if !t.is_empty() => {
            map.insert(to.to_string(), t);
        }
        _ => {
            map.remove(to);
        }
    }
    drop(map);
    ui.fire_save_now();
}

/// The row's "this app answers differently" marker: one word in the reading
/// language, shown only while the row really differs from the shared answer.
#[derive(Clone)]
struct OverrideMarker(gtk4::Box);

impl OverrideMarker {
    fn new(cell: &gtk4::Box) -> Self {
        Self(cell.clone())
    }

    fn set_visible(&self, on: bool) {
        if on {
            self.0.add_css_class("overridden");
        } else {
            self.0.remove_css_class("overridden");
        }
    }
}

/// Build (without presenting) the window for one rule's pattern. Every change
/// saves at once, like the table: there is no apply button. A plain
/// `adw::Window`, not `adw::PreferencesDialog`: the latter's floating sheet
/// draws no close button at all, so Esc was the only way out.
pub(crate) fn build(ui: &Rc<Ui>, pattern: &str, readable: &str) -> Built {
    let window = adw::Window::builder()
        .modal(false)
        .default_width(760)
        .default_height(680)
        .build();
    let title = t("app_tuning.title", "Tùy chỉnh riêng cho {app}").replace("{app}", readable);
    window.set_title(Some(&title));
    const APP_TUNING_CSS: &str = "
.app-tabs button { border-radius: 999px; padding: 5px 12px; }
.app-tabs button:checked { background-color: @accent_bg_color; color: @accent_fg_color; }
.app-tile {
  background-color: @card_bg_color;
  border: 1px solid alpha(@window_fg_color, 0.15);
  border-radius: 10px;
  padding: 4px 6px;
  min-width: 170px;
}
.app-tile.overridden { border-color: #ff7800; }
.app-tile dropdown > button { min-width: 130px; max-width: 130px; }
";
    if let Some(display) = gtk4::gdk::Display::default() {
        let provider = gtk4::CssProvider::new();
        provider.load_from_data(APP_TUNING_CSS);
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }

    let groups_box = gtk4::Box::new(Orientation::Vertical, 8);
    let current = ui
        .app_tuning
        .borrow()
        .get(pattern)
        .cloned()
        .unwrap_or_default();

    // --- the drawn design, one group at a time ---
    let mut choices = Vec::new();
    // Undoing a row means driving its own widget back to the shared answer:
    // the row's handler then clears the override, so the model and what the
    // owner sees can never disagree.
    let mut resets: Resets = Vec::new();
    let saved = crate::config::Config::load();
    let experimental = saved.experimental_features;
    let globals = std::rc::Rc::new(crate::app_tuning::Tuning::from_config(&saved));
    let mut sections: Vec<(gtk4::Label, gtk4::Grid)> = Vec::new();
    let mut rows = Vec::new();
    for group in GROUPS {
        if group.key == "pages.tone" {
            // --- the timings, unchanged ---
            let grid = gtk4::Grid::builder()
                .column_spacing(4)
                .row_spacing(4)
                .margin_top(2)
                .margin_bottom(2)
                .build();
            grid.set_column_homogeneous(true);
            let mut grid_col = 0i32;
            let mut grid_row = 0i32;
            for meta in catalogue().iter().filter(|m| m.per_app) {
                let group = gtk4::Box::new(Orientation::Vertical, 0);
                group.add_css_class("app-tile");
                let global = (meta.spin_of)(ui).value() as u64;
                let row = adw::ActionRow::new();
                row.set_title(&t(&format!("{}.title", meta.key), meta.title));
                row.set_title_lines(1);
                row.set_subtitle_lines(1);
                row.set_subtitle(&format!(
                    "{} · {}",
                    meta.modes,
                    t(&format!("{}.subtitle", meta.key), meta.subtitle)
                ));

                let spin = gtk4::SpinButton::with_range(0.0, 5000.0, 5.0);
                spin.set_valign(gtk4::Align::Center);
                spin.set_value(current.get(meta.config).unwrap_or(global) as f64);
                let switch = gtk4::Switch::new();
                switch.set_valign(gtk4::Align::Center);
                switch.set_active(current.get(meta.config).is_some());
                let badge = OverrideMarker::new(&group);
                badge.set_visible(current.get(meta.config).is_some());
                {
                    let badge = badge.clone();
                    switch.connect_active_notify(move |sw| badge.set_visible(sw.is_active()));
                }
                // Off: the number still shows the global value, but dimmed and locked.
                spin.set_sensitive(switch.is_active());

                {
                    let ui = ui.clone();
                    let pattern = pattern.to_string();
                    let key = meta.config;
                    let spin = spin.clone();
                    switch.connect_active_notify(move |sw| {
                        let on = sw.is_active();
                        spin.set_sensitive(on);
                        let mut map = ui.app_tuning.borrow_mut();
                        if on {
                            map.entry(pattern.clone())
                                .or_default()
                                .set(key, Some(spin.value() as u64));
                        } else if let Some(entry) = map.get_mut(&pattern) {
                            // A cleared switch drops the key, and a block left with no
                            // key disappears: config.toml never collects empty tables.
                            entry.set(key, None);
                            if entry.is_empty() {
                                map.remove(&pattern);
                            }
                        }
                        drop(map);
                        ui.fire_save_now();
                    });
                }
                {
                    let ui = ui.clone();
                    let pattern = pattern.to_string();
                    let key = meta.config;
                    let switch = switch.clone();
                    spin.connect_value_notify(move |sp| {
                        if !switch.is_active() {
                            return;
                        }
                        ui.app_tuning
                            .borrow_mut()
                            .entry(pattern.clone())
                            .or_default()
                            .set(key, Some(sp.value() as u64));
                        ui.fire_save_now();
                    });
                }

                {
                    let switch = switch.clone();
                    let spin = spin.clone();
                    resets.push((
                        meta.config,
                        Rc::new(move |block: &crate::app_tuning::Tuning| {
                            let own = block.get(meta.config);
                            spin.set_value(own.unwrap_or(global) as f64);
                            switch.set_active(own.is_some());
                        }),
                    ));
                }
                row.add_suffix(&spin);
                row.add_suffix(&switch);
                group.append(&row);
                group.set_widget_name(&row.title().to_lowercase());
                add_cell_4(&grid, &group, &mut grid_col, &mut grid_row);
                rows.push(TuningRow {
                    key: meta.config,
                    switch,
                    spin,
                });
            }
            let timings_heading = gtk4::Label::new(None);
            timings_heading.set_markup(&t("groups.tune.nhip.title", "Nhịp gõ"));
            timings_heading.add_css_class("heading");
            timings_heading.set_xalign(0.0);
            timings_heading.set_margin_top(6);
            groups_box.append(&timings_heading);
            groups_box.append(&grid);
            sections.push((timings_heading, grid));
        }
        // A trial group is not drawn at all while the trial switch is off: a
        // greyed row still takes the eye, and it answers nothing then.
        if group.experimental && !experimental {
            continue;
        }
        let grid = gtk4::Grid::builder()
            .column_spacing(4)
            .row_spacing(4)
            .margin_top(2)
            .margin_bottom(2)
            .build();
        grid.set_column_homogeneous(true);
        let mut grid_col = 0i32;
        let mut grid_row = 0i32;
        for spec in group.rows {
            let cell = gtk4::Box::new(Orientation::Vertical, 0);
            cell.add_css_class("app-tile");
            match spec {
                Row::Pick {
                    key,
                    text,
                    title,
                    pairs,
                    values,
                } if *key == "suggest_language" => {
                    let _ = (key, text, title, pairs, values);
                }
                Row::Pick {
                    key,
                    text,
                    title,
                    pairs,
                    values,
                } => {
                    let row = adw::ActionRow::new();
                    row.set_title(&t(&format!("rows.{text}.title"), title));
                    row.set_title_lines(1);
                    row.set_subtitle_lines(1);
                    ellipsize_labels(&row);
                    let row_subtitle = t(&format!("rows.{text}.subtitle"), "");
                    if !row_subtitle.is_empty() {
                        row.set_subtitle(&row_subtitle);
                    }
                    let tip = row_tooltip(text, &row.title());
                    row.set_tooltip_text(Some(&tip));
                    // No "inherit" entry: the menu shows the answer in force,
                    // and picking the global one again drops the override.
                    let labels = crate::gui::labels(pairs);
                    let label_refs: Vec<&str> = labels.iter().map(String::as_str).collect();
                    let pick = gtk4::DropDown::from_strings(&label_refs);
                    ellipsize_dropdown(&pick);
                    pick.set_valign(gtk4::Align::Center);
                    pick.set_tooltip_text(Some(&tip));
                    let in_force = (0..values.len())
                        .find(|i| current.choice_is(key, values[*i]))
                        .or_else(|| (0..values.len()).find(|i| globals.choice_is(key, values[*i])))
                        .unwrap_or(0);
                    pick.set_selected(in_force as u32);
                    if *key == "retone_committed" {
                        row.set_subtitle(&crate::gui::pages::tune::retone_line(in_force as u32));
                        let row = row.clone();
                        pick.connect_selected_notify(move |dd| {
                            row.set_subtitle(&crate::gui::pages::tune::retone_line(dd.selected()));
                        });
                    }
                    {
                        let ui = ui.clone();
                        let pattern = pattern.to_string();
                        let values: Vec<&str> = values.to_vec();
                        let key = *key;
                        let globals = globals.clone();
                        pick.connect_selected_notify(move |dd| {
                            let Some(value) = values.get(dd.selected() as usize).copied() else {
                                return;
                            };
                            let global = values
                                .iter()
                                .rev()
                                .find(|v| globals.choice_is(key, v))
                                .copied();
                            write(&ui, &pattern, |t| {
                                t.set_choice(key, (global != Some(value)).then_some(value));
                            });
                        });
                    }
                    {
                        let pick = pick.clone();
                        let key = *key;
                        let globals = globals.clone();
                        let values: Vec<&str> = values.to_vec();
                        resets.push((
                            key,
                            Rc::new(move |block: &crate::app_tuning::Tuning| {
                                // The block's own answer leads; a key the block
                                // leaves alone shows the shared one.
                                let answer = (0..values.len())
                                    .find(|i| block.choice_is(key, values[*i]))
                                    .or_else(|| {
                                        (0..values.len())
                                            .find(|i| globals.choice_is(key, values[*i]))
                                    })
                                    .unwrap_or(0);
                                pick.set_selected(answer as u32);
                            }),
                        ));
                    }
                    let badge = OverrideMarker::new(&cell);
                    let current_index =
                        (0..values.len()).find(|i| current.choice_is(key, values[*i]));
                    let global_index =
                        (0..values.len()).find(|i| globals.choice_is(key, values[*i]));
                    badge.set_visible(current_index.is_some() && current_index != global_index);
                    {
                        let badge = badge.clone();
                        let globals = globals.clone();
                        let values: Vec<&str> = values.to_vec();
                        pick.connect_selected_notify(move |dd| {
                            let same = values
                                .get(dd.selected() as usize)
                                .is_some_and(|v| globals.choice_is(key, v));
                            badge.set_visible(!same);
                        });
                    }
                    row.add_suffix(&pick);
                    cell.append(&row);
                    cell.set_widget_name(&row.title().to_lowercase());
                    add_cell_4(&grid, &cell, &mut grid_col, &mut grid_row);
                    choices.push(ChoiceRow {
                        key,
                        choice: Some(pick),
                        switch: None,
                    });
                }
                Row::PickPair {
                    keys,
                    title,
                    pairs,
                    values,
                } => {
                    let row = adw::ActionRow::new();
                    let title_key = if keys.0 == "dodge_inline_autocomplete" {
                        "rows.dodge_fix.title"
                    } else {
                        "rows.backspace_tone.title"
                    };
                    row.set_title(&t(title_key, title));
                    row.set_title_lines(1);
                    row.set_subtitle_lines(1);
                    ellipsize_labels(&row);
                    let subtitle_key = if keys.0 == "dodge_inline_autocomplete" {
                        "rows.dodge_fix.subtitle".to_string()
                    } else {
                        format!("rows.{}.subtitle", keys.0)
                    };
                    let row_subtitle = t(&subtitle_key, "");
                    if !row_subtitle.is_empty() {
                        row.set_subtitle(&row_subtitle);
                    }
                    let tip = row_tooltip(keys.0, title);
                    row.set_tooltip_text(Some(&tip));
                    let labels = crate::gui::labels(pairs);
                    let label_refs: Vec<&str> = labels.iter().map(String::as_str).collect();
                    let pick = gtk4::DropDown::from_strings(&label_refs);
                    ellipsize_dropdown(&pick);
                    pick.set_valign(gtk4::Align::Center);
                    pick.set_tooltip_text(Some(&tip));
                    // The pair in force: this app's if it overrides both keys,
                    // the shared answer otherwise.
                    let in_force = (0..values.len())
                        .find(|i| {
                            current.choice_is(keys.0, values[*i].0)
                                && current.choice_is(keys.1, values[*i].1)
                        })
                        .or_else(|| {
                            (0..values.len()).find(|i| {
                                globals.choice_is(keys.0, values[*i].0)
                                    && globals.choice_is(keys.1, values[*i].1)
                            })
                        })
                        .unwrap_or(0);
                    pick.set_selected(in_force as u32);
                    {
                        let ui = ui.clone();
                        let pattern = pattern.to_string();
                        let values: Vec<(&str, &str)> = values.to_vec();
                        let globals = globals.clone();
                        let keys = *keys;
                        pick.connect_selected_notify(move |dd| {
                            let Some((mode, scope)) = values.get(dd.selected() as usize).copied()
                            else {
                                return;
                            };
                            // Picking the shared pair drops the override
                            // instead of pinning what already applies.
                            let shared = (0..values.len()).any(|i| {
                                values[i] == (mode, scope)
                                    && globals.choice_is(keys.0, mode)
                                    && globals.choice_is(keys.1, scope)
                            });
                            write(&ui, &pattern, |t| {
                                t.set_choice(keys.0, (!shared).then_some(mode));
                                t.set_choice(keys.1, (!shared).then_some(scope));
                            });
                        });
                    }
                    {
                        let pick = pick.clone();
                        let globals = globals.clone();
                        let values: Vec<(&str, &str)> = values.to_vec();
                        resets.push((
                            keys.0,
                            Rc::new(move |block: &crate::app_tuning::Tuning| {
                                let answer = (0..values.len())
                                    .find(|i| {
                                        block.choice_is(keys.0, values[*i].0)
                                            && block.choice_is(keys.1, values[*i].1)
                                    })
                                    .or_else(|| {
                                        (0..values.len()).find(|i| {
                                            globals.choice_is(keys.0, values[*i].0)
                                                && globals.choice_is(keys.1, values[*i].1)
                                        })
                                    })
                                    .unwrap_or(0);
                                pick.set_selected(answer as u32);
                            }),
                        ));
                    }
                    let badge = OverrideMarker::new(&cell);
                    let current_pair = (0..values.len()).find(|i| {
                        current.choice_is(keys.0, values[*i].0)
                            && current.choice_is(keys.1, values[*i].1)
                    });
                    let global_pair = (0..values.len()).find(|i| {
                        globals.choice_is(keys.0, values[*i].0)
                            && globals.choice_is(keys.1, values[*i].1)
                    });
                    badge.set_visible(current_pair.is_some() && current_pair != global_pair);
                    {
                        let badge = badge.clone();
                        let globals = globals.clone();
                        let values: Vec<(&str, &str)> = values.to_vec();
                        pick.connect_selected_notify(move |dd| {
                            let same = values.get(dd.selected() as usize).is_some_and(|pair| {
                                globals.choice_is(keys.0, pair.0)
                                    && globals.choice_is(keys.1, pair.1)
                            });
                            badge.set_visible(!same);
                        });
                    }
                    row.add_suffix(&pick);
                    cell.append(&row);
                    cell.set_widget_name(&row.title().to_lowercase());
                    add_cell_4(&grid, &cell, &mut grid_col, &mut grid_row);
                    choices.push(ChoiceRow {
                        key: keys.0,
                        choice: Some(pick),
                        switch: None,
                    });
                }
                Row::Bool { key, text, title } if *key == "suggest_words" => {
                    let _ = (text, title);
                    let row = action_row(
                        &t("rows.suggest_words.title", "Gợi ý từ khi gõ"),
                        &t("rows.suggest_words.subtitle", "Dải gợi ý cạnh con trỏ"),
                    );
                    row.set_tooltip_text(Some(&row_tooltip("suggest_words", &row.title())));
                    let mut labels = vec![t("rows.suggest_words.off", "Tắt")];
                    labels.extend(crate::gui::labels(crate::gui::SUGGEST_LANGUAGE_CHOICES));
                    let label_refs: Vec<&str> = labels.iter().map(String::as_str).collect();
                    let pick = gtk4::DropDown::new(
                        Some(StringList::new(&label_refs)),
                        gtk4::Expression::NONE,
                    );
                    ellipsize_dropdown(&pick);
                    pick.set_tooltip_text(Some(&t(
                        "rows.suggest_language.title",
                        "Ngôn ngữ gợi ý",
                    )));
                    pick.set_valign(gtk4::Align::Center);
                    let values = crate::gui::SUGGEST_LANGUAGE_VALUES;
                    let strip_set = current.bool_of("suggest_words");
                    let strip_global = globals.bool_of("suggest_words").unwrap_or(false);
                    let global_lang = (0..values.len())
                        .find(|i| globals.choice_is("suggest_language", values[*i]))
                        .unwrap_or(0);
                    let lang = (0..values.len())
                        .find(|i| current.choice_is("suggest_language", values[*i]))
                        .unwrap_or(global_lang);
                    let in_force = if strip_set.unwrap_or(strip_global) {
                        1 + lang
                    } else {
                        0
                    };
                    pick.set_selected(in_force as u32);
                    let badge = OverrideMarker::new(&cell);
                    let current_lang = (0..values.len())
                        .find(|i| current.choice_is("suggest_language", values[*i]));
                    let strip_diff = strip_set.is_some_and(|value| value != strip_global);
                    let lang_diff = current_lang.is_some() && current_lang != Some(global_lang);
                    badge.set_visible(strip_diff || lang_diff);
                    {
                        let ui = ui.clone();
                        let pattern = pattern.to_string();
                        let badge = badge.clone();
                        let values: Vec<&str> = values.to_vec();
                        let globals = globals.clone();
                        pick.connect_selected_notify(move |dd| {
                            let sel = dd.selected() as usize;
                            let (bool_override, lang_override) = if sel == 0 {
                                (strip_global.then_some(false), None)
                            } else {
                                let lang = values.get(sel - 1).copied().unwrap_or(values[0]);
                                (
                                    (strip_global != true).then_some(true),
                                    (!globals.choice_is("suggest_language", lang)).then_some(lang),
                                )
                            };
                            badge.set_visible(bool_override.is_some() || lang_override.is_some());
                            write(&ui, &pattern, |t| {
                                t.set_bool("suggest_words", bool_override);
                                t.set_choice("suggest_language", lang_override);
                            });
                        });
                    }
                    {
                        let pick = pick.clone();
                        let values: Vec<&str> = values.to_vec();
                        let globals = globals.clone();
                        let reset: Rc<dyn Fn(&crate::app_tuning::Tuning)> =
                            Rc::new(move |block: &crate::app_tuning::Tuning| {
                                let on = block.bool_of("suggest_words").unwrap_or(strip_global);
                                let lang = (0..values.len())
                                    .find(|i| block.choice_is("suggest_language", values[*i]))
                                    .or_else(|| {
                                        (0..values.len()).find(|i| {
                                            globals.choice_is("suggest_language", values[*i])
                                        })
                                    })
                                    .unwrap_or(0);
                                pick.set_selected(if on { 1 + lang } else { 0 } as u32);
                            });
                        resets.push(("suggest_words", Rc::clone(&reset)));
                        resets.push(("suggest_language", reset));
                    }
                    row.add_suffix(&pick);
                    cell.append(&row);
                    cell.set_widget_name(&row.title().to_lowercase());
                    add_cell_4(&grid, &cell, &mut grid_col, &mut grid_row);
                    choices.push(ChoiceRow {
                        key: "suggest_words",
                        choice: Some(pick.clone()),
                        switch: None,
                    });
                    choices.push(ChoiceRow {
                        key: "suggest_language",
                        choice: Some(pick),
                        switch: None,
                    });
                }
                Row::Bool { key, text, title } => {
                    bool_row(
                        &cell,
                        &mut choices,
                        &mut resets,
                        ui,
                        pattern,
                        *key,
                        text,
                        title,
                        &current,
                        &globals,
                    );
                    cell.set_widget_name(&t(&format!("rows.{text}.title"), *title).to_lowercase());
                    add_cell_4(&grid, &cell, &mut grid_col, &mut grid_row);
                }
            }
        }
        let heading = gtk4::Label::new(None);
        // A `pages.*` entry is the page's own name; the tuning dialog's tone
        // group carries its own longer heading.
        let heading_text = match group.key {
            "pages.tone" => t("groups.app_tuning.tone.title", group.title),
            "pages.experimental" => t("pages.experimental", group.title),
            _ => t(&format!("{}.title", group.key), group.title),
        };
        heading.set_markup(&heading_text);
        heading.add_css_class("heading");
        heading.set_xalign(0.0);
        heading.set_margin_top(6);
        groups_box.append(&heading);
        groups_box.append(&grid);
        sections.push((heading, grid));
    }

    // --- the toolbar: search plus the reset action ---
    let toolbar = gtk4::Box::new(Orientation::Horizontal, 8);
    let search = gtk4::SearchEntry::new();
    search.set_placeholder_text(Some(&t("app_tuning.search", "Tìm cài đặt…")));
    search.set_hexpand(true);
    toolbar.append(&search);
    let reset = gtk4::Button::with_label(&t("app_tuning.reset.button", "Khôi phục"));
    reset.add_css_class("destructive-action");
    reset.set_valign(gtk4::Align::Center);
    {
        let ui = ui.clone();
        let pattern = pattern.to_string();
        let steps = Rc::new(resets.clone());
        reset.connect_clicked(move |_| {
            let shared = crate::app_tuning::Tuning::default();
            for (_, reset) in steps.iter() {
                reset(&shared);
            }
            write(&ui, &pattern, |t| *t = Default::default());
        });
    }
    // --- take another app's block as this one's own ---
    if !crate::gui::pages::import_dialog::plan(ui, pattern).is_empty() {
        let open = gtk4::Button::with_label(&t("app_tuning.import.button", "Chọn nguồn"));
        open.set_valign(gtk4::Align::Center);
        {
            let ui = ui.clone();
            let pattern = pattern.to_string();
            let readable = readable.to_string();
            let steps = Rc::new(resets.clone());
            open.connect_clicked(move |button| {
                let tooltip_button = button.clone();
                let done: Rc<dyn Fn(String)> = Rc::new(move |summary| {
                    tooltip_button.set_tooltip_text(Some(&summary));
                });
                crate::gui::pages::import_dialog::open(
                    &ui,
                    button,
                    &pattern,
                    &readable,
                    steps.as_ref().clone(),
                    done,
                );
            });
        }
        toolbar.append(&open);
    }
    toolbar.append(&reset);

    // The header bar draws the window's own close button; Esc is the second
    // way out for keyboard users.
    // Search reflows the matching tiles into one compact flow; an empty
    // query puts every tile back into its original two-column grid.
    let results_flow = gtk4::FlowBox::new();
    results_flow.set_selection_mode(gtk4::SelectionMode::None);
    results_flow.set_column_spacing(4);
    results_flow.set_row_spacing(4);
    results_flow.set_max_children_per_line(2);
    results_flow.set_homogeneous(true);
    results_flow.set_visible(false);
    groups_box.append(&results_flow);
    {
        let views: Rc<std::cell::RefCell<Vec<(gtk4::Label, gtk4::Grid, Vec<gtk4::Widget>)>>> =
            Rc::new(std::cell::RefCell::new(Vec::new()));
        for (heading, grid) in sections {
            let mut tiles = Vec::new();
            let mut child = grid.first_child();
            while let Some(c) = child {
                let next = c.next_sibling();
                c.unparent();
                tiles.push(c);
                child = next;
            }
            for (i, tile) in tiles.iter().enumerate() {
                grid.attach(tile, (i % 2) as i32, (i / 2) as i32, 1, 1);
            }
            views.borrow_mut().push((heading, grid, tiles));
        }
        let results_for_search = results_flow.clone();
        search.connect_search_changed(move |entry| {
            let q = entry.text().to_lowercase();
            let mut found = false;
            while let Some(child) = results_for_search.first_child() {
                results_for_search.remove(&child);
            }
            for (heading, grid, tiles) in views.borrow().iter() {
                if q.is_empty() {
                    heading.set_visible(true);
                    grid.set_visible(true);
                    while let Some(child) = grid.first_child() {
                        child.unparent();
                    }
                    for (i, tile) in tiles.iter().enumerate() {
                        grid.attach(tile, (i % 2) as i32, (i / 2) as i32, 1, 1);
                    }
                } else {
                    heading.set_visible(false);
                    grid.set_visible(false);
                    while let Some(child) = grid.first_child() {
                        child.unparent();
                    }
                    for tile in tiles {
                        if tile.widget_name().to_lowercase().contains(&q) {
                            results_for_search.append(tile);
                            found = true;
                        }
                    }
                }
            }
            results_for_search.set_visible(found);
        });
    }
    let content = gtk4::Box::new(Orientation::Vertical, 8);
    content.set_margin_top(10);
    content.set_margin_start(10);
    content.set_margin_end(10);
    content.append(&toolbar);
    content.append(&groups_box);
    let scroller = gtk4::ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .vscrollbar_policy(gtk4::PolicyType::Automatic)
        .vexpand(true)
        .child(&content)
        .build();
    let view = adw::ToolbarView::new();
    view.add_top_bar(&adw::HeaderBar::new());
    view.set_content(Some(&scroller));
    window.set_content(Some(&view));
    // Esc closes it too: a modal window without a keyboard way out traps
    // anyone who reaches for the keyboard instead of the button.
    let esc = gtk4::EventControllerKey::new();
    {
        let window = window.clone();
        esc.connect_key_pressed(move |_, key, _, _| {
            if key == gtk4::gdk::Key::Escape {
                window.close();
                gtk4::glib::Propagation::Stop
            } else {
                gtk4::glib::Propagation::Proceed
            }
        });
    }
    window.add_controller(esc);
    (window, rows, choices, resets)
}

// Present the window over the settings window and hand it back, so a caller
// that opened it on its own can quit when it closes.
thread_local! {
    static CURRENT_WINDOW: std::cell::RefCell<Option<(String, gtk4::Window)>> =
        const { std::cell::RefCell::new(None) };
}

pub(crate) fn open(
    ui: &Rc<Ui>,
    parent: &impl IsA<gtk4::Widget>,
    pattern: &str,
    readable: &str,
) -> (gtk4::Window, Vec<TuningRow>, Vec<ChoiceRow>, Resets) {
    CURRENT_WINDOW.with(|slot| {
        if let Some((_, old)) = slot.borrow_mut().take() {
            old.close();
        }
    });
    let (window, rows, choices, resets) = build(ui, pattern, readable);
    if let Some(root) = parent.root().and_downcast::<gtk4::Window>() {
        window.set_application(root.application().as_ref());
    }
    // The settings window flushes its debounced save when it closes; this
    // window must do the same, or the value typed last dies with it — and in
    // the standalone popup the process quits the moment it closes. Spins
    // commit their typed text first, since a close can arrive with the caret
    // still in the box (the caller keeps the rows, so the handler owns clones).
    let spins: Vec<gtk4::SpinButton> = rows.iter().map(|r| r.spin.clone()).collect();
    {
        let ui = ui.clone();
        window.connect_close_request(move |_| {
            for spin in &spins {
                spin.update();
            }
            // A close is no place for a modal: log instead, so the failure
            // still reaches the debug log.
            if let Err(e) = ui.save_all() {
                crate::debug_log::log(&format!("cfg ok=0 why=save err={e}"));
            }
            gtk4::glib::Propagation::Proceed
        });
    }
    window.present();
    CURRENT_WINDOW.with(|slot| {
        *slot.borrow_mut() = Some((pattern.to_string(), window.clone().upcast()));
    });
    (window.upcast(), rows, choices, resets)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every row must reach an override, or the window shows a control that
    /// writes nothing. Adding a row here without its `Tuning` field is the
    /// mistake this catches, by the key the row itself carries.
    #[test]
    fn every_row_reaches_the_tuning_override() {
        for group in GROUPS {
            for spec in group.rows {
                let mut t = crate::app_tuning::Tuning::default();
                match spec {
                    Row::Bool { key, .. } => {
                        assert!(t.set_bool(key, Some(true)), "{key} is not a per-app switch");
                        assert_eq!(t.bool_of(key), Some(true), "{key} does not read back");
                    }
                    Row::PickPair { keys, values, .. } => {
                        let (mode, scope) = *values.last().expect("a pair carries its values");
                        assert!(
                            t.set_choice(keys.0, Some(mode)),
                            "{} is not a per-app choice",
                            keys.0
                        );
                        assert!(
                            t.set_choice(keys.1, Some(scope)),
                            "{} is not a per-app choice",
                            keys.1
                        );
                        assert!(t.choice_is(keys.0, mode), "{} does not read back", keys.0);
                        assert!(t.choice_is(keys.1, scope), "{} does not read back", keys.1);
                    }
                    Row::Pick { key, values, .. } => {
                        let value = values.last().expect("a pick carries its values");
                        assert!(
                            t.set_choice(key, Some(value)),
                            "{key} is not a per-app choice"
                        );
                        assert!(t.choice_is(key, value), "{key} does not read back");
                    }
                }
            }
        }
    }

    /// The window draws the address-bar fix as three answers; this row drew it
    /// as a switch, so an app could not ask for the `·` marker at all.
    #[test]
    fn the_address_bar_row_keeps_the_windows_three_answers() {
        let row = GROUPS
            .iter()
            .flat_map(|group| group.rows)
            .find(|spec| {
                matches!(spec, Row::PickPair { keys, .. }
                    if *keys == ("dodge_inline_autocomplete", "autocomplete_fix"))
            })
            .expect("the address-bar row");
        let Row::PickPair { pairs, .. } = row else {
            unreachable!("found as a pair row")
        };
        assert_eq!(pairs.len(), 3, "off, rewrite, marker");
        let mut t = crate::app_tuning::Tuning::default();
        assert!(t.set_choice("dodge_inline_autocomplete", Some("true")));
        assert!(t.set_choice("autocomplete_fix", Some("marker")));
        assert!(t.choice_is("dodge_inline_autocomplete", "true"));
        let mut c = crate::config::Config::default();
        t.apply_to(&mut c);
        assert_eq!(c.autocomplete_fix, crate::config::AutocompleteFix::Marker);
        assert!(c.dodge_inline_autocomplete);
    }
}

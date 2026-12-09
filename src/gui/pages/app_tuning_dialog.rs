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
        pairs: &'static [(&'static str, &'static str)],
        values: &'static [&'static str],
    },
    /// One list behind two config keys: the retone fix and its scope are a
    /// single answer, so the dialog offers the settings window's own five
    /// choices and writes both keys.
    PickPair {
        keys: (&'static str, &'static str),
        title: &'static str,
        pairs: &'static [(&'static str, &'static str)],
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
            // How the text reaches the application — the settings the app
            // itself decides (a terminal, a game, a browser's address bar).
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
        ],
    },
    Group {
        key: "pages.tone",
        title: "Dấu &amp; Chính tả",
        experimental: false,
        rows: &[
            // The spelling rules first, then the automatic ones, then the
            // key tricks — each block keeps the settings window's order.
            Row::Bool {
                key: "extended_finals",
                text: "extended_finals",
                title: "Âm cuối mở rộng",
            },
            Row::Bool {
                key: "extended_onsets",
                text: "extended_onsets",
                title: "Âm đầu mở rộng",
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
                key: "auto_capitalize",
                text: "auto_capitalize",
                title: "Tự viết hoa đầu câu",
            },
            Row::Bool {
                key: "double_space_period",
                text: "double_space",
                title: "Hai dấu cách thành dấu chấm",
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
            Row::Bool {
                key: "em_dash",
                text: "em_dash",
                title: "Gạch ngang dài",
            },
            Row::Bool {
                key: "modern_tone_style",
                text: "modern",
                title: "Kiểu dấu mới",
            },
            Row::Bool {
                key: "free_tone_marking",
                text: "free",
                title: "Dấu tự do",
            },
            Row::Bool {
                key: "auto_correct",
                text: "auto_correct",
                title: "Từ sai trả phím gốc",
            },
        ],
    },
    Group {
        key: "groups.tune.marks",
        title: "Dấu &amp; điều hướng",
        experimental: false,
        rows: &[
            // The six behaviours the window lists: the model and the
            // whole-character models' tone-key flag travel together.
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
            // The window's own three-way row, both keys: an app that needs
            // the `·` marker could not ask for it while this was a switch.
            Row::PickPair {
                keys: ("dodge_inline_autocomplete", "autocomplete_fix"),
                title: "Sửa lỗi gõ trong ô địa chỉ",
                pairs: crate::gui::DODGE_CHOICES,
                values: crate::gui::DODGE_VALUES,
            },
            Row::Bool {
                key: "forward_repeat_delete",
                text: "forward_repeat",
                title: "Xoá phím lặp ở chế độ chuyển phím",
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
                key: "emoji_enabled",
                text: "emoji_enabled",
                title: "Bảng biểu tượng",
            },
        ],
    },
    Group {
        key: "pages.experimental",
        title: "Thử nghiệm",
        experimental: true,
        rows: &[
            Row::Bool {
                key: "macro_expand_valid_words",
                text: "macro_valid_words",
                title: "Gõ tắt thắng từ tiếng Việt",
            },
            Row::Bool {
                key: "keep_repeats_raw",
                text: "keep_repeats_raw",
                title: "Giữ phím lặp như bàn phím thường",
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
            Row::Bool {
                key: "flow_atomic_rewrite",
                text: "flow_atomic_rewrite",
                title: "Đổi dấu không nháy (Flow)",
            },
            Row::PickPair {
                keys: ("retone_committed", "retone_scope"),
                title: "Sửa dấu từ đã gõ",
                pairs: crate::gui::RETONE_CHOICES,
                values: crate::gui::RETONE_CHOICE_VALUES,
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

/// Write one override and save, dropping the block when it ends up empty.
fn write(ui: &Rc<Ui>, pattern: &str, edit: impl FnOnce(&mut crate::app_tuning::Tuning)) {
    let mut map = ui.app_tuning.borrow_mut();
    let entry = map.entry(pattern.to_string()).or_default();
    edit(entry);
    if entry.is_empty() {
        map.remove(pattern);
    }
    drop(map);
    ui.fire_save();
}

/// One switch row: the window's shape (title, subtitle, a "Modify" badge and
/// the switch), writing the per-app override and clearing it again when the
/// answer matches the shared one. Used by the switch groups and by the two
/// timings that carry an on/off switch in the window.
#[allow(clippy::too_many_arguments)]
fn bool_row(
    card: &adw::PreferencesGroup,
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
    let row_subtitle = t(&format!("rows.{text}.subtitle"), "");
    if !row_subtitle.is_empty() {
        row.set_subtitle(&row_subtitle);
    }
    let set = current.bool_of(key);
    let global = globals.bool_of(key).unwrap_or(false);
    let badge = gtk4::Label::new(Some(&t("app_tuning.overridden", "Modify")));
    badge.add_css_class("accent");
    badge.add_css_class("caption");
    badge.set_visible(set.is_some());
    let switch = gtk4::Switch::new();
    switch.set_valign(gtk4::Align::Center);
    switch.set_active(set.unwrap_or(global));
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
    row.add_suffix(&badge);
    row.add_suffix(&switch);
    card.add(&row);
    choices.push(ChoiceRow {
        key,
        choice: None,
        switch: Some(switch),
    });
}

/// The on/off switch a timing row has in the window, by the timing's config
/// key: (timing key, switch key, `rows.*` text key). Without it an app could
/// say how long to wait but could not turn the wait off.
const TIMING_SWITCHES: &[(&str, &str, &str)] = &[
    ("echo_stale_ms", "echo_stale_enabled", "echo_stale"),
    ("idle_commit_ms", "idle_commit_enabled", "idle_commit"),
];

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
    ui.fire_save();
}

/// The row's "this app answers differently" marker: one word in the reading
/// language, shown only while the row really differs from the shared answer.
fn modify_badge() -> gtk4::Label {
    let badge = gtk4::Label::new(Some(&t("app_tuning.overridden", "Modify")));
    badge.add_css_class("accent");
    badge.add_css_class("caption");
    badge.set_visible(false);
    badge
}

/// Build (without presenting) the window for one rule's pattern. Every change
/// saves at once, like the table: there is no apply button. A plain
/// `adw::Window`, not `adw::PreferencesDialog`: the latter's floating sheet
/// draws no close button at all, so Esc was the only way out.
pub(crate) fn build(ui: &Rc<Ui>, pattern: &str, readable: &str) -> Built {
    let window = adw::Window::builder()
        .modal(true)
        .default_width(620)
        .default_height(680)
        .build();
    let title = t("app_tuning.title", "Tùy chỉnh riêng cho {app}").replace("{app}", readable);
    window.set_title(Some(&title));

    let page = adw::PreferencesPage::new();
    let current = ui
        .app_tuning
        .borrow()
        .get(pattern)
        .cloned()
        .unwrap_or_default();

    // --- the drawn design, one group at a time ---
    let mut choices = Vec::new();
    // The group that ends up holding the language picker: the row leaves it
    // while the strip is off (see the wiring at the end).
    let language_card: std::rc::Rc<std::cell::RefCell<Option<adw::PreferencesGroup>>> =
        std::rc::Rc::new(std::cell::RefCell::new(None));
    // Undoing a row means driving its own widget back to the shared answer:
    // the row's handler then clears the override, so the model and what the
    // owner sees can never disagree.
    let mut resets: Resets = Vec::new();
    let saved = crate::config::Config::load();
    let experimental = saved.experimental_features;
    let globals = std::rc::Rc::new(crate::app_tuning::Tuning::from_config(&saved));
    for group in GROUPS {
        // A trial group is not drawn at all while the trial switch is off: a
        // greyed row still takes the eye, and it answers nothing then.
        if group.experimental && !experimental {
            continue;
        }
        let card = adw::PreferencesGroup::builder()
            .title(t(&format!("{}.title", group.key), group.title))
            .build();
        for spec in group.rows {
            match spec {
                Row::Pick {
                    key,
                    text,
                    title,
                    pairs,
                    values,
                } => {
                    let row = adw::ActionRow::new();
                    row.set_title(&t(&format!("rows.{text}.title"), title));
                    let row_subtitle = t(&format!("rows.{text}.subtitle"), "");
                    if !row_subtitle.is_empty() {
                        row.set_subtitle(&row_subtitle);
                    }
                    // No "inherit" entry: the menu shows the answer in force,
                    // and picking the global one again drops the override.
                    let labels = crate::gui::labels(pairs);
                    let pick = gtk4::DropDown::from_strings(&labels);
                    pick.set_valign(gtk4::Align::Center);
                    let in_force = (0..values.len())
                        .find(|i| current.choice_is(key, values[*i]))
                        .or_else(|| (0..values.len()).find(|i| globals.choice_is(key, values[*i])))
                        .unwrap_or(0);
                    pick.set_selected(in_force as u32);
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
                    let badge = modify_badge();
                    badge.set_visible(current.carries(key));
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
                    row.add_suffix(&badge);
                    row.add_suffix(&pick);
                    card.add(&row);
                    if *key == "suggest_language" {
                        *language_card.borrow_mut() = Some(card.clone());
                    }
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
                    row.set_title(title);
                    let labels = crate::gui::labels(pairs);
                    let pick = gtk4::DropDown::from_strings(&labels);
                    pick.set_valign(gtk4::Align::Center);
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
                    let badge = modify_badge();
                    badge.set_visible(current.carries(keys.0) || current.carries(keys.1));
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
                    row.add_suffix(&badge);
                    row.add_suffix(&pick);
                    card.add(&row);
                    choices.push(ChoiceRow {
                        key: keys.0,
                        choice: Some(pick),
                        switch: None,
                    });
                }
                Row::Bool { key, text, title } => {
                    bool_row(
                        &card,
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
                }
            }
        }
        page.add(&card);
    }

    // --- the timings, unchanged ---
    let group = adw::PreferencesGroup::builder()
        .title(t("groups.tune.nhip.title", "Nhịp gõ"))
        .build();
    let mut rows = Vec::new();
    for meta in catalogue().iter().filter(|m| m.per_app) {
        if let Some((_, switch_key, text)) = TIMING_SWITCHES
            .iter()
            .find(|(timing, _, _)| *timing == meta.config)
        {
            let title = t(&format!("{}.title", meta.key), meta.title);
            bool_row(
                &group,
                &mut choices,
                &mut resets,
                ui,
                pattern,
                switch_key,
                text,
                &title,
                &current,
                &globals,
            );
        }
        let global = (meta.spin_of)(ui).value() as u64;
        let row = adw::ActionRow::new();
        row.set_title(&t(&format!("{}.title", meta.key), meta.title));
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
        let badge = modify_badge();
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
                ui.fire_save();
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
                ui.fire_save();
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
        row.add_suffix(&badge);
        row.add_suffix(&spin);
        row.add_suffix(&switch);
        group.add(&row);
        rows.push(TuningRow {
            key: meta.config,
            switch,
            spin,
        });
    }
    page.add(&group);

    // --- the two actions, last: clear this app's block, or carry it ---
    let resets_for_button = Rc::new(resets.clone());
    let actions = adw::PreferencesGroup::new();
    let reset_row = adw::ActionRow::new();
    reset_row.set_title(&t("app_tuning.reset.title", "Bỏ riêng cho app này"));
    reset_row.set_subtitle(&t(
        "app_tuning.reset.subtitle",
        "Xoá mọi giá trị riêng, dùng lại toàn bộ giá trị chung",
    ));
    let reset = gtk4::Button::with_label(&t("app_tuning.reset.button", "Đặt lại"));
    reset.add_css_class("destructive-action");
    reset.add_css_class("flat");
    reset.set_valign(gtk4::Align::Center);
    {
        let ui = ui.clone();
        let pattern = pattern.to_string();
        let for_button = resets_for_button.clone();
        reset.connect_clicked(move |_| {
            let shared = crate::app_tuning::Tuning::default();
            for (_, reset) in for_button.iter() {
                reset(&shared);
            }
            write(&ui, &pattern, |t| *t = Default::default());
        });
    }
    reset_row.add_suffix(&reset);
    actions.add(&reset_row);
    page.add(&actions);
    // --- take another app's block as this one's own ---
    if !crate::gui::pages::import_dialog::plan(ui, pattern).is_empty() {
        let group = adw::PreferencesGroup::new();
        let row = adw::ActionRow::new();
        row.set_title(&t("app_tuning.import.title", "Lấy bộ cài từ app khác"));
        row.set_subtitle(&t(
            "app_tuning.import.subtitle",
            "Chép giá trị riêng của app khác vào app này",
        ));
        let open = gtk4::Button::with_label(&t("app_tuning.import.button", "Chọn app nguồn…"));
        open.add_css_class("flat");
        open.set_valign(gtk4::Align::Center);
        {
            let ui = ui.clone();
            let pattern = pattern.to_string();
            let readable = readable.to_string();
            let steps = Rc::new(resets.clone());
            let row = row.clone();
            open.connect_clicked(move |button| {
                let row = row.clone();
                let done: Rc<dyn Fn(String)> = Rc::new(move |summary| {
                    // The summary is the sign that the rows below just changed.
                    row.set_subtitle(&summary);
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
        row.add_suffix(&open);
        group.add(&row);
        page.add(&group);
    }

    // The header bar draws the window's own close button; Esc is the second
    // way out for keyboard users.
    let view = adw::ToolbarView::new();
    view.add_top_bar(&adw::HeaderBar::new());
    view.set_content(Some(&page));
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
    // The strip's language only means something with the strip on, so its row
    // follows this dialog's own switch: off hides it here as it does on the
    // experimental page.
    if let (Some(strip), Some(picker), Some(card)) = (
        choices
            .iter()
            .find(|row| row.key == "suggest_words")
            .and_then(|row| row.switch.clone()),
        choices
            .iter()
            .find(|row| row.key == "suggest_language")
            .and_then(|row| row.choice.clone()),
        language_card.borrow().clone(),
    ) {
        // The dropdown sits inside the row's suffix box, so the row is an
        // ancestor rather than the parent.
        if let Some(row) = picker
            .ancestor(adw::ActionRow::static_type())
            .and_downcast::<adw::ActionRow>()
        {
            // Removing the row is what hides it here: a preferences group
            // rebuilds its list around its children, and a row flipped
            // invisible in place never comes back.
            let sync = |on: bool| {
                if on {
                    if row.parent().is_none() {
                        card.add(&row);
                    }
                } else if row.parent().is_some() {
                    card.remove(&row);
                }
            };
            sync(strip.is_active());
            let row_for = row.clone();
            let card_for = card.clone();
            strip.connect_active_notify(move |switch| {
                let on = switch.is_active();
                if on {
                    if row_for.parent().is_none() {
                        card_for.add(&row_for);
                    }
                } else if row_for.parent().is_some() {
                    card_for.remove(&row_for);
                }
            });
        }
    }
    (window, rows, choices, resets)
}

/// Present the window over the settings window and hand it back, so a caller
/// that opened it on its own can quit when it closes.
pub(crate) fn open(
    ui: &Rc<Ui>,
    parent: &impl IsA<gtk4::Widget>,
    pattern: &str,
    readable: &str,
) -> (gtk4::Window, Vec<TuningRow>, Vec<ChoiceRow>, Resets) {
    let (window, rows, choices, resets) = build(ui, pattern, readable);
    if let Some(root) = parent.root().and_downcast::<gtk4::Window>() {
        window.set_transient_for(Some(&root));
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

    /// Two timings carry an on/off switch in the window. The dialog drew only
    /// their number, so an app could make the wait shorter but never off.
    #[test]
    fn the_switched_timings_can_be_turned_off_per_app() {
        for (timing, switch_key, _) in TIMING_SWITCHES {
            assert!(
                catalogue()
                    .iter()
                    .any(|meta| meta.config == *timing && meta.per_app),
                "{timing} has no per-app row to put a switch beside"
            );
            let mut t = crate::app_tuning::Tuning::default();
            assert!(
                t.set_bool(switch_key, Some(false)),
                "{switch_key} is not a per-app switch"
            );
            assert_eq!(t.bool_of(switch_key), Some(false), "and it reads back");
            let mut c = crate::config::Config::default();
            t.apply_to(&mut c);
            match *switch_key {
                "echo_stale_enabled" => assert!(!c.echo_stale_enabled),
                "idle_commit_enabled" => assert!(!c.idle_commit_enabled),
                other => panic!("{other} has no engine field in this test"),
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

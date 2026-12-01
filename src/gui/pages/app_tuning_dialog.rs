//! Per-app settings: the rules tab's ⋮ menu (and the picker's tune row) opens
//! this — the typing switches this app needs different, then the "Nhịp gõ"
//! timings. Each row opts into an override: off means the global value, so a
//! cleared row leaves no key behind in config.toml.

use super::*;
use crate::gui::pages::nhip::catalogue;

/// One row of the window: a switch, or a choice with its own options written
/// the way `config.toml` spells them.
pub(crate) enum Row {
    Bool {
        key: &'static str,
        title: &'static str,
    },
    Pick {
        key: &'static str,
        title: &'static str,
        options: &'static [(&'static str, &'static str)],
    },
}

/// A group of rows. The window mirrors the drawn design one group at a time —
/// same names, same order — so a screenshot and the design can be compared
/// row by row.
pub(crate) struct Group {
    /// The settings window's own group key, so the two never drift apart.
    pub key: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub rows: &'static [Row],
}

pub(crate) const GROUPS: &[Group] = &[
    Group {
        key: "groups.typing.style",
        title: "Cách gõ",
        description: "",
        rows: &[
            Row::Pick {
                key: "method",
                title: "Kiểu gõ",
                options: &[
                    ("Telex", "telex"),
                    ("Telex 2", "telex2"),
                    ("Telex + VNI", "telexvni"),
                    ("Telex + VNI + VIQR", "telexvniviqr"),
                    ("Telex W", "telexw"),
                    ("VNI", "vni"),
                    ("VNI (bàn phím Pháp)", "vnifrench"),
                    ("VIQR", "viqr"),
                    ("Microsoft", "microsoft"),
                ],
            },
            Row::Pick {
                key: "charset",
                title: "Bảng mã",
                options: &[
                    ("Unicode", "unicode"),
                    ("NFD", "nfd"),
                    ("TCVN3", "tcvn3"),
                    ("VNI Windows", "vni"),
                    ("VIQR", "viqr"),
                    ("VISCII", "viscii"),
                    ("VPS", "vps"),
                    ("CP1258", "cp1258"),
                ],
            },
        ],
    },
    Group {
        key: "groups.typing.display",
        title: "Hiển thị",
        description: "",
        rows: &[Row::Bool {
            key: "hide_underline",
            title: "Ẩn gạch chân",
        }],
    },
    Group {
        key: "groups.tone.tones",
        title: "Dấu thanh",
        description: "Kiểu đặt dấu trên nguyên âm",
        rows: &[
            Row::Bool {
                key: "modern_tone_style",
                title: "Đặt dấu kiểu mới",
            },
            Row::Bool {
                key: "free_tone_marking",
                title: "Đặt dấu tự do",
            },
        ],
    },
    Group {
        key: "groups.tone.spelling",
        title: "Chính tả",
        description: "Sửa lỗi và khôi phục từ",
        rows: &[
            Row::Bool {
                key: "auto_correct",
                title: "Trả lại phím khi gõ sai",
            },
            Row::Bool {
                key: "extended_finals",
                title: "Âm cuối mở rộng",
            },
            Row::Bool {
                key: "extended_onsets",
                title: "Âm đầu mở rộng",
            },
            Row::Bool {
                key: "auto_restore",
                title: "Khôi phục từ nước ngoài",
            },
            Row::Bool {
                key: "bypass_url",
                title: "Không gõ dấu sau URL",
            },
            Row::Bool {
                key: "abbreviations",
                title: "Giữ đ trong từ viết tắt",
            },
        ],
    },
    Group {
        key: "groups.tone.auto",
        title: "Tự động",
        description: "Viết hoa và dấu câu tự động",
        rows: &[
            Row::Bool {
                key: "auto_capitalize",
                title: "Tự viết hoa đầu câu",
            },
            Row::Bool {
                key: "double_space_period",
                title: "Hai dấu cách thành dấu chấm",
            },
        ],
    },
    Group {
        key: "groups.tone.special",
        title: "Ký tự đặc biệt",
        description: "Chuyển đổi phím tắt ký tự",
        rows: &[
            Row::Pick {
                key: "bracket",
                title: "[ ] thành ơ ư",
                options: &[
                    ("Tắt", "disabled"),
                    ("Không đầu từ", "nonstart"),
                    ("Mọi vị trí", "everywhere"),
                ],
            },
            Row::Bool {
                key: "em_dash",
                title: "Gạch ngang dài",
            },
        ],
    },
    Group {
        key: "groups.macros.settings",
        title: "Gõ tắt",
        description: "Mở rộng cụm tắt thành câu đầy đủ",
        rows: &[
            Row::Bool {
                key: "macro_enabled",
                title: "Bật gõ tắt",
            },
            Row::Bool {
                key: "capitalize_macro",
                title: "Viết hoa cụm mở rộng",
            },
            Row::Bool {
                key: "macro_in_off_mode",
                title: "Gõ tắt khi tắt tiếng Việt",
            },
        ],
    },
    Group {
        key: "groups.data.dictionary",
        title: "Từ điển của tôi",
        description: "Từ trong từ điển không bị khôi phục về chuỗi phím.",
        rows: &[Row::Bool {
            key: "dictionary_enabled",
            title: "Dùng từ điển cá nhân",
        }],
    },
    Group {
        key: "groups.tune.marks",
        title: "Dấu & điều hướng",
        description: "",
        rows: &[
            Row::Pick {
                key: "backspace_tone",
                title: "Xóa dấu bằng Backspace",
                options: &[
                    ("Dấu trước", "tonefirst"),
                    ("Cả chữ", "wholechar"),
                    ("Đi lùi như Unikey", "unikeywalk"),
                ],
            },
            Row::Bool {
                key: "dodge_inline_autocomplete",
                title: "Sửa lỗi gõ trong ô địa chỉ",
            },
            Row::Pick {
                key: "nav_key_while_preedit",
                title: "Điều hướng khi còn từ",
                options: &[
                    ("Đi như bình thường", "forward"),
                    ("Nuốt phím đầu", "swallow"),
                    ("Gửi lại phím", "replay"),
                ],
            },
        ],
    },
    Group {
        key: "groups.tune.held",
        title: "Giữ phím Backspace",
        description: "",
        rows: &[Row::Bool {
            key: "forward_repeat_delete",
            title: "Giữ phím Backspace",
        }],
    },
    Group {
        key: "groups.tune.xim",
        title: "Tương thích X11/XIM",
        description: "",
        rows: &[Row::Bool {
            key: "preedit_for_xim",
            title: "Cửa sổ preedit riêng cho XIM",
        }],
    },
    Group {
        key: "groups.experimental.typing",
        title: "Dấu & gõ tắt",
        description: "",
        rows: &[
            Row::Bool {
                key: "macro_expand_valid_words",
                title: "Gõ tắt thắng từ tiếng Việt",
            },
            Row::Bool {
                key: "keep_composed_words",
                title: "Giữ từ khi gõ thêm phím lạ",
            },
            Row::Bool {
                key: "keep_repeats_raw",
                title: "Giữ phím lặp nguyên bản (Flow)",
            },
            Row::Bool {
                key: "suggest_words",
                title: "Gợi ý từ khi gõ",
            },
        ],
    },
];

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

/// Build (without presenting) the window for one rule's pattern. Every change
/// saves at once, like the table: there is no apply button. A plain
/// `adw::Window`, not `adw::PreferencesDialog`: the latter's floating sheet
/// draws no close button at all, so Esc was the only way out.
pub(crate) fn build(
    ui: &Rc<Ui>,
    pattern: &str,
    readable: &str,
) -> (adw::Window, Vec<TuningRow>, Vec<ChoiceRow>) {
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
    let globals = std::rc::Rc::new(crate::app_tuning::Tuning::from_config(
        &crate::config::Config::load(),
    ));
    for group in GROUPS {
        let card = adw::PreferencesGroup::builder()
            .title(t(
                &format!("app_tuning.group.{}.title", group.title),
                group.title,
            ))
            .description(t(
                &format!("app_tuning.group.{}.description", group.title),
                group.description,
            ))
            .build();
        for spec in group.rows {
            match spec {
                Row::Pick {
                    key,
                    title,
                    options,
                } => {
                    let row = adw::ActionRow::new();
                    row.set_title(&t(&format!("rows.{key}.title"), title));
                    let row_subtitle = t(&format!("rows.{key}.subtitle"), "");
                    if !row_subtitle.is_empty() {
                        row.set_subtitle(&row_subtitle);
                    }
                    // No "inherit" entry: the menu shows the answer in force,
                    // and picking the global one again drops the override.
                    let labels: Vec<&str> = options.iter().map(|(label, _)| *label).collect();
                    let pick = gtk4::DropDown::from_strings(&labels);
                    pick.set_valign(gtk4::Align::Center);
                    let in_force = (0..options.len())
                        .find(|i| current.choice_is(key, options[*i].1))
                        .or_else(|| {
                            (0..options.len()).find(|i| globals.choice_is(key, options[*i].1))
                        })
                        .unwrap_or(0);
                    pick.set_selected(in_force as u32);
                    {
                        let ui = ui.clone();
                        let pattern = pattern.to_string();
                        let options: Vec<(&str, &str)> = options.to_vec();
                        let key = *key;
                        let globals = globals.clone();
                        pick.connect_selected_notify(move |dd| {
                            let Some((_, value)) = options.get(dd.selected() as usize) else {
                                return;
                            };
                            let value = *value;
                            let global = options
                                .iter()
                                .enumerate()
                                .rev()
                                .find(|(_, (_, v))| globals.choice_is(key, v))
                                .map(|(_, (_, v))| *v);
                            write(&ui, &pattern, |t| {
                                t.set_choice(key, (global != Some(value)).then_some(value));
                            });
                        });
                    }
                    row.add_suffix(&pick);
                    card.add(&row);
                    choices.push(ChoiceRow {
                        key,
                        choice: Some(pick),
                        switch: None,
                    });
                }
                Row::Bool { key, title } => {
                    let row = adw::ActionRow::new();
                    row.set_title(&t(&format!("rows.{key}.title"), title));
                    let row_subtitle = t(&format!("rows.{key}.subtitle"), "");
                    if !row_subtitle.is_empty() {
                        row.set_subtitle(&row_subtitle);
                    }
                    let set = current.bool_of(key);
                    let global = globals.bool_of(key).unwrap_or(false);
                    let badge = gtk4::Label::new(Some(&t("app_tuning.overridden", "khác chung")));
                    badge.add_css_class("accent");
                    badge.add_css_class("caption");
                    badge.set_visible(set.is_some());
                    let switch = gtk4::Switch::new();
                    switch.set_valign(gtk4::Align::Center);
                    switch.set_active(set.unwrap_or(global));
                    {
                        let ui = ui.clone();
                        let pattern = pattern.to_string();
                        let key = *key;
                        let badge = badge.clone();
                        let globals = globals.clone();
                        switch.connect_active_notify(move |sw| {
                            let on = sw.is_active();
                            let value = (on != global).then_some(on);
                            write(&ui, &pattern, |t| {
                                t.set_bool(key, value);
                            });
                            badge.set_visible(value.is_some());
                        });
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
        reset.connect_clicked(move |_| write(&ui, &pattern, |t| *t = Default::default()));
    }
    reset_row.add_suffix(&reset);
    actions.add(&reset_row);
    page.add(&actions);
    // --- carry this app's block to another rule ---
    let others: Vec<String> = ui
        .read()
        .app_rules
        .iter()
        .map(|rule| rule.pattern.clone())
        .filter(|p| p != pattern)
        .collect();
    if !others.is_empty() {
        let group = adw::PreferencesGroup::new();
        let row = adw::ActionRow::new();
        row.set_title(&t(
            "app_tuning.copy.title",
            "Áp dụng bộ cài này cho app khác",
        ));
        row.set_subtitle(&t(
            "app_tuning.copy.subtitle",
            "Chép mọi giá trị riêng của app này sang luật đã chọn",
        ));
        let menu = gtk4::MenuButton::new();
        menu.set_icon_name("pan-down-symbolic");
        menu.set_valign(gtk4::Align::Center);
        menu.add_css_class("flat");
        let pop = gtk4::Popover::new();
        let list = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        for other in others {
            let item = list_button(&other);
            {
                let ui = ui.clone();
                let pop = pop.clone();
                let from = pattern.to_string();
                let to = other.clone();
                item.connect_clicked(move |_| {
                    pop.popdown();
                    copy_block(&ui, &from, &to);
                });
            }
            list.append(&item);
        }
        pop.set_child(Some(&list));
        menu.set_popover(Some(&pop));
        row.add_suffix(&menu);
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
    (window, rows, choices)
}

/// Present the window over the settings window and hand it back, so a caller
/// that opened it on its own can quit when it closes.
pub(crate) fn open(
    ui: &Rc<Ui>,
    parent: &impl IsA<gtk4::Widget>,
    pattern: &str,
    readable: &str,
) -> (gtk4::Window, Vec<TuningRow>, Vec<ChoiceRow>) {
    let (window, rows, choices) = build(ui, pattern, readable);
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
    (window.upcast(), rows, choices)
}

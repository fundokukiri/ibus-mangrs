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
        subtitle: &'static str,
    },
    Pick {
        key: &'static str,
        title: &'static str,
        subtitle: &'static str,
        options: &'static [(&'static str, &'static str)],
    },
}

/// A group of rows. The window mirrors the drawn design one group at a time —
/// same names, same order — so a screenshot and the design can be compared
/// row by row.
pub(crate) struct Group {
    pub title: &'static str,
    pub description: &'static str,
    pub rows: &'static [Row],
}

pub(crate) const GROUPS: &[Group] = &[
    Group {
        title: "Kiểu gõ",
        description: "Cách bỏ dấu và bảng mã",
        rows: &[
            Row::Pick {
                key: "method",
                title: "Kiểu gõ",
                subtitle: "Cách gõ dấu tiếng Việt",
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
                subtitle: "Unicode và các bảng mã cũ",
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
            Row::Bool {
                key: "modern_tone_style",
                title: "Đặt dấu kiểu mới",
                subtitle: "hòa (chuẩn mới) thay vì hoà (chuẩn cũ)",
            },
            Row::Bool {
                key: "free_tone_marking",
                title: "Đặt dấu tự do",
                subtitle: "Đặt dấu tự do trong từ: hoangf → hoàng",
            },
            Row::Pick {
                key: "bracket",
                title: "Phím [ ]",
                subtitle: "[ và ] ra ơ, ư theo vị trí",
                options: &[
                    ("Tắt", "disabled"),
                    ("Không đầu từ", "nonstart"),
                    ("Mọi vị trí", "everywhere"),
                ],
            },
            Row::Bool {
                key: "extended_onsets",
                title: "Âm đầu mở rộng",
                subtitle: "f, j, w làm âm đầu",
            },
            Row::Bool {
                key: "extended_finals",
                title: "Âm cuối mở rộng",
                subtitle: "g, k, h, nk thay ng, c, nh",
            },
            Row::Pick {
                key: "backspace_tone",
                title: "Xóa dấu bằng Backspace",
                subtitle: "Cách xoá dấu khi Backspace",
                options: &[
                    ("Dấu trước", "tonefirst"),
                    ("Cả chữ", "wholechar"),
                    ("Đi lùi như Unikey", "unikeywalk"),
                ],
            },
        ],
    },
    Group {
        title: "Khôi phục & ngoại lệ",
        description: "Khi nào trả lại phím gốc",
        rows: &[
            Row::Bool {
                key: "auto_correct",
                title: "Trả lại phím khi gõ sai",
                subtitle: "Âm tiết lạ thì trả phím gốc",
            },
            Row::Bool {
                key: "auto_restore",
                title: "Khôi phục từ nước ngoài",
                subtitle: "Từ ngoại lai trả về phím gốc",
            },
            Row::Bool {
                key: "bypass_url",
                title: "Không gõ dấu sau URL",
                subtitle: "URL giữ nguyên tới dấu cách",
            },
            Row::Bool {
                key: "keep_composed_words",
                title: "Giữ từ khi gõ thêm phím lạ",
                subtitle: "tùng + g → tùngg thay vì tungfg",
            },
            Row::Bool {
                key: "keep_repeats_raw",
                title: "Giữ phím lặp nguyên bản (Flow)",
                subtitle: "giữ o → oooo… thay vì dừng ở ô",
            },
            Row::Bool {
                key: "dodge_inline_autocomplete",
                title: "Sửa lỗi gõ trong ô địa chỉ",
                subtitle: "Trước ra oỏ, giờ ra ỏ",
            },
        ],
    },
    Group {
        title: "Câu & viết hoa",
        description: "Những gì engine tự thêm khi gõ tiếp",
        rows: &[
            Row::Bool {
                key: "auto_capitalize",
                title: "Tự viết hoa đầu câu",
                subtitle: "Sau . ! ? và Enter",
            },
            Row::Bool {
                key: "double_space_period",
                title: "Hai dấu cách thành dấu chấm",
                subtitle: "Thay cho gõ dấu chấm tay",
            },
            Row::Bool {
                key: "em_dash",
                title: "Gạch ngang dài",
                subtitle: "Hai dấu trừ thành gạch dài",
            },
            Row::Pick {
                key: "nav_key_while_preedit",
                title: "Điều hướng khi còn từ",
                subtitle: "Phím mũi tên đầu tiên khi còn từ gõ dở",
                options: &[
                    ("Đi như bình thường", "forward"),
                    ("Nuốt phím đầu", "swallow"),
                    ("Gửi lại phím", "replay"),
                ],
            },
        ],
    },
    Group {
        title: "Gõ tắt & emoji",
        description: "Mở rộng cụm tắt, emoji, từ điển riêng",
        rows: &[
            Row::Bool {
                key: "macro_enabled",
                title: "Bật gõ tắt",
                subtitle: "Khoá mở rộng thành cụm khi hết từ",
            },
            Row::Bool {
                key: "capitalize_macro",
                title: "Viết hoa cụm mở rộng",
                subtitle: "Câu mở rộng theo câu đang gõ",
            },
            Row::Bool {
                key: "macro_in_off_mode",
                title: "Gõ tắt khi tắt tiếng Việt",
                subtitle: "Vẫn mở rộng khi tiếng Việt đang tắt",
            },
            Row::Bool {
                key: "macro_expand_valid_words",
                title: "Gõ tắt thắng từ tiếng Việt",
                subtitle: "Khoá trùng từ thật vẫn mở",
            },
            Row::Bool {
                key: "emoji_enabled",
                title: "Gõ tắt emoji",
                subtitle: "Gõ :tên: thành emoji",
            },
            Row::Bool {
                key: "dictionary_enabled",
                title: "Dùng từ điển cá nhân",
                subtitle: "Bổ sung từ vào gợi ý",
            },
            Row::Bool {
                key: "abbreviations",
                title: "Giữ đ trong từ viết tắt",
                subtitle: "ddc, ddk không thành đ",
            },
        ],
    },
    Group {
        title: "Chèn phím & hiển thị",
        description: "Transport và cách chữ hiện ra",
        rows: &[
            Row::Bool {
                key: "hide_underline",
                title: "Ẩn gạch chân",
                subtitle: "Chữ đang gõ không có gạch chân",
            },
            Row::Pick {
                key: "autocomplete_fix",
                title: "Sửa ô địa chỉ kiểu gì",
                subtitle: "Khi bật sửa lỗi gõ trong ô địa chỉ",
                options: &[("Xoá thẳng", "raw"), ("Chèn dấu ·", "marker")],
            },
            Row::Bool {
                key: "preedit_for_xim",
                title: "Preedit cho XIM",
                subtitle: "Cửa sổ preedit riêng cho app Java/JetBrains",
            },
            Row::Bool {
                key: "forward_repeat_delete",
                title: "Giữ phím Backspace",
                subtitle: "Cửa sổ tự chuyển phím lặp",
            },
            Row::Bool {
                key: "suggest_words",
                title: "Gợi ý từ khi gõ",
                subtitle: "Dải gợi ý cạnh con trỏ",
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

    // --- presets: one click for the common bundles, then fine-tune ---
    let presets = adw::PreferencesGroup::builder()
        .title(t("app_tuning.presets.title", "Hồ sơ nhanh"))
        .description(t(
            "app_tuning.presets.description",
            "Đặt sẵn một bộ cho app này; sau đó sửa từng dòng nếu muốn.",
        ))
        .build();
    let bar = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    bar.set_margin_top(6);
    bar.set_margin_bottom(6);
    bar.set_margin_start(6);
    bar.set_margin_end(6);
    for (label, bundle) in [
        (
            "Văn bản",
            &[
                ("modern_tone_style", Some(true)),
                ("auto_correct", Some(true)),
                ("auto_restore", Some(true)),
                ("auto_capitalize", Some(true)),
                ("macro_enabled", Some(true)),
            ][..],
        ),
        (
            "Code / Terminal",
            &[
                ("auto_correct", Some(false)),
                ("auto_restore", Some(false)),
                ("auto_capitalize", Some(false)),
                ("macro_enabled", Some(false)),
                ("hide_underline", Some(true)),
            ][..],
        ),
        (
            "Chat",
            &[
                ("auto_capitalize", Some(true)),
                ("double_space_period", Some(true)),
                ("emoji_enabled", Some(true)),
                ("hide_underline", Some(true)),
            ][..],
        ),
    ] {
        let button = gtk4::Button::with_label(label);
        button.add_css_class("pill");
        {
            let ui = ui.clone();
            let pattern = pattern.to_string();
            let bundle: Vec<(&str, Option<bool>)> = bundle.iter().map(|(k, v)| (*k, *v)).collect();
            button.connect_clicked(move |_| {
                for (key, value) in &bundle {
                    write(&ui, &pattern, |t| {
                        t.set_bool(key, *value);
                    });
                }
            });
        }
        bar.append(&button);
    }
    let reset = gtk4::Button::with_label(&t("app_tuning.presets.reset", "Bỏ hết riêng"));
    reset.add_css_class("pill");
    {
        let ui = ui.clone();
        let pattern = pattern.to_string();
        reset.connect_clicked(move |_| write(&ui, &pattern, |t| *t = Default::default()));
    }
    bar.append(&reset);
    presets.add(&bar);
    page.add(&presets);

    // --- the drawn design, one group at a time ---
    let mut choices = Vec::new();
    let globals = crate::app_tuning::Tuning::from_config(&crate::config::Config::load());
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
                    subtitle,
                    options,
                } => {
                    let row = adw::ActionRow::new();
                    row.set_title(&t(&format!("{key}.title"), title));
                    row.set_subtitle(&t(&format!("{key}.subtitle"), subtitle));
                    let inherit = t("app_tuning.inherit", "Theo chung");
                    let mut labels: Vec<&str> = vec![inherit.as_str()];
                    labels.extend(options.iter().map(|(label, _)| *label));
                    let pick = gtk4::DropDown::from_strings(&labels);
                    pick.set_valign(gtk4::Align::Center);
                    pick.set_selected(
                        options
                            .iter()
                            .position(|(_, value)| current.choice_is(key, value))
                            .map(|i| i as u32 + 1)
                            .unwrap_or(0),
                    );
                    {
                        let ui = ui.clone();
                        let pattern = pattern.to_string();
                        let options: Vec<(&str, &str)> = options.to_vec();
                        let key = *key;
                        pick.connect_selected_notify(move |dd| {
                            // "Theo chung" clears the key instead of writing it.
                            let value = (dd.selected() as usize)
                                .checked_sub(1)
                                .and_then(|i| options.get(i))
                                .map(|(_, v)| *v);
                            write(&ui, &pattern, |t| {
                                t.set_choice(key, value);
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
                Row::Bool {
                    key,
                    title,
                    subtitle,
                } => {
                    let row = adw::ActionRow::new();
                    row.set_title(&t(&format!("{key}.title"), title));
                    row.set_subtitle(&t(&format!("{key}.subtitle"), subtitle));
                    let set = current.bool_of(key);
                    let global = globals.bool_of(key).unwrap_or(false);
                    let badge = gtk4::Label::new(Some(&t("app_tuning.overridden", "khác chung")));
                    badge.add_css_class("accent");
                    badge.add_css_class("caption");
                    badge.set_visible(set.is_some());
                    let reset = gtk4::Button::from_icon_name("edit-undo-symbolic");
                    reset.add_css_class("flat");
                    reset.set_tooltip_text(Some(&t(
                        "app_tuning.reset_row",
                        "Bỏ riêng cho app này, dùng lại giá trị chung",
                    )));
                    reset.set_visible(set.is_some());
                    let switch = gtk4::Switch::new();
                    switch.set_valign(gtk4::Align::Center);
                    switch.set_active(set.unwrap_or(global));
                    {
                        let ui = ui.clone();
                        let pattern = pattern.to_string();
                        let key = *key;
                        let badge = badge.clone();
                        let reset = reset.clone();
                        switch.connect_active_notify(move |sw| {
                            let on = sw.is_active();
                            // Back to the global answer means no key at all: a
                            // row the user left alone leaves nothing behind.
                            let value = (on != global).then_some(on);
                            write(&ui, &pattern, |t| {
                                t.set_bool(key, value);
                            });
                            badge.set_visible(value.is_some());
                            reset.set_visible(value.is_some());
                        });
                    }
                    {
                        let ui = ui.clone();
                        let pattern = pattern.to_string();
                        let key = *key;
                        let switch = switch.clone();
                        let badge = badge.clone();
                        reset.connect_clicked(move |_| {
                            write(&ui, &pattern, |t| {
                                t.set_bool(key, None);
                            });
                            badge.set_visible(false);
                            switch.set_active(global);
                        });
                    }
                    row.add_suffix(&badge);
                    row.add_suffix(&reset);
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

// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Page "Phím tắt": the four built-in shortcuts as activatable rows, the
//! user's own shortcuts above an add row, and the mode-cycle order as an
//! expander. Capture happens in the shared dialog (`gui/hotkey.rs`); the
//! rows only open it. The page hosts its own ToastOverlay for the delete
//! undo; the window shell stays untouched.

use super::*;

/// The display label of a custom-shortcut function ("Bật/tắt tiếng Việt").
fn function_label(action: &str) -> String {
    crate::config::CUSTOM_HOTKEY_ACTIONS
        .iter()
        .position(|k| *k == action)
        .map(|idx| t(CUSTOM_ACTION_KEYS[idx].1, CUSTOM_ACTION_DEFAULTS[idx]))
        .unwrap_or_else(|| action.to_string())
}

impl Ui {
    /// The function name already holding this combo, if any — the dialog's
    /// inline conflict message. `skip` is the row's own current value when
    /// it is being re-assigned.
    pub(crate) fn conflict_for(&self, spec: &str, skip: Option<&str>) -> Option<String> {
        let mut assigned: Vec<(String, String)> = vec![
            (
                self.hotkey_value.borrow().clone(),
                t("rows.hotkey_mode.title", "Phím tắt đổi chế độ gõ"),
            ),
            (
                self.enabled_hotkey_value.borrow().clone(),
                t("rows.hotkey_enabled.title", "Phím tắt bật/tắt tiếng Việt"),
            ),
            (
                self.app_rule_hotkey_value.borrow().clone(),
                t(
                    "rows.hotkey_app_rule.title",
                    "Phím tắt chọn luật theo ứng dụng",
                ),
            ),
            (
                self.emoji_hotkey_value.borrow().clone(),
                t("rows.hotkey_emoji.title", "Phím tắt mở bảng emoji"),
            ),
        ];
        assigned.extend(
            self.custom
                .borrow()
                .iter()
                .map(|(s, a)| (s.clone(), function_label(a))),
        );
        assigned
            .iter()
            .find(|(s, _)| skip.is_none_or(|k| k != s) && same_combo(s, spec))
            .map(|(_, label)| label.clone())
    }

    /// Rebuild the custom-shortcut rows: the empty state, one row per
    /// shortcut, the add row. The design vector is the source of truth and
    /// every edit refills, so the captured indices stay valid.
    pub(crate) fn fill_custom(self: &Rc<Self>) {
        while let Some(row) = self.custom_box.row_at_index(0) {
            self.custom_box.remove(&row);
        }
        if self.custom.borrow().is_empty() {
            let empty = gtk4::Label::new(Some(&t(
                "groups.hotkeys.custom.empty",
                "Chưa có phím tắt riêng",
            )));
            empty.add_css_class("dim-label");
            empty.set_hexpand(true);
            empty.set_xalign(0.5);
            empty.set_margin_top(6);
            empty.set_margin_bottom(6);
            self.custom_box.append(&empty);
        }
        for (i, (spec, action)) in self.custom.borrow().iter().enumerate() {
            let label = function_label(action);
            let row = adw::ActionRow::builder()
                .title(&label)
                .use_markup(false)
                .activatable(false)
                .build();
            let display = ShortcutDisplay::new(&label);
            display.render(spec);
            row.add_suffix(display.widget());
            let trash = gtk4::Button::from_icon_name("user-trash-symbolic");
            trash.add_css_class("flat");
            trash.set_tooltip_text(Some(&t("misc.delete", "Xóa")));
            trash.update_property(&[gtk4::accessible::Property::Label(&t("misc.delete", "Xóa"))]);
            trash.set_valign(gtk4::Align::Center);
            // Turns red under the pointer, like the rule rows' trash.
            {
                let del_enter = trash.clone();
                let del_leave = trash.clone();
                let hover = gtk4::EventControllerMotion::new();
                hover.connect_enter(move |_, _, _| del_enter.add_css_class("error"));
                hover.connect_leave(move |_| del_leave.remove_css_class("error"));
                trash.add_controller(hover);
            }
            {
                let ui = self.clone();
                trash.connect_clicked(move |_| {
                    let (spec, action) = ui.custom.borrow()[i].clone();
                    ui.custom.borrow_mut().remove(i);
                    ui.fill_custom();
                    ui.fire_save();
                    // Undo re-inserts at the old slot while the toast lives;
                    // toasts silenced, the delete just stands.
                    if ui.toasts_on() {
                        let toast = adw::Toast::new(&t("misc.deleted_toast", "Đã xóa"));
                        toast.set_button_label(Some(&t("misc.undo", "Hoàn tác")));
                        {
                            let ui = ui.clone();
                            toast.connect_button_clicked(move |_| {
                                let at = i.min(ui.custom.borrow().len());
                                ui.custom
                                    .borrow_mut()
                                    .insert(at, (spec.clone(), action.clone()));
                                ui.fill_custom();
                                ui.fire_save();
                            });
                        }
                        ui.hotkey_overlay.add_toast(toast);
                    }
                });
            }
            row.add_suffix(&trash);
            self.custom_box.append(&row);
        }
        let add_row = adw::ActionRow::builder()
            .title(t("groups.hotkeys.custom.add_row", "Thêm phím tắt riêng"))
            .use_markup(false)
            .activatable(true)
            .build();
        add_row.add_prefix(&gtk4::Image::from_icon_name("list-add-symbolic"));
        {
            let ui = self.clone();
            let parent = add_row.clone();
            add_row.connect_activated(move |_| open_add_dialog(&ui, &parent));
        }
        self.custom_box.append(&add_row);
    }
}

/// One built-in shortcut row: activating it opens the capture dialog with
/// the row's title; the result lands in `value` and re-renders `display`.
/// `tip` carries the long form of `subtitle`, which stays one short line.
fn default_row(
    ui: &Rc<Ui>,
    title: &str,
    subtitle: &str,
    tip: Option<(&str, &str)>,
    value: &Rc<RefCell<String>>,
    display: ShortcutDisplay,
) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .title(title)
        .subtitle(subtitle)
        .use_markup(false)
        .activatable(true)
        .build();
    if let Some((key, fallback)) = tip {
        row.set_tooltip_text(Some(&t(key, fallback)));
    }
    row.add_suffix(display.widget());
    {
        let ui = ui.clone();
        let value = value.clone();
        let display = display.clone();
        let parent = row.clone();
        let title = title.to_string();
        row.connect_activated(move |_| {
            let old = value.borrow().clone();
            open_capture_dialog(
                &parent,
                &title,
                &t(
                    "misc.capture_body",
                    "Nhấn tổ hợp phím mới. Esc để hủy, Backspace để xóa.",
                ),
                None,
                None,
                {
                    let ui = ui.clone();
                    let old = old.clone();
                    move |spec| ui.conflict_for(spec, Some(&old))
                },
                {
                    let ui = ui.clone();
                    let value = value.clone();
                    let display = display.clone();
                    move |result| {
                        *value.borrow_mut() = result.unwrap_or_default();
                        let current = value.borrow().clone();
                        display.render(&current);
                        ui.fire_save();
                    }
                },
            );
        });
    }
    row
}

/// The trial switches a custom shortcut does not take: each of these two is a
/// wait with its own row in the per-app window, so a shortcut for it would name
/// a setting the app cannot tune. The IBus menu still offers both.
pub(crate) const NOT_ASSIGNABLE: &[&str] = &["echo_stale_enabled", "idle_commit_enabled"];

/// Every trial switch the shortcut picker can hand out, in registry order.
/// Tests only: the picker itself filters by `NOT_ASSIGNABLE` where it builds
/// each row, so a plain build does not carry a second list.
#[cfg(test)]
pub(crate) fn assignable_trials() -> Vec<&'static str> {
    crate::config::EXPERIMENTAL_HOTKEY_ACTIONS
        .iter()
        .copied()
        .filter(|action| !NOT_ASSIGNABLE.contains(action))
        .collect()
}

/// The trial actions the picker lists but cannot hand out right now: the gate
/// is shut, or the switch itself is off. They stay in the list, marked, the
/// way the per-app window lists a trial row greyed out instead of dropping it.
pub(crate) fn locked_actions(ui: &Ui) -> Vec<&'static str> {
    let gate = ui.experimental_features.is_active();
    let switches = [
        ("suggest_words", ui.suggest_words.is_active()),
        ("keep_repeats_raw", ui.keep_repeats_raw.is_active()),
        ("macro_expand_valid_words", ui.macro_valid_words.is_active()),
        ("flow_atomic_rewrite", ui.flow_atomic_rewrite.is_active()),
    ];
    switches
        .iter()
        .filter(|(.., on)| !gate || !on)
        .map(|(action, _)| *action)
        .collect()
}

/// The functions the add dialog offers: the fixed table, then every trial
/// switch. A locked one keeps its place with a "needs trials" mark, and the
/// add dialog refuses it — the engine ignores it anyway while the gate is shut.
pub(crate) fn action_choices(ui: &Ui) -> Vec<(&'static str, String)> {
    let mut out: Vec<(&'static str, String)> = CUSTOM_ACTION_KEYS
        .iter()
        .zip(CUSTOM_ACTION_DEFAULTS)
        .map(|((action, content), fallback)| (*action, t(content, fallback)))
        .collect();
    let locked = locked_actions(ui);
    let experimental: [(&'static str, &str, &str, bool); 4] = [
        (
            "suggest_words",
            "rows.suggest_words.title",
            "Gợi ý từ khi gõ",
            ui.suggest_words.is_active(),
        ),
        (
            "keep_repeats_raw",
            "rows.keep_repeats_raw.title",
            "Giữ phím lặp như bàn phím thường",
            ui.keep_repeats_raw.is_active(),
        ),
        (
            "macro_expand_valid_words",
            "rows.macro_valid_words.title",
            "Gõ tắt thắng từ tiếng Việt",
            ui.macro_valid_words.is_active(),
        ),
        (
            "flow_atomic_rewrite",
            "rows.flow_atomic_rewrite.title",
            "Flow vẽ lại một lần",
            ui.flow_atomic_rewrite.is_active(),
        ),
    ];
    // A shut gate hides the trial functions outright: the picker lists what
    // can be handed out, and a marked row still asks the reader to decode it.
    if ui.experimental_features.is_active() {
        out.extend(experimental.iter().map(|(action, content, fallback, _)| {
            let label = t(content, fallback);
            if locked.contains(action) {
                let mark = t("misc.needs_trial", "cần bật Thử nghiệm");
                (*action, format!("{label} · {mark}"))
            } else {
                (*action, label)
            }
        }));
    }
    out
}

/// The functions the picker offers, grouped the way the window groups them.
pub(crate) fn action_sections(ui: &Ui) -> Vec<crate::gui::PickSection> {
    const GROUPS: &[(&str, &str, &[&str])] = &[
        (
            "misc.pick_modes",
            "Chế độ & bảng mã",
            &["mode", "charset", "method"],
        ),
        (
            "misc.pick_features",
            "Bật/tắt tính năng",
            &[
                "auto_capitalize",
                "abbreviations",
                "auto_correct",
                "bypass_url",
                "double_space",
                "em_dash",
                "free_tone",
                "modern_tone",
                "hide_underline",
                "macro",
            ],
        ),
        (
            "misc.pick_pages",
            "Mở trang",
            &["emoji", "macro_editor", "settings"],
        ),
        ("misc.pick_trials", "Thử nghiệm", &[]),
    ];
    let choices = action_choices(ui);
    let mut sections: Vec<crate::gui::PickSection> = Vec::new();
    for (title, fallback, actions) in GROUPS {
        let mut items = Vec::new();
        for (action, label) in &choices {
            let mine = if actions.is_empty() {
                crate::config::EXPERIMENTAL_HOTKEY_ACTIONS.contains(action)
                    && !NOT_ASSIGNABLE.contains(action)
            } else {
                actions.contains(action)
            };
            if mine {
                items.push(((*action).to_string(), label.clone()));
            }
        }
        if !items.is_empty() {
            sections.push(crate::gui::PickSection {
                title: t(title, fallback),
                items,
            });
        }
    }
    sections
}

/// The add dialog: a searchable function picker plus the shared capture
/// behavior. Committing adds `(spec, action)` to the design vector and saves.
/// The searchable list of functions: the widget, the cell holding the chosen
/// index, and the action key behind each row in order.
pub(crate) fn function_picker(ui: &Ui) -> (gtk4::Widget, Rc<std::cell::Cell<usize>>, Vec<String>) {
    // The picker's own activation does nothing here: the shortcut is committed
    // by the key combo that follows, not by the row press.
    let picker = crate::gui::pick::build(
        &action_sections(ui),
        &crate::gui::pick::search_hint(),
        |_| {},
    );
    (picker.root, picker.chosen, picker.ids)
}

fn open_add_dialog(ui: &Rc<Ui>, parent: &impl IsA<gtk4::Widget>) {
    let (list, chosen, actions) = function_picker(ui);
    open_capture_dialog(
        parent,
        &t("groups.hotkeys.custom.add_row", "Thêm phím tắt riêng"),
        &t(
            "misc.capture_add_body",
            "Chọn chức năng rồi nhấn tổ hợp phím. Esc để hủy.",
        ),
        Some(list.upcast_ref()),
        None,
        {
            let ui = ui.clone();
            let actions = actions.clone();
            let chosen = chosen.clone();
            move |spec| {
                // A trial action arrives marked and is refused here, so the row
                // never claims a shortcut the engine would ignore.
                if let Some(action) = actions.get(chosen.get()) {
                    if locked_actions(&ui)
                        .iter()
                        .any(|known| *known == action.as_str())
                    {
                        return Some(t(
                            "misc.needs_trial_short",
                            "Cần bật Thử nghiệm để dùng chức năng này",
                        ));
                    }
                }
                ui.conflict_for(spec, None)
            }
        },
        {
            let ui = ui.clone();
            let actions = actions.clone();
            let chosen = chosen.clone();
            move |result| {
                let Some(spec) = result else {
                    return;
                };
                let action = actions
                    .get(chosen.get())
                    .cloned()
                    .unwrap_or_else(|| "mode".to_string());
                ui.custom.borrow_mut().push((spec, action));
                ui.fill_custom();
                ui.fire_save();
            }
        },
    );
}

pub(crate) fn build(ui: &Rc<Ui>) -> adw::ToastOverlay {
    let page = adw::PreferencesPage::new();

    // The four built-ins: whole-row activation replaces the old pencil.
    let group = adw::PreferencesGroup::builder()
        .title(t("groups.hotkeys.keys.title", "Phím tắt mặc định"))
        .description(t(
            "groups.hotkeys.keys.description",
            "Bấm vào một dòng rồi nhấn tổ hợp phím mới.",
        ))
        .build();
    group.add(&default_row(
        ui,
        &t("rows.hotkey_mode.title", "Phím tắt đổi chế độ gõ"),
        &t("rows.hotkey_mode.subtitle", "Đổi chế độ gõ bằng phím"),
        None,
        &ui.hotkey_value,
        ui.hotkey_display.clone(),
    ));
    group.add(&default_row(
        ui,
        &t("rows.hotkey_enabled.title", "Phím tắt bật/tắt tiếng Việt"),
        &t(
            "rows.hotkey_enabled.subtitle",
            "Bật tắt tiếng Việt bằng phím",
        ),
        None,
        &ui.enabled_hotkey_value,
        ui.enabled_hotkey_display.clone(),
    ));
    group.add(&default_row(
        ui,
        &t(
            "rows.hotkey_app_rule.title",
            "Phím tắt chọn luật theo ứng dụng",
        ),
        &t(
            "rows.hotkey_app_rule.subtitle",
            "Mở menu chế độ ngay ở vị trí con trỏ",
        ),
        Some((
            "tips.hotkey_app_rule",
            "Mở bảng chọn chế độ gõ ngay ở vị trí con trỏ. Gán tổ hợp ở trang Phím tắt.",
        )),
        &ui.app_rule_hotkey_value,
        ui.app_rule_hotkey_display.clone(),
    ));
    group.add(&default_row(
        ui,
        &t("rows.hotkey_emoji.title", "Phím tắt mở bảng emoji"),
        &t(
            "rows.hotkey_emoji.subtitle",
            "Mở menu emoji ngay ở vị trí con trỏ",
        ),
        Some((
            "tips.hotkey_emoji",
            "Mở menu emoji ngay ở vị trí con trỏ. Gán tổ hợp ở trang Phím tắt.",
        )),
        &ui.emoji_hotkey_value,
        ui.emoji_hotkey_display.clone(),
    ));
    page.add(&group);

    // The user's own shortcuts: rebuilt by `fill_custom` after every edit.
    let custom_group = adw::PreferencesGroup::builder()
        .title(t("groups.hotkeys.custom.title", "Phím tắt riêng"))
        .description(t(
            "groups.hotkeys.custom.description",
            "Gán thêm phím cho cùng chức năng với phím mặc định.",
        ))
        .build();
    custom_group.add(&ui.custom_box);
    page.add(&custom_group);

    // The mode-cycle order, data not decoration: the same list the engine
    // cycles.
    let visible_modes = ModeConfig::ALL;
    let order_group = adw::PreferencesGroup::new();
    let expander = adw::ExpanderRow::builder()
        .title(t("groups.hotkeys.cycle.title", "Thứ tự khi đổi chế độ"))
        .subtitle(
            t("groups.hotkeys.cycle.subtitle", "{n} chế độ, xoay vòng")
                .replace("{n}", &visible_modes.len().to_string()),
        )
        .use_markup(false)
        .build();
    let sequence = adw::ActionRow::builder()
        .use_markup(false)
        .activatable(false)
        .subtitle(mode_labels(&visible_modes).join(" → "))
        .build();
    // The mode names do not fit one line at the default width.
    sequence.set_subtitle_lines(3);
    expander.add_row(&sequence);
    order_group.add(&expander);
    page.add(&order_group);

    let overlay = adw::ToastOverlay::new();
    overlay.set_child(Some(&page));
    overlay
}

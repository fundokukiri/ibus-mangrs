// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! The "Nhịp gõ" table: every value the typing modes read, one row per
//! value, each with its shipped default and its own reset. The timings
//! were scattered over two merged rows before; a user tuning Flow against
//! Surrounding needs them side by side.

use super::*;

/// A row whose switch is off fades as a whole, the way a locked row does;
/// its switch has to stay live so the feature can come back, so the fade
/// is a class instead of `set_sensitive` on the row.
const NHIP_OFF: &str = "nhip-off";
const NHIP_CSS: &str = ".nhip-off { opacity: 0.5; }";

struct Row {
    /// Translation key prefix; `.title` and `.subtitle` follow it.
    key: &'static str,
    /// The key this row edits in config.toml — shown in the tooltip so a
    /// user can go straight to the file (and a bug report can name it).
    config: &'static str,
    title: &'static str,
    subtitle: &'static str,
    /// One sentence on what the key does, under the key name in the tooltip.
    purpose: &'static str,
    /// The modes the value reaches.
    scope: &'static str,
    /// What raising or lowering it does, in the tooltip's last line.
    effect: &'static str,
    /// The modes the value acts on, as the badge under the subtitle:
    /// P = Preedit, S = Surrounding, F = Flow, FB = ForwardBackspace.
    modes: &'static str,
    spin: gtk4::SpinButton,
    /// The switch that gates the value, for the two optional timings.
    switch: Option<gtk4::Switch>,
    default: u64,
}

impl Row {
    fn title(&self) -> String {
        t(&format!("{}.title", self.key), self.title)
    }
}

pub(crate) fn build(ui: &Rc<Ui>) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder()
        .title(t("groups.tune.nhip.title", "Nhịp gõ"))
        .description(t(
            "groups.tune.nhip.description",
            "Thời gian chờ của cả bốn chế độ, tính bằng mili giây. P: gạch chân · S: Surrounding · F: Flow · FB: ForwardBackspace.",
        ))
        .build();
    let rows = rows(ui);
    for row in &rows {
        let widget = spin_or_switch_row(row);
        // The tooltip leads with the config key, then three catalogue lines:
        // what the key does, the modes it reaches, what raising it does. All
        // four travel through `t` so an English window reads English.
        let line =
            |field: &str, fallback: &str| t(&format!("nhip.{}.{}", row.config, field), fallback);
        let text = format!(
            "`{}`\n{}\n{}: {}\n{}: {}",
            row.config,
            line("purpose", row.purpose),
            t("rows.nhip.scope", "Áp dụng"),
            line("scope", row.scope),
            t("rows.nhip.effect", "Hiệu quả"),
            line("effect", row.effect)
        );
        widget.set_tooltip_text(Some(&text));
        if let Some(switch) = &row.switch {
            let fade = {
                let widget = widget.clone();
                move |on: bool| {
                    if on {
                        widget.remove_css_class(NHIP_OFF);
                    } else {
                        widget.add_css_class(NHIP_OFF);
                    }
                }
            };
            fade(switch.is_active());
            switch.connect_active_notify(move |sw| fade(sw.is_active()));
            // The switch owns its number: off locks and dims the value, and
            // nothing else — least of all the experimental gate — decides.
            let spin = row.spin.clone();
            spin.set_sensitive(switch.is_active());
            switch.connect_active_notify(move |sw| spin.set_sensitive(sw.is_active()));
        }
        group.add(&widget);
    }
    group.set_header_suffix(Some(&header_controls(&rows)));
    if let Some(display) = gtk4::gdk::Display::default() {
        let provider = gtk4::CssProvider::new();
        provider.load_from_data(NHIP_CSS);
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
    // Every spin saves on its own: the table has no apply button.
    for spin in rows.iter().map(|r| r.spin.clone()) {
        let s = ui.save_cb.clone();
        spin.connect_value_notify(move |_| {
            if let Some(save) = s.borrow().as_ref() {
                save();
            }
        });
    }
    group
}

fn spin_or_switch_row(row: &Row) -> adw::ActionRow {
    // The modes lead the description line: a user compares values by what
    // they reach, so the badge comes before the prose.
    let widget = action_row(
        &row.title(),
        &format!(
            "{} {}",
            row.modes,
            t(&format!("{}.subtitle", row.key), row.subtitle)
        ),
    );
    {
        let (spin, default, switch) = (&row.spin, row.default, &row.switch);
        {
            // The switch first: it gates the value that follows it.
            if let Some(switch) = switch {
                switch.set_valign(gtk4::Align::Center);
                widget.add_suffix(switch);
            }
            let value = gtk4::Label::new(Some(&format!("{default} ms")));
            value.add_css_class("dim-label");
            value.add_css_class("numeric");
            value.set_valign(gtk4::Align::Center);
            value.set_tooltip_text(Some(&t(
                "rows.nhip.default_tooltip",
                "Giá trị gốc của dòng này",
            )));
            let reset = gtk4::Button::with_label("↺");
            reset.add_css_class("flat");
            reset.add_css_class("circular");
            reset.set_valign(gtk4::Align::Center);
            reset.set_tooltip_text(Some(&t("rows.nhip.reset_one", "Về giá trị gốc")));
            reset.update_property(&[gtk4::accessible::Property::Label(&format!(
                "{}: {}",
                t("rows.nhip.reset_one", "Về giá trị gốc"),
                row.title()
            ))]);
            {
                let spin = spin.clone();
                let default = row.default;
                reset.connect_clicked(move |_| spin.set_value(default as f64));
            }
            spin.set_valign(gtk4::Align::Center);
            spin.update_property(&[gtk4::accessible::Property::Label(&format!(
                "{} (ms)",
                row.title()
            ))]);
            widget.add_suffix(&value);
            widget.add_suffix(&reset);
            widget.add_suffix(spin);
        }
    }
    widget
}

/// Write the shipped values back through the spins, so the normal save
/// funnel persists them.
pub(crate) fn reset_spins(defaults: &[(gtk4::SpinButton, u64)]) {
    for (spin, value) in defaults {
        spin.set_value(*value as f64);
    }
}

/// The group header carries one control, right of the title: the button that
/// puts every value back. The table holds six rows, so it needs no filter.
fn header_controls(rows: &[Row]) -> gtk4::Box {
    let bar = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    bar.set_valign(gtk4::Align::Center);

    let reset = gtk4::Button::from_icon_name("view-refresh-symbolic");
    reset.add_css_class("flat");
    let reset_label = t("rows.nhip.reset", "Khôi phục mặc định");
    reset.set_tooltip_text(Some(&reset_label));
    reset.update_property(&[gtk4::accessible::Property::Label(&reset_label)]);
    {
        let defaults: Vec<(gtk4::SpinButton, u64)> =
            rows.iter().map(|r| (r.spin.clone(), r.default)).collect();
        reset.connect_clicked(move |button| {
            // A reset rewrites ten values at once, and the button sits in a
            // header a scroll can brush past: ask first.
            let Some(window) = button.root().and_downcast::<gtk4::Window>() else {
                reset_spins(&defaults);
                return;
            };
            let dialog = adw::AlertDialog::builder()
                .heading(t("rows.nhip.reset_confirm_title", "Khôi phục mặc định?"))
                .body(t(
                    "rows.nhip.reset_confirm_body",
                    "Mọi giá trị trong bảng trở về như lúc mới cài.",
                ))
                .build();
            dialog.add_response("cancel", &t("misc.cancel", "Hủy"));
            dialog.add_response("reset", &t("rows.nhip.reset", "Khôi phục mặc định"));
            dialog.set_response_appearance("reset", adw::ResponseAppearance::Destructive);
            dialog.set_default_response(Some("cancel"));
            dialog.set_close_response("cancel");
            let defaults = defaults.clone();
            dialog.connect_response(None, move |_, response| {
                if response == "reset" {
                    reset_spins(&defaults);
                }
            });
            dialog.present(Some(&window));
        });
    }

    bar.append(&reset);
    bar
}

/// One tunable timing: the text and the default that the table and the
/// per-app dialog both show, so the two can never disagree about a row.
pub(crate) struct TimingMeta {
    /// The key this row edits in config.toml — the tooltip's first line, and
    /// the field name in `Tuning` for a per-app override.
    pub config: &'static str,
    /// Translation key prefix; `.title` and `.subtitle` follow it.
    pub key: &'static str,
    pub title: &'static str,
    pub subtitle: &'static str,
    /// One sentence on what the key does, under the key name in the tooltip.
    pub purpose: &'static str,
    /// The modes the value reaches.
    pub scope: &'static str,
    /// What raising or lowering it does, in the tooltip's last line.
    pub effect: &'static str,
    /// The modes the value acts on, as the badge under the subtitle:
    /// P = Preedit, S = Surrounding, F = Flow, FB = ForwardBackspace.
    pub modes: &'static str,
    /// Behind the experimental gate: locked while the gate is off.
    /// Whether a per-app override makes sense for this value at all.
    pub per_app: bool,
    /// The shipped default, read off a fresh config.
    pub default_of: fn(&crate::config::Config) -> u64,
    /// The table's spin for this row; the dialog reads the global value
    /// from it, so the two never hold different "chung" numbers.
    pub spin_of: fn(&Ui) -> gtk4::SpinButton,
    /// The switch that gates this value globally, for the two optional ones.
    pub switch_of: Option<fn(&Ui) -> gtk4::Switch>,
}

/// The timings, in table order — the per-app window lists them in this order too.
pub(crate) const TIMINGS: [TimingMeta; 6] = [
    TimingMeta {
        config: "backspace_interval_ms",
        key: "rows.backspace_interval",
        title: "Nhịp xoá bằng Backspace",
        subtitle: "Giảm số mili giây nếu xoá chậm",
        purpose: "Flow, Surrounding và ForwardBackspace",
        scope: "Khoảng cách giữa các phím Backspace ảo; giảm khi app xoá chậm.",
        effect: "Tăng: xoá chậm lại nhưng ít mất ký tự; giảm: xoá nhanh hơn, dễ mất ký tự nếu ứng dụng xử lý chậm.",
        modes: "[S,F,FB]",
        per_app: true,
        default_of: |c| c.backspace_interval_ms,
        spin_of: |ui: &Ui| ui.backspace_interval.clone(),
        switch_of: None,
    },
    TimingMeta {
        config: "echo_apply_grace_ms",
        key: "rows.echo_apply_grace",
        title: "Chờ sau phím Backspace",
        subtitle: "Quá ngắn thì chữ hiện trước dấu",
        purpose: "Surrounding, Flow, ForwardBackspace",
        scope: "Chờ việc xoá xong; quá ngắn thì chữ hiện trước dấu, quá dài thì gõ bị trễ.",
        effect: "Tăng: chữ chắc chắn hiện sau khi xoá xong nhưng gõ trễ; giảm: mượt hơn, có thể hiện chữ trước dấu.",
        modes: "[S,F,FB]",
        per_app: true,
        default_of: |c| c.echo_apply_grace_ms,
        spin_of: |ui: &Ui| ui.echo_apply_grace_spin.clone(),
        switch_of: None,
    },
    TimingMeta {
        config: "flow_per_key_delay_ms",
        key: "rows.flow_per_key_delay",
        title: "Flow: hiện dấu",
        subtitle: "Chờ rồi mới chèn lại từ",
        purpose: "chỉ Flow",
        scope: "Flow chờ số mili giây này rồi mới viết lại từ sau khi đổi dấu.",
        effect: "Tăng: dấu hiện chậm nhưng đúng; giảm: dấu hiện ngay, dễ nhấp nháy hoặc lẫn dấu.",
        modes: "[F]",
        per_app: true,
        default_of: |c| c.flow_per_key_delay_ms,
        spin_of: |ui: &Ui| ui.flow_per_key_spin.clone(),
        switch_of: None,
    },
    TimingMeta {
        config: "focus_bounce_ms",
        key: "rows.focus_bounce",
        title: "Hoãn đặt lại khi mất lựa chọn",
        subtitle: "Mất lựa chọn thoáng qua vẫn giữ từ",
        purpose: "tất cả các chế độ",
        scope: "Cửa sổ mất lựa chọn trong khoảng này thì giữ nguyên từ đang gõ, không đặt lại bộ gõ.",
        effect: "Tăng: giữ từ qua lần mất lựa chọn lâu hơn; giảm: bắt đầu lại sớm, dễ mất từ khi cửa sổ mất lựa chọn.",
        modes: "[P,S,F,FB]",
        per_app: true,
        default_of: |c| c.focus_bounce_ms,
        spin_of: |ui: &Ui| ui.focus_bounce_spin.clone(),
        switch_of: None,
    },
    TimingMeta {
        config: "echo_stale_ms",
        key: "rows.echo_stale",
        title: "Chờ phím ảo quay về",
        subtitle: "Tự chờ lâu hơn khi máy chậm",
        purpose: "Quá thời gian chờ này mà không thấy phím ảo quay về thì gửi luôn từ đang chờ, để không mất chữ trên Wayland.",
        scope: "Flow, Surrounding và ForwardBackspace",
        effect: "Tăng: chờ lâu hơn nên ít mất chữ nhưng chữ hiện trễ; giảm: gửi từ sớm, dễ mất chữ khi phím ảo về chậm.",
        modes: "[S,F,FB]",
        per_app: true,
        default_of: |c| c.echo_stale_ms,
        spin_of: |ui: &Ui| ui.echo_stale_spin.clone(),
        switch_of: Some(|ui: &Ui| ui.echo_stale_switch.clone()),
    },
    TimingMeta {
        config: "idle_commit_ms",
        key: "rows.idle_commit",
        title: "Tự chốt từ khi ngừng gõ",
        subtitle: "Tự chốt từ như vừa nhấn dấu cách",
        purpose: "Ngừng gõ quá lâu thì tự chốt từ đang được gạch chân, như vừa nhấn dấu cách.",
        scope: "Preedit, chế độ gạch chân từ đang gõ",
        effect: "Tăng: từ giữ nguyên gạch chân lâu hơn; giảm: tự chốt từ sớm, gõ tiếp thành từ mới.",
        modes: "[P]",
        per_app: true,
        default_of: |c| c.idle_commit_ms,
        spin_of: |ui: &Ui| ui.idle_commit_spin.clone(),
        switch_of: Some(|ui: &Ui| ui.idle_commit_switch.clone()),
    },
];

pub(crate) fn catalogue() -> &'static [TimingMeta] {
    &TIMINGS
}

fn rows(ui: &Rc<Ui>) -> Vec<Row> {
    let d = crate::config::Config::default();
    TIMINGS
        .iter()
        .map(|m| Row {
            key: m.key,
            config: m.config,
            title: m.title,
            subtitle: m.subtitle,
            purpose: m.purpose,
            scope: m.scope,
            effect: m.effect,
            modes: m.modes,
            spin: (m.spin_of)(ui),
            switch: m.switch_of.map(|f| f(ui)),
            default: (m.default_of)(&d),
        })
        .collect()
}

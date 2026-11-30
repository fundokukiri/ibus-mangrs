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

/// The filter's two buckets: the two uinput pacing values, and everything
/// that parks a commit.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Bucket {
    Uinput,
    Park,
}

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
    bucket: Bucket,
    default: u64,
    /// Behind the experimental gate: locked while the gate is off.
    gated: bool,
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
    let mut placed: Vec<(gtk4::Widget, Bucket)> = Vec::new();
    // The marker pause dims as a whole row, like the gated ones, so the
    // handle is kept here instead of only the spin inside it.
    let mut marker_row = None;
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
            t("rows.nhip.effect", "Chỉnh"),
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
        }
        if row.config == "marker_wait_ms" {
            marker_row = Some(widget.clone());
        }
        if row.gated {
            ui.nhip_gated.borrow_mut().push(widget.clone().upcast());
        }
        placed.push((widget.clone().upcast(), row.bucket));
        group.add(&widget);
    }
    group.set_header_suffix(Some(&header_controls(&rows, placed)));
    // The marker pause only exists for one address-bar style: the dot that
    // makes a browser drop its inline completion. Locked for the other two.
    if let Some(row) = marker_row {
        gate_marker_pause(ui, &row);
    }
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

/// The marker pause follows the address-bar style: editable only while
/// "Chèn dấu ·" is the pick.
fn gate_marker_pause(ui: &Rc<Ui>, row: &adw::ActionRow) {
    row.set_sensitive(ui.dodge_fix.selected() == 2);
    let row = row.clone();
    ui.dodge_fix
        .connect_selected_notify(move |d| row.set_sensitive(d.selected() == 2));
}

/// The group header carries both controls, right of the title: the filter
/// that narrows the table and the button that puts every value back.
fn header_controls(rows: &[Row], placed: Vec<(gtk4::Widget, Bucket)>) -> gtk4::Box {
    let bar = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    bar.set_valign(gtk4::Align::Center);

    let filter = gtk4::DropDown::from_strings(&[
        &t("rows.nhip.filter_all", "Tất cả"),
        &t("rows.nhip.filter_uinput", "Phím ảo"),
        &t("rows.nhip.filter_park", "Chờ chữ hiện"),
    ]);
    filter.set_tooltip_text(Some(&t(
        "rows.nhip.filter_subtitle",
        "Chọn nhóm thông số muốn xem",
    )));
    {
        filter.connect_selected_notify(move |d| {
            let wanted = match d.selected() {
                1 => Some(Bucket::Uinput),
                2 => Some(Bucket::Park),
                _ => None,
            };
            for (row, bucket) in &placed {
                row.set_visible(wanted.is_none_or(|w| w == *bucket));
            }
        });
    }

    let reset = gtk4::Button::with_label(&t("rows.nhip.reset", "Khôi phục mặc định"));
    reset.set_tooltip_text(Some(&t(
        "rows.nhip.reset_tooltip",
        "Đưa cả bảng về giá trị gốc",
    )));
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

    bar.append(&filter);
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
    pub bucket: Bucket,
    /// Behind the experimental gate: locked while the gate is off.
    pub gated: bool,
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
pub(crate) const TIMINGS: [TimingMeta; 10] = [
    TimingMeta {
        config: "backspace_interval_ms",
        key: "rows.backspace_interval",
        title: "Xoá lùi",
        subtitle: "Giảm nếu xoá chậm",
        purpose: "các chế độ bấm phím ảo: Flow, Surrounding, ForwardBackspace",
        scope: "Khoảng cách giữa các phím Backspace ảo; giảm khi app xoá chậm.",
        effect: "Tăng: xoá chậm mà chắc ở app nặng; giảm: xoá nhanh, dễ mất ký tự nếu app xử lý chậm.",
        modes: "[S,F,FB]",
        bucket: Bucket::Uinput,
        gated: false,
        per_app: true,
        default_of: |c| c.backspace_interval_ms,
        spin_of: |ui: &Ui| ui.backspace_interval.clone(),
        switch_of: None,
    },
    TimingMeta {
        config: "post_delay_ms",
        key: "rows.post_delay",
        title: "Chờ viết lại từ",
        subtitle: "Cho app xử lý phím chậm",
        purpose: "các chế độ bấm phím ảo: Flow, Surrounding, ForwardBackspace",
        scope: "Nghỉ sau mỗi lần sửa màn hình trước khi nhận phím tiếp.",
        effect: "Tăng: app kịp xử lý nhưng gõ thấy trễ; giảm: mượt hơn, dễ dính chữ khi app chậm.",
        modes: "[S,F,FB]",
        bucket: Bucket::Uinput,
        gated: false,
        per_app: true,
        default_of: |c| c.post_delay_ms,
        spin_of: |ui: &Ui| ui.post_delay.clone(),
        switch_of: None,
    },
    TimingMeta {
        config: "echo_apply_grace_ms",
        key: "rows.echo_apply_grace",
        title: "Chờ sau phím xoá",
        subtitle: "Quá ngắn thì chữ hiện trước dấu",
        purpose: "Surrounding, Flow, ForwardBackspace",
        scope: "Commit chờ phím xoá áp xong; quá ngắn thì chữ hiện trước dấu, quá dài thì gõ bị trễ.",
        effect: "Tăng: chữ chắc chắn hiện sau khi xoá xong nhưng gõ trễ; giảm: mượt hơn, có thể hiện chữ trước dấu.",
        modes: "[S,F,FB]",
        bucket: Bucket::Park,
        gated: false,
        per_app: true,
        default_of: |c| c.echo_apply_grace_ms,
        spin_of: |ui: &Ui| ui.echo_apply_grace_spin.clone(),
        switch_of: None,
    },
    TimingMeta {
        config: "key_delete_grace_ms",
        key: "rows.key_delete_grace",
        title: "Chờ sau phím xoá thật",
        subtitle: "Cho app không báo chữ đang gõ",
        purpose: "Surrounding, khi app không báo chữ đang gõ",
        scope: "Mức chờ riêng cho app phải xoá bằng phím thật vì không báo chữ đang gõ, ví dụ Docs trong Chrome.",
        effect: "Tăng: an toàn cho app chậm nhưng gõ trễ; giảm: nhanh hơn, dễ hiện chữ khi chưa xoá xong.",
        modes: "[S]",
        bucket: Bucket::Park,
        gated: false,
        per_app: true,
        default_of: |c| c.key_delete_grace_ms,
        spin_of: |ui: &Ui| ui.key_delete_grace_spin.clone(),
        switch_of: None,
    },
    TimingMeta {
        config: "flow_per_key_delay_ms",
        key: "rows.flow_per_key_delay",
        title: "Flow: hiện dấu",
        subtitle: "Chờ rồi mới chèn lại từ",
        purpose: "chỉ Flow",
        scope: "Flow chờ chừng này rồi mới chèn lại từ sau khi đổi dấu.",
        effect: "Tăng: dấu hiện chậm mà chắc; giảm: dấu hiện ngay, dễ nhấp nháy hoặc lẫn dấu.",
        modes: "[F]",
        bucket: Bucket::Park,
        gated: false,
        per_app: true,
        default_of: |c| c.flow_per_key_delay_ms,
        spin_of: |ui: &Ui| ui.flow_per_key_spin.clone(),
        switch_of: None,
    },
    TimingMeta {
        config: "flow_backspace_restore_delay_ms",
        key: "rows.flow_backspace_restore_delay",
        title: "Flow: hoàn dấu sau Backspace",
        subtitle: "Chờ Backspace đi khỏi rồi vá",
        purpose: "chỉ Flow",
        scope: "Chờ phím Backspace của bạn đi khỏi rồi mới vá lại dấu.",
        effect: "Tăng: chắc phím Backspace đã xong nên hoàn dấu đúng hơn; giảm: sớm quá thì phím Backspace xoá mất.",
        modes: "[F]",
        bucket: Bucket::Park,
        gated: false,
        per_app: true,
        default_of: |c| c.flow_backspace_restore_delay_ms,
        spin_of: |ui: &Ui| ui.flow_backspace_restore_spin.clone(),
        switch_of: None,
    },
    TimingMeta {
        config: "focus_bounce_ms",
        key: "rows.focus_bounce",
        title: "Hoãn reset khi mất focus",
        subtitle: "Nháy mất focus vẫn giữ từ",
        purpose: "tất cả các chế độ",
        scope: "Mất focus trong khoảng này thì coi là nháy, giữ nguyên từ đang gõ.",
        effect: "Tăng: giữ từ qua lần mất focus lâu hơn; giảm: reset sớm, dễ mất từ khi cửa sổ nháy.",
        modes: "[P,S,F,FB]",
        bucket: Bucket::Park,
        gated: false,
        per_app: true,
        default_of: |c| c.focus_bounce_ms,
        spin_of: |ui: &Ui| ui.focus_bounce_spin.clone(),
        switch_of: None,
    },
    TimingMeta {
        config: "marker_wait_ms",
        key: "rows.marker_wait",
        title: "Chờ sau dấu ·",
        subtitle: "Chỉ dùng khi chèn dấu ·",
        purpose: "tất cả, nhưng chỉ khi chọn cách Chèn dấu ·",
        scope: "Chờ sau khi chèn dấu · để browser bỏ gợi ý trước khi xoá.",
        effect: "Tăng: browser kịp bỏ gợi ý rồi mới xoá; giảm: xoá sớm, dễ xoá nhầm gợi ý.",
        modes: "[S,F,FB]",
        bucket: Bucket::Park,
        gated: false,
        per_app: false,
        default_of: |c| c.marker_wait_ms,
        spin_of: |ui: &Ui| ui.marker_wait_spin.clone(),
        switch_of: None,
    },
    TimingMeta {
        config: "echo_stale_ms",
        key: "rows.echo_stale",
        title: "Chờ phím ảo quay về",
        subtitle: "Quá hạn thì đổ chữ luôn",
        purpose: "Quá hạn này không thấy phím ảo quay về thì đổ chữ đã treo, để không mất chữ trên Wayland.",
        scope: "các chế độ bấm phím ảo: Flow, Surrounding, ForwardBackspace",
        effect: "Tăng: chờ lâu hơn nên ít mất chữ nhưng chữ hiện trễ; giảm: đổ chữ sớm, dễ mất chữ khi phím ảo về chậm.",
        modes: "[S,F,FB]",
        bucket: Bucket::Park,
        gated: true,
        per_app: true,
        default_of: |c| c.echo_stale_ms,
        spin_of: |ui: &Ui| ui.echo_stale_spin.clone(),
        switch_of: Some(|ui: &Ui| ui.echo_stale_switch.clone()),
    },
    TimingMeta {
        config: "idle_commit_ms",
        key: "rows.idle_commit",
        title: "Tự chốt từ khi ngừng gõ",
        subtitle: "Như bấm dấu cách",
        purpose: "Ngừng gõ quá lâu thì tự chốt từ đang gạch chân, như vừa bấm dấu cách.",
        scope: "chế độ còn gạch chân từ đang gõ (Preedit)",
        effect: "Tăng: từ giữ gạch chân lâu hơn; giảm: tự chốt từ sớm, gõ tiếp thành từ mới.",
        modes: "[P]",
        bucket: Bucket::Park,
        gated: true,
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
            bucket: m.bucket,
            default: (m.default_of)(&d),
            gated: m.gated,
        })
        .collect()
}

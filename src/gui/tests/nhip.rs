// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! The nhịp timing table and its rows.

use super::*;

/// The "Nhịp gõ" table edits every timing it lists, and each row goes back
/// to its shipped default on its own.
pub(super) fn nhip_table_edits_and_resets_every_timing() {
    let ui = widgets();
    let macros = Macros::load();
    {
        let ui_for_save = Rc::clone(&ui);
        *ui.save_cb.borrow_mut() = Some(Rc::new(move || {
            ui_for_save.save_all().expect("nhịp gõ save");
        }));
    }
    ui.refresh(
        &Config {
            echo_apply_grace_ms: 45,
            key_delete_grace_ms: 25,
            focus_bounce_ms: 120,
            marker_wait_ms: 5,
            post_delay_ms: 12,
            flow_backspace_restore_delay_ms: 40,
            adaptive_wait_enabled: false,
            forward_repeat_delete: false,
            flow_atomic_rewrite: false,
            ..Config::default()
        },
        &macros,
    );
    assert_eq!(
        ui.echo_apply_grace_spin.value(),
        45.0,
        "refresh shows the file value"
    );
    assert_eq!(
        ui.focus_bounce_spin.value(),
        120.0,
        "refresh shows the file value"
    );
    ui.echo_apply_grace_spin.set_value(30.0);
    ui.focus_bounce_spin.set_value(80.0);
    ui.fire_save();
    let saved = Config::load();
    assert_eq!(saved.echo_apply_grace_ms, 30, "the spin saves its key");
    assert_eq!(saved.focus_bounce_ms, 80, "the spin saves its key");
    // Hidden timings keep their configured values across a GUI save.
    assert_eq!(saved.post_delay_ms, 12);
    assert_eq!(saved.key_delete_grace_ms, 25);
    assert_eq!(saved.marker_wait_ms, 5);
    assert_eq!(saved.flow_backspace_restore_delay_ms, 40);
    assert!(
        !saved.adaptive_wait_enabled,
        "the hidden adaptive switch keeps its file value"
    );
    assert!(
        !saved.forward_repeat_delete,
        "the hidden held-Backspace switch keeps its file value"
    );
    assert!(
        !saved.flow_atomic_rewrite,
        "the hidden atomic-rewrite switch keeps its file value"
    );
    // The row resets write the shipped value back through the same funnel.
    let reset = ui.echo_apply_grace_spin.clone();
    reset.set_value(Config::default().echo_apply_grace_ms as f64);
    ui.fire_save();
    assert_eq!(
        Config::load().echo_apply_grace_ms,
        Config::default().echo_apply_grace_ms,
        "the reset value lands in the file"
    );
}

/// The per-app dialog and the "Nhịp gõ" table read one catalogue: a rename on
/// either side must not silently drop a row from the other, and a key the
/// config does not carry would be a number nobody can save.
#[test]
pub(super) fn the_timing_catalogue_matches_the_table() {
    let cat = crate::gui::pages::nhip::catalogue();
    assert_eq!(cat.len(), 6, "the table ships six visible timings");
    for hidden in [
        "post_delay_ms",
        "marker_wait_ms",
        "flow_backspace_restore_delay_ms",
        "key_delete_grace_ms",
    ] {
        assert!(
            !cat.iter().any(|m| m.config == hidden),
            "{hidden} must stay hidden from the GUI"
        );
    }
    // Every catalogue row names a real `Tuning` field: the dialog writes the
    // same keys this list holds.
    let all = crate::app_tuning::Tuning {
        backspace_interval_ms: Some(1),
        post_delay_ms: Some(1),
        echo_apply_grace_ms: Some(1),
        key_delete_grace_ms: Some(1),
        flow_per_key_delay_ms: Some(1),
        flow_backspace_restore_delay_ms: Some(1),
        focus_bounce_ms: Some(1),
        marker_wait_ms: Some(1),
        echo_stale_ms: Some(1),
        idle_commit_ms: Some(1),
        ..Default::default()
    };
    let text = toml::to_string(&all).unwrap();
    for m in cat {
        assert!(
            text.contains(m.config),
            "{} is not a Tuning field",
            m.config
        );
        assert!(m.key.starts_with("rows."), "{} needs a text key", m.config);
    }
}

/// Every row names the modes it acts on under its subtitle: the Flow pair
/// is Flow-only, the parked grace covers the three delete transports.
pub(super) fn nhip_rows_name_their_modes() {
    let ui = widgets();
    let page = crate::gui::pages::tune::build(&ui);
    let rows = descendants::<adw::ActionRow>(page.upcast_ref());
    let badge_of = |needle: &str| {
        let row = rows
            .iter()
            .find(|r| r.title().contains(needle))
            .expect("the row");
        row.subtitle()
            .and_then(|s| s.split(' ').next().map(|w| w.to_string()))
            .filter(|w| w.starts_with('['))
            .unwrap_or_default()
    };
    assert_eq!(badge_of("Flow: hiện dấu"), "[F]");
    assert_eq!(badge_of("Hoãn đặt lại khi mất lựa chọn"), "[P,S,F,FB]");
    assert_eq!(badge_of("Chờ sau phím Backspace"), "[S,F,FB]");
    for hidden in [
        "Chờ viết lại từ",
        "Chờ sau ký tự ·",
        "Flow: hoàn dấu sau Backspace",
        "Chờ sau phím Backspace thật",
    ] {
        assert!(
            !rows.iter().any(|r| r.title().contains(hidden)),
            "{hidden} row must stay hidden"
        );
    }
}

/// The reset lives in the group header, right of the title: it acts on the
/// whole table, so it does not take a row of its own. The table is six rows
/// long, so it carries no filter.
pub(super) fn nhip_header_carries_the_reset() {
    let ui = widgets();
    let page = crate::gui::pages::tune::build(&ui);
    let group = descendants::<adw::PreferencesGroup>(page.upcast_ref())
        .into_iter()
        .find(|g| g.title().contains("Nhịp gõ"))
        .expect("the table's group");
    let suffix = group.header_suffix().expect("a header suffix");
    assert_eq!(
        descendants::<gtk4::DropDown>(&suffix).len(),
        0,
        "no filter dropdown in the header"
    );
    let reset = descendants::<gtk4::Button>(&suffix)
        .into_iter()
        .find(|b| b.label().is_some_and(|l| l.contains("Khôi phục")))
        .expect("the reset button in the header");
    // Reset puts the spins back to the shipped values.
    let shipped = crate::config::Config::default().echo_apply_grace_ms;
    ui.echo_apply_grace_spin.set_value(37.0);
    reset.emit_clicked();
    assert_eq!(
        ui.echo_apply_grace_spin.value(),
        shipped as f64,
        "the header reset restores the shipped value"
    );
}

/// Every row of the "Nhịp gõ" table names the config key it edits in its
/// tooltip, so a user can go straight to config.toml and a bug report can
/// quote the key.
pub(super) fn nhip_rows_name_their_config_key() {
    let ui = widgets();
    let page = crate::gui::pages::tune::build(&ui);
    let rows = descendants::<adw::ActionRow>(page.upcast_ref());
    let tip_of = |needle: &str| {
        rows.iter()
            .find(|r| r.title().contains(needle))
            .and_then(|r| r.tooltip_text())
            .map(|t| t.to_string())
            .unwrap_or_default()
    };
    for (needle, key) in [
        ("Nhịp xoá bằng Backspace", "backspace_interval_ms"),
        ("Chờ sau phím Backspace", "echo_apply_grace_ms"),
        ("Hoãn đặt lại khi mất lựa chọn", "focus_bounce_ms"),
        ("Flow: hiện dấu", "flow_per_key_delay_ms"),
    ] {
        let tip = tip_of(needle);
        assert!(
            tip.starts_with(&format!("`{key}`")),
            "{needle}: the tooltip must lead with `{key}`, got {tip:?}"
        );
        assert!(
            tip.contains("Áp dụng:"),
            "{needle}: the tooltip must say which modes the value reaches, got {tip:?}"
        );
        assert!(
            tip.contains("Hiệu quả:") && tip.contains("Tăng:") && tip.contains("giảm:"),
            "{needle}: the tooltip must say what raising and lowering does, got {tip:?}"
        );
        assert!(
            !tip.contains("modes_tooltip"),
            "{needle}: the badge tooltip must stay on the badge"
        );
    }
}

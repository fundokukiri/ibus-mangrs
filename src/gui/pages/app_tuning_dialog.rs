//! Per-app timings: the rules tab's ⋮ menu opens this, one row per value from
//! the "Nhịp gõ" table. Each row opts into an override — off means the global
//! value, so a cleared row leaves no key behind in config.toml.

use super::*;
use crate::gui::pages::nhip::catalogue;

/// One row of the dialog, kept so tests can drive it; the window itself only
/// needs the widgets, which it already holds.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) struct TuningRow {
    pub key: &'static str,
    pub switch: gtk4::Switch,
    pub spin: gtk4::SpinButton,
}

/// Build (without presenting) the window for one rule's pattern. Every change
/// saves at once, like the table: there is no apply button. A plain
/// `adw::Window`, not `adw::PreferencesDialog`: the latter's floating sheet
/// draws no close button at all, so Esc was the only way out.
pub(crate) fn build(ui: &Rc<Ui>, pattern: &str, readable: &str) -> (adw::Window, Vec<TuningRow>) {
    let window = adw::Window::builder()
        .modal(true)
        .default_width(620)
        .default_height(680)
        .build();
    let title = t("app_tuning.title", "Tinh chỉnh cho {app}").replace("{app}", readable);
    window.set_title(Some(&title));

    let page = adw::PreferencesPage::new();
    let group = adw::PreferencesGroup::builder()
        .title(t("app_tuning.group", "Thông số riêng của app"))
        .description(t(
            "app_tuning.description",
            "Chỉ áp cho app này. Công tắc tắt là dùng giá trị chung; bật rồi chỉnh thì số này thắng giá trị chung.",
        ))
        .build();

    let current = ui
        .app_tuning
        .borrow()
        .get(pattern)
        .cloned()
        .unwrap_or_default();
    let mut rows = Vec::new();
    for meta in catalogue() {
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
    let header = adw::HeaderBar::new();
    let close = gtk4::Button::with_label(&t("misc.close", "Đóng"));
    {
        let window = window.clone();
        close.connect_clicked(move |_| window.close());
    }
    header.pack_end(&close);
    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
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
    (window, rows)
}

/// Present the window over the settings window.
pub(crate) fn open(ui: &Rc<Ui>, parent: &impl IsA<gtk4::Widget>, pattern: &str, readable: &str) {
    let (window, _rows) = build(ui, pattern, readable);
    if let Some(root) = parent.root().and_downcast::<gtk4::Window>() {
        window.set_transient_for(Some(&root));
    }
    window.present();
}

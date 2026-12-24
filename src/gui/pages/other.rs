// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Page "Cài đặt nâng cao": everything that is neither everyday typing nor a
//! per-feature page — the app-grid icon, the JSON backup and the
//! restore-defaults action next to the debug-log switch. The page owns its
//! action buttons, their handlers and the toast host.

use super::*;

fn style_warning_button(root: &gtk4::Widget, label: &str) -> bool {
    if let Some(btn) = root.downcast_ref::<gtk4::Button>() {
        if btn.label().as_deref() == Some(label) {
            btn.remove_css_class("suggested-action");
            btn.add_css_class("warning");
            btn.add_css_class("compact-action");
            if let Some(display) = gtk4::gdk::Display::default() {
                let provider = gtk4::CssProvider::new();
                provider
                    .load_from_data(".compact-action { padding-left: 8px; padding-right: 8px; }");
                gtk4::style_context_add_provider_for_display(
                    &display,
                    &provider,
                    gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
                );
            }
            return true;
        }
    }
    let mut child = root.first_child();
    while let Some(c) = child {
        if style_warning_button(&c, label) {
            return true;
        }
        child = c.next_sibling();
    }
    false
}

/// A one-line JSON file filter for the open/save dialogs.
fn json_filter() -> gtk4::FileFilter {
    let filter = gtk4::FileFilter::new();
    filter.add_mime_type("application/json");
    filter.add_pattern("*.json");
    filter.set_name(Some(&t("other.json_filter", "Tệp JSON")));
    filter
}

/// The window a dialog presents on: the button's own root.
fn window_of(btn: &gtk4::Button) -> Option<gtk4::Window> {
    btn.root().and_downcast::<gtk4::Window>()
}

/// The restart script: restart the daemon, then bring the XIM bridge back.
///
/// On a Wayland session `ibus-x11` starts once, from the distro hook
/// `/etc/xdg/Xwayland-session.d/10-ibus-x11` (`/usr/lib/ibus/ibus-x11 &`),
/// and nothing respawns it — after a plain `ibus restart` XIM clients
/// (JetBrains) cannot type until the next login while the stale
/// `XIM_SERVERS` root property still advertises the dead server. Wait for
/// the daemon, then start the bridge the way the hook does (nohup: this
/// script's shell exits right after), skipped when one already runs (an
/// X11 session keeps its own under the daemon's `--xim`). Java apps opened
/// before the restart may still need one reopen — AWT holds a stale XIC
/// (JDK-8213183).
pub(crate) fn restart_script(session_type: Option<&str>) -> &'static str {
    if session_type == Some("wayland") {
        "ibus restart; sleep 2; pgrep -x ibus-x11 >/dev/null 2>&1 \
         || nohup /usr/lib/ibus/ibus-x11 >/dev/null 2>&1 &"
    } else {
        "ibus restart"
    }
}

pub(super) fn restart_ibus() -> std::io::Result<()> {
    let script = restart_script(std::env::var("XDG_SESSION_TYPE").ok().as_deref());
    std::process::Command::new("sh")
        .arg("-c")
        .arg(script)
        .spawn()
        .map(|_| ())
}

pub(crate) fn build(ui: &Rc<Ui>) -> adw::ToastOverlay {
    let page = adw::PreferencesPage::new();
    let toast_overlay = adw::ToastOverlay::new();

    // One shared width for every action button, the longest ("Khôi phục…")
    // deciding it.
    let sizes = gtk4::SizeGroup::new(gtk4::SizeGroupMode::Horizontal);

    // App-grid icon: the switch writes/removes a user-level desktop-entry
    // override; `refresh` keeps the state in sync from the filesystem.
    let interface = adw::PreferencesGroup::builder()
        .title(t("groups.other.interface.title", "Giao diện"))
        .build();
    ui.desktop_icon.set_tooltip_text(Some(&t(
        "tips.desktop_icon",
        "Ẩn hay hiện dòng MăngRS trong lưới ứng dụng GNOME. GNOME cần vài giây để nhận thay đổi.",
    )));
    interface.add(&ui.desktop_icon);
    interface.add(&ui.show_toasts);
    interface.add(&ui.language.row);
    page.add(&interface);

    // Advanced: the debug-log switches and the destructive reset share one
    // group, so the page holds four groups instead of five fragments. The
    // experimental gate moved into the "Thử nghiệm" tab it controls.
    let advanced = adw::PreferencesGroup::builder()
        .title(t("groups.other.advanced.title", "Nâng cao"))
        .build();
    let restart_row = action_row(
        &t("rows.restart.title", "Khởi động lại IBus"),
        &t(
            "rows.restart.subtitle",
            "Dùng khi IBus bị treo hoặc sau khi cài lại bộ gõ",
        ),
    );
    let restart_btn = action_button(
        Some("system-reboot-symbolic"),
        &t("rows.restart.button", "Khởi động lại…"),
    );
    // Amber rather than the accent blue: the restart drops every app's open
    // composition, so the button reads as a warning.
    restart_btn.add_css_class("warning");
    sizes.add_widget(&restart_btn);
    restart_row.add_suffix(&restart_btn);
    advanced.add(&ui.debug_log);
    // Learned picks are behavioral data the user may want gone; the switch
    // that turns learning on lives with the strip, so the eraser sits here.
    let learn_clear_row = action_row(
        &t("rows.learn_clear.title", "Xoá dữ liệu đã học"),
        &t("rows.learn_clear.subtitle", "Bộ gõ học lại từ đầu"),
    );
    learn_clear_row.set_tooltip_text(Some(&t(
        "tips.learn_clear",
        "Chỉ ghi lại gợi ý đã chọn, không ghi phím gõ. Xoá xong bộ gõ học lại từ đầu.",
    )));
    let learn_clear_btn = action_button(None, &t("rows.learn_clear.button", "Xoá…"));
    sizes.add_widget(&learn_clear_btn);
    learn_clear_row.add_suffix(&learn_clear_btn);
    {
        let row = learn_clear_row.clone();
        learn_clear_btn.connect_clicked(move |_| {
            let dialog = adw::AlertDialog::builder()
                .heading(t("learn_clear.heading", "Xoá dữ liệu đã học?"))
                .body(t(
                    "learn_clear.body",
                    "Hai tệp học-theo-chọn sẽ bị xoá. Bộ gõ sẽ học lại từ đầu.",
                ))
                .build();
            dialog.add_response("cancel", &t("learn_clear.cancel", "Huỷ"));
            dialog.set_default_response(Some("cancel"));
            dialog.set_close_response("cancel");
            dialog.add_response("delete", &t("learn_clear.delete", "Xoá"));
            dialog.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
            dialog.connect_response(Some("delete"), |_, _| {
                if let Some(dir) = crate::user_dirs::config_dir().map(|d| d.join("ibus-mangrs")) {
                    crate::learn::clear_dir(&dir);
                }
            });
            dialog.present(row.root().and_downcast::<gtk4::Window>().as_ref());
        });
    }
    advanced.add(&learn_clear_row);
    let reset_row = action_row(
        &t("rows.reset_defaults.title", "Khôi phục mặc định"),
        &t(
            "rows.reset_defaults.subtitle",
            "Về mặc định, giữ nguyên gõ tắt",
        ),
    );
    reset_row.set_tooltip_text(Some(&t(
        "tips.reset_defaults",
        "Ghi đè config.toml bằng giá trị mặc định, kể cả menu IBus, luật theo ứng dụng và phím tắt. Gõ tắt vẫn giữ.",
    )));
    // Label only and no red: the reference keeps the reset quiet, the
    // destructive confirmation dialog carries the warning.
    let reset_btn = action_button(None, &t("misc.reset_button", "Khôi phục…"));
    sizes.add_widget(&reset_btn);
    reset_row.add_suffix(&reset_btn);
    advanced.add(&reset_row);
    advanced.add(&restart_row);
    page.add(&advanced);

    // Backup: one JSON per machine transfer; the two rows share the size
    // group with the other buttons. Group titles are Pango markup fields
    // with no opt-out — the & must be escaped here and in the content file.
    let backup = adw::PreferencesGroup::builder()
        .title(t("groups.other.backup.title", "Sao lưu &amp; khôi phục"))
        .description(t(
            "groups.other.backup.description",
            "Một tệp JSON chứa cấu hình, gõ tắt và từ điển.",
        ))
        .build();
    let export_row = action_row(
        &t("rows.export.title", "Xuất cấu hình ra JSON"),
        &t(
            "rows.export.subtitle",
            "Lưu ra tệp để mang đi hoặc dự phòng",
        ),
    );
    export_row.set_tooltip_text(Some(&t(
        "tips.export",
        "Lưu cấu hình, gõ tắt và từ điển ra một tệp JSON để chép sang máy khác.",
    )));
    let export_btn = action_button(
        Some("document-save-symbolic"),
        &t("misc.export_button", "Xuất…"),
    );
    sizes.add_widget(&export_btn);
    export_row.add_suffix(&export_btn);
    backup.add(&export_row);
    let import_row = action_row(
        &t("rows.import.title", "Nhập cấu hình từ JSON"),
        &t("rows.import.subtitle", "Đọc lại từ tệp đã xuất"),
    );
    import_row.set_tooltip_text(Some(&t(
        "tips.import",
        "Đọc tệp JSON đã xuất và ghi đè cấu hình cùng gõ tắt hiện tại.",
    )));
    let import_btn = action_button(
        Some("document-revert-symbolic"),
        &t("misc.import_button", "Nhập…"),
    );
    sizes.add_widget(&import_btn);
    import_row.add_suffix(&import_btn);
    backup.add(&import_row);
    page.add(&backup);

    restart_btn.connect_clicked(move |btn| {
        // User-initiated only — the engine never restarts IBus itself — and
        // confirmed, because unsent composition in open windows is lost.
        let window = window_of(btn);
        let dialog = adw::AlertDialog::builder()
            .heading(t("other.restart_confirm_heading", "Khởi động lại IBus?"))
            .body(t(
                "other.restart_confirm_body",
                "Chữ bạn đang gõ còn dang dở trong các cửa sổ sẽ mất. Dùng khi IBus bị treo hoặc sau khi cài lại bộ gõ.",
            ))
            .build();
        dialog.add_response("cancel", &t("panel.rename_cancel", "Hủy"));
        let apply_label = t("other.restart_confirm_apply", "Khởi động lại");
        dialog.add_response("apply", &apply_label);
        dialog.set_response_appearance("apply", adw::ResponseAppearance::Suggested);
        dialog.set_default_response(Some("cancel"));
        dialog.set_close_response("cancel");
        let btn = btn.clone();
        dialog.connect_response(Some("apply"), move |_, _| {
            if let Err(e) = restart_ibus() {
                if let Some(window) = window_of(&btn) {
                    alert(&window, &format!("Không khởi động lại được IBus: {e}"));
                }
            }
        });
        if let Some(window) = window {
            dialog.present(Some(&window));
            style_warning_button(window.upcast_ref(), &apply_label);
        }
    });

    // The icon switch talks to the filesystem; report through a toast.
    {
        let ui = ui.clone();
        let overlay_toasts = toast_overlay.clone();
        let switch = ui.desktop_icon.clone();
        switch.connect_active_notify(move |sw| {
            if *ui.desktop_icon_loading.borrow() {
                return;
            }
            let hide = !sw.is_active();
            match set_desktop_icon_hidden(hide) {
                Ok(()) => {
                    let msg = if hide {
                        t("misc.other_icon_toast_hidden", "Đã ẩn khỏi menu ứng dụng")
                    } else {
                        t(
                            "misc.other_icon_toast_shown",
                            "Đã hiện lại trong menu ứng dụng",
                        )
                    };
                    ui.fire_toast(&overlay_toasts, &msg);
                }
                Err(e) => {
                    ui.fire_toast(&overlay_toasts, &e);
                    // Revert the switch so it shows the real disk state.
                    *ui.desktop_icon_loading.borrow_mut() = true;
                    ui.desktop_icon.set_active(!hide);
                    *ui.desktop_icon_loading.borrow_mut() = false;
                }
            }
        });
    }

    // Export: save the whole state as one JSON file.
    {
        let ui = ui.clone();
        let overlay_toasts = toast_overlay.clone();
        export_btn.connect_clicked(move |btn| {
            let dialog = gtk4::FileDialog::builder()
                .title(t("misc.export_dialog", "Xuất cấu hình"))
                .modal(true)
                .initial_name("mangrs-config.json")
                .default_filter(&json_filter())
                .build();
            let overlay_toasts = overlay_toasts.clone();
            let ui = ui.clone();
            let window = window_of(btn);
            let dialog_parent = window.clone();
            dialog.save(
                dialog_parent.as_ref(),
                gtk4::gio::Cancellable::NONE,
                // A dismissed dialog is also an Err: nothing to save, no error.
                move |result| {
                    if let Ok(file) = result {
                        match export_json(file.path()) {
                            Ok(()) => ui.fire_toast(
                                &overlay_toasts,
                                &t("misc.exported_toast", "Đã xuất cấu hình"),
                            ),
                            Err(e) => {
                                if let Some(window) = window {
                                    alert(&window, &e);
                                }
                            }
                        }
                    }
                },
            );
        });
    }

    // Import: read a JSON backup back in; a success rewrites config.toml
    // wholesale, like any other save.
    {
        let ui = ui.clone();
        let overlay_toasts = toast_overlay.clone();
        import_btn.connect_clicked(move |btn| {
            let dialog = gtk4::FileDialog::builder()
                .title(t("misc.import_dialog", "Nhập cấu hình"))
                .modal(true)
                .default_filter(&json_filter())
                .build();
            let ui = ui.clone();
            let overlay_toasts = overlay_toasts.clone();
            let window = window_of(btn);
            let dialog_parent = window.clone();
            dialog.open(
                dialog_parent.as_ref(),
                gtk4::gio::Cancellable::NONE,
                // A dismissed dialog is also an Err: nothing to import.
                move |result| {
                    if let Ok(file) = result {
                        match import_json(file.path(), &ui) {
                            Ok(()) => {
                                ui.fire_toast(
                                    &overlay_toasts,
                                    &t("misc.imported_toast", "Đã nhập cấu hình"),
                                );
                            }
                            Err(e) => {
                                if let Some(window) = window {
                                    alert(&window, &e);
                                }
                            }
                        }
                    }
                },
            );
        });
    }

    // Every action asks first: installing writes files and flips a GNOME
    // setting, and a logout drops whatever is open.
    // Restore defaults: destructive, confirmed; macros and the emoji table
    // survive, everything else rewrites to the shipped values.
    {
        let ui = ui.clone();
        let overlay_toasts = toast_overlay.clone();
        reset_btn.connect_clicked(move |btn| {
            let dialog = adw::AlertDialog::builder()
                .heading(t("other.reset_heading", "Khôi phục mặc định?"))
                .body(t(
                    "other.reset_body",
                    "Cấu hình sẽ về mặc định. Gõ tắt và từ điển được giữ nguyên.",
                ))
                .build();
            dialog.add_response("cancel", &t("panel.rename_cancel", "Hủy"));
            dialog.add_response("apply", &t("other.reset_apply", "Khôi phục"));
            dialog.set_response_appearance("apply", adw::ResponseAppearance::Destructive);
            dialog.set_default_response(Some("cancel"));
            dialog.set_close_response("cancel");
            {
                let ui = ui.clone();
                let overlay_toasts = overlay_toasts.clone();
                let window = window_of(btn);
                dialog.connect_response(Some("apply"), move |_, _| {
                    if let Err(e) = Config::default().save_fresh() {
                        if let Some(window) = &window {
                            alert(window, &format!("Không ghi được cấu hình mặc định: {e}"));
                        }
                        return;
                    }
                    let config = Config::load();
                    let macros = Macros::load();
                    // Suppressed like `external_reload`: the refresh fires
                    // the row handlers, and a mid-refresh save would write
                    // back the pre-reset values still held by the widgets.
                    ui.suppress_save.set(true);
                    ui.refresh(&config, &macros);
                    ui.suppress_save.set(false);
                    ui.fire_toast(
                        &overlay_toasts,
                        &t("misc.reset_toast", "Đã khôi phục mặc định"),
                    );
                });
            }
            dialog.present(btn.root().and_downcast::<gtk4::Window>().as_ref());
        });
    }

    toast_overlay.set_child(Some(&page));
    toast_overlay
}

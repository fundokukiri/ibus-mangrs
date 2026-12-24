// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Page "Chung": typing on/off, input style, the preedit underline and the
//! GNOME Shell focus extension — the things users touch every day. The
//! keyboard shortcuts live on their own "Phím tắt" page (see hotkeys.rs).
//! The rows come from `build`; this file groups them — no group repeats a
//! row's title — and caps the combo subtitles at two lines so they can never
//! squeeze the selected value.

use super::*;

/// The selected value of a combo row must not be squeezed to "Gạch
/// chân…": Adwaita lets the title box take every spare pixel and shrinks
/// the inline value view to its minimum (an ellipsized label's minimum).
/// Making the value view expand splits the spare space with the title
/// box, and the value label right-aligns inside its half, so long values
/// stay whole at the default width and only ellipsize on a narrow window.
/// Alignment must come from a factory-owned label: the item widgets are
/// rebuilt for every pick, so poking "the first label" of the internal
/// ListView either raced the item bind or targeted another pooled item —
/// the value then sat at the default alignment until the window reopened.
/// The Backspace row's subtitle: the behaviour spelled out with the keys the
/// user pressed, in the window's language. The index is the dropdown's order
/// (`BACKSPACE_TONE_CHOICES`).
pub(crate) fn backspace_tone_line(choice: u32) -> String {
    let (key, vi) = match choice {
        1 => (
            "rows.backspace_tone.sub.walk",
            "hạ + ⌫ → hã: mỗi lần lùi một phím đã bấm",
        ),
        2 => (
            "rows.backspace_tone.sub.one",
            "hạ + ⌫ → h: mỗi lần xoá đúng một ký tự",
        ),
        3 => (
            "rows.backspace_tone.sub.release",
            "tiếng + ⌫ → tiêng: nhả phím dấu gõ cuối",
        ),
        4 => (
            "rows.backspace_tone.sub.mark",
            "chào, gõ f, ⌫ → chào: dấu vừa gỡ hiện lại",
        ),
        5 => (
            "rows.backspace_tone.sub.full",
            "tiếng + ⌫ → tiêng; chào, gõ f, ⌫ → chào",
        ),
        _ => (
            "rows.backspace_tone.sub.first",
            "hạ + ⌫ → ha: gỡ dấu trước, chữ còn nguyên",
        ),
    };
    t(key, vi)
}

#[allow(dead_code)]
pub(crate) fn widen_value(row: &adw::ComboRow) {
    if let Some(view) = combo_value_view(row) {
        view.set_hexpand(true);
    }
    // Only the display label right-aligns; the popup factory lives with the
    // other combo builders (widgets.rs) — every combo in the app shares it.
    row.set_factory(Some(&value_factory()));
}

/// The item factory for the row's inline value: the label is born
/// right-aligned, so every pick shows an aligned label without racing
/// the item bind.
#[allow(dead_code)]
fn value_factory() -> gtk4::SignalListItemFactory {
    let factory = gtk4::SignalListItemFactory::new();
    factory.connect_setup(|_, obj| {
        let Some(item) = obj.downcast_ref::<gtk4::ListItem>() else {
            return;
        };
        let label = gtk4::Label::builder()
            .hexpand(true)
            .xalign(1.0)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .build();
        item.set_child(Some(&label));
    });
    factory.connect_bind(|_, obj| {
        let Some(item) = obj.downcast_ref::<gtk4::ListItem>() else {
            return;
        };
        let Some(label) = item.child().and_downcast::<gtk4::Label>() else {
            return;
        };
        let text = item
            .item()
            .and_downcast::<gtk4::StringObject>()
            .map(|s| s.string().to_string())
            .unwrap_or_default();
        label.set_text(&text);
    });
    factory
}

/// Wire the extension button: confirm, run, then let the row read the disk
/// and the shell again. The button always makes whatever request the current
/// state asks for, so one button covers install, update, enable and logout.
fn wire_extension_button(
    btn: &gtk4::Button,
    ui: &Rc<Ui>,
    overlay_toasts: &adw::ToastOverlay,
    row: &adw::ActionRow,
) {
    let ui = ui.clone();
    let overlay_toasts = overlay_toasts.clone();
    let row = row.clone();
    let btn_handle = btn.clone();
    btn.connect_clicked(move |btn| {
        let request = match extension_row_for(extension_state()).button {
            Some((_, request)) => request,
            None => return,
        };
        let (heading, body, apply) = extension_dialog(request);
        let destructive = matches!(request, ExtensionRequest::Logout);
        let dialog = adw::AlertDialog::builder()
            .heading(&heading)
            .body(&body)
            .build();
        dialog.add_response("cancel", &t("panel.rename_cancel", "Hủy"));
        dialog.add_response("apply", &apply);
        dialog.set_response_appearance(
            "apply",
            if destructive {
                adw::ResponseAppearance::Destructive
            } else {
                adw::ResponseAppearance::Suggested
            },
        );
        dialog.set_default_response(Some("cancel"));
        dialog.set_close_response("cancel");
        {
            let ui = ui.clone();
            let overlay_toasts = overlay_toasts.clone();
            let row = row.clone();
            let primary = btn_handle.clone();
            let btn = btn.clone();
            dialog.connect_response(Some("apply"), move |_, _| {
                match request {
                    ExtensionRequest::Logout => {
                        let _ = std::process::Command::new("gnome-session-quit")
                            .args(["--logout", "--no-prompt"])
                            .status();
                    }
                    ExtensionRequest::Enable => match enable_focus_extension() {
                        Ok(()) => ui.fire_toast(
                            &overlay_toasts,
                            &t("other.extension_enabled_toast", "Đã bật extension"),
                        ),
                        Err(e) => {
                            if let Some(window) = window_of(&btn) {
                                alert(&window, &e);
                            }
                        }
                    },
                    ExtensionRequest::InstallNew | ExtensionRequest::Update => {
                        match install_focus_extension() {
                            Ok(msg) => ui.fire_toast(&overlay_toasts, &msg),
                            Err(e) => {
                                if let Some(window) = window_of(&btn) {
                                    alert(&window, &e);
                                }
                            }
                        }
                    }
                }
                // The disk and the shell have moved: re-read both.
                show_extension_row(&row, &primary);
            });
        }
        dialog.present(btn.root().and_downcast::<gtk4::Window>().as_ref());
    });
}

const EXTENSION_STATUS_CSS: &str = "
.extension-status-green { color: @success_color; }
.extension-status-yellow { color: @warning_color; }
.extension-status-red { color: @error_color; }
";

fn load_extension_css() {
    static LOADED: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    if LOADED.get().is_some() {
        return;
    }
    let _ = LOADED.set(());
    if let Some(display) = gtk4::gdk::Display::default() {
        let provider = gtk4::CssProvider::new();
        provider.load_from_data(EXTENSION_STATUS_CSS);
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

/// Put the current situation on the row: the subtitle names it and the one
/// button offers the action that fixes it. A working extension shows no
/// button at all.
fn show_extension_row(row: &adw::ActionRow, primary: &gtk4::Button) {
    load_extension_css();
    let state = extension_state();
    let text = extension_row_for(state);
    let tone = match state {
        ExtensionState::Running => "extension-status-green",
        ExtensionState::Missing => "extension-status-red",
        ExtensionState::Stale | ExtensionState::Disabled | ExtensionState::NeedsLogout => {
            "extension-status-yellow"
        }
    };
    row.set_subtitle(&format!("● {}", t(text.subtitle.0, text.subtitle.1)));
    if let Some(label) = row_subtitle(row) {
        for class in [
            "extension-status-green",
            "extension-status-yellow",
            "extension-status-red",
        ] {
            label.remove_css_class(class);
        }
        label.add_css_class(tone);
    }
    match text.button {
        Some((label, _)) => {
            primary.set_label(&t(label.0, label.1));
            primary.set_visible(true);
        }
        None => primary.set_visible(false),
    }
}

/// The confirmation for a request: heading, body and button label, so an
/// update never says "install" and a removal warns about what it deletes.
pub(crate) fn extension_dialog(request: ExtensionRequest) -> (String, String, String) {
    match request {
        ExtensionRequest::InstallNew => (
            t("other.extension_confirm_heading", "Cài extension MăngRS Focus?"),
            t(
                "other.extension_confirm_body",
                "Vài tệp sẽ được ghi vào ~/.local/share/gnome-shell/extensions và extension được bật. Cần cho luật theo app trên Wayland.",
            ),
            t("other.extension_apply", "Cài đặt"),
        ),
        ExtensionRequest::Update => (
            t(
                "other.extension_update_heading",
                "Cập nhật extension MăngRS Focus?",
            ),
            t(
                "other.extension_update_body",
                "Bản trên máy cũ hơn bản trong app này. Ghi đè bằng bản mới rồi bật, sau đó cần đăng xuất để GNOME tải.",
            ),
            t("other.extension_update_apply", "Cập nhật"),
        ),
        ExtensionRequest::Enable => (
            t(
                "other.extension_enable_heading",
                "Bật extension MăngRS Focus?",
            ),
            t(
                "other.extension_enable_body",
                "Extension đã cài nhưng đang tắt. Bật ngay, không phải đăng xuất.",
            ),
            t("other.extension_enable_apply", "Bật"),
        ),
        ExtensionRequest::Logout => (
            t(
                "other.extension_logout_heading",
                "Đăng xuất để GNOME tải extension?",
            ),
            t(
                "other.extension_logout_body",
                "Chữ đang gõ dở trong các cửa sổ sẽ mất. Đăng nhập lại thì extension bắt đầu chạy.",
            ),
            t("other.extension_logout_apply", "Đăng xuất"),
        ),
    }
}

/// The window a dialog presents on: the button's own root.
fn window_of(btn: &gtk4::Button) -> Option<gtk4::Window> {
    btn.root().and_downcast::<gtk4::Window>()
}

pub(crate) fn build(ui: &Rc<Ui>) -> adw::ToastOverlay {
    let page = adw::PreferencesPage::new();
    let toast_overlay = adw::ToastOverlay::new();

    // One shared width for every action button on the page.
    let sizes = gtk4::SizeGroup::new(gtk4::SizeGroupMode::Horizontal);

    // The on/off switch leads the page alone; a "Trạng thái / Bật tiếng
    // Việt" group header would repeat the row title.
    let status = adw::PreferencesGroup::new();
    status.add(&ui.enabled);
    page.add(&status);

    let style = adw::PreferencesGroup::builder()
        .title(t("groups.typing.style.title", "Cách gõ"))
        .build();
    style.add(&ui.method.row);
    style.add(&ui.charset.row);
    style.add(&ui.mode.row);
    page.add(&style);

    // Two subtitle lines max, full value width: a long subtitle can never
    // squeeze the selected value again.
    for row in [&ui.method, &ui.charset, &ui.mode] {
        row.set_subtitle_lines(2);
    }

    // Extras: the focus extension and the on-demand update check sit together.
    // The extension row hides on non-GNOME sessions — it cannot run anywhere
    // else.
    let extras = adw::PreferencesGroup::builder()
        .title(t("groups.typing.extras.title", "Cập nhật &amp; tiện ích"))
        .description(t(
            "groups.typing.extras.description",
            "Cần cho luật theo app trên Wayland.",
        ))
        .build();
    let extension_row = adw::ActionRow::new();
    extension_row.set_use_markup(false);
    extension_row.set_title(&t("rows.focus_extension.title", "Extension MăngRS Focus"));
    extension_row.set_tooltip_text(Some(&t(
        "tips.focus_extension",
        "Extension báo tên cửa sổ đang focus cho engine, để luật theo app chạy được với app Wayland như Chrome, Firefox.",
    )));
    let extension_btn = action_button(None, "");
    extension_btn.set_size_request(150, -1);
    sizes.add_widget(&extension_btn);
    extension_row.add_suffix(&extension_btn);
    show_extension_row(&extension_row, &extension_btn);
    if session_is_gnome() {
        // Re-read the situation each time the tab is opened: the extension
        // may have been installed or switched on in the Extensions app since
        // this window was built.
        let row = extension_row.clone();
        let btn = extension_btn.clone();
        page.connect_map(move |_| show_extension_row(&row, &btn));
        extras.add(&extension_row);
    }

    // The one place that asks the website on demand: the sidebar badge only
    // appears once a check found something.
    extras.add(&super::update_check::check_row());
    page.add(&extras);

    // Every action asks first: installing writes files and flips a GNOME
    // setting, and a logout drops whatever is open.
    wire_extension_button(&extension_btn, ui, &toast_overlay, &extension_row);

    toast_overlay.set_child(Some(&page));
    toast_overlay
}

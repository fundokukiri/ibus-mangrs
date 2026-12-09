// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Page "Tinh chỉnh": the knobs that change how typing feels — the two
//! caret edits, the uinput pacing (Flow only) and the X11/XIM workarounds.
//! The rows themselves come from `build`; this page groups them and keeps
//! subtitles to two lines.

use super::*;

pub(crate) fn build(ui: &Rc<Ui>) -> adw::PreferencesPage {
    let page = adw::PreferencesPage::new();

    // How Backspace and the arrow keys behave while a word is open: they
    // change the typing feel, not the spelling rules of the tab above.
    let marks = adw::PreferencesGroup::builder()
        .title(t("groups.tune.marks.title", "Dấu &amp; điều hướng"))
        .build();
    marks.add(&ui.backspace_tone_row);
    // The address-bar fix and the navigation choice change the typing feel
    // too, so they sit with the two caret edits instead of in the table.
    marks.add(&ui.dodge_fix);
    marks.add(&ui.nav_key_while_preedit);
    page.add(&marks);

    // Every timing of the four transports in one table: the uinput pacing,
    // both parked graces, the two Flow delays and the two robustness
    // windows, each with its shipped default and a reset.
    page.add(&nhip::build(ui));

    // The adaptive wait sits above the timing table it drives: it widens the
    // waits the table sets, so the switch belongs next to them.
    let adaptive = adw::PreferencesGroup::builder()
        .title(t("groups.tune.adaptive.title", "Chế độ thích ứng"))
        .description(t(
            "groups.tune.adaptive.description",
            "Máy chậm hoặc app dội phím về muộn thì tự chờ thêm, tối đa 30 ms. Số trong bảng vẫn là mức tối thiểu.",
        ))
        .build();
    adaptive.add(&ui.adaptive_wait);
    page.add(&adaptive);

    // X11/XIM workarounds last: they matter for those windows only.
    let xim = adw::PreferencesGroup::builder()
        .title(t("groups.tune.xim.title", "Tương thích X11/XIM"))
        .description(t(
            "groups.tune.xim.description",
            "Cho app X11 trực tiếp và app XIM (Java/JetBrains).",
        ))
        .build();
    xim.add(&ui.x11_delete);
    xim.add(&ui.preedit_xim);
    ui.x11_delete.set_subtitle(&t(
        "rows.x11_delete.subtitle",
        "App X11 xoá đuôi từ mà không báo cáo, giống ibus-bamboo. Có thể xoá nhầm ký tự nếu con trỏ bị đổi chỗ.",
    ));
    ui.preedit_xim.set_subtitle(&t(
        "rows.preedit_xim.subtitle",
        "Cửa sổ preedit riêng cho XIM",
    ));
    page.add(&xim);

    // Last, and on by default: the one switch that touches how a held key is
    // delivered, kept out of the timing table because it is a transport choice.
    let held = adw::PreferencesGroup::builder()
        .title(t("groups.tune.held.title", "Giữ phím Backspace"))
        .description(t(
            "groups.tune.held.description",
            "Cửa sổ do compositor chuyển tiếp (terminal, Firefox) bỏ phím lặp khi giữ Backspace. Tắt thì phím lặp do phiên tự chuyển, như trước.",
        ))
        .build();
    held.add(&ui.forward_repeat);
    page.add(&held);

    page
}

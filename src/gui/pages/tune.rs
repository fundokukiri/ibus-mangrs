// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Page "Tinh chỉnh": the knobs that change how typing feels — the two
//! caret edits, the uinput pacing (Flow only) and the X11/XIM workarounds.
//! The rows themselves come from `build`; this page groups them and keeps
//! subtitles to two lines.

use super::*;

/// The merged retone row's subtitle: the choice spelled out, in the window's
/// language. The index is the dropdown's order (`RETONE_CHOICES`).
pub(crate) fn retone_line(choice: u32) -> String {
    let (key, vi) = match choice {
        1 => (
            "rows.retone_committed.sub.word_end",
            "Sửa, con trỏ về cuối từ",
        ),
        2 => (
            "rows.retone_committed.sub.line_end",
            "Sửa, con trỏ về cuối dòng",
        ),
        3 => (
            "rows.retone_committed.sub.keep_position",
            "Sửa, con trỏ giữ nguyên vị trí",
        ),
        _ => ("rows.retone_committed.sub.off", "Không sửa"),
    };
    t(key, vi)
}

pub(crate) fn build(ui: &Rc<Ui>) -> adw::PreferencesPage {
    let page = adw::PreferencesPage::new();

    // How Backspace and the arrow keys behave while a word is open: they
    // change the typing feel, not the spelling rules of the tab above.
    let marks = adw::PreferencesGroup::builder()
        .title(t("groups.tune.marks.title", "Dấu &amp; điều hướng"))
        .build();
    marks.add(&ui.backspace_tone_row.row);
    // The address-bar fix and the navigation choice change the typing feel
    // too, so they sit with the two caret edits instead of in the table.
    marks.add(&ui.dodge_fix.row);
    marks.add(&ui.nav_key_while_preedit.row);
    page.add(&marks);

    // Every timing of the four transports in one table: the uinput pacing,
    // both parked graces, the two Flow delays and the two robustness
    // windows, each with its shipped default and a reset.
    page.add(&nhip::build(ui));

    let compat = adw::PreferencesGroup::builder()
        .title(t(
            "groups.tune.compat_display.title",
            "Tương thích &amp; hiển thị",
        ))
        .build();
    compat.add(&ui.hide_underline);
    compat.add(&ui.reopen_last_committed);
    compat.add(&ui.x11_delete);
    compat.add(&ui.preedit_xim);
    compat.add(&ui.keep_repeats_raw);
    ui.x11_delete.set_subtitle(&t(
        "rows.x11_delete.subtitle",
        "App X11 xoá phần cuối từ mà không gửi lên, giống ibus-bamboo. Có thể xoá nhầm ký tự nếu con trỏ bị đổi chỗ.",
    ));
    ui.preedit_xim.set_subtitle(&t(
        "rows.preedit_xim.subtitle",
        "Cửa sổ preedit riêng cho XIM",
    ));
    page.add(&compat);

    page
}

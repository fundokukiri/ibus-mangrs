// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Page "Dấu & tự động": tone style, spelling recovery, automatic
//! capitalization and the special-character shortcuts. The rows come from
//! `build`; this page only groups them and decorates the experimental
//! double-space row with a caption badge before its switch.

use super::*;

pub(crate) fn build(ui: &Rc<Ui>) -> adw::PreferencesPage {
    let page = adw::PreferencesPage::new();

    // Row titles match the quick-menu registry labels (ibus_prop
    // ::QUICK_TOGGLES): a toggle ticked in the panel menu must be findable
    // under the same name here.
    let tones = adw::PreferencesGroup::builder()
        .title(t("groups.tone.tones.title", "Dấu thanh"))
        .description(t(
            "groups.tone.tones.description",
            "Kiểu đặt dấu trên nguyên âm",
        ))
        .build();
    tones.add(&ui.modern);
    tones.add(&ui.free);
    tones.add(&ui.retone_choice.row);
    page.add(&tones);

    let spelling = adw::PreferencesGroup::builder()
        .title(t("groups.tone.spelling.title", "Chính tả"))
        .description(t(
            "groups.tone.spelling.description",
            "Sửa lỗi và khôi phục từ",
        ))
        .build();
    spelling.add(&ui.auto_correct);
    spelling.add(&ui.abbrev);
    spelling.add(&ui.bypass_url);
    spelling.add(&ui.extended_finals);
    spelling.add(&ui.extended_onsets.row);
    page.add(&spelling);

    let automatic = adw::PreferencesGroup::builder()
        .title(t(
            "groups.tone.auto_special.title",
            "Tự động &amp; ký tự đặc biệt",
        ))
        .description(t(
            "groups.tone.auto_special.description",
            "Viết hoa, dấu câu và chuyển đổi ký tự",
        ))
        .build();
    automatic.add(&ui.auto_capitalize);
    automatic.add(&ui.double_space);
    automatic.add(&ui.em_dash);
    automatic.add(&ui.w2u.row);
    automatic.add(&ui.bracket.row);
    // double_space graduated: no "Thử nghiệm" badge, not gated by the
    // experimental master switch.
    page.add(&automatic);

    page
}

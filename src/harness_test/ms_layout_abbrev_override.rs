// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Microsoft layout: a shifted digit key after an abbreviation drops the
//! stale override.
//!
//! `dd{` re-applies the dd→đ transform as an abbreviation and keeps the
//! override; `@` feeds its capital Â, so bamboo outputs something else and
//! the override from the previous key hid the change from Preedit while the
//! inline modes applied its edit (`dd{@` was `đ{` in Preedit against
//! `dd{Â` inline, and the next key duplicated the prefix: `dddd{Âx`).
//! Run: cargo test --lib harness_test::ms_layout_abbrev_override

use super::*;

const ALL_MODES: [Mode; 5] = [
    Mode::Preedit,
    Mode::Surrounding,
    Mode::Flow,
    Mode::ForwardBackspace,
    Mode::Off,
];

#[test]
fn a_shifted_key_after_an_abbreviation_agrees_in_every_mode() {
    for mode in ALL_MODES {
        for (keys, want) in [
            ("dd{@", "dd{@"),
            ("dd{@ ", "dd{@ "),
            ("dd{@x", "dd{@x"),
            ("dd{@x ", "dd{@x "),
            ("ddc@x ", "ddc@x "),
            ("dd2@x ", "dd2@x "),
            ("dd{@x y", "dd{@x y"),
        ] {
            assert_eq!(
                screen_in(Method::MsLayout, mode, keys),
                want,
                "{keys:?} in {mode:?}"
            );
        }
    }
}

#[test]
fn the_abbreviation_still_keeps_its_d_with_letters() {
    for mode in MODES {
        assert_eq!(screen_in(Method::MsLayout, mode, "ddc "), "đc ", "{mode:?}");
        assert_eq!(
            screen_in(Method::MsLayout, mode, "ddch "),
            "ddch ",
            "{mode:?}"
        );
    }
}

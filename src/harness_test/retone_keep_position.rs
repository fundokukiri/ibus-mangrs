// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! The three active retone options land the caret differently after repairing
//! a word from inside it: "Về cuối từ" leaves it at the word's end, "Về cuối
//! dòng" walks it to the line's end, and "Giữ vị trí" keeps it where the user
//! typed. All three repair from inside or at the end of the word in every
//! mode.
//! Run: cargo test --lib harness_test::retone_keep_position

use super::*;
use crate::config::RetoneMode;

const ALL_MODES: [Mode; 5] = [
    Mode::Preedit,
    Mode::Surrounding,
    Mode::Flow,
    Mode::ForwardBackspace,
    Mode::Off,
];
const RETONE_MODES: [RetoneMode; 3] = [
    RetoneMode::Mark,
    RetoneMode::MarkLineEnd,
    RetoneMode::KeepPosition,
];

fn screen(method: Method, mode: Mode, retone: RetoneMode, script: &str) -> String {
    let mut app = new_app_method(
        method,
        mode,
        Client::Direct,
        BackspaceToneConfig::WholeChar,
        false,
    );
    app.e.apply_config(&Config {
        method: method_config(method),
        mode: mode.into(),
        retone_committed: retone,
        ..Config::default()
    });
    for c in script.chars() {
        app.key(script_key(c));
        after_key(&mut app, Pace::Slow, c);
    }
    app.settle();
    app.screen()
}

#[test]
fn each_option_lands_the_caret_where_its_name_says() {
    for mode in ALL_MODES {
        for (retone, want) in [
            (RetoneMode::Mark, "cháok nhe"),
            (RetoneMode::MarkLineEnd, "cháo nhek"),
            (RetoneMode::KeepPosition, "chkáo nhe"),
        ] {
            let want = if mode == Mode::Off {
                "chskao nhe"
            } else {
                want
            };
            assert_eq!(
                screen(Method::Telex, mode, retone, "chao nhe^>>sk"),
                want,
                "{retone:?} in {mode:?}"
            );
        }
    }
}

#[test]
fn keep_position_works_for_a_digit_tone_key_inside_the_word() {
    for mode in ALL_MODES {
        let want = if mode == Mode::Off {
            "ch1kao"
        } else {
            "chkáo"
        };
        assert_eq!(
            screen(Method::Vni, mode, RetoneMode::KeepPosition, "chao^>>1k"),
            want,
            "{mode:?}"
        );
    }
}

#[test]
fn inside_positions_keep_their_place_across_all_options() {
    for mode in ALL_MODES {
        for retone in RETONE_MODES {
            assert_eq!(
                screen(Method::Telex, mode, retone, "chao<sk"),
                if mode == Mode::Off {
                    "chasko".to_string()
                } else if retone == RetoneMode::KeepPosition {
                    "cháko".to_string()
                } else {
                    "cháok".to_string()
                },
                "{retone:?} one-left in {mode:?}"
            );
            let two_left = if mode == Mode::Off {
                "chskao"
            } else if retone == RetoneMode::KeepPosition {
                "chkáo"
            } else {
                "cháok"
            };
            assert_eq!(
                screen(Method::Telex, mode, retone, "chao<<sk"),
                two_left,
                "{retone:?} two-left in {mode:?}"
            );
        }
    }
}

/// A Backspace that only removes literal text still arms retone in Flow, so
/// the next tone key repairs the word inside every mode (`bu` + Left + `$` +
/// Backspace + `j`).
#[test]
fn keep_position_after_a_plain_backspace_agrees_in_every_mode() {
    for mode in ALL_MODES {
        let want = if mode == Mode::Off { "bju" } else { "bụ" };
        assert_eq!(
            screen(Method::Telex, mode, RetoneMode::KeepPosition, "bu<$\u{8}j"),
            want,
            "{mode:?}"
        );
    }
}

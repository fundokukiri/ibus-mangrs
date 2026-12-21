// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! An arrow key at the end of a word is the documented way to put the caret
//! behind that word, so the next tone key repairs its mark in every mode even
//! when the caret cannot move further. Delete is not a navigation key and
//! still starts a new word.
//! Run: cargo test --lib harness_test::retone_after_edit_key

use super::*;
use crate::config::RetoneMode;

const ALL_MODES: [Mode; 5] = [
    Mode::Preedit,
    Mode::Surrounding,
    Mode::Flow,
    Mode::ForwardBackspace,
    Mode::Off,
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
fn an_arrow_at_the_word_end_arms_retone_in_every_mode() {
    for mode in ALL_MODES {
        for method in [Method::Telex, Method::TelexW] {
            for retone in [
                RetoneMode::Mark,
                RetoneMode::MarkLineEnd,
                RetoneMode::KeepPosition,
            ] {
                let want = if mode == Mode::Off { "chaos" } else { "cháo" };
                assert_eq!(
                    screen(method, mode, retone, "chao>s"),
                    want,
                    "{method:?} {retone:?} in {mode:?}"
                );
            }
        }
        let want = if mode == Mode::Off { "ayx" } else { "ãy" };
        assert_eq!(
            screen(Method::Telex, mode, RetoneMode::MarkLineEnd, "ay>x"),
            want,
            "Về cuối dòng in {mode:?}"
        );
    }
}

#[test]
fn delete_does_not_arm_retone() {
    for mode in ALL_MODES {
        for retone in [
            RetoneMode::Mark,
            RetoneMode::MarkLineEnd,
            RetoneMode::KeepPosition,
        ] {
            assert_eq!(
                screen(Method::Telex, mode, retone, "chao\u{7f}s"),
                "chaos",
                "{retone:?} in {mode:?}"
            );
        }
    }
}

/// The fix must not disarm a real caret move: after the space commits the
/// word, Left puts the caret at its end and the tone key still repairs it in
/// every mode.
#[test]
fn a_real_caret_move_still_arms_retone_in_every_mode() {
    for mode in ALL_MODES {
        for retone in [
            RetoneMode::Mark,
            RetoneMode::MarkLineEnd,
            RetoneMode::KeepPosition,
        ] {
            let want = if mode == Mode::Off {
                "chaos "
            } else {
                "cháo "
            };
            assert_eq!(
                screen(Method::Telex, mode, retone, "chao <s"),
                want,
                "{retone:?} in {mode:?}"
            );
        }
    }
}

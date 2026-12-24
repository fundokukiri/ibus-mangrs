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

fn screen_seeded(
    method: Method,
    mode: Mode,
    retone: RetoneMode,
    seed: &str,
    cursor: usize,
    script: &str,
) -> String {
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
    app.buf = seed.chars().collect();
    app.cursor = cursor.min(app.buf.len());
    app.report();
    for c in script.chars() {
        app.key(script_key(c));
        after_key(&mut app, Pace::Slow, c);
    }
    app.settle();
    app.screen()
}

/// A Backspace that empties the new word leaves the caret right after the
/// committed word before it; the next tone key must repair that word in the
/// inline modes too, as Flow already does (`chào` + `a` Backspace + `s` gave
/// `chàos` in Preedit, Surrounding and Forward against `cháo` in Flow).
#[test]
fn a_backspace_that_erases_the_new_word_arms_retone_in_every_mode() {
    for mode in ALL_MODES {
        for retone in [
            RetoneMode::Mark,
            RetoneMode::MarkLineEnd,
            RetoneMode::KeepPosition,
        ] {
            for (method, seed, script, want) in [
                (Method::Telex, "chào", "a\u{8}s", "cháo"),
                (Method::Telex, "chào", "b\u{8}f", "chaof"),
                (Method::Vni, "chào", "a\u{8}1", "cháo"),
                (Method::Viqr, "chào", "a\u{8}?", "chảo"),
            ] {
                let want = if mode == Mode::Off {
                    match (method, script) {
                        (Method::Telex, "a\u{8}s") => "chàos",
                        (Method::Telex, "b\u{8}f") => "chàof",
                        (Method::Vni, "a\u{8}1") => "chào1",
                        _ => "chào?",
                    }
                } else {
                    want
                };
                assert_eq!(
                    screen_seeded(method, mode, retone, seed, seed.chars().count(), script),
                    want,
                    "{method:?} {retone:?} {script:?} in {mode:?}"
                );
            }
        }
    }
}

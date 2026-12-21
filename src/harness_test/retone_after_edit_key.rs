// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! An arrow key at the end of a word is the documented way to put the caret
//! behind that word, so the next tone key repairs its mark in every mode even
//! when the caret cannot move further. Surrounding, Flow and Forward Backspace
//! used to refuse that arm; Preedit only fired it because its preedit commit
//! looked like a caret move. Delete is not a navigation key and still starts a
//! new word.
//! Run: cargo test --lib harness_test::retone_after_edit_key

use super::*;
use crate::config::{RetoneMode, RetoneScope};

const ALL_MODES: [Mode; 5] = [
    Mode::Preedit,
    Mode::Surrounding,
    Mode::Flow,
    Mode::ForwardBackspace,
    Mode::Off,
];

fn screen(
    method: Method,
    mode: Mode,
    retone: RetoneMode,
    scope: RetoneScope,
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
        retone_scope: scope,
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
            let want = if mode == Mode::Off { "chaos" } else { "cháo" };
            assert_eq!(
                screen(
                    method,
                    mode,
                    RetoneMode::Mark,
                    RetoneScope::Anywhere,
                    "chao>s"
                ),
                want,
                "{method:?} Trong từ, giữ chỗ in {mode:?}"
            );
        }
        let want = if mode == Mode::Off { "ayx" } else { "ãy" };
        assert_eq!(
            screen(
                Method::Telex,
                mode,
                RetoneMode::MarkLineEnd,
                RetoneScope::WordEnd,
                "ay>x"
            ),
            want,
            "Cuối từ, về cuối in {mode:?}"
        );
    }
}

#[test]
fn delete_does_not_arm_retone() {
    for mode in ALL_MODES {
        assert_eq!(
            screen(
                Method::Telex,
                mode,
                RetoneMode::Mark,
                RetoneScope::Anywhere,
                "chao\u{7f}s"
            ),
            "chaos",
            "{mode:?}"
        );
    }
}

/// The fix must not disarm a real caret move: after the space commits the
/// word, Left puts the caret at its end and the tone key still repairs it in
/// every mode.
#[test]
fn a_real_caret_move_still_arms_retone_in_every_mode() {
    for mode in ALL_MODES {
        let want = if mode == Mode::Off {
            "chaos "
        } else {
            "cháo "
        };
        assert_eq!(
            screen(
                Method::Telex,
                mode,
                RetoneMode::Mark,
                RetoneScope::Anywhere,
                "chao <s"
            ),
            want,
            "{mode:?}"
        );
    }
}

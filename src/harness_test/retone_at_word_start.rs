// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Fixing a mark only works with the caret inside or at the end of the word,
//! never at its start: `|chao` plus a tone key types the key before the word
//! (`schao`) in every mode and scope, while `ch|ao` (inside too) and `chao|`
//! still repair the word.
//! Run: cargo test --lib harness_test::retone_at_word_start

use super::*;
use crate::config::{RetoneMode, RetoneScope};

const ALL_MODES: [Mode; 5] = [
    Mode::Preedit,
    Mode::Surrounding,
    Mode::Flow,
    Mode::ForwardBackspace,
    Mode::Off,
];

fn screen(mode: Mode, scope: RetoneScope, script: &str) -> String {
    let mut app = new_app_method(
        Method::Telex,
        mode,
        Client::Direct,
        BackspaceToneConfig::WholeChar,
        false,
    );
    app.e.apply_config(&Config {
        method: method_config(Method::Telex),
        mode: mode.into(),
        retone_committed: RetoneMode::Mark,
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
fn a_caret_at_the_start_of_a_word_types_normally() {
    for mode in ALL_MODES {
        for scope in [RetoneScope::Anywhere, RetoneScope::WordEnd] {
            for (script, want) in [("chao^s", "schao"), ("xin chao<<<<s", "xin schao")] {
                assert_eq!(
                    screen(mode, scope, script),
                    want,
                    "{scope:?} {script:?} in {mode:?}"
                );
            }
        }
    }
}

#[test]
fn inside_and_end_of_the_word_still_repair_in_their_scope() {
    for mode in ALL_MODES {
        let inside = if mode == Mode::Off { "chaso" } else { "cháo" };
        for (script, want) in [
            ("chao<s", inside),
            ("chao<<s", if mode == Mode::Off { "chsao" } else { "cháo" }),
        ] {
            assert_eq!(
                screen(mode, RetoneScope::Anywhere, script),
                want,
                "Anywhere {script:?} in {mode:?}"
            );
        }
        for (scope, script, want) in [
            (RetoneScope::WordEnd, "chao<s", "chaso"),
            (
                RetoneScope::Anywhere,
                "chao>s",
                if mode == Mode::Off { "chaos" } else { "cháo" },
            ),
            (
                RetoneScope::WordEnd,
                "chao>s",
                if mode == Mode::Off { "chaos" } else { "cháo" },
            ),
        ] {
            assert_eq!(
                screen(mode, scope, script),
                want,
                "{scope:?} {script:?} in {mode:?}"
            );
        }
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Fixing a mark only works with the caret inside or at the end of the word,
//! never at its start: `|chao` plus a tone key types the key before the word
//! (`schao`) in every mode and option, while `ch|ao` and `chao|` still repair
//! the word whichever caret landing the option picks.
//! Run: cargo test --lib harness_test::retone_at_word_start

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

fn screen(mode: Mode, retone: RetoneMode, script: &str) -> String {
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
fn a_caret_at_the_start_of_a_word_types_normally() {
    for mode in ALL_MODES {
        for retone in RETONE_MODES {
            for (script, want) in [("chao^s", "schao"), ("xin chao<<<<s", "xin schao")] {
                assert_eq!(
                    screen(mode, retone, script),
                    want,
                    "{retone:?} {script:?} in {mode:?}"
                );
            }
        }
    }
}

#[test]
fn inside_and_end_of_the_word_still_repair() {
    for mode in ALL_MODES {
        for retone in RETONE_MODES {
            let inside = if mode == Mode::Off { "chaso" } else { "cháo" };
            assert_eq!(
                screen(mode, retone, "chao<s"),
                inside,
                "{retone:?} inside in {mode:?}"
            );
            let end = if mode == Mode::Off { "chaos" } else { "cháo" };
            assert_eq!(
                screen(mode, retone, "chao>s"),
                end,
                "{retone:?} end in {mode:?}"
            );
        }
        let two = if mode == Mode::Off { "chsao" } else { "cháo" };
        assert_eq!(
            screen(mode, RetoneMode::KeepPosition, "chao<<s"),
            two,
            "KeepPosition second inside position in {mode:?}"
        );
    }
}

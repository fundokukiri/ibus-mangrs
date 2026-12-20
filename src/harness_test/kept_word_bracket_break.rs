// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! A kept word broken by a bracket ends once in every mode.
//!
//! In Telex+VNI a digit that cannot mark a complete syllable keeps the
//! composition (`ija9` shows `ịa9`). The bracket option then breaks the word
//! on `[`: bamboo drops its composition, and the kept override outlived it.
//! Flow saw no composition at the next key and treated the terminator as a
//! new word, writing the whole word again (`ịa9[ịa9[,`); Preedit and the
//! inline modes kept the word. The kept text must close on the bracket and
//! the next key must not repeat it.
//! Run: cargo test --lib harness_test::kept_word_bracket_break

use super::*;
use crate::config::BracketConfig;

const ALL_MODES: [Mode; 5] = [
    Mode::Preedit,
    Mode::Surrounding,
    Mode::Flow,
    Mode::ForwardBackspace,
    Mode::Off,
];

fn screen_kept(mode: Mode, script: &str) -> String {
    let c = Config {
        method: crate::config::MethodConfig::TelexVni,
        mode: mode.into(),
        abbreviations: false,
        bracket: BracketConfig::NonStart,
        ..Config::default()
    };
    let mut app = new_app_method(
        Method::TelexVni,
        mode,
        Client::Direct,
        BackspaceToneConfig::WholeChar,
        false,
    );
    app.e.apply_config(&c);
    for ch in script.chars() {
        app.key(script_key(ch));
        after_key(&mut app, Pace::Slow, ch);
    }
    app.settle();
    app.screen()
}

#[test]
fn a_kept_word_broken_by_a_bracket_ends_once_in_every_mode() {
    for mode in ALL_MODES {
        for (keys, ime) in [
            ("ija9[,b", "ịa9[,b"),
            ("ija9[", "ịa9["),
            ("ija9[ ", "ịa9[ "),
            ("ija9[b", "ịa9[b"),
            ("ija9[,b ", "ịa9[,b "),
            ("`ija9[,b", "`ịa9[,b"),
        ] {
            let want = if mode == Mode::Off { keys } else { ime };
            assert_eq!(screen_kept(mode, keys), want, "{keys:?} in {mode:?}");
        }
    }
}

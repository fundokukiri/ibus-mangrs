// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Backspace in Preedit deletes the word the preedit actually shows. When
//! bamboo left its output as the raw keys and the superseded tone keys are
//! dropped, the preedit shows `restore_raw()` (`ifxj}` -> `ij}`); the wrapper
//! used to stay unaware the screen held those keys, so Backspace committed
//! the full raw word and forwarded one press, leaving `ifxj` instead of `ij`.
//! Run: cargo test --lib harness_test::preedit_backspace_shown_keys

use super::*;

const ALL_MODES: [Mode; 5] = [
    Mode::Preedit,
    Mode::Surrounding,
    Mode::Flow,
    Mode::ForwardBackspace,
    Mode::Off,
];

fn raw_after_backspaces(script: &str) -> String {
    let mut out = String::new();
    for c in script.chars() {
        if c == '\u{8}' {
            out.pop();
        } else {
            out.push(c);
        }
    }
    out
}

fn screen(mode: Mode, script: &str) -> String {
    let mut app = new_app_method(
        Method::TelexW,
        mode,
        Client::Direct,
        BackspaceToneConfig::WholeChar,
        false,
    );
    app.e.apply_config(&Config {
        method: method_config(Method::TelexW),
        mode: mode.into(),
        bracket: crate::config::BracketConfig::Everywhere,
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
fn backspace_after_superseded_tone_keys_deletes_the_shown_word() {
    for mode in ALL_MODES {
        let script = "ifxj}\u{8}";
        let want = if mode == Mode::Off {
            raw_after_backspaces(script)
        } else {
            "ij".to_string()
        };
        assert_eq!(screen(mode, script), want, "{script:?} in {mode:?}");
    }
}

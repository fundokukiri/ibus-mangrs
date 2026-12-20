// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! A closing bracket after a word bamboo reverted to its raw keys.
//!
//! With "[ ] thành ơ ư" on, `{h` shows its raw keys (`Ơ` + `h` is not a
//! syllable), and the closing `}` made bamboo-core return an empty output for
//! the whole composition. Preedit rendered that as an empty preedit, so the
//! typed word vanished, and the next Backspace subtracted one from the empty
//! output and panicked. The inline modes already landed the raw keys plus the
//! bracket: Preedit must show the same text.
//! Run: cargo test --lib harness_test::bracket_keys

use super::*;

fn bracket_app(method: Method, mode: Mode, bracket: crate::config::BracketConfig) -> App {
    let mut app = new_app_method(
        method,
        mode,
        Client::Direct,
        BackspaceToneConfig::WholeChar,
        false,
    );
    let c = Config {
        method: method_config(method),
        mode: match mode {
            Mode::Preedit => crate::config::ModeConfig::Preedit,
            Mode::Surrounding => crate::config::ModeConfig::Surrounding,
            Mode::Flow => crate::config::ModeConfig::Flow,
            Mode::ForwardBackspace => crate::config::ModeConfig::ForwardBackspace,
            Mode::Off => crate::config::ModeConfig::Off,
        },
        backspace_tone: BackspaceToneConfig::WholeChar,
        bracket,
        ..Config::default()
    };
    app.e.apply_config(&c);
    app
}

fn typed(
    method: Method,
    mode: Mode,
    bracket: crate::config::BracketConfig,
    script: &str,
) -> String {
    let mut app = bracket_app(method, mode, bracket);
    for ch in script.chars() {
        app.key(script_key(ch));
        after_key(&mut app, Pace::Slow, ch);
    }
    app.settle();
    app.screen()
}

/// Every display mode, OFF included: the wrapper runs in OFF too.
const ALL_MODES: [Mode; 5] = [
    Mode::Preedit,
    Mode::Surrounding,
    Mode::Flow,
    Mode::ForwardBackspace,
    Mode::Off,
];

/// The key the user typed stays on screen with the keys before it, in every
/// mode.
#[test]
fn a_closing_bracket_after_a_reverted_word_keeps_the_typed_keys() {
    use crate::config::BracketConfig as B;
    for mode in ALL_MODES {
        for (method, bracket, script) in [
            (Method::Telex, B::Everywhere, "{h}"),
            (Method::Telex, B::Everywhere, "[rh]"),
            (Method::Telex, B::Everywhere, "a{r}"),
            (Method::Telex, B::NonStart, "a{r}"),
            (Method::Vni, B::Everywhere, "{h}"),
        ] {
            assert_eq!(
                typed(method, mode, bracket, script),
                script,
                "{method:?} {bracket:?} {script:?} in {mode:?}"
            );
        }
    }
}

/// One Backspace after that word deletes one character, like any raw text.
#[test]
fn backspace_after_the_closing_bracket_deletes_one_character() {
    use crate::config::BracketConfig as B;
    for mode in ALL_MODES {
        for (bracket, script, want) in [
            (B::Everywhere, "{h}\u{8}", "{h"),
            (B::Everywhere, "[rh]\u{8}", "[rh"),
            (B::NonStart, "a{r}\u{8}", "a{r"),
        ] {
            assert_eq!(
                typed(Method::Telex, mode, bracket, script),
                want,
                "{bracket:?} {script:?} in {mode:?}"
            );
        }
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Backspace over a composition holding bracket keys recomposes the raw keys
//! the way live typing built them: the uppercase `{` stays `Ơ` (Telex 2) and
//! a dropped bracket word (`aaa[`) is not erased whole.

use super::*;
use crate::config::*;

fn run(method: Method, mode: Mode, pace: Pace, cfg: &Config, script: &str) -> String {
    let mut c = cfg.clone();
    c.method = method_config(method);
    c.mode = mode.into();
    let mut app = new_app_method(
        method,
        mode,
        Client::Direct,
        c.backspace_tone,
        !c.backspace_tone_follow_style,
    );
    app.e.apply_config(&c);
    for ch in script.chars() {
        app.key(script_key(ch));
        after_key(&mut app, pace, ch);
    }
    app.settle();
    app.screen()
}

#[test]
fn backspace_after_an_uppercase_bracket_keeps_its_case() {
    let cfg = Config {
        auto_correct: false,
        bracket: BracketConfig::NonStart,
        backspace_tone: BackspaceToneConfig::ToneFirst,
        ..Config::default()
    };
    for pace in [Pace::Slow, Pace::Steady, Pace::Fast] {
        for (script, want) in [("{a\u{8}", "Ơ"), ("{a\u{8}n", "Ơn"), ("{a\u{8} ", "Ơ ")] {
            for mode in MODES {
                assert_eq!(
                    run(Method::Telex2, mode, pace, &cfg, script),
                    want,
                    "{pace:?} {script:?} in {mode:?}"
                );
            }
        }
    }
}

#[test]
fn backspace_after_a_dot_in_a_bracket_composition_only_removes_the_dot() {
    let cfg = Config {
        bracket: BracketConfig::Everywhere,
        backspace_tone: BackspaceToneConfig::ToneFirst,
        ..Config::default()
    };
    for pace in [Pace::Slow, Pace::Steady, Pace::Fast] {
        for (script, want) in [("aaa[.\u{8}", "aa["), ("aaa[.\u{8} ", "aa[ ")] {
            for mode in MODES {
                assert_eq!(
                    run(Method::TelexVniViqr, mode, pace, &cfg, script),
                    want,
                    "{pace:?} {script:?} in {mode:?}"
                );
            }
        }
    }
}

/// Backspacing out of a released raw-restored word leaves the remaining
/// letter live, as Flow already tracks it: `owg` + two Backspaces keeps `o`
/// in the word, so the following `n]` is `on]` in every mode (a bracket
/// cannot attach after the final `n`), not `onư` in the inline modes.
#[test]
fn a_released_word_shortened_by_backspace_stays_live_in_the_inline_modes() {
    let cfg = Config {
        bracket: BracketConfig::Everywhere,
        ..Config::default()
    };
    for mode in MODES {
        for (script, want) in [
            ("owg\u{8}\u{8}n]", "on]"),
            ("owg\u{8}\u{8}n}", "on}"),
            ("owg\u{8}\u{8}n{", "on{"),
        ] {
            assert_eq!(
                run(Method::Telex, mode, Pace::Slow, &cfg, script),
                want,
                "{script:?} in {mode:?}"
            );
        }
    }
}

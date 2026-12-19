// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! A doubled tone key gives the raw word back when a Vietnamese mark remains.
//!
//! `tieengss` used to show `tiêngs`: the mark disappeared and a key was lost.
//! When the word still carries a mark (`tiêngs`, `câuj`) and is no longer a
//! possible Vietnamese word, it shows the raw keys at once. When the undo
//! leaves no mark (`pus`, `tungf`), the typed-on form stays (`push`, `tungf`).
//! Run: cargo test --lib harness_test::doubled_tone_key_raw

use super::*;

#[test]
fn a_doubled_tone_key_keeps_the_mark_raw_at_once() {
    for mode in MODES {
        for (keys, want) in [
            ("tieengss", "tieengss"),
            ("tieengss ", "tieengss "),
            ("caaujj", "caaujj"),
            ("caaujj ", "caaujj "),
            ("tieengsa ", "tieengsa "),
        ] {
            assert_eq!(
                screen_in(Method::Telex, mode, keys),
                want,
                "{keys:?} in {mode:?}"
            );
        }
    }
}

#[test]
fn a_doubled_tone_key_that_drops_the_mark_still_loses_its_key() {
    for mode in MODES {
        for (keys, want) in [
            ("pussh", "push"),
            ("pussh ", "push "),
            ("tungff", "tungf"),
            ("tungff ", "tungf "),
            ("pass ", "pas "),
            ("coffee ", "cofee "),
        ] {
            assert_eq!(
                screen_in(Method::Telex, mode, keys),
                want,
                "{keys:?} in {mode:?}"
            );
        }
    }
}

#[test]
fn backspace_after_the_raw_display_matches_an_appended_letter() {
    for mode in MODES {
        for tone in [
            BackspaceToneConfig::ToneFirst,
            BackspaceToneConfig::WholeChar,
            BackspaceToneConfig::UnikeyWalk,
            BackspaceToneConfig::WholeCharRestore,
        ] {
            let appended = screen_of_tone(mode, Pace::Slow, tone, false, "tieengsa\u{8}");
            let doubled = screen_of_tone(mode, Pace::Slow, tone, false, "tieengss\u{8}");
            assert_eq!(
                doubled, appended,
                "tieengss + Backspace must equal tieengsa + Backspace for {mode:?} {tone:?}"
            );
        }
    }
    assert_eq!(
        screen_of_tone(
            Mode::Preedit,
            Pace::Slow,
            BackspaceToneConfig::WholeCharRestore,
            false,
            "tieengss\u{8}"
        ),
        "tiếng"
    );
}

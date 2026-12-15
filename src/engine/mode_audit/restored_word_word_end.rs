// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! docs/audit/restored-word-at-the-word-end/README.md.
//!
//! A Backspace inside a word the doubled key already put on its keys leaves
//! the keys on screen. The word end must land those keys: `lists`, one
//! Backspace and a space used to recompose the preedit into `lít`, a word the
//! user never saw.

use super::*;

/// The preedit is the word on screen and Flow's application holds it, so the
/// word end lands what is there as it stands. The two modes that write the
/// word end to the application already did, because their text matched the
/// keys.
#[test]
fn a_backspace_inside_the_keys_keeps_them_at_the_word_end() {
    for mode in MODES {
        for (script, want) in [
            ("lists\u{8} ", "list "),
            ("tests\u{8} ", "test "),
            ("horses\u{8} ", "horse "),
        ] {
            assert_eq!(
                screen_in(Method::Telex, mode, script),
                want,
                "{script:?} mode={mode:?}"
            );
        }
    }
}

/// The keys only stand until the next key composes: a vowel after the
/// Backspace starts the word again and takes its mark.
#[test]
fn a_key_after_the_backspace_composes_again() {
    for mode in MODES {
        assert_eq!(
            screen_in(Method::Telex, mode, "vie\u{8}jt "),
            "vịt ",
            "mode={mode:?}"
        );
    }
}

/// The keys mark belongs to the word it was set on. A key typed after it
/// composes again, and every later word ends as it should: in Flow the mark
/// used to outlive its word, because that path writes its keys itself and
/// never cleared it, so one Backspace made every following word end land the
/// composed text (`lists`, Backspace, then `guru` gave `gủu`).
#[test]
fn the_keys_mark_does_not_outlive_its_word() {
    for mode in MODES {
        for (script, want) in [
            ("lists\u{8} guru ", "list guru "),
            ("lists\u{8} guest ", "list guest "),
            ("lists\u{8} peru ", "list peru "),
            ("lists\u{8} lists\u{8} ", "list list "),
        ] {
            assert_eq!(
                screen_in(Method::Telex, mode, script),
                want,
                "{script:?} mode={mode:?}"
            );
        }
    }
}

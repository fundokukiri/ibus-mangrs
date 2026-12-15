// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! docs/audit/restored-word-at-the-word-end/README.md.
//!
//! A Backspace inside a word the doubled key already put on its keys leaves
//! the keys on screen. The word end must land those keys: `lists`, one
//! Backspace and a space used to recompose the preedit into `lít`, a word the
//! user never saw.

use super::*;

/// The preedit is the word on screen, so the terminator commits it as it
/// stands. Both committing modes already did, because they write the word
/// end to the application and it matched the keys.
#[test]
fn a_backspace_inside_the_keys_keeps_them_at_the_word_end() {
    for mode in [Mode::Preedit, Mode::Surrounding, Mode::ForwardBackspace] {
        assert_eq!(
            screen_in(Method::Telex, mode, "lists\u{8} "),
            "list ",
            "mode={mode:?}"
        );
    }
}

/// Flow commits every key to the application, so its word end still recomposes
/// what the screen holds and `lists`, one Backspace and a space gives `lít `
/// there. The rule is asserted on the three modes that agree.
#[test]
fn flow_still_recomposes_the_keys_it_kept() {
    assert_eq!(screen_in(Method::Telex, Mode::Flow, "lists\u{8} "), "lít ");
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

// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! A word the restore gave back to its keys, and the Backspace that deletes one
//! of them: the word end lands what the screen shows.
//!
//! `lists` closes on a doubled key, so the tone key it undid keeps the word on
//! screen as the keys. One Backspace leaves `list`, and the word end used to
//! recompose those keys into `lít`, a word the user never saw.

use super::*;

/// The screen text survives the word end, in every display mode.
#[test]
fn a_backspace_inside_the_keys_keeps_them_at_the_word_end() {
    for mode in MODES {
        for (script, want) in [
            ("lists\u{8} ", "list "),
            ("lists\u{8}\u{8} ", "lis "),
            ("lists ", "lists "),
        ] {
            assert_eq!(
                screen_in(Method::Telex, mode, script),
                want,
                "{script:?} in {mode:?}"
            );
        }
    }
}

/// A key that composes the word again is the screen: the restore's keys must
/// not win over it (`thuorw` ends on a key that makes `thuở`).
#[test]
fn a_later_key_that_composes_still_lands_its_word() {
    for mode in MODES {
        assert_eq!(
            screen_in(Method::Telex, mode, "thuorw "),
            "thuở ",
            "{mode:?}"
        );
        assert_eq!(
            screen_in(Method::Telex, mode, "thuowr "),
            "thuở ",
            "{mode:?}"
        );
    }
}

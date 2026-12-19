// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! A mark cancelled by its repeated key leaves the rest of the word literal.
//!
//! Typing the third `o` cancels the circumflex (`dooo` -> `doo`). The keys
//! after it used to reach bamboo over the cancelled shape: the tone keys
//! marked the plain `oo` (`booomx` -> `boõm`) and a later `d` turned the
//! first `d` into `đ` while eating the key (`dooomday` -> `đoomay`), and the
//! undo exemption kept the corrupted text at the word end.
//! Run: cargo test --lib harness_test::cancelled_mark_literal_tail

use super::*;

#[test]
fn the_word_after_a_cancelled_mark_stays_literal() {
    for mode in MODES {
        for (keys, want) in [
            ("dooomday ", "doomday "),
            ("dooomda ", "doomda "),
            ("dooomd ", "doomd "),
            ("dooomdy ", "doomdy "),
            ("dooomdi ", "doomdi "),
            ("dooomdu ", "doomdu "),
            ("dooomdiem ", "doomdiem "),
            ("dooomad ", "doomad "),
            ("dooomx ", "doomx "),
            ("dooomf ", "doomf "),
            ("dooomr ", "doomr "),
            ("dooomj ", "doomj "),
            ("dooomz ", "doomz "),
            ("booomsday ", "boomsday "),
            ("gooomsday ", "goomsday "),
            ("xooomsday ", "xoomsday "),
            ("dooomsday ", "doomsday "),
            ("dooomssday ", "doomssday "),
            ("ddooom ", "đoom "),
            ("ddooomday ", "đoomday "),
            ("DOOOMDAY ", "DOOMDAY "),
            ("Dooomday ", "Doomday "),
            ("doomday ", "doomday "),
        ] {
            assert_eq!(
                screen_in(Method::Telex, mode, keys),
                want,
                "{keys:?} in {mode:?}"
            );
        }
    }
}

/// The same cancellation for `a`, `e`, `w` and `d` keeps its pair literal.
/// A doubled tone key that leaves a vowel mark shows the raw word
/// (`tieengss`, `caaujj`); one that drops the mark keeps its one-key loss.
#[test]
fn other_cancelled_marks_and_escapes_are_unchanged() {
    for mode in MODES {
        for (keys, want) in [
            ("xaaamday ", "xaamday "),
            ("xeeemsday ", "xeemsday "),
            ("dawwmday ", "dawmday "),
            ("dowwmday ", "dowmday "),
            ("duwwmday ", "duwmday "),
            ("dddmday ", "ddmday "),
            ("pass ", "pas "),
            ("coffee ", "cofee "),
            ("passport ", "pasport "),
            ("tieengss ", "tieengss "),
            ("caaujj ", "caaujj "),
            ("toool ", "tool "),
            ("tooolbox ", "toolbox "),
            ("teeen ", "teen "),
            ("nexxt ", "next "),
            ("pussh ", "push "),
        ] {
            assert_eq!(
                screen_in(Method::Telex, mode, keys),
                want,
                "{keys:?} in {mode:?}"
            );
        }
    }
}

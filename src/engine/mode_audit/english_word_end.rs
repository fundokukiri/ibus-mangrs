// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! English words a lenient prefix verdict used to keep composed.
//!
//! bamboo's prefix answer is what keeps a word still being typed composed
//! (`đuo` on its way to `được`), so the engine cannot simply require a whole
//! syllable. A vowel group or a final no Vietnamese syllable writes is not
//! something the next key turns into one, though, and once the word is closed
//! the raw keys are what the user meant.

use super::*;

/// Every lowercase word of the machine's list that closed on a group no
/// syllable writes: the `-ye`/`-ie` tails (`yes`, `diets`, `died`), the `ue`
/// tail (`guest`), `k` as a final (`ask`), and the `uo`/`eu`/`uu` open tails.
///
/// `girfriend` is the one left out: its key is lost mid-word (`giriend`
/// before any word end), which is not the word-end decision this covers.
const WORDS: [&str; 37] = [
    "ask", "bask", "buxom", "buyer", "buyers", "byers", "cask", "deus", "died", "diets", "dyed",
    "dyer", "dyers", "dyes", "guest", "guru", "guyer", "guyers", "huron", "liens", "lyre", "mask",
    "myers", "peru", "purest", "pyre", "pyrex", "quiets", "risen", "rufous", "rufus", "siren",
    "sirens", "task", "truest", "vixen", "yes",
];

/// The word end gives the raw keys back in every display mode.
#[test]
fn an_english_word_comes_back_as_typed() {
    for mode in MODES {
        for w in WORDS {
            let typed = format!("{w} ");
            assert_eq!(
                screen_in(Method::Telex, mode, &typed),
                typed,
                "{w} in {mode:?}"
            );
        }
    }
}

/// The method's own escape is a lost key the user asked for: the doubled mark
/// key right after itself, kept composed even though `j` closes nothing.
#[test]
fn the_doubled_key_escape_still_loses_its_one_key() {
    for mode in MODES {
        for (typed, want) in [
            ("pass ", "pas "),
            ("coffee ", "cofee "),
            ("caaujj ", "câuj "),
            ("nexxt ", "next "),
            ("pussh ", "push "),
            ("too ", "tô "),
        ] {
            assert_eq!(
                screen_in(Method::Telex, mode, typed),
                want,
                "{typed} in {mode:?}"
            );
        }
    }
}

/// Vietnamese words bamboo only calls a prefix stay composed: `gièm` is `gi` +
/// `èm`, and `Đắk Lắk` is the one `k` a syllable may end on.
#[test]
fn a_vietnamese_word_that_is_only_a_prefix_stays_composed() {
    for mode in MODES {
        for (keys, want) in [
            ("gieesng ", "giếng "),
            ("gieengf ", "giềng "),
            ("gieeng ", "giêng "),
            ("giemf ", "gièm "),
            ("giuwowngf ", "giường "),
            ("thuowr ", "thuở "),
            ("tuaanf ", "tuần "),
            ("khuya ", "khuya "),
            ("khuyru ", "khuỷu "),
            ("quyeets ", "quyết "),
            ("nguowif ", "người "),
            ("ddawsk lawsk ", "đắk lắk "),
        ] {
            assert_eq!(
                screen_in(Method::Telex, mode, keys),
                want,
                "{keys} in {mode:?}"
            );
        }
    }
}

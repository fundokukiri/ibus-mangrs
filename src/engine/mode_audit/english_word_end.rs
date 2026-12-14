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
/// tail (`guest`), `k` as a final (`ask`), the `uo`/`eu`/`uu` open tails, and
/// `girfriend`, whose `f` and `r` a tone key made redundant while a vowel
/// followed them.
const WORDS: [&str; 38] = [
    "ask",
    "bask",
    "buxom",
    "buyer",
    "buyers",
    "byers",
    "cask",
    "deus",
    "died",
    "diets",
    "dyed",
    "dyer",
    "dyers",
    "dyes",
    "girfriend",
    "guest",
    "guru",
    "guyer",
    "guyers",
    "huron",
    "liens",
    "lyre",
    "mask",
    "myers",
    "peru",
    "purest",
    "pyre",
    "pyrex",
    "quiets",
    "risen",
    "rufous",
    "rufus",
    "siren",
    "sirens",
    "task",
    "truest",
    "vixen",
    "yes",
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

/// The method's own escape drops one key while typing, and the word end gives
/// every key back: the escaped key is a letter the user typed (`coffee`). Flow
/// keeps the escaped form, its word end cannot repeat a committed key.
#[test]
fn the_doubled_key_escape_loses_its_key_while_typing_only() {
    for mode in [Mode::Preedit, Mode::Surrounding, Mode::ForwardBackspace] {
        for (typed, while_typing, at_the_end) in [
            ("pass", "pas", "pass "),
            ("coffee", "cofee", "coffee "),
            ("caaujj", "câuj", "caaujj "),
            ("nexxt", "next", "nexxt "),
            ("pussh", "push", "pussh "),
        ] {
            assert_eq!(
                screen_in(Method::Telex, mode, typed),
                while_typing,
                "{typed} in {mode:?}"
            );
            assert_eq!(
                screen_in(Method::Telex, mode, &format!("{typed} ")),
                at_the_end,
                "{typed} in {mode:?}"
            );
        }
        // `too` doubles a vowel, not a tone key: `tô` is the word.
        assert_eq!(screen_in(Method::Telex, mode, "too "), "tô ", "{mode:?}");
    }
    // Punctuation keys keep the escape: one full stop, one apostrophe.
    for mode in MODES {
        assert_eq!(screen_in(Method::Viqr, mode, "No.. "), "No. ", "{mode:?}");
        assert_eq!(screen_in(Method::Viqr, mode, "I''m "), "I'm ", "{mode:?}");
    }
    // Flow cannot repeat the committed key, so it keeps the escaped form.
    assert_eq!(screen_in(Method::Telex, Mode::Flow, "coffee "), "cofee ");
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

/// A final consonant no syllable writes needs no space: the key that types it
/// gives the raw word back.
#[test]
fn a_final_no_syllable_has_comes_back_at_once() {
    for mode in MODES {
        for w in [
            "ask", "bask", "cask", "dusk", "husk", "mask", "musk", "rusk", "task", "tusk",
        ] {
            assert_eq!(screen_in(Method::Telex, mode, w), w, "{w} in {mode:?}");
        }
    }
}

/// A vowel group a later key can still repair keeps the word composed until the
/// word end: `uo` becomes `uô` by typing `o` again.
#[test]
fn a_group_a_later_key_repairs_waits_for_the_word_end() {
    for mode in MODES {
        assert_eq!(screen_in(Method::Telex, mode, "dduo"), "đuo", "{mode:?}");
        assert_eq!(screen_in(Method::Telex, mode, "dduo "), "dduo ", "{mode:?}");
    }
}

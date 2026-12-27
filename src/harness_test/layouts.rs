//! Microsoft layout edge cases: abbreviations and digits that type letters.

pub(super) use super::*;

// ms layout abbrev override
mod ms_layout_abbrev_override {
    //! ms layout abbrev override regression tests.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    //! Microsoft layout: a shifted digit key after an abbreviation drops the
    //! stale override.
    //!
    //! `dd{` re-applies the dd→đ transform as an abbreviation and keeps the
    //! override; `@` feeds its capital Â, so bamboo outputs something else and
    //! the override from the previous key hid the change from Preedit while the
    //! inline modes applied its edit (`dd{@` was `đ{` in Preedit against
    //! `dd{Â` inline, and the next key duplicated the prefix: `dddd{Âx`).
    //! Run: cargo test --lib harness_test::ms_layout_abbrev_override

    use super::*;

    const ALL_MODES: [Mode; 5] = [
        Mode::Preedit,
        Mode::Surrounding,
        Mode::Flow,
        Mode::ForwardBackspace,
        Mode::Off,
    ];

    #[test]
    fn a_shifted_key_after_an_abbreviation_agrees_in_every_mode() {
        for mode in ALL_MODES {
            for (keys, want) in [
                ("dd{@", "dd{@"),
                ("dd{@ ", "dd{@ "),
                ("dd{@x", "dd{@x"),
                ("dd{@x ", "dd{@x "),
                ("ddc@x ", "ddc@x "),
                ("dd2@x ", "dd2@x "),
                ("dd{@x y", "dd{@x y"),
            ] {
                assert_eq!(
                    screen_in(Method::MsLayout, mode, keys),
                    want,
                    "{keys:?} in {mode:?}"
                );
            }
        }
    }

    #[test]
    fn the_abbreviation_still_keeps_its_d_with_letters() {
        for mode in MODES {
            assert_eq!(screen_in(Method::MsLayout, mode, "ddc "), "đc ", "{mode:?}");
            assert_eq!(
                screen_in(Method::MsLayout, mode, "ddch "),
                "ddch ",
                "{mode:?}"
            );
        }
    }
}

// ms layout digit types a letter
mod ms_layout_digit_types_a_letter {
    //! ms layout digit types a letter regression tests.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    //! Microsoft layout: a digit that ends a word stays a digit.
    //!
    //! The layout maps 1, 2, 3, 4 and 0 to ă, â, ê, ô and đ, so a digit typed
    //! alone used to become a letter (`1.` gave `ă.`, `3.14` gave `ê.14`). A
    //! digit is a letter only inside a word that continues past it (`ti3ng8`,
    //! `0i`, `n1ng`); a word ending on the digit keeps its keys.
    //! Run: cargo test --lib harness_test::ms_layout_digit_types_a_letter

    use super::*;

    /// Digits that end a word, and the numbers written with them.
    const LONE: [&str; 24] = [
        "0. ",
        "1. ",
        "2. ",
        "3. ",
        "4. ",
        "3.14 ",
        "0.5 ",
        "1,5 ",
        "1) ",
        "1/2 ",
        "1:2 ",
        "1. 2. 3. ",
        "v1.2 ",
        "x1 ",
        "! ",
        "@ ",
        "# ",
        "$ ",
        ") ",
        "a! ",
        "a) ",
        "hello! ",
        "x! ",
        "N!N! ",
    ];

    #[test]
    fn a_digit_that_ends_a_word_stays_a_digit() {
        for mode in MODES {
            for text in LONE {
                assert_eq!(
                    screen_in(Method::MsLayout, mode, text),
                    text,
                    "{text} in {mode:?}"
                );
            }
        }
    }

    /// The shifted digit row types the capitals: ! @ # $ ) are Ă Â Ê Ô Đ inside
    /// a word (`N!NG` gives `NĂNG`, `V#T9` gives `VỆT`), and their punctuation
    /// stays literal when the word lands on them.
    #[test]
    fn a_shifted_digit_capitalizes_inside_a_word() {
        for mode in MODES {
            for (keys, want) in [
                ("N!NG ", "NĂNG "),
                ("T!NG8 ", "TẮNG "),
                ("!N ", "ĂN "),
                ("M@M ", "MÂM "),
                ("#M ", "ÊM "),
                ("B$NG ", "BÔNG "),
                (")I ", "ĐI "),
                ("V#T9 ", "VỆT "),
            ] {
                assert_eq!(
                    screen_in(Method::MsLayout, mode, keys),
                    want,
                    "{keys:?} in {mode:?}"
                );
            }
        }
    }

    /// The shifted capitals keep their case in every word, not only the first:
    /// bamboo's DFA fast path used to rebuild the result from the clause's
    /// lowercase form, so the second `!n` gave `ăn`.
    #[test]
    fn a_shifted_digit_keeps_its_capital_in_every_word() {
        for mode in MODES {
            for (keys, want) in [
                ("!n !n ", "Ăn Ăn "),
                ("N!NG N!NG ", "NĂNG NĂNG "),
                ("T!NG8 T!NG8 ", "TẮNG TẮNG "),
                ("B$NG B$NG ", "BÔNG BÔNG "),
                (")I )I ", "ĐI ĐI "),
            ] {
                assert_eq!(
                    screen_in(Method::MsLayout, mode, keys),
                    want,
                    "{keys:?} in {mode:?}"
                );
            }
        }
    }

    /// Right today: a digit marks inside a word as FEATURES documents the layout
    /// (ti3ng8 gives tiếng), and VNI, documented the same way, keeps a digit
    /// that cannot mark.
    #[test]
    fn a_digit_mark_inside_a_word_still_marks() {
        for mode in MODES {
            assert_eq!(
                screen_in(Method::MsLayout, mode, "ti3ng8 "),
                "tiếng ",
                "ti3ng8 in {mode:?}"
            );
            assert_eq!(screen_in(Method::MsLayout, mode, "2026 "), "2026 ");
            assert_eq!(screen_in(Method::MsLayout, mode, "30 "), "30 ");
            assert_eq!(screen_in(Method::Vni, mode, "1. "), "1. ", "1. in {mode:?}");
            assert_eq!(
                screen_in(Method::Vni, mode, "3.14 "),
                "3.14 ",
                "3.14 in {mode:?}"
            );
        }
    }
}

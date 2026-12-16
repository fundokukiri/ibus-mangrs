// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! docs/audit/mark-key-repeated-apart-from-its-twin/README.md.
//!
//! A child of the engine audit harness: copy the file to
//! src/engine/harness_test/mark_key_repeated_apart_from_its_twin.rs, add
//! `mod mark_key_repeated_apart_from_its_twin;` to src/engine/harness_test.rs
//! and run `cargo test --lib harness_test::mark_key_repeated_apart_from_its_twin`.
//! The first two tests are red until the defect is fixed; the third is green
//! now and must stay green.

use super::*;

/// English words whose second tone key cannot act any more.
const TELEX_WORDS: [&str; 10] = [
    "lists", "horses", "costs", "basis", "asks", "awkward", "misuse", "versus", "posts", "tests",
];

/// VIQR abbreviations whose second full stop cannot act any more.
const DOTTED: [&str; 4] = ["a.m.", "9 a.m.", "e.m.", "o.c."];

#[test]
fn a_tone_key_repeated_apart_from_its_twin_keeps_the_word() {
    for method in [
        Method::Telex,
        Method::Telex2,
        Method::TelexVni,
        Method::TelexVniViqr,
        Method::TelexW,
    ] {
        for mode in MODES {
            for word in TELEX_WORDS {
                assert_eq!(
                    screen_in(method, mode, &format!("{word} ")),
                    format!("{word} "),
                    "{word} in {method:?} in {mode:?}"
                );
            }
        }
    }
}

#[test]
fn a_full_stop_repeated_apart_from_its_twin_keeps_both() {
    for method in [Method::Viqr, Method::TelexVniViqr] {
        for mode in MODES {
            for text in DOTTED {
                assert_eq!(
                    screen_in(method, mode, &format!("{text} ")),
                    format!("{text} "),
                    "{text} in {method:?} in {mode:?}"
                );
            }
        }
    }
}

/// The doubled key right beside its twin is the method's own escape and
/// keeps typing itself once.
#[test]
fn a_tone_key_doubled_beside_its_twin_still_escapes() {
    for mode in MODES {
        assert_eq!(
            screen_in(Method::Telex, mode, "pass "),
            "pas ",
            "pass in {mode:?}"
        );
        assert_eq!(
            screen_in(Method::Viqr, mode, "No.. "),
            "No. ",
            "No.. in {mode:?}"
        );
        assert_eq!(
            screen_in(Method::Viqr, mode, "I''m "),
            "I'm ",
            "I''m in {mode:?}"
        );
    }
}

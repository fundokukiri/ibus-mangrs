// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Keys at a word end arriving inside the park window, in Flow.
//!
//! See held_keys for the model. A terminator typed before the delay after the
//! last letter has passed waits, and the key after it waits with it, so the two
//! reach the engine back to back.

use super::held_keys::*;

/// Right today: every key gets its own pass of the main loop.
#[test]
fn a_word_lands_when_every_key_gets_its_own_pass() {
    assert_eq!(flow_screen("c|h|a|o|. "), "chao. ");
    assert_eq!(flow_screen("h|e|l|l|o|. "), "hello. ");
}

/// The word already on screen stays there when its terminator and the key
/// after it arrive inside the same window.
#[test]
fn a_word_survives_the_keys_that_end_it() {
    for (script, want) in [
        ("c|h|a|o. ", "chao. "),
        ("chao|. ", "chao. "),
        ("hello|. ", "hello. "),
        ("xin chao. ", "xin chao. "),
        ("ch|ao|. ", "chao. "),
        ("e|.g|. ", "e.g. "),
        ("chao, ", "chao, "),
    ] {
        assert_eq!(flow_screen(script), want, "{script:?}");
    }
}

/// A burst that holds two finished words keeps both: a digit- or
/// punctuation-terminated word and the word after it arriving inside the same
/// park window. The parked text before the second word was dropped when its
/// terminator landed, so `a1a1` came out `a1`.
#[test]
fn a_burst_keeps_a_parked_prefix_before_the_next_word() {
    for (script, want) in [
        ("a1a1", "a1a1"),
        ("b1a1", "b1a1"),
        ("a.a1", "a.a1"),
        ("a1b1", "a1b1"),
        ("a1a.", "a1a."),
        ("a1a ", "a1a "),
    ] {
        assert_eq!(flow_screen(script), want, "{script:?}");
    }
}

/// A bare digit terminator typed after a landed digit keeps the first digit:
/// `44z4z` in one burst came out `4z4z`. The second digit starts a fresh
/// tracked region over the landed first one, and the parked insert before
/// the next word lost it.
#[test]
fn a_burst_keeps_a_digit_landed_before_a_bare_terminator() {
    for (script, want) in [("44z4z", "44z4z"), ("44z4z ", "44z4z "), ("74z4z", "74z4z")] {
        assert_eq!(flow_screen(script), want, "{script:?}");
    }
}

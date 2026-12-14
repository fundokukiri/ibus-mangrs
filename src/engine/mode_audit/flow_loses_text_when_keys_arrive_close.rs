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

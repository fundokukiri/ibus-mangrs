// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! A Backspace that arrives while a Flow batch is parked.
//!
//! See held_keys for the model: the server holds a key while one of the
//! engine's batches is parked and replays the held keys back to back, so the
//! Backspace reaches the engine with a letter still parked.

use super::held_keys::*;

/// Right today: a pass of the main loop before the Backspace, and a
/// Vietnamese word in every placement.
#[test]
fn a_backspace_after_a_pass_deletes_the_last_letter() {
    assert_eq!(flow_screen("t|u|e|s|\u{8}|\n"), "tue\n");
    assert_eq!(flow_screen("c|h|a|o|\u{8} "), "cha ");
    assert_eq!(flow_screen("chao\u{8} "), "cha ");
}

/// The letter parked when the press arrives lands first, so the press deletes
/// the letter on screen and not one before it.
#[test]
fn a_backspace_replayed_after_its_letter_deletes_that_letter() {
    for (script, want) in [
        ("t|ue|s\u{8}|\n", "tue\n"),
        ("tues\u{8}\n", "tue\n"),
        ("t|ues\u{8}\n", "tue\n"),
        ("t|u|es\u{8}\n", "tue\n"),
        ("t|ue|s\u{8}\u{8}|\n", "tu\n"),
    ] {
        assert_eq!(flow_screen(script), want, "{script:?}");
    }
}

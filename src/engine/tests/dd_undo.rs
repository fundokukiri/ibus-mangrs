// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! The dd to đ undo.

use super::*;

#[test]
fn dd_undo_shows_the_composition_in_preedit() {
    // `dd` forms `đ`; the next `d` undoes the rule (bamboo's own
    // semantics): the preedit shows the composition `dd`, not the raw
    // `ddd` the auto-restore would put there.
    let mut e = engine(Mode::Preedit, Config::default());
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    let mut last = String::new();
    for c in "ddd".chars() {
        for a in e.process_char(c) {
            if let Action::UpdatePreedit { text, .. } = a {
                last = text;
            }
        }
    }
    assert_eq!(last, "dd");
}

#[test]
fn dd_undo_keeps_the_composition_at_word_end() {
    // The word end must commit the composition `dd` in every committed-text
    // display mode — the auto-restore must not resurrect `ddd` over an
    // undone đ.
    for mode in [Mode::Preedit, Mode::Surrounding] {
        let mut e = engine(mode, Config::default());
        assert_eq!(type_replay(&mut e, "ddd "), "dd ", "{mode:?}");
    }
}

#[test]
fn dd_undo_rewrites_flowat_word_end() {
    // The per-key display shows the composition live; the word end parks
    // it with the terminator — the undone đ must not keep `ddd` on screen.
    let mut e = engine(Mode::Flow, Config::default());
    e.set_uinput_available(true);
    type_str(&mut e, "ddd");
    let _ = e.process_char(' ');
    // The word-end terminator travels inside the parked batch.
    let flushed = flush_per_key(&mut e);
    assert!(
        flushed
            .iter()
            .any(|a| matches!(a, Action::CommitNow(t) if t == "dd ")),
        "{flushed:?}"
    );
    assert_eq!(e.tail, "dd ", "the composition replaced the raw keys");
}

// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! The 32-slot buffer overflow as a word boundary.

use super::*;

#[test]
fn overflow_boundary_commits_the_word_in_preedit() {
    // The preedit owns the word; at the 32-slot boundary the engine commits
    // it underneath. The client must receive it as committed text before
    // the fresh preedit replaces it, or the word vanishes from the screen.
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    e.set_client(Some("gnome-shell".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT);
    let mut buf = String::new();
    let mut preedit = String::new();
    for c in "b".repeat(35).chars() {
        for a in e.process_char(c) {
            match a {
                Action::Commit(t) | Action::CommitNow(t) => buf.push_str(&t),
                Action::UpdatePreedit { text, .. } => preedit = text,
                Action::HidePreedit => preedit.clear(),
                Action::Forward => buf.push(c),
                _ => {}
            }
        }
    }
    // Mid-word, one boundary in: everything typed is still on screen.
    assert_eq!(buf, "b".repeat(32));
    assert_eq!(preedit, "b".repeat(3));
    for c in " vieejt ".chars() {
        for a in e.process_char(c) {
            match a {
                Action::Commit(t) | Action::CommitNow(t) => buf.push_str(&t),
                Action::UpdatePreedit { text, .. } => preedit = text,
                Action::HidePreedit => preedit.clear(),
                Action::Forward => buf.push(c),
                _ => {}
            }
        }
    }
    assert_eq!(buf, format!("{} việt ", "b".repeat(35)));
    assert!(preedit.is_empty(), "the terminators land everything");
}

#[test]
fn overflow_boundary_keeps_every_char_in_surrounding() {
    // The commit-as-you-type display replays deltas literally: a boundary
    // delta that deletes the word erased the committed characters (the
    // "xóa trắng"). Every character must survive the boundary, and the
    // word after it must still compose.
    let mut e = engine(Mode::Surrounding, Config::default());
    // Mid-word, one boundary in: every committed character must still be
    // there — the destructive delta used to white the word out right here
    // (the word-end auto-restore only happened to put the raw keys back).
    let mid = type_replay(&mut e, &"b".repeat(35));
    assert_eq!(mid, "b".repeat(35));
    let rest = type_replay(&mut e, " vieejt ");
    assert_eq!(format!("{mid}{rest}"), format!("{} việt ", "b".repeat(35)));
}

#[test]
fn overflow_boundary_lands_the_word_in_flow() {
    // The per-key display: the boundary word must land as committed text
    // (the fresh word appends after it), and the word-end rewrite may only
    // cover the fresh word — never the committed one.
    let mut e = per_key_engine(Mode::Flow);
    let mut buf = String::new();
    let mut keys = String::new();
    for c in "b".repeat(35).chars() {
        keys.push(c);
        for a in e.process_char(c) {
            match a {
                Action::InjectBackspaces(n) => {
                    let keep = buf.chars().count().saturating_sub(n as usize);
                    buf = buf.chars().take(keep).collect();
                }
                Action::Commit(t) | Action::CommitNow(t) => buf.push_str(&t),
                Action::Forward => buf.push(c),
                _ => {}
            }
        }
        for a in flush_per_key(&mut e) {
            if let Action::Commit(t) | Action::CommitNow(t) = a {
                buf.push_str(&t);
            }
        }
    }
    // Mid-word, one boundary in: everything typed is still on screen.
    assert_eq!(buf, "b".repeat(35));
    for c in " chaof ".chars() {
        keys.push(c);
        for a in e.process_char(c) {
            match a {
                Action::InjectBackspaces(n) => {
                    let keep = buf.chars().count().saturating_sub(n as usize);
                    buf = buf.chars().take(keep).collect();
                }
                Action::Commit(t) | Action::CommitNow(t) => buf.push_str(&t),
                Action::Forward => buf.push(c),
                _ => {}
            }
        }
        for a in flush_per_key(&mut e) {
            if let Action::Commit(t) | Action::CommitNow(t) = a {
                buf.push_str(&t);
            }
        }
    }
    assert_eq!(buf, format!("{} chào ", "b".repeat(35)));
}

#[test]
fn backspace_after_the_boundary_never_touches_the_committed_word() {
    // After the boundary the wrapper's raw holds only the fresh word's
    // keys: Backspace recomposes that word alone — the committed word
    // keeps every character, and no delete reaches past the buffer.
    let mut e = engine(Mode::Surrounding, Config::default());
    let (text, oor) = type_replay_backspaces(&mut e, &format!("{}\u{8}\u{8}", "b".repeat(40)));
    assert!(!oor, "a delete reached past the buffer");
    assert_eq!(text, "b".repeat(38));
}

#[test]
fn extended_onsets_switch_reaches_the_engine() {
    // bamboo-core 0.6.0: f/j/w can act as onset consonants and take marks
    // (fos -> fó). Off by default: the keys stay as typed — no Vietnamese
    // syllable starts with them, so English words keep raw keys.
    for mode in [Mode::Preedit, Mode::Surrounding] {
        assert_eq!(typed(mode, "fos "), "fos ", "{mode:?}");
        assert_eq!(typed(mode, "jus "), "jus ", "{mode:?}");
        assert_eq!(typed(mode, "wos "), "wos ", "{mode:?}");
    }
    let mut e = per_key_engine(Mode::Flow);
    let mut buf = String::new();
    for c in "fos ".chars() {
        for a in e.process_char(c) {
            match a {
                Action::InjectBackspaces(n) => {
                    let keep = buf.chars().count().saturating_sub(n as usize);
                    buf = buf.chars().take(keep).collect();
                }
                Action::Commit(t) | Action::CommitNow(t) => buf.push_str(&t),
                Action::Forward => buf.push(c),
                _ => {}
            }
        }
        for a in flush_per_key(&mut e) {
            if let Action::Commit(t) | Action::CommitNow(t) = a {
                buf.push_str(&t);
            }
        }
    }
    assert_eq!(buf, "fos ");
    // On: the tone key marks the extended onset.
    let mut e = engine(
        Mode::Preedit,
        Config {
            extended_onsets: crate::config::ExtendedOnsetsConfig::All,
            ..Config::default()
        },
    );
    assert_eq!(type_replay(&mut e, "fos "), "fó ");
}

#[test]
fn w2u_everywhere_composes_a_word_start_w() {
    // The auto-restore used to force raw keys over every f/j/w word: a
    // word-start `w` under w2u=Everywhere composed `ưo` and then got
    // restored right back to `wo`. The restore only handles invalid words
    // now, so the w2u composition survives.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config {
        w2u: crate::config::W2uConfig::Everywhere,
        ..Config::default()
    });
    assert_eq!(type_replay(&mut e, "wo "), "ưo ");
    assert_eq!(type_replay(&mut e, "wos "), "ứo ");
}

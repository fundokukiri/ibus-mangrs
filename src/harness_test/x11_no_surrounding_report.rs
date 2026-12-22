// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! An X11 client that advertises surrounding text but never reports it
//! (`x11_delete_without_report`): a word rewrite at the word end must land
//! before the terminator the user typed.
//!
//! With Telex and Surrounding text, typing `life ` on such a client gave
//! ` life` (the space arrived before the restored word) while Preedit, Flow
//! and Forward Backspace gave `life `.
//! Run: cargo test --lib harness_test::x11_no_surrounding_report

use super::*;
use crate::config::*;
use crate::engine::{CAP_PREEDIT_TEXT, CAP_SURROUNDING_TEXT};
use std::time::{Duration, Instant};

fn settle_no_report(app: &mut App, held: &mut Vec<Key>) {
    for _ in 0..8 {
        let mut pending = false;
        if let Some((at, _)) = app.e.per_key_park.as_mut() {
            *at = Instant::now() - Duration::from_millis(1);
            pending = true;
        }
        if let Some(at) = app.e.park_grace_until.as_mut() {
            *at = Instant::now() - Duration::from_millis(1);
            pending = true;
        }
        if let Some((at, _)) = app.e.deferred_fix.as_mut() {
            *at = Instant::now() - Duration::from_millis(1);
            pending = true;
        }
        for (at, _) in app.e.timed_commits.iter_mut() {
            *at = Instant::now() - Duration::from_millis(1);
            pending = true;
        }
        if !pending {
            break;
        }
        let actions = app.e.tick();
        app.emit(&actions);
    }
    if !app.e.has_deferred()
        && !app.e.pending_echoes()
        && app.e.timed_commits.is_empty()
        && !held.is_empty()
    {
        for key in held.drain(..) {
            match key {
                Key::Char(c) => app.insert(&c.to_string()),
                Key::Backspace => app.backspaces(1),
                _ => {}
            }
        }
    }
}

fn key_no_report(app: &mut App, key: Key, held: &mut Vec<Key>) {
    if !held.is_empty() {
        held.push(key);
        return;
    }
    match key {
        Key::Char(c) => {
            let actions = app.e.process_char(c);
            let forwarded = actions.contains(&Action::Forward);
            app.emit(&actions);
            if forwarded {
                if app.e.has_deferred() || app.e.pending_echoes() || !app.e.timed_commits.is_empty()
                {
                    held.push(key);
                } else {
                    app.insert(&c.to_string());
                }
            }
        }
        Key::Backspace => {
            let actions = app.e.backspace();
            match actions {
                Some(actions) => {
                    let forwarded = actions.contains(&Action::Forward);
                    app.emit(&actions);
                    if forwarded {
                        if app.e.has_deferred()
                            || app.e.pending_echoes()
                            || !app.e.timed_commits.is_empty()
                        {
                            held.push(key);
                        } else {
                            app.backspaces(1);
                        }
                    }
                }
                None => app.backspaces(1),
            }
            app.e.note_backspace_released();
        }
        Key::Left => app.cursor = app.cursor.saturating_sub(1),
        Key::Right => app.cursor = (app.cursor + 1).min(app.buf.len()),
        Key::Home => app.cursor = 0,
        _ => {}
    }
    let actions = app.e.note_human_key_released();
    app.emit(&actions);
}

fn x11_no_report_caps(method: Method, mode: Mode, pace: Pace, caps: u32, script: &str) -> String {
    let cfg = Config {
        method: method_config(method),
        mode: mode.into(),
        ..Config::default()
    };
    let mut app = new_app_method(
        method,
        mode,
        Client::Direct,
        cfg.backspace_tone,
        !cfg.backspace_tone_follow_style,
    );
    app.e.apply_config(&cfg);
    app.e.set_client(Some("x11:Sublime_text".into()));
    app.e.set_capabilities(caps);
    let mut held = Vec::new();
    for ch in script.chars() {
        key_no_report(&mut app, script_key(ch), &mut held);
        if pace != Pace::Fast || ch == ' ' {
            settle_no_report(&mut app, &mut held);
        }
    }
    settle_no_report(&mut app, &mut held);
    app.screen()
}

fn x11_no_report(method: Method, mode: Mode, pace: Pace, script: &str) -> String {
    x11_no_report_caps(
        method,
        mode,
        pace,
        CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT,
        script,
    )
}

#[test]
fn a_restored_word_stays_before_the_terminator_without_reports() {
    for mode in MODES {
        for (method, pace, script, want) in [
            (Method::Telex, Pace::Slow, "life ", "life "),
            (Method::Telex, Pace::Fast, "as ", "á "),
            (Method::Vni, Pace::Fast, "nak8 h", "năk h"),
        ] {
            assert_eq!(
                x11_no_report(method, mode, pace, script),
                want,
                "{method:?} {pace:?} {script:?} in {mode:?}"
            );
        }
    }
}

/// The user's full sentence on Sublime Text X11, all four modes: the last
/// word's restore and the accented words before it must land after the
/// word, never before or shifted.
#[test]
fn a_full_sentence_lands_in_order_without_reports() {
    let script = "xin chaof cacs caauj nhes life ";
    let want = "xin chào các cậu nhé life ";
    for mode in MODES {
        assert_eq!(
            x11_no_report(Method::Telex, mode, Pace::Slow, script),
            want,
            "Surrounding/X11 {mode:?}"
        );
    }
    // Sublime advertises no preedit capability, so the Preedit rule falls
    // back to commit-as-you-type; it must still land the sentence in order.
    assert_eq!(
        x11_no_report_caps(
            Method::Telex,
            Mode::Preedit,
            Pace::Slow,
            CAP_SURROUNDING_TEXT,
            script,
        ),
        want,
        "Preedit fallback on Sublime X11"
    );
}

/// A client with Preedit capability but no surrounding capability has no
/// protocol delete at all: the rewrite injects Backspaces and its commit
/// parks behind their echoes. The terminator must wait for that commit on
/// every configured mode.
#[test]
fn a_restored_word_waits_for_its_commit_without_surrounding_capability() {
    for mode in MODES {
        for (method, script, want) in [
            (Method::Telex, "life ", "life "),
            (Method::MsLayout, "3 ka5", "3 kà"),
            (
                Method::Telex,
                "xin chaof cacs caauj nhes life ",
                "xin chào các cậu nhé life ",
            ),
        ] {
            assert_eq!(
                x11_no_report_caps(method, mode, Pace::Slow, CAP_PREEDIT_TEXT, script,),
                want,
                "{method:?} {script:?} in {mode:?}"
            );
        }
    }
}

/// An XIM client on X11 (caps 0, never reports surrounding text) in Preedit
/// must reopen the word before the erased terminator like the other modes:
/// `a` space Backspace `s` is `á` everywhere, not `as` in Preedit.
#[test]
fn a_xim_preedit_reopens_the_word_after_backspace_without_reports() {
    for (script, want) in [("a \u{8}s", "á"), ("a \u{8}s ", "á "), ("y \u{8}x", "ỹ")] {
        let cfg = Config {
            method: method_config(Method::Telex),
            mode: ModeConfig::Preedit,
            ..Config::default()
        };
        let mut app = new_app_method(
            Method::Telex,
            Mode::Preedit,
            Client::Direct,
            cfg.backspace_tone,
            !cfg.backspace_tone_follow_style,
        );
        app.e.apply_config(&cfg);
        app.e.set_client(Some("xim".into()));
        app.e.set_capabilities(0);
        let mut held = Vec::new();
        for ch in script.chars() {
            key_no_report(&mut app, script_key(ch), &mut held);
            settle_no_report(&mut app, &mut held);
        }
        assert_eq!(app.screen(), want, "{script:?} in XIM Preedit");
    }
}

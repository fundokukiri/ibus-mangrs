// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Flow keeps the repaired word after the retone key and a Backspace.
//!
//! With the experimental retone on, "chào" + Right + `s` repairs the mark to
//! "cháo"; a Backspace leaves "chá" and the next letter `q` must give
//! "cháq". In Flow the Backspace re-tracked the screen as typed keys
//! (`chas`), and `q` auto-restored those keys over the word: `chasq`.
//! Run: cargo test --lib harness_test::retone_flow_backspace

use super::*;
use crate::config::RetoneMode;

fn key_of(c: char) -> Key {
    match c {
        '>' => Key::Right,
        '<' => Key::Left,
        '\u{7f}' => Key::Delete,
        _ => script_key(c),
    }
}

fn seeded(method: Method, mode: Mode, retone: RetoneMode, seed: &str, script: &str) -> String {
    let mut app = new_app_method(
        method,
        mode,
        Client::Direct,
        BackspaceToneConfig::WholeChar,
        false,
    );
    app.e.apply_config(&Config {
        method: method_config(method),
        mode: mode.into(),
        retone_committed: retone,
        ..Config::default()
    });
    app.buf = seed.chars().collect();
    app.cursor = app.buf.len();
    app.report();
    for c in script.chars() {
        app.key(key_of(c));
        after_key(&mut app, Pace::Slow, c);
    }
    app.settle();
    app.screen()
}

#[test]
fn a_backspace_after_a_retone_repair_keeps_the_word_in_every_mode() {
    for mode in MODES {
        for retone in [
            RetoneMode::Mark,
            RetoneMode::KeepPosition,
            RetoneMode::MarkLineEnd,
        ] {
            for (method, seed, script, want) in [
                (Method::Telex, "chào", ">s\u{8}q", "cháq"),
                (Method::Vni, "chào", ">1\u{8}q", "cháq"),
                (Method::Viqr, "chào", ">.\u{8}l", "chạl"),
            ] {
                assert_eq!(
                    seeded(method, mode, retone, seed, script),
                    want,
                    "{method:?} {retone:?} {script:?} in {mode:?}"
                );
            }
        }
    }
}

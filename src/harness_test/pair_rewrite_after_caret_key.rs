// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Pair rewrites after a caret key match in every mode.
//!
//! With "Gạch ngang dài" on, `-`, Right, `-` gave `-—` in Flow against `—`
//! in the other modes; with "Hai dấu cách thành dấu chấm" on, space, Right,
//! space stayed two spaces in Flow against `. ` elsewhere. The caret key
//! clears `tail` but keeps `last_char`, and the inline modes rewrite from
//! `last_char` while Flow looked for the previous character in `tail`.
//! Run: cargo test --lib harness_test::pair_rewrite_after_caret_key

use super::*;
use crate::config::Config;

fn typed(mode: Mode, script: &str) -> String {
    let mut app = new_app_method(
        Method::Telex,
        mode,
        Client::Direct,
        BackspaceToneConfig::WholeChar,
        false,
    );
    app.e.apply_config(&Config {
        method: method_config(Method::Telex),
        mode: mode.into(),
        em_dash: true,
        double_space_period: true,
        ..Config::default()
    });
    for c in script.chars() {
        app.key(script_key(c));
        after_key(&mut app, Pace::Slow, c);
    }
    app.settle();
    app.screen()
}

#[test]
fn a_pair_rewrite_after_a_caret_key_matches_in_every_mode() {
    for mode in MODES {
        for (script, want) in [
            ("->-", "—"),
            (" > ", ". "),
            ("a > ", "a. "),
            (" \u{7f} ", ". "),
        ] {
            assert_eq!(typed(mode, script), want, "{script:?} in {mode:?}");
        }
    }
}

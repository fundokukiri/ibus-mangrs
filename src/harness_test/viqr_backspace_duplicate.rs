// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! VIQR on default settings: after an invalid key and two Backspaces, a key
//! typed into the reopened raw word must not duplicate its leading letter in
//! the inline modes.

use super::*;
use crate::config::*;

#[test]
fn a_key_after_reopening_the_raw_viqr_word_does_not_duplicate_it() {
    for pace in [Pace::Slow, Pace::Steady, Pace::Fast] {
        for mode in MODES {
            let cfg = Config {
                method: method_config(Method::Viqr),
                mode: mode.into(),
                ..Config::default()
            };
            let mut app = new_app_method(
                Method::Viqr,
                mode,
                Client::Direct,
                cfg.backspace_tone,
                !cfg.backspace_tone_follow_style,
            );
            app.e.apply_config(&cfg);
            for ch in "u?e\u{8}6\u{8}e".chars() {
                app.key(script_key(ch));
                after_key(&mut app, pace, ch);
            }
            app.settle();
            assert_eq!(app.screen(), "u?e", "{pace:?} in {mode:?}");
        }
    }
}

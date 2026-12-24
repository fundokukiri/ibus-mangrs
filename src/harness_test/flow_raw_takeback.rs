// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Flow with "Xóa & nhả phím" (whole-char, follow_style off) must not
//! recompose a raw-restored word on Backspace: `4` `2` Backspace keeps `4`,
//! not `ô`.

use super::*;
use crate::config::*;

#[test]
fn backspace_on_a_raw_restored_word_does_not_take_a_digit_as_a_tone_key() {
    let cfg = Config {
        method: method_config(Method::MsLayout),
        backspace_tone: BackspaceToneConfig::WholeChar,
        backspace_tone_follow_style: false,
        ..Config::default()
    };
    for pace in [Pace::Slow, Pace::Steady, Pace::Fast] {
        for (script, want) in [("42\u{8}", "4"), ("34\u{8}7", "37")] {
            for mode in MODES {
                let mut app = new_app_method(
                    Method::MsLayout,
                    mode,
                    Client::Direct,
                    cfg.backspace_tone,
                    !cfg.backspace_tone_follow_style,
                );
                let mut c = cfg.clone();
                c.mode = mode.into();
                app.e.apply_config(&c);
                for ch in script.chars() {
                    app.key(script_key(ch));
                    after_key(&mut app, pace, ch);
                }
                app.settle();
                assert_eq!(app.screen(), want, "{pace:?} {script:?} in {mode:?}");
            }
        }
    }
}

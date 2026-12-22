// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Flow Backspace under the Unikey walk undoes the last raw key even when
//! the word is not a Vietnamese syllable.
//!
//! With VNI, "Khôi phục từ không phải tiếng Việt" off and "Lùi từng phím",
//! `4A6` Backspace is `4A` in Preedit, Surrounding and Forward Backspace but
//! `4` in Flow: the physical Backspace deleted the whole `Â` instead of
//! undoing the raw `6` key.
//! Run: cargo test --lib harness_test::flow_unikey_shape_backspace

use super::*;
use crate::config::{BackspaceToneConfig, Config};

fn typed(method: Method, mode: Mode, script: &str) -> String {
    let mut app = new_app_method(
        method,
        mode,
        Client::Direct,
        BackspaceToneConfig::UnikeyWalk,
        false,
    );
    app.e.apply_config(&Config {
        method: method_config(method),
        mode: mode.into(),
        auto_correct: false,
        backspace_tone: BackspaceToneConfig::UnikeyWalk,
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
fn flow_backspace_walks_back_one_raw_key_on_a_shape_key() {
    for mode in MODES {
        for (method, script, want) in [
            (Method::Vni, "4A6\u{8}", "4A"),
            (Method::TelexVni, "4A6\u{8}", "4A"),
            (Method::Vni, "4E6\u{8}", "4E"),
        ] {
            assert_eq!(
                typed(method, mode, script),
                want,
                "{method:?} {script:?} in {mode:?}"
            );
        }
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Flow Backspace on a legacy charset re-tracks the decoded word, not the
//! encoded bytes as raw keys.
//!
//! With Telex and NFD, `bats` Backspace `e` gives `base` in Preedit,
//! Surrounding and Forward Backspace but `báe` (`ba\u{301}e`) in Flow: the
//! Backspace re-tracked the encoded screen text as if it were raw keys.
//! Run: cargo test --lib harness_test::flow_backspace_legacy_retrack

use super::*;
use crate::config::CharsetConfig;

fn typed(mode: Mode, charset: CharsetConfig, script: &str) -> String {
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
        charset,
        backspace_tone: BackspaceToneConfig::WholeChar,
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
fn a_flow_backspace_on_a_legacy_screen_keeps_the_next_key_raw_restored() {
    use CharsetConfig as C;
    for mode in MODES {
        for charset in [
            C::Nfd,
            C::Tcvn3,
            C::Vni,
            C::Viqr,
            C::Viscii,
            C::Vps,
            C::Cp1258,
        ] {
            assert_eq!(
                typed(mode, charset, "bats\u{8}e"),
                "base",
                "{charset:?} {mode:?}"
            );
            assert_eq!(
                typed(mode, charset, "bats\u{8}e "),
                "base ",
                "{charset:?} {mode:?} word end"
            );
        }
    }
}

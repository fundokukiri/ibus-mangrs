// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! A legacy charset keeps the raw keys mid-word for a shape that cannot be
//! Vietnamese, as Preedit and Unicode do.
//!
//! With Telex and a legacy charset (NFD, TCVN3, VNI, VIQR, VISCII, VPS,
//! Windows 1258), typing `sure` shows the raw keys in Preedit but the
//! composed encoded word (`sũe`, `sñe`, ...) in Surrounding, Flow and Forward
//! Backspace until the terminator restores it.
//! Run: cargo test --lib harness_test::legacy_midword_restore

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
fn an_impossible_word_keeps_its_raw_keys_mid_word_in_every_legacy_charset() {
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
            assert_eq!(typed(mode, charset, "sure"), "sure", "{charset:?} {mode:?}");
            assert_eq!(
                typed(mode, charset, "sure "),
                "sure ",
                "{charset:?} {mode:?} at word end"
            );
        }
    }
}

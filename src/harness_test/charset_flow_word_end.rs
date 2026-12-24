// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! A legacy charset word end in Flow lands the encoded word once.
//!
//! The encodings that change character counts (NFD, VNI, VIQR, Windows 1258)
//! hold two characters for one marked letter (`e` plus a mark). Flow's
//! per-key batch already shows those two characters, and the word end must
//! replace or extend them, not delete by the Unicode letter count and commit
//! the word again: `ef ` became `ee` plus the mark.
//! Run: cargo test --lib harness_test::charset_flow_word_end

use super::*;
use crate::config::CharsetConfig;

fn typed(method: Method, mode: Mode, charset: CharsetConfig, script: &str) -> String {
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
        charset,
        backspace_tone: BackspaceToneConfig::WholeChar,
        ..Config::default()
    });
    for ch in script.chars() {
        app.key(script_key(ch));
        after_key(&mut app, Pace::Slow, ch);
    }
    app.settle();
    app.screen()
}

#[test]
fn a_legacy_word_end_lands_the_word_once_in_every_mode() {
    use CharsetConfig as C;
    for mode in MODES {
        for (charset, script, want) in [
            (C::Nfd, "ef ", "e\u{300} "),
            (C::Nfd, "as ", "a\u{301} "),
            (C::Vni, "ef ", "e\u{f8} "),
            (C::Vni, "as ", "a\u{f9} "),
            (C::Vni, "aa ", "a\u{e2} "),
            (C::Viqr, "ef ", "e` "),
            (C::Viqr, "as ", "a' "),
            (C::Viqr, "aa ", "a^ "),
            (C::Cp1258, "ef ", "e\u{cc} "),
            (C::Cp1258, "as ", "a\u{ec} "),
        ] {
            assert_eq!(
                typed(Method::Telex, mode, charset, script),
                want,
                "{script:?} in {charset:?} {mode:?}"
            );
        }
    }
}

/// Backspace in Flow erases the whole letter, not one code unit of the
/// legacy encoding: a marked letter is two characters in NFD, VNI, VIQR and
/// Windows 1258, and one forwarded Backspace only took the mark away
/// (`ef` Backspace left `e` in Flow against an empty field elsewhere).
#[test]
fn a_legacy_backspace_erases_the_whole_letter_in_every_mode() {
    use CharsetConfig as C;
    for mode in MODES {
        for (charset, script, want) in [
            (C::Nfd, "ef\u{8}", ""),
            (C::Nfd, "as\u{8}", ""),
            (C::Nfd, "ef\u{8}q", "q"),
            (C::Nfd, "ef\u{8} ", " "),
            (C::Vni, "ef\u{8}", ""),
            (C::Vni, "as\u{8}", ""),
            (C::Vni, "aa\u{8}", ""),
            (C::Viqr, "ef\u{8}", ""),
            (C::Viqr, "dd\u{8}", ""),
            (C::Cp1258, "ef\u{8}", ""),
        ] {
            assert_eq!(
                typed(Method::Telex, mode, charset, script),
                want,
                "{script:?} in {charset:?} {mode:?}"
            );
        }
    }
}

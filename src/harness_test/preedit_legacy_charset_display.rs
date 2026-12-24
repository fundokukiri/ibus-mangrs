// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Preedit displays the chosen legacy charset while typing, matching the
//! committed modes: VNI `boy1` shows `boyù` on the last key instead of the
//! Unicode `boý`, and Telex 2 VIQR `]` shows `u+` instead of `ư`.
//! Run: cargo test --lib harness_test::preedit_legacy_charset_display

use super::*;
use crate::config::*;

fn typed(method: Method, charset: CharsetConfig, auto_correct: bool, script: &str) -> Vec<String> {
    let cfg = Config {
        method: method_config(method),
        charset,
        auto_correct,
        mode: Mode::Preedit.into(),
        ..Config::default()
    };
    let mut app = new_app_method(
        method,
        Mode::Preedit,
        Client::Direct,
        cfg.backspace_tone,
        !cfg.backspace_tone_follow_style,
    );
    app.e.apply_config(&cfg);
    let mut screens = Vec::new();
    for ch in script.chars() {
        app.key(script_key(ch));
        after_key(&mut app, Pace::Slow, ch);
        app.settle();
        screens.push(app.screen());
    }
    screens
}

#[test]
fn preedit_shows_the_legacy_encoded_text_while_typing() {
    assert_eq!(
        typed(Method::TelexVni, CharsetConfig::Vni, false, "boy1"),
        vec!["b", "bo", "boy", "boyù"]
    );
    assert_eq!(
        typed(Method::TelexVni, CharsetConfig::Vni, false, "boy1\u{8}"),
        vec!["b", "bo", "boy", "boyù", "bo"]
    );
    assert_eq!(
        typed(Method::Telex2, CharsetConfig::Viqr, true, "]"),
        vec!["u+"]
    );
    assert_eq!(
        typed(Method::Telex2, CharsetConfig::Viqr, true, "w"),
        vec!["u+"]
    );
}

/// Backspace restoring the raw keys of a marked word must keep showing the
/// chosen legacy charset: VNI `ddd` Backspace `0` space shows `ñ0 `, not
/// Unicode `đ0 `, like the committed modes.
#[test]
fn preedit_after_backspace_uses_the_legacy_charset() {
    for (charset, script, want) in [
        (CharsetConfig::Vni, "ddd\u{8}0 ", "ñ0 "),
        (CharsetConfig::Vni, "ddd\u{8} ", "ñ "),
        (CharsetConfig::VietwareX, "ddd\u{8}? ", "â? "),
    ] {
        let screens = typed(Method::Vni, charset, true, script);
        assert_eq!(
            screens.last().map(String::as_str),
            Some(want),
            "{charset:?} {script:?}: {screens:?}"
        );
    }
}

/// A word stepping past the 32-slot overflow boundary commits the finished
/// part in Preedit: with a legacy charset it must be encoded there like every
/// other commit (VNI `dd` + 31 `a` + space commits `dd...`, not Unicode `đ...`).
#[test]
fn preedit_commits_the_encoded_word_at_the_overflow_boundary() {
    let script = format!("dd{} ", "a".repeat(31));
    let want = format!("dd{} ", "a".repeat(31));
    let screens = typed(Method::Vni, CharsetConfig::Viqr, true, &script);
    assert_eq!(
        screens.last().map(String::as_str),
        Some(want.as_str()),
        "{screens:?}"
    );
}

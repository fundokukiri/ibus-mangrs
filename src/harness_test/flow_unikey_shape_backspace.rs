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

fn typed_tone(method: Method, mode: Mode, tone: BackspaceToneConfig, script: &str) -> String {
    let mut app = new_app_method(method, mode, Client::Direct, tone, false);
    app.e.apply_config(&Config {
        method: method_config(method),
        mode: mode.into(),
        auto_correct: false,
        backspace_tone: tone,
        ..Config::default()
    });
    for c in script.chars() {
        app.key(script_key(c));
        after_key(&mut app, Pace::Slow, c);
    }
    app.settle();
    app.screen()
}

fn typed(method: Method, mode: Mode, script: &str) -> String {
    typed_tone(method, mode, BackspaceToneConfig::UnikeyWalk, script)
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

/// A Telex repeated-vowel shape key (`oo` -> `ô`) on a word that is not a
/// Vietnamese syllable takes the same raw-key walk: with "Khôi phục từ
/// không phải tiếng Việt" off and "Lùi từng phím" or "Gỡ dấu trước", `foo`
/// Backspace is `fo` in the other modes but `f` in Flow.
#[test]
fn flow_backspace_walks_back_a_telex_repeated_shape_key() {
    for tone in [
        BackspaceToneConfig::UnikeyWalk,
        BackspaceToneConfig::ToneFirst,
    ] {
        for mode in MODES {
            for (method, script, want) in [
                (Method::Telex, "foo\u{8}", "fo"),
                (Method::Telex, "foo\u{8} ", "fo "),
                (Method::TelexW, "foo\u{8}", "fo"),
                (Method::Telex2, "foo\u{8}", "fo"),
                (Method::TelexVni, "foo\u{8}", "fo"),
            ] {
                assert_eq!(
                    typed_tone(method, mode, tone, script),
                    want,
                    "{method:?} {tone:?} {script:?} in {mode:?}"
                );
            }
        }
    }
}

/// A Telex shape key that lands after a final consonant (`ccaya` -> `ccây`)
/// still has to walk back one raw key under "Gỡ dấu trước" with
/// "Khôi phục từ không phải tiếng Việt" off: the other modes erase the last
/// raw `a` back to `ccay`, while Flow deletes the visible `y` and leaves
/// `ccâ`.
#[test]
fn flow_backspace_walks_back_a_shape_key_after_a_final_consonant() {
    for mode in MODES {
        for (method, script, want) in [
            (Method::Telex, "ccaya\u{8}", "ccay"),
            (Method::Telex, "ccaya\u{8} ", "ccay "),
            (Method::TelexVni, "ccaya\u{8}", "ccay"),
        ] {
            assert_eq!(
                typed_tone(method, mode, BackspaceToneConfig::ToneFirst, script),
                want,
                "{method:?} {script:?} in {mode:?}"
            );
        }
    }
}

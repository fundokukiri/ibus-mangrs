// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! `--` becomes `—` in every mode, including the French VNI preset.
//!
//! That preset marks `-` as nặng, so a lone `-` stayed a live composition:
//! Preedit did not hide it before committing the dash (`--` gave `—-`), and
//! Flow fed the second `-` to the wrapper and kept two hyphens (`--`).
//! The dash replaces that composition in both paths now.
//! Run: cargo test --lib harness_test::em_dash_vni_french

use super::*;
use crate::config::BracketConfig;

const ALL_MODES: [Mode; 5] = [
    Mode::Preedit,
    Mode::Surrounding,
    Mode::Flow,
    Mode::ForwardBackspace,
    Mode::Off,
];

fn screen_dash(method: Method, mode: Mode, script: &str) -> String {
    let c = Config {
        method: method_config(method),
        mode: mode.into(),
        bracket: BracketConfig::NonStart,
        em_dash: true,
        ..Config::default()
    };
    let mut app = new_app_method(
        method,
        mode,
        Client::Direct,
        BackspaceToneConfig::WholeChar,
        false,
    );
    app.e.apply_config(&c);
    for ch in script.chars() {
        app.key(script_key(ch));
        after_key(&mut app, Pace::Slow, ch);
    }
    app.settle();
    app.screen()
}

#[test]
fn a_double_hyphen_is_one_dash_in_every_mode() {
    for mode in ALL_MODES {
        for (keys, ime) in [
            ("--", "—"),
            ("---", "—-"),
            ("--a", "—a"),
            ("-- ", "— "),
            ("s)--", "s)—"),
            ("-- xin", "— xin"),
            ("a--", "a-"),
            ("a--b", "a-b"),
            ("a -- b", "a — b"),
        ] {
            let want = if mode == Mode::Off { keys } else { ime };
            assert_eq!(
                screen_dash(Method::VniFrench, mode, keys),
                want,
                "{keys:?} in {mode:?}"
            );
        }
    }
}

#[test]
fn the_plain_presets_keep_their_dash_in_every_mode() {
    for method in [Method::Telex, Method::Vni] {
        for mode in ALL_MODES {
            for (keys, ime) in [
                ("--", "—"),
                ("---", "—-"),
                ("s)--", "s)—"),
                ("a--", "a—"),
                ("a--b", "a—b"),
            ] {
                let want = if mode == Mode::Off { keys } else { ime };
                assert_eq!(
                    screen_dash(method, mode, keys),
                    want,
                    "{keys:?} with {method:?} in {mode:?}"
                );
            }
        }
    }
}

/// A word typed before the dash keeps its letters in Preedit too.
/// In French VNI a lone `-` after a vowel is a live preedit composition
/// (`oy-`); the second `-` hid the whole preedit and committed only the dash,
/// so `oy--` came out `—` in Preedit while every other mode kept `oy—`.
#[test]
fn a_word_before_the_dash_keeps_its_letters() {
    for mode in ALL_MODES {
        for (keys, ime) in [
            ("oy--", "oy—"),
            ("oy--)ga", "oy—)ga"),
            ("oy--x", "oy—x"),
            ("oy-- ", "oy— "),
            ("xin -- chao", "xin — chao"),
            ("ha--", "ha-"),
        ] {
            let want = if mode == Mode::Off { keys } else { ime };
            assert_eq!(
                screen_dash(Method::VniFrench, mode, keys),
                want,
                "{keys:?} in {mode:?}"
            );
        }
    }
}

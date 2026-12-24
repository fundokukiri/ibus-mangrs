// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Flow Backspace with "Gỡ dấu trước" on a legacy charset must remove only
//! the tone mark: in VIQR `os` is encoded `o'` and Backspace leaves `o`, not
//! the empty field.

use super::*;
use crate::config::*;

#[test]
fn a_tone_first_flow_backspace_on_viqr_keeps_the_base_letter() {
    let cfg = Config {
        method: method_config(Method::Telex),
        charset: CharsetConfig::Viqr,
        backspace_tone: BackspaceToneConfig::ToneFirst,
        ..Config::default()
    };
    for pace in [Pace::Slow, Pace::Steady, Pace::Fast] {
        for (script, want) in [
            ("os\u{8}", "o"),
            ("of\u{8}", "o"),
            ("ox\u{8}", "o"),
            ("os\u{8} 0", "o 0"),
        ] {
            for mode in MODES {
                let mut app = new_app_method(
                    Method::Telex,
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

#[test]
fn a_telex2_bracket_backspace_leaves_no_ghost_letter_in_viqr() {
    for tone in [
        BackspaceToneConfig::ToneFirst,
        BackspaceToneConfig::UnikeyWalk,
    ] {
        for client in [Client::Direct, Client::Relay] {
            let cfg = Config {
                method: method_config(Method::Telex2),
                charset: CharsetConfig::Viqr,
                backspace_tone: tone,
                ..Config::default()
            };
            for mode in MODES {
                for (script, want) in [
                    ("]\u{8}", ""),
                    ("]\u{8} ", " "),
                    ("]\u{8}x", "x"),
                    ("w\u{8}", ""),
                ] {
                    let mut app = new_app_method(
                        Method::Telex2,
                        mode,
                        client,
                        cfg.backspace_tone,
                        !cfg.backspace_tone_follow_style,
                    );
                    let mut c = cfg.clone();
                    c.mode = mode.into();
                    app.e.apply_config(&c);
                    for ch in script.chars() {
                        app.key(script_key(ch));
                        after_key(&mut app, Pace::Slow, ch);
                    }
                    app.settle();
                    assert_eq!(
                        app.screen(),
                        want,
                        "{tone:?} {client:?} {script:?} in {mode:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_bracket_word_restore_keeps_the_legacy_composed_letter_on_backspace() {
    for tone in [
        BackspaceToneConfig::ToneFirst,
        BackspaceToneConfig::UnikeyWalk,
    ] {
        let cfg = Config {
            method: method_config(Method::Telex),
            charset: CharsetConfig::Viqr,
            bracket: BracketConfig::Everywhere,
            backspace_tone: tone,
            ..Config::default()
        };
        for mode in MODES {
            for (script, want) in [
                ("]d\u{8}", "u+"),
                ("]d\u{8} ", "u+ "),
                ("]d\u{8}a", "u+a"),
                ("[d\u{8}", "o+"),
                ("}d\u{8}", "U+"),
            ] {
                let mut app = new_app_method(
                    Method::Telex,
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
                    after_key(&mut app, Pace::Slow, ch);
                }
                app.settle();
                assert_eq!(app.screen(), want, "{tone:?} {script:?} in {mode:?}");
            }
        }
    }
}

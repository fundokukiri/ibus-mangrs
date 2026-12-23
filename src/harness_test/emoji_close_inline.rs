// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! An emoji shortcode whose keys compose as Vietnamese still erases the
//! leading colon in every mode.
//!
//! With emoji on, Telex `:ghost:` becomes `:👻` in Surrounding and Forward
//! Backspace: the inline close counted the delete from the wrapper's
//! composed word (`ghót`, four chars) instead of the raw keys shown on
//! screen (`ghost`, five chars), leaving the leading colon behind.
//! Run: cargo test --lib harness_test::emoji_close_inline

use super::*;
use crate::config::Config;

fn typed(method: Method, mode: Mode, script: &str) -> String {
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
        emoji_enabled: true,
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
fn an_emoji_shortcode_whose_keys_compose_erases_the_leading_colon() {
    for mode in MODES {
        for (method, script, want) in [
            (Method::Telex, ":ghost:", "👻"),
            (Method::Telex, ":ghost:q", "👻q"),
            (Method::Telex2, ":ghost:q", "👻q"),
            (Method::Viqr, "x:dodo:", "x🦤"),
        ] {
            assert_eq!(
                typed(method, mode, script),
                want,
                "{method:?} {script:?} in {mode:?}"
            );
        }
    }
}

/// With Emoji on and a mark-first Backspace model, Backspace inside the
/// unfinished shortcode drops one raw key in the inline modes (`:aa⌫` gives
/// `:a`); Flow used to drop both `a`s and leave only `:`.
#[test]
fn a_backspace_inside_a_shortcode_candidate_stays_in_step_in_flow() {
    for tone in [
        BackspaceToneConfig::ToneFirst,
        BackspaceToneConfig::UnikeyWalk,
    ] {
        let cfg = Config {
            method: method_config(Method::Telex),
            mode: Mode::Preedit.into(),
            emoji_enabled: true,
            backspace_tone: tone,
            ..Config::default()
        };
        for mode in MODES {
            for (script, want) in [(":aa\u{8}", ":a"), (":aa\u{8} ", ":a ")] {
                let mut app = new_app_method(
                    Method::Telex,
                    mode,
                    Client::Direct,
                    tone,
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

/// A closed shortcode followed directly by text without a new opening colon
/// keeps that text literal: `:ghost:smile:` is `👻smile:` in every mode,
/// not `😄` in the inline modes.
#[test]
fn text_after_a_closed_shortcode_stays_literal_without_a_new_colon() {
    for mode in MODES {
        for (script, want) in [
            (":ghost:smile:", "👻smile:"),
            (":ghost:smile:aa", "👻smile:â"),
            (":ghost:smile: ", "👻smile: "),
        ] {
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
                emoji_enabled: true,
                ..Config::default()
            });
            for ch in script.chars() {
                app.key(script_key(ch));
                after_key(&mut app, Pace::Slow, ch);
            }
            app.settle();
            assert_eq!(app.screen(), want, "{script:?} in {mode:?}");
        }
    }
}

/// An unmatched shortcode with a legacy charset stays the raw keys:
/// Telex + VNI charset with Emoji on, `:aa:` is `:aa:` in every mode, not
/// `:aaa:` in the committing modes.
#[test]
fn an_unmatched_shortcode_with_a_legacy_charset_keeps_the_raw_keys() {
    for mode in MODES {
        for (script, want) in [(":aa:", ":aa:"), (":aa:x", ":aa:x")] {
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
                charset: crate::config::CharsetConfig::Vni,
                emoji_enabled: true,
                ..Config::default()
            });
            for ch in script.chars() {
                app.key(script_key(ch));
                after_key(&mut app, Pace::Slow, ch);
            }
            app.settle();
            assert_eq!(app.screen(), want, "{script:?} in {mode:?}");
        }
    }
}

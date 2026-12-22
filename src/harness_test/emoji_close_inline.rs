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

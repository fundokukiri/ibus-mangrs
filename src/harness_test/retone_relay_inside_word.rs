// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Retone from inside a word on a Wayland relayed client must not use the
//! negative-offset DeleteSurroundingText: X.com/Chrome leaves the caret one
//! character early, so `xin cha|fo` + `f` became `xinchào  các bạn`.
//! Run: cargo test --lib harness_test::retone_relay_inside_word

use super::*;
use crate::config::RetoneMode;

#[test]
fn a_relay_client_keeps_its_spaces_when_retone_repairs_inside_a_word() {
    for mode in [
        Mode::Preedit,
        Mode::Surrounding,
        Mode::Flow,
        Mode::ForwardBackspace,
    ] {
        for (retone, cursor) in [
            (RetoneMode::Mark, 8),
            (RetoneMode::MarkLineEnd, 16),
            (RetoneMode::KeepPosition, 7),
        ] {
            for faulty in [false, true] {
                let mut app = new_app_method(
                    Method::Telex,
                    mode,
                    Client::Relay,
                    BackspaceToneConfig::WholeChar,
                    false,
                );
                app.e.apply_config(&Config {
                    method: method_config(Method::Telex),
                    mode: mode.into(),
                    retone_committed: retone,
                    ..Config::default()
                });
                RELAY_OFFSET_CARET.with(|flag| flag.set(faulty));
                for ch in "xin chao cacs banj ".chars() {
                    app.key(script_key(ch));
                    after_key(&mut app, Pace::Slow, ch);
                }
                app.settle();
                assert_eq!(app.screen(), "xin chao các bạn ");
                app.buf.pop();
                app.preedit.clear();
                app.cursor = 7;
                let actions = app.e.on_client_reset();
                app.emit(&actions);
                app.report();
                app.key(script_key('f'));
                app.report();
                app.settle();
                assert_eq!(
                    app.screen(),
                    "xin chào các bạn",
                    "{retone:?} {mode:?} faulty={faulty}"
                );
                assert_eq!(app.cursor, cursor, "{retone:?} {mode:?} faulty={faulty}");
            }
        }
    }
    RELAY_OFFSET_CARET.with(|flag| flag.set(false));
}

#[test]
fn chrome_flow_retone_inside_a_word_keeps_its_spaces_for_every_option() {
    for (retone, cursor) in [
        (RetoneMode::Mark, 8),
        (RetoneMode::MarkLineEnd, 16),
        (RetoneMode::KeepPosition, 7),
    ] {
        let mut app = new_app_method(
            Method::Telex,
            Mode::Flow,
            Client::Relay,
            BackspaceToneConfig::WholeChar,
            false,
        );
        app.e.set_app_name(Some("wayland:google-chrome".into()));
        app.e.apply_config(&Config {
            method: method_config(Method::Telex),
            mode: Mode::Flow.into(),
            retone_committed: retone,
            ..Config::default()
        });
        RELAY_OFFSET_CARET.with(|flag| flag.set(true));
        for ch in "xin chao cacs banj ".chars() {
            app.key(script_key(ch));
            after_key(&mut app, Pace::Slow, ch);
        }
        app.settle();
        assert_eq!(app.screen(), "xin chao các bạn ");
        app.buf.pop();
        app.preedit.clear();
        app.cursor = 7;
        let actions = app.e.on_client_reset();
        app.emit(&actions);
        app.report();
        app.key(script_key('f'));
        app.report();
        app.settle();
        assert_eq!(app.screen(), "xin chào các bạn", "{retone:?}");
        assert_eq!(app.cursor, cursor, "{retone:?}");
    }
    RELAY_OFFSET_CARET.with(|flag| flag.set(false));
}

#[test]
fn a_relay_retone_at_the_line_start_waits_for_the_right_key() {
    for (retone, cursor) in [
        (RetoneMode::Mark, 3),
        (RetoneMode::MarkLineEnd, 16),
        (RetoneMode::KeepPosition, 2),
    ] {
        let mut app = new_app_method(
            Method::Telex,
            Mode::Flow,
            Client::Relay,
            BackspaceToneConfig::WholeChar,
            false,
        );
        app.e.apply_config(&Config {
            method: method_config(Method::Telex),
            mode: Mode::Flow.into(),
            retone_committed: retone,
            ..Config::default()
        });
        RELAY_RIGHT_RACE.with(|flag| flag.set(true));
        for ch in "xin chao cacs banj ".chars() {
            app.key(script_key(ch));
            after_key(&mut app, Pace::Slow, ch);
        }
        app.settle();
        assert_eq!(app.screen(), "xin chao các bạn ");
        app.buf.pop();
        app.preedit.clear();
        app.cursor = 2;
        let actions = app.e.on_client_reset();
        app.emit(&actions);
        app.report();
        app.key(script_key('s'));
        app.report();
        app.settle();
        assert_eq!(app.screen(), "xín chao các bạn", "{retone:?}");
        assert_eq!(app.cursor, cursor, "{retone:?}");
    }
    RELAY_RIGHT_RACE.with(|flag| flag.set(false));
}

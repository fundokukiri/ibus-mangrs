// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Flow Backspace on a legacy charset must follow the chosen Backspace model:
//! "Delete & release the key" takes the tone key back (`boy`, not `bo`), and
//! "Delete & restore the mark" erases the whole encoded letter (`bo`) even on
//! a relay where an injected Backspace sent while the key is down is dropped.
//! Run: cargo test --lib harness_test::flow_backspace_legacy_model

use super::*;
use crate::config::*;

fn typed(
    mode: Mode,
    tone: BackspaceToneConfig,
    follow: bool,
    client: Client,
    drop_inject: bool,
    script: &str,
) -> String {
    let cfg = Config {
        method: method_config(Method::TelexVni),
        charset: CharsetConfig::Vni,
        backspace_tone: tone,
        backspace_tone_follow_style: follow,
        auto_correct: false,
        mode: mode.into(),
        ..Config::default()
    };
    let mut app = new_app_method(Method::TelexVni, mode, client, tone, !follow);
    app.e
        .set_app_name(Some("wayland:org.gnome.TextEditor".into()));
    app.e.apply_config(&cfg);
    RELAY_BACKSPACE_INJECT_DROP.with(|flag| flag.set(drop_inject));
    for ch in script.chars() {
        app.key(script_key(ch));
        if ch == '\u{8}' {
            // The server tick releases an injected Backspace held while the
            // physical key was down.
            for _ in 0..4 {
                let actions = app.e.tick();
                if actions.is_empty() {
                    break;
                }
                app.emit(&actions);
                app.report();
            }
        }
        after_key(&mut app, Pace::Slow, ch);
    }
    app.settle();
    RELAY_BACKSPACE_INJECT_DROP.with(|flag| flag.set(false));
    app.screen()
}

#[test]
fn flow_backspace_takes_the_tone_key_back_in_a_legacy_charset() {
    for mode in [
        Mode::Preedit,
        Mode::Surrounding,
        Mode::Flow,
        Mode::ForwardBackspace,
    ] {
        for (client, drop_inject) in [(Client::Direct, false), (Client::Relay, false)] {
            for (script, want) in [("boy1\u{8}", "boy"), ("boy1\u{8} 0", "boy 0")] {
                assert_eq!(
                    typed(
                        mode,
                        BackspaceToneConfig::WholeChar,
                        false,
                        client,
                        drop_inject,
                        script
                    ),
                    want,
                    "{mode:?} {client:?} {script:?}"
                );
            }
        }
    }
}

#[test]
fn flow_backspace_restore_waits_for_the_key_release_on_a_relay() {
    for mode in [
        Mode::Preedit,
        Mode::Surrounding,
        Mode::Flow,
        Mode::ForwardBackspace,
    ] {
        for (client, drop_inject) in [(Client::Direct, false), (Client::Relay, true)] {
            for (script, want) in [("boy1\u{8}", "bo"), ("boy1\u{8} 0", "bo 0")] {
                assert_eq!(
                    typed(
                        mode,
                        BackspaceToneConfig::WholeCharRestore,
                        true,
                        client,
                        drop_inject,
                        script
                    ),
                    want,
                    "{mode:?} {client:?} {script:?}"
                );
            }
        }
    }
}

#[test]
fn flow_backspace_erases_a_legacy_letter_in_one_dispatch() {
    let cfg = Config {
        method: method_config(Method::TelexVni),
        charset: CharsetConfig::Vni,
        backspace_tone: BackspaceToneConfig::WholeCharRestore,
        backspace_tone_follow_style: true,
        auto_correct: false,
        mode: Mode::Flow.into(),
        ..Config::default()
    };
    let mut app = new_app_method(
        Method::TelexVni,
        Mode::Flow,
        Client::Relay,
        cfg.backspace_tone,
        !cfg.backspace_tone_follow_style,
    );
    app.e
        .set_app_name(Some("wayland:org.gnome.TextEditor".into()));
    app.e.apply_config(&cfg);
    for ch in "boy1".chars() {
        app.key(script_key(ch));
        after_key(&mut app, Pace::Slow, ch);
    }
    app.settle();
    assert_eq!(app.screen(), "boyù");
    app.key(Key::Backspace);
    // The whole encoded letter must be gone on the press, not after release.
    assert_eq!(app.screen(), "bo");
    app.settle();
    assert_eq!(app.screen(), "bo");
    app.key(script_key('n'));
    after_key(&mut app, Pace::Slow, 'n');
    app.settle();
    assert_eq!(app.screen(), "bon");
}

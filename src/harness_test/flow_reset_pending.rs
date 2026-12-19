// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Keys that arrive before Flow's parked state settles, then end the word.
//!
//! Enter and Tab end a word through the engine's reset path. A Flow
//! Backspace correction still waiting for its delay and a per-key batch
//! still parked must both survive that reset without vanishing or landing
//! twice.

use super::*;

/// One script with no tick between keys: every key arrives inside the
/// park window, the way a fast typist reaches Enter or Tab.
fn fast_screen(
    method: Method,
    mode: Mode,
    client: Client,
    tone: BackspaceToneConfig,
    script: &str,
) -> String {
    let mut app = new_app_method(method, mode, client, tone, false);
    for c in script.chars() {
        app.key(script_key(c));
        after_key(&mut app, Pace::Fast, c);
    }
    app.settle();
    app.screen()
}

/// A Flow Backspace that restored a mark queues the rewrite for its delay.
/// Enter, Tab and Delete end the word before that delay ends; the queued
/// mark must land before the key reaches the application.
#[test]
fn a_flow_reset_keeps_the_pending_backspace_restore() {
    for client in [Client::Direct, Client::Relay] {
        for (tone, want) in [
            (BackspaceToneConfig::WholeChar, "chao"),
            (BackspaceToneConfig::WholeCharRestore, "chào"),
            (BackspaceToneConfig::ToneFirst, "chào"),
            (BackspaceToneConfig::UnikeyWalk, "chào"),
        ] {
            for (key, suffix) in [('\n', "\n"), ('\t', "\t"), ('\u{7f}', "")] {
                let script = format!("chaoff\u{8}{key}");
                let expected = format!("{want}{suffix}");
                assert_eq!(
                    fast_screen(Method::Telex, Mode::Flow, client, tone, &script),
                    expected,
                    "{script:?} in Flow on {client:?} with {tone:?}"
                );
            }
        }
    }
}

/// Enter and Tab end a Flow word while its per-key batch is still parked.
/// The reset must not commit the word twice, and a word with no rewrite at
/// all must still keep its parked text.
#[test]
fn a_flow_reset_does_not_double_a_parked_word() {
    for client in [Client::Direct, Client::Relay] {
        for method in [Method::Viqr, Method::TelexVniViqr] {
            for (key, suffix) in [('\n', "\n"), ('\t', "\t")] {
                let script = format!("a.m.{key}");
                let expected = format!("a.m.{suffix}");
                assert_eq!(
                    fast_screen(
                        method,
                        Mode::Flow,
                        client,
                        BackspaceToneConfig::WholeCharRestore,
                        &script
                    ),
                    expected,
                    "{script:?} in {method:?} in Flow on {client:?}"
                );
            }
        }
        for (script, expected) in [
            ("tues\n", "tues\n"),
            ("yes\n", "yes\n"),
            ("died\n", "died\n"),
            ("lists\n", "lists\n"),
            ("dduo\n", "dduo\n"),
            ("chao\n", "chao\n"),
            ("chaof\n", "chào\n"),
            ("hello\n", "hello\n"),
            ("tieengs\n", "tiếng\n"),
        ] {
            assert_eq!(
                fast_screen(
                    Method::Telex,
                    Mode::Flow,
                    client,
                    BackspaceToneConfig::WholeCharRestore,
                    script
                ),
                expected,
                "{script:?} in Telex in Flow on {client:?}"
            );
        }
    }
}

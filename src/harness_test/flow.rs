//! Flow transport bugs: parked batches, raw takeback, legacy charsets, held keys, repeats and reset.

pub(super) use super::*;

// flow atomic first word
mod flow_atomic_first_word {
    //! flow atomic first word regression tests.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    //! Flow's first word before the first surrounding report arrives.
    //!
    //! A Chrome client starts the focus session without a report, so the engine
    //! must not reject the atomic route for the whole word before a report has
    //! had a chance to prove the client holds our text. Once the first key's
    //! report describes the word, a mark key must take the protocol route.

    use super::*;

    fn chrome_flow_app(report_wait: bool) -> App {
        let mut app = new_app_method(
            Method::Telex,
            Mode::Flow,
            Client::Direct,
            BackspaceToneConfig::WholeCharRestore,
            false,
        );
        app.e.set_client(Some("wayland:google-chrome".into()));
        let _ = app.e.apply_config(&Config {
            method: crate::config::MethodConfig::Telex,
            mode: crate::config::ModeConfig::Flow,
            experimental_features: true,
            flow_atomic_rewrite: true,
            flow_report_wait: report_wait,
            ..Config::default()
        });
        app
    }

    #[test]
    fn flow_first_word_uses_the_protocol_route_after_the_report() {
        for report_wait in [false, true] {
            let mut app = chrome_flow_app(report_wait);
            // The first key arrives before any report: no report yet is not a
            // verdict that this word must use injected Backspaces.
            app.key(script_key('a'));
            after_key(&mut app, Pace::Slow, 'a');
            assert_eq!(app.screen(), "a", "report_wait={report_wait}");

            // The report now proves the client holds `a`; the second key rewrites
            // the same first word to `â` and must use the protocol route.
            app.key(script_key('a'));
            assert!(
                app.e.per_key_park.is_none(),
                "first word parked a commit for injected Backspaces (report_wait={report_wait})"
            );
            after_key(&mut app, Pace::Slow, 'a');
            assert_eq!(app.screen(), "â", "report_wait={report_wait}");
        }
    }
}

// flow backspace legacy model
mod flow_backspace_legacy_model {
    //! flow backspace legacy model regression tests.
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
}

// flow backspace legacy retrack
mod flow_backspace_legacy_retrack {
    //! flow backspace legacy retrack regression tests.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    //! Flow Backspace on a legacy charset re-tracks the decoded word, not the
    //! encoded bytes as raw keys.
    //!
    //! With Telex and NFD, `bats` Backspace `e` gives `base` in Preedit,
    //! Surrounding and Forward Backspace but `báe` (`ba\u{301}e`) in Flow: the
    //! Backspace re-tracked the encoded screen text as if it were raw keys.
    //! Run: cargo test --lib harness_test::flow_backspace_legacy_retrack

    use super::*;
    use crate::config::CharsetConfig;

    fn typed(mode: Mode, charset: CharsetConfig, script: &str) -> String {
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
            charset,
            backspace_tone: BackspaceToneConfig::WholeChar,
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
    fn a_flow_backspace_on_a_legacy_screen_keeps_the_next_key_raw_restored() {
        use CharsetConfig as C;
        for mode in MODES {
            for charset in [
                C::Nfd,
                C::Tcvn3,
                C::Vni,
                C::Viqr,
                C::Viscii,
                C::Vps,
                C::Cp1258,
            ] {
                assert_eq!(
                    typed(mode, charset, "bats\u{8}e"),
                    "base",
                    "{charset:?} {mode:?}"
                );
                assert_eq!(
                    typed(mode, charset, "bats\u{8}e "),
                    "base ",
                    "{charset:?} {mode:?} word end"
                );
            }
        }
    }
}

// flow key right after backspace
mod flow_key_right_after_backspace {
    //! flow key right after backspace regression tests.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    //! A Backspace that arrives while a Flow batch is parked.
    //!
    //! See held_keys for the model: the server holds a key while one of the
    //! engine's batches is parked and replays the held keys back to back, so the
    //! Backspace reaches the engine with a letter still parked.

    use super::held_keys::*;

    /// Right today: a pass of the main loop before the Backspace, and a
    /// Vietnamese word in every placement.
    #[test]
    fn a_backspace_after_a_pass_deletes_the_last_letter() {
        assert_eq!(flow_screen("t|u|e|s|\u{8}|\n"), "tue\n");
        assert_eq!(flow_screen("c|h|a|o|\u{8} "), "cha ");
        assert_eq!(flow_screen("chao\u{8} "), "cha ");
    }

    /// The letter parked when the press arrives lands first, so the press deletes
    /// the letter on screen and not one before it.
    #[test]
    fn a_backspace_replayed_after_its_letter_deletes_that_letter() {
        for (script, want) in [
            ("t|ue|s\u{8}|\n", "tue\n"),
            ("tues\u{8}\n", "tue\n"),
            ("t|ues\u{8}\n", "tue\n"),
            ("t|u|es\u{8}\n", "tue\n"),
            ("t|ue|s\u{8}\u{8}|\n", "tu\n"),
        ] {
            assert_eq!(flow_screen(script), want, "{script:?}");
        }
    }
}

// flow loses text when keys arrive close
mod flow_loses_text_when_keys_arrive_close {
    //! flow loses text when keys arrive close regression tests.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    //! Keys at a word end arriving inside the park window, in Flow.
    //!
    //! See held_keys for the model. A terminator typed before the delay after the
    //! last letter has passed waits, and the key after it waits with it, so the two
    //! reach the engine back to back.

    use super::held_keys::*;

    /// Right today: every key gets its own pass of the main loop.
    #[test]
    fn a_word_lands_when_every_key_gets_its_own_pass() {
        assert_eq!(flow_screen("c|h|a|o|. "), "chao. ");
        assert_eq!(flow_screen("h|e|l|l|o|. "), "hello. ");
    }

    /// The word already on screen stays there when its terminator and the key
    /// after it arrive inside the same window.
    #[test]
    fn a_word_survives_the_keys_that_end_it() {
        for (script, want) in [
            ("c|h|a|o. ", "chao. "),
            ("chao|. ", "chao. "),
            ("hello|. ", "hello. "),
            ("xin chao. ", "xin chao. "),
            ("ch|ao|. ", "chao. "),
            ("e|.g|. ", "e.g. "),
            ("chao, ", "chao, "),
        ] {
            assert_eq!(flow_screen(script), want, "{script:?}");
        }
    }

    /// A burst that holds two finished words keeps both: a digit- or
    /// punctuation-terminated word and the word after it arriving inside the same
    /// park window. The parked text before the second word was dropped when its
    /// terminator landed, so `a1a1` came out `a1`.
    #[test]
    fn a_burst_keeps_a_parked_prefix_before_the_next_word() {
        for (script, want) in [
            ("a1a1", "a1a1"),
            ("b1a1", "b1a1"),
            ("a.a1", "a.a1"),
            ("a1b1", "a1b1"),
            ("a1a.", "a1a."),
            ("a1a ", "a1a "),
        ] {
            assert_eq!(flow_screen(script), want, "{script:?}");
        }
    }

    /// A bare digit terminator typed after a landed digit keeps the first digit:
    /// `44z4z` in one burst came out `4z4z`. The second digit starts a fresh
    /// tracked region over the landed first one, and the parked insert before
    /// the next word lost it.
    #[test]
    fn a_burst_keeps_a_digit_landed_before_a_bare_terminator() {
        for (script, want) in [("44z4z", "44z4z"), ("44z4z ", "44z4z "), ("74z4z", "74z4z")] {
            assert_eq!(flow_screen(script), want, "{script:?}");
        }
    }
}

// flow raw takeback
mod flow_raw_takeback {
    //! flow raw takeback regression tests.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    //! Flow with "Xóa & nhả phím" (whole-char, follow_style off) must not
    //! recompose a raw-restored word on Backspace: `4` `2` Backspace keeps `4`,
    //! not `ô`.

    use super::*;
    use crate::config::*;

    #[test]
    fn backspace_on_a_raw_restored_word_does_not_take_a_digit_as_a_tone_key() {
        let cfg = Config {
            method: method_config(Method::MsLayout),
            backspace_tone: BackspaceToneConfig::WholeChar,
            backspace_tone_follow_style: false,
            ..Config::default()
        };
        for pace in [Pace::Slow, Pace::Steady, Pace::Fast] {
            for (script, want) in [("42\u{8}", "4"), ("34\u{8}7", "37")] {
                for mode in MODES {
                    let mut app = new_app_method(
                        Method::MsLayout,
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
}

// flow reset pending
mod flow_reset_pending {
    //! flow reset pending regression tests.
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
}

// flow unikey shape backspace
mod flow_unikey_shape_backspace {
    //! flow unikey shape backspace regression tests.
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
}

// held keys
mod held_keys {
    //! held keys regression tests.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    //! The server's key hold, for the audit tests that need it.
    //!
    //! The harness hands every key to the engine at once. The server does not:
    //! while one of the engine's batches is parked it holds every key event
    //! (`holds_keystroke`, src/server/mod.rs) and replays the held keys back to
    //! back inside one pass of its main loop (`replay_buffered_keys`), with no
    //! client report able to arrive between two of them. A finding that depends on
    //! that order is only reproduced with this model in place.

    use super::*;

    /// The keys that wait while one of the engine's batches is parked, as the
    /// server's own buffer holds them (BurstBuffer, src/server/mod.rs).
    pub(super) type Held = Vec<Key>;

    /// One key event under the server's hold: while one of the engine's batches is
    /// parked, or keys already wait, the key waits too.
    pub(super) fn press(app: &mut App, held: &mut Held, key: Key) {
        if app.e.has_deferred() || !held.is_empty() {
            held.push(key);
        } else {
            app.key(key);
        }
    }

    /// App::key without the client report at the end: the server replays the keys
    /// it held back to back inside one pass of its main loop.
    fn replay_key(app: &mut App, key: Key) {
        app.log.clear();
        match key {
            Key::Char(c) => {
                let actions = app.e.process_char(c);
                let forwarded = actions.contains(&Action::Forward);
                app.emit(&actions);
                if forwarded {
                    app.insert(&c.to_string());
                }
            }
            Key::Backspace => {
                match app.e.backspace() {
                    Some(actions) => {
                        let forwarded = actions.contains(&Action::Forward);
                        app.emit(&actions);
                        if forwarded {
                            app.backspaces(1);
                        }
                    }
                    None => app.backspaces(1),
                }
                app.e.note_backspace_released();
            }
            key => {
                if !app.e.pending_echoes() {
                    for text in app.e.flush_deferred() {
                        app.insert(&text);
                    }
                }
                let actions = app.e.reset();
                app.emit(&actions);
                match key {
                    Key::Enter => app.insert("\n"),
                    Key::Tab => app.insert("\t"),
                    Key::Left => app.cursor = app.cursor.saturating_sub(1),
                    Key::Right => app.cursor = (app.cursor + 1).min(app.buf.len()),
                    Key::Home => app.cursor = 0,
                    Key::Delete if app.cursor < app.buf.len() => {
                        app.buf.remove(app.cursor);
                    }
                    _ => {}
                }
            }
        }
        app.e.note_key_released();
    }

    /// One pass of the main loop: what is parked lands, then the keys that waited
    /// replay back to back.
    pub(super) fn pass(app: &mut App, held: &mut Held) {
        app.settle();
        for key in held.drain(..) {
            replay_key(app, key);
        }
        // The client reports once the whole burst has landed.
        if app.e.per_key_park.is_none() && !app.e.has_deferred() {
            app.report();
        }
    }

    /// One script on Flow, Telex and a direct client. `|` is a pass of the main
    /// loop: two keys with none between them arrive inside the same window.
    pub(super) fn flow_screen(script: &str) -> String {
        let mut app = new_app_method(
            Method::Telex,
            Mode::Flow,
            Client::Direct,
            BackspaceToneConfig::WholeChar,
            false,
        );
        let mut held = Held::new();
        for c in script.chars() {
            if c == '|' {
                pass(&mut app, &mut held);
                continue;
            }
            press(&mut app, &mut held, script_key(c));
            if c == ' ' {
                pass(&mut app, &mut held);
            }
        }
        for _ in 0..8 {
            pass(&mut app, &mut held);
        }
        app.settle();
        app.screen()
    }
}

// keep repeats flow
mod keep_repeats_flow {
    //! keep repeats flow regression tests.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    //! "Giữ phím lặp như bàn phím thường" during a real Flow hold: off keeps
    //! the old composed/rewrite behavior, on streams raw letters with no rewrite.

    use super::*;

    fn app(keep_repeats_raw: bool) -> App {
        let method = Method::Telex;
        let mode = Mode::Flow;
        let mut e = Engine::new(method, mode);
        e.apply_config(&Config {
            method: method_config(method),
            mode: mode.into(),
            backspace_tone: BackspaceToneConfig::WholeCharRestore,
            keep_repeats_raw,
            ..Config::default()
        });
        e.set_client(Some("gtk4-im:test".into()));
        e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
        e.set_uinput_available(true);
        App {
            e,
            buf: Vec::new(),
            cursor: 0,
            preedit: String::new(),
            dropped: 0,
            stuck: false,
            swallow: false,
            log: Vec::new(),
            rewrites: Vec::new(),
            swallowed: 0,
        }
    }

    /// One press, then repeats with no release in between: a held `o`.
    fn hold(keep_repeats_raw: bool, repeats: usize) -> App {
        let mut app = app(keep_repeats_raw);
        // A release from the key before the hold proves the client reports them.
        app.e.note_key_released();
        app.key_held(Key::Char('o'));
        app.settle();
        for _ in 1..repeats {
            std::thread::sleep(Duration::from_millis(30));
            app.key_held(Key::Char('o'));
            app.settle();
        }
        std::thread::sleep(Duration::from_millis(40));
        let _ = app.e.note_key_released();
        app.report();
        app
    }

    /// A deliberate press: key down, then the finger comes up after ~40 ms.
    fn press_released(app: &mut App, c: char) {
        app.key_held(Key::Char(c));
        app.settle();
        std::thread::sleep(Duration::from_millis(40));
        let actions = app.e.note_key_released();
        app.emit(&actions);
        app.settle();
        app.report();
    }

    #[test]
    fn a_flow_hold_uses_the_switch_off_and_on() {
        let on = hold(true, 4);
        let off = hold(false, 4);
        assert_eq!(on.screen(), "oooo", "on streams every held letter raw");
        assert_eq!(
            off.screen(),
            "ooo",
            "off keeps Flow's old composition and rewrite"
        );
        assert_ne!(off.screen(), on.screen(), "off and on must differ");
        assert!(
            on.rewrites.is_empty(),
            "on fires no rewrite: {:?}",
            on.rewrites
        );
    }

    #[test]
    fn a_flow_hold_released_resumes_normal_typing() {
        let mut app = hold(true, 4);
        press_released(&mut app, ' ');
        press_released(&mut app, 'a');
        press_released(&mut app, 'a');
        assert_eq!(
            app.screen(),
            "oooo â",
            "after the hold a deliberate double composes"
        );
    }

    #[test]
    fn a_deferred_double_does_not_flash_the_raw_pair_before_the_release() {
        let mut app = new_app_method(
            Method::Telex,
            Mode::Flow,
            Client::Direct,
            BackspaceToneConfig::WholeCharRestore,
            false,
        );
        app.e.apply_config(&Config {
            method: method_config(Method::Telex),
            mode: Mode::Flow.into(),
            backspace_tone: BackspaceToneConfig::WholeCharRestore,
            keep_repeats_raw: true,
            flow_atomic_rewrite: false,
            ..Config::default()
        });
        let actions = app.e.note_human_key_released();
        app.emit(&actions);
        app.key_held(Key::Char('e'));
        app.settle();
        let actions = app.e.note_human_key_released();
        app.emit(&actions);
        app.settle();
        app.key_held(Key::Char('e'));
        app.settle();
        assert_eq!(
            app.screen(),
            "e",
            "no raw ee frame while the second key is down"
        );
        let actions = app.e.note_human_key_released();
        app.emit(&actions);
        app.settle();
        assert_eq!(app.screen(), "ê");
    }
}

// flow backspace after an undone mark
mod flow_backspace_after_an_undone_mark {
    //! A Backspace that drops a pending tone correction must leave the
    //! word-end rewrite counting the characters the screen really holds.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    use super::*;

    fn screen(pace: Pace, script: &str) -> String {
        let mut app = new_app(
            Mode::Flow,
            Client::Direct,
            BackspaceToneConfig::WholeCharRestore,
        );
        for c in script.chars() {
            app.key(script_key(c));
            after_key(&mut app, pace, c);
        }
        app.settle();
        app.screen()
    }

    #[test]
    fn fast_backspaces_after_an_undone_mark_agree_with_slow() {
        // `huongwrw` ends on an undone horn, so each Backspace owns a tone
        // correction. At a fast pace the next Backspace drops that correction
        // and the screen keeps the raw keys, which are longer than the word
        // the wrapper recomposed: the word end must measure the screen, not
        // the composition, or it deletes three characters of five and leaves
        // `hu` in front of the word.
        for (script, want) in [
            ("huongwrw\u{8}\u{8}\u{8} ", "hưở "),
            ("huongwrw\u{8}\u{8} ", "hưởn "),
            ("huongwrw\u{8} ", "hưởng "),
            ("nuowcsw\u{8} ", "nước "),
        ] {
            assert_eq!(screen(Pace::Slow, script), want, "slow {script:?}");
            assert_eq!(screen(Pace::Fast, script), want, "fast {script:?}");
        }
    }
}

// flow fast tone model backspace
mod flow_fast_tone_model_backspace {
    //! Fast typing with the two step-back Backspace models must agree with slow
    //! typing and the inline modes: `aos` Backspace Backspace space leaves `a `,
    //! not ` `.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    use super::*;

    fn screen(mode: Mode, tone: BackspaceToneConfig, pace: Pace, script: &str) -> String {
        let mut app = new_app_method(Method::Telex, mode, Client::Direct, tone, false);
        for c in script.chars() {
            app.key(script_key(c));
            after_key(&mut app, pace, c);
        }
        app.settle();
        app.screen()
    }

    #[test]
    fn fast_flow_backspace_matches_slow_for_tone_first_and_unikey_walk() {
        for tone in [
            BackspaceToneConfig::ToneFirst,
            BackspaceToneConfig::UnikeyWalk,
        ] {
            for mode in MODES {
                for (script, want) in [
                    ("aos\u{8}\u{8} ", "a "),
                    ("aos\u{8}\u{8}", "a"),
                    ("air\u{8}\u{8} ", "a "),
                    ("amr\u{8}\u{8} ", "a "),
                    ("anj\u{8}\u{8} ", "a "),
                    ("ats\u{8}\u{8} ", "a "),
                    ("ayf\u{8}\u{8} ", "a "),
                    ("bax\u{8}\u{8} ", "b "),
                ] {
                    assert_eq!(
                        screen(mode, tone, Pace::Slow, script),
                        want,
                        "slow {tone:?} {mode:?} {script:?}"
                    );
                    assert_eq!(
                        screen(mode, tone, Pace::Fast, script),
                        want,
                        "fast {tone:?} {mode:?} {script:?}"
                    );
                }
            }
        }
    }
}

// flow backspace after punctuation
mod flow_backspace_after_punctuation {
    //! A single-letter word after punctuation must keep the text before the
    //! punctuation when Backspace pops it under the step-back models.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    use super::*;

    fn screen(mode: Mode, tone: BackspaceToneConfig, pace: Pace, script: &str) -> String {
        let mut app = new_app_method(Method::Telex, mode, Client::Direct, tone, false);
        for c in script.chars() {
            app.key(script_key(c));
            after_key(&mut app, pace, c);
        }
        app.settle();
        app.screen()
    }

    #[test]
    fn fast_flow_backspace_keeps_the_punctuation_prefix() {
        for tone in [
            BackspaceToneConfig::ToneFirst,
            BackspaceToneConfig::UnikeyWalk,
        ] {
            for mode in MODES {
                for (script, want) in [
                    ("a;b\u{8}", "a;"),
                    ("ab;c\u{8}", "ab;"),
                    ("a;b\u{8} ", "a; "),
                ] {
                    assert_eq!(
                        screen(mode, tone, Pace::Slow, script),
                        want,
                        "slow {tone:?} {mode:?} {script:?}"
                    );
                    assert_eq!(
                        screen(mode, tone, Pace::Fast, script),
                        want,
                        "fast {tone:?} {mode:?} {script:?}"
                    );
                }
            }
        }
    }
}

// flow tone backspace after space
mod flow_tone_backspace_after_space {
    //! A held Flow burst must keep the space before a tone strip on a word
    //! after it, like the same keys with a main-loop pass between them.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    use super::held_keys::*;
    use super::*;

    fn held_screen(tone: BackspaceToneConfig, script: &str) -> String {
        let mut app = new_app_method(Method::Telex, Mode::Flow, Client::Direct, tone, false);
        let mut held = Held::new();
        for c in script.chars() {
            if c == '|' {
                pass(&mut app, &mut held);
                continue;
            }
            press(&mut app, &mut held, script_key(c));
            if c == ' ' {
                pass(&mut app, &mut held);
            }
        }
        for _ in 0..8 {
            pass(&mut app, &mut held);
        }
        app.settle();
        app.screen()
    }

    #[test]
    fn tone_backspace_after_space_keeps_the_space_in_a_burst() {
        for tone in [
            BackspaceToneConfig::ToneFirst,
            BackspaceToneConfig::UnikeyWalk,
        ] {
            for (script, spaced, want) in [
                ("h as\u{8}", "h| |a|s|\u{8}", "h a"),
                ("h as\u{8}nd", "h| |a|s|\u{8}|n|d", "h and"),
                ("toi as\u{8}nd", "t|o|i| |a|s|\u{8}|n|d", "toi and"),
                ("h as\u{8} ", "h| |a|s|\u{8}| ", "h a "),
            ] {
                assert_eq!(held_screen(tone, spaced), want, "{tone:?} {spaced:?}");
                assert_eq!(held_screen(tone, script), want, "{tone:?} {script:?}");
            }
        }
    }
}

// flow reverted mark after prefix
mod flow_reverted_mark_after_prefix {
    //! A held Flow burst over a bracket-reverted mark must restore the mark
    //! and keep the earlier punctuation and prefix, like a pass between keys.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    use super::held_keys::*;
    use super::*;

    fn held_screen(script: &str) -> String {
        let mut app = new_app_method(
            Method::Telex2,
            Mode::Flow,
            Client::Direct,
            BackspaceToneConfig::WholeCharRestore,
            false,
        );
        let mut held = Held::new();
        for c in script.chars() {
            if c == '|' {
                pass(&mut app, &mut held);
                continue;
            }
            press(&mut app, &mut held, script_key(c));
            if c == ' ' {
                pass(&mut app, &mut held);
            }
        }
        for _ in 0..8 {
            pass(&mut app, &mut held);
        }
        app.settle();
        app.screen()
    }

    #[test]
    fn reverted_bracket_mark_keeps_the_prefix_in_a_burst() {
        for (script, spaced, want) in [
            ("l.wsr]\u{8}", "l|.|w|s|r|]|\u{8}", "l.ử"),
            ("l.wsr}\u{8}", "l|.|w|s|r|}|\u{8}", "l.ử"),
            ("l.wsr]\u{8}\u{8}", "l|.|w|s|r|]|\u{8}|\u{8}", "l."),
        ] {
            assert_eq!(held_screen(spaced), want, "{spaced:?}");
            assert_eq!(held_screen(script), want, "{script:?}");
        }
    }
}

// flow legacy charset burst
mod flow_legacy_charset_burst {
    //! A held Flow burst on a legacy charset must keep the text before
    //! punctuation instead of replacing it with the word after it.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    use super::held_keys::*;
    use super::*;
    use crate::config::{CharsetConfig, Config};

    fn held_screen(charset: CharsetConfig, script: &str) -> String {
        let cfg = Config {
            method: method_config(Method::Telex),
            mode: Mode::Flow.into(),
            charset,
            ..Config::default()
        };
        let mut app = new_app_method(
            Method::Telex,
            Mode::Flow,
            Client::Direct,
            cfg.backspace_tone,
            !cfg.backspace_tone_follow_style,
        );
        app.e.apply_config(&cfg);
        let mut held = Held::new();
        for c in script.chars() {
            if c == '|' {
                pass(&mut app, &mut held);
                continue;
            }
            press(&mut app, &mut held, script_key(c));
            if c == ' ' {
                pass(&mut app, &mut held);
            }
        }
        for _ in 0..8 {
            pass(&mut app, &mut held);
        }
        app.settle();
        app.screen()
    }

    #[test]
    fn legacy_charset_keeps_the_prefix_in_a_held_flow_burst() {
        for charset in [CharsetConfig::Tcvn3, CharsetConfig::Vni] {
            for (script, spaced, want) in [
                ("a.b", "a|.|b", "a.b"),
                ("ab.cd", "a|b|.|c|d", "ab.cd"),
                ("a,b", "a|,|b", "a,b"),
                ("a.b\u{8}", "a|.|b|\u{8}", "a."),
                ("a.b ", "a|.|b| ", "a.b "),
            ] {
                assert_eq!(held_screen(charset, spaced), want, "{charset:?} {spaced:?}");
                assert_eq!(held_screen(charset, script), want, "{charset:?} {script:?}");
            }
        }
    }
}

// flow tone model after prefix
mod flow_tone_model_after_prefix {
    //! A held Flow burst must keep the prefix before punctuation when a
    //! Backspace strips the tone of the word after it.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    use super::held_keys::*;
    use super::*;

    fn held_screen(tone: BackspaceToneConfig, script: &str) -> String {
        let mut app = new_app_method(Method::Telex, Mode::Flow, Client::Direct, tone, false);
        let mut held = Held::new();
        for c in script.chars() {
            if c == '|' {
                pass(&mut app, &mut held);
                continue;
            }
            press(&mut app, &mut held, script_key(c));
            if c == ' ' {
                pass(&mut app, &mut held);
            }
        }
        for _ in 0..8 {
            pass(&mut app, &mut held);
        }
        app.settle();
        app.screen()
    }

    #[test]
    fn tone_backspace_after_prefix_keeps_the_prefix_in_a_burst() {
        for tone in [
            BackspaceToneConfig::ToneFirst,
            BackspaceToneConfig::UnikeyWalk,
        ] {
            for (script, spaced, want) in [
                ("a'ys\u{8}", "a|'|y|s|\u{8}", "a'y"),
                ("a'yr\u{8}", "a|'|y|r|\u{8}", "a'y"),
                ("a'ys\u{8} ", "a|'|y|s|\u{8}| ", "a'y "),
            ] {
                assert_eq!(held_screen(tone, spaced), want, "{tone:?} {spaced:?}");
                assert_eq!(held_screen(tone, script), want, "{tone:?} {script:?}");
            }
        }
    }
}

// flow takeback after prefix
mod flow_takeback_after_prefix {
    //! A held Flow burst under "Khôi phục phím" must keep the prefix before
    //! punctuation when Backspace takes the tone key back.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    use super::held_keys::*;
    use super::*;

    fn held_screen(script: &str) -> String {
        let mut app = new_app_method(
            Method::Telex,
            Mode::Flow,
            Client::Direct,
            BackspaceToneConfig::WholeCharRestore,
            true,
        );
        let mut held = Held::new();
        for c in script.chars() {
            if c == '|' {
                pass(&mut app, &mut held);
                continue;
            }
            press(&mut app, &mut held, script_key(c));
            if c == ' ' {
                pass(&mut app, &mut held);
            }
        }
        for _ in 0..8 {
            pass(&mut app, &mut held);
        }
        app.settle();
        app.screen()
    }

    #[test]
    fn takeback_after_prefix_keeps_the_prefix_in_a_burst() {
        for (script, spaced, want) in [
            ("a'ys\u{8}", "a|'|y|s|\u{8}", "a'y"),
            ("a'yrs\u{8}", "a|'|y|r|s|\u{8}", "a'ỷ"),
            ("a'yrsnf\u{8}", "a|'|y|r|s|n|f|\u{8}", "a'ýn"),
        ] {
            assert_eq!(held_screen(spaced), want, "{spaced:?}");
            assert_eq!(held_screen(script), want, "{script:?}");
        }
    }
}

// flow non-unicode raw revert prefix
mod flow_non_unicode_revert_prefix {
    //! A held Flow burst on a non-Unicode charset must keep the prefix before
    //! punctuation when a word reverts to its raw keys.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    use super::held_keys::*;
    use super::*;
    use crate::config::{CharsetConfig, Config};

    fn held_screen(method: Method, charset: CharsetConfig, script: &str) -> String {
        let cfg = Config {
            method: method_config(method),
            mode: Mode::Flow.into(),
            charset,
            ..Config::default()
        };
        let mut app = new_app_method(
            method,
            Mode::Flow,
            Client::Direct,
            cfg.backspace_tone,
            !cfg.backspace_tone_follow_style,
        );
        app.e.apply_config(&cfg);
        let mut held = Held::new();
        for c in script.chars() {
            if c == '|' {
                pass(&mut app, &mut held);
                continue;
            }
            press(&mut app, &mut held, script_key(c));
            if c == ' ' {
                pass(&mut app, &mut held);
            }
        }
        for _ in 0..8 {
            pass(&mut app, &mut held);
        }
        app.settle();
        app.screen()
    }

    #[test]
    fn raw_revert_keeps_the_prefix_in_a_held_flow_burst() {
        let charset = CharsetConfig::Tcvn3;
        for (method, script, spaced, want) in [
            (Method::MsLayout, "k?!tjc", "k|?|!|t|j|c", "k?!tjc"),
            (Method::Telex, "a?irsrln", "a|?|i|r|s|r|l|n", "a?irln"),
        ] {
            assert_eq!(
                held_screen(method, charset, spaced),
                want,
                "{method:?} {charset:?} {spaced:?}"
            );
            assert_eq!(
                held_screen(method, charset, script),
                want,
                "{method:?} {charset:?} {script:?}"
            );
        }
    }
}

// flow mixed digit restore
mod flow_mixed_digit_restore {
    //! A mixed digit and letter burst restores the non-Vietnamese word at a
    //! fast Flow pace like every other mode and slow Flow.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    use super::*;

    #[test]
    fn a_mixed_digit_and_letter_burst_agrees_in_every_mode() {
        for mode in MODES {
            for pace in [Pace::Slow, Pace::Fast] {
                for (script, want) in [
                    ("1ixo2pore ", "1ixo2pore "),
                    ("2pore ", "2pore "),
                    ("a2pore ", "a2pore "),
                ] {
                    let mut app = new_app_method(
                        Method::Telex,
                        mode,
                        Client::Direct,
                        BackspaceToneConfig::WholeCharRestore,
                        false,
                    );
                    for c in script.chars() {
                        app.key(script_key(c));
                        after_key(&mut app, pace, c);
                    }
                    app.settle();
                    assert_eq!(app.screen(), want, "{mode:?} {pace:?} {script:?}");
                }
            }
        }
    }
}

// flow undone mark after prefix burst
mod flow_undone_mark_after_prefix_burst {
    //! Fast Flow Backspace after an undone mark following punctuation keeps
    //! the prefix, like the same keys at a slow pace.
    use super::*;

    fn screen(pace: Pace, script: &str) -> String {
        let mut app = new_app_method(
            Method::Telex,
            Mode::Flow,
            Client::Direct,
            BackspaceToneConfig::WholeCharRestore,
            false,
        );
        for c in script.chars() {
            app.key(script_key(c));
            after_key(&mut app, pace, c);
        }
        app.settle();
        app.screen()
    }

    #[test]
    fn undone_mark_backspace_keeps_the_prefix_at_fast_pace() {
        for script in [
            "l.huww\u{8}",
            "l.huww\u{8} ",
            "l.huongwrw\u{8}\u{8}\u{8} ",
            "l.chaofe\u{8}",
        ] {
            assert_eq!(
                screen(Pace::Fast, script),
                screen(Pace::Slow, script),
                "{script:?}"
            );
        }
    }
}

// flow edit after backspace
mod flow_edit_after_backspace {
    //! An editing key arriving after a Flow Backspace left a landed prefix
    //! and a parked word must not commit that word a second time.
    use super::*;

    fn screen(pace: Pace, script: &str) -> String {
        let mut app = new_app_method(
            Method::Telex,
            Mode::Flow,
            Client::Direct,
            BackspaceToneConfig::WholeCharRestore,
            false,
        );
        for c in script.chars() {
            app.key(script_key(c));
            after_key(&mut app, pace, c);
        }
        app.settle();
        app.screen()
    }

    #[test]
    fn an_editing_key_after_backspace_keeps_the_flow_word_once() {
        for (script, want) in [
            ("ab\u{8}c<", "ac"),
            ("ab\u{8}c\t", "ac\t"),
            ("ab\u{8}c\n", "ac\n"),
        ] {
            assert_eq!(screen(Pace::Fast, script), want, "{script:?}");
            assert_eq!(screen(Pace::Slow, script), want, "{script:?}");
        }
    }
}

// flow folded restore
mod flow_folded_restore {
    //! A Flow Backspace restore that is still waiting when the next key
    //! arrives must not lose the tone when another Backspace follows fast.
    use super::*;

    fn screen(pace: Pace, script: &str) -> String {
        let mut app = new_app_method(
            Method::Telex,
            Mode::Flow,
            Client::Direct,
            BackspaceToneConfig::WholeCharRestore,
            false,
        );
        for c in script.chars() {
            app.key(script_key(c));
            after_key(&mut app, pace, c);
        }
        app.settle();
        app.screen()
    }

    #[test]
    fn a_quick_next_key_after_backspace_keeps_the_restored_tone() {
        for script in ["axd\u{8}d\u{8}", "axd\u{8}d\u{8} "] {
            assert_eq!(
                screen(Pace::Fast, script),
                screen(Pace::Slow, script),
                "{script:?}"
            );
        }
        assert_eq!(screen(Pace::Fast, "axd\u{8}d\u{8}"), "ã");
    }

    #[test]
    fn a_quick_restore_after_a_prefix_keeps_the_prefix() {
        assert_eq!(screen(Pace::Fast, "n:axd\u{8}d\u{8}"), "n:ã");
        assert_eq!(
            screen(Pace::Fast, "n:axd\u{8}d\u{8}"),
            screen(Pace::Slow, "n:axd\u{8}d\u{8}")
        );
    }
}

// flow deferred fix prefix
mod flow_deferred_fix_prefix {
    //! A ToneFirst Flow Backspace correction that waits for the key release
    //! must keep text that sits before the current word.
    use super::*;
    use crate::config::BackspaceToneConfig;

    fn screen(pace: Pace, script: &str) -> String {
        let mut app = new_app_method(
            Method::Telex,
            Mode::Flow,
            Client::Direct,
            BackspaceToneConfig::ToneFirst,
            false,
        );
        for c in script.chars() {
            app.key(script_key(c));
            after_key(&mut app, pace, c);
        }
        app.settle();
        app.screen()
    }

    #[test]
    fn a_deferred_tone_fix_keeps_the_prefix() {
        assert_eq!(screen(Pace::Fast, "t7mefg\u{8}"), "t7mè");
        assert_eq!(
            screen(Pace::Fast, "t7mefg\u{8}"),
            screen(Pace::Slow, "t7mefg\u{8}")
        );
    }
}

// flow reopen after digit
mod flow_reopen_after_digit {
    //! Erasing a word and the space before it must bring back the token
    //! directly before that space, not an earlier word remembered in Flow.
    use super::*;
    use crate::config::BackspaceToneConfig;

    fn screen(pace: Pace, script: &str) -> String {
        let mut app = new_app_method(
            Method::Telex,
            Mode::Flow,
            Client::Direct,
            BackspaceToneConfig::WholeChar,
            false,
        );
        for c in script.chars() {
            app.key(script_key(c));
            after_key(&mut app, pace, c);
        }
        app.settle();
        app.screen()
    }

    #[test]
    fn a_space_after_reopening_a_digit_word_keeps_the_digit_word() {
        for pace in [Pace::Slow, Pace::Fast] {
            assert_eq!(screen(pace, "a 9 f\u{8}\u{8} "), "a 9 ", "{pace:?}");
            assert_eq!(screen(pace, "a 9 f\u{8}\u{8}!b"), "a 9!b", "{pace:?}");
        }
    }
}

// flow double space after erase
mod flow_double_space_after_erase {
    //! Erasing a letter back to a trailing space must leave the space as the
    //! last character, so the next space still triggers the double-space rule.
    use super::*;
    use crate::config::Config;

    fn screen(pace: Pace, script: &str) -> String {
        let mut app = new_app_method(
            Method::Telex,
            Mode::Flow,
            Client::Direct,
            BackspaceToneConfig::WholeCharRestore,
            false,
        );
        app.e.apply_config(&Config {
            method: method_config(Method::Telex),
            mode: Mode::Flow.into(),
            double_space_period: true,
            ..Config::default()
        });
        for c in script.chars() {
            app.key(script_key(c));
            after_key(&mut app, pace, c);
        }
        app.settle();
        app.screen()
    }

    #[test]
    fn a_space_after_erasing_a_letter_still_makes_the_period() {
        for pace in [Pace::Slow, Pace::Fast] {
            assert_eq!(screen(pace, "a  x\u{8} "), "a.. ", "{pace:?}");
        }
    }
}

// flow macro revert double backspace
mod flow_macro_revert_double_backspace {
    //! Two quick Backspaces after a Flow macro preview revert the expansion
    //! and then erase the remaining raw key, even while the revert waited for
    //! the first key's release.
    use super::*;
    use crate::config::{Config, MacroTimingConfig};

    fn screen(pace: Pace, timing: MacroTimingConfig, script: &str) -> String {
        let mut app = new_app_method(
            Method::Telex,
            Mode::Flow,
            Client::Direct,
            BackspaceToneConfig::WholeCharRestore,
            false,
        );
        app.e
            .macros
            .set_entries([("vn".to_string(), "Việt Nam".to_string())].into_iter());
        app.e.apply_config(&Config {
            method: method_config(Method::Telex),
            mode: Mode::Flow.into(),
            macro_enabled: true,
            macro_timing: timing,
            ..Config::default()
        });
        for c in script.chars() {
            app.key(script_key(c));
            after_key(&mut app, pace, c);
        }
        app.settle();
        app.screen()
    }

    #[test]
    fn a_second_quick_backspace_erases_the_reverted_key() {
        for timing in [
            MacroTimingConfig::Preview,
            MacroTimingConfig::Instant,
            MacroTimingConfig::PreviewAfterBackspace,
        ] {
            assert_eq!(screen(Pace::Fast, timing, "vn\u{8}\u{8}"), "", "{timing:?}");
            assert_eq!(
                screen(Pace::Fast, timing, "vn\u{8}\u{8} "),
                screen(Pace::Slow, timing, "vn\u{8}\u{8} "),
                "{timing:?}"
            );
        }
    }
}

// flow erase after manual period
mod flow_erase_after_manual_period {
    //! A typed period plus space is not the double-space rewrite: erasing
    //! the following word and pressing space must not add another period or
    //! capitalize the next letter.
    use super::*;
    use crate::config::Config;

    fn screen(pace: Pace, script: &str) -> String {
        let mut app = new_app_method(
            Method::Telex,
            Mode::Flow,
            Client::Direct,
            BackspaceToneConfig::WholeCharRestore,
            false,
        );
        app.e.apply_config(&Config {
            method: method_config(Method::Telex),
            mode: Mode::Flow.into(),
            auto_capitalize: true,
            double_space_period: true,
            ..Config::default()
        });
        for c in script.chars() {
            app.key(script_key(c));
            after_key(&mut app, pace, c);
        }
        app.settle();
        app.screen()
    }

    #[test]
    fn a_space_after_erasing_after_typed_period_stays_plain() {
        for pace in [Pace::Slow, Pace::Fast] {
            assert_eq!(screen(pace, "a. x\u{8} y"), "a.  y", "{pace:?}");
        }
    }
}

// flow backspace prefix retrack
mod flow_backspace_prefix_retrack {
    //! Backspace after a digit literal must keep the composition of the
    //! word after a prefix that is still part of Flow's tracked tail.
    use super::*;

    fn screen(pace: Pace, script: &str) -> String {
        let mut app = new_app_method(
            Method::Telex,
            Mode::Flow,
            Client::Direct,
            BackspaceToneConfig::WholeCharRestore,
            false,
        );
        for c in script.chars() {
            app.key(script_key(c));
            after_key(&mut app, pace, c);
        }
        app.settle();
        app.screen()
    }

    #[test]
    fn a_digit_backspace_keeps_the_word_after_a_prefix() {
        let script = "t7ra\u{8}e1\u{8}r";
        assert_eq!(screen(Pace::Fast, script), "t7rẻ");
        assert_eq!(screen(Pace::Fast, script), screen(Pace::Slow, script));
    }
}

// flow reset pending caret
mod flow_reset_pending_caret {
    //! A caret key ending a Flow word while a Backspace correction waits
    //! must rewrite the whole screen word, not keep its first letter and
    //! duplicate it.
    use super::*;

    fn screen(pace: Pace, script: &str) -> String {
        let mut app = new_app_method(
            Method::Telex,
            Mode::Flow,
            Client::Direct,
            BackspaceToneConfig::WholeCharRestore,
            false,
        );
        for c in script.chars() {
            app.key(script_key(c));
            after_key(&mut app, pace, c);
        }
        app.settle();
        app.screen()
    }

    #[test]
    fn a_caret_key_after_a_deferred_fix_rewrites_the_word_once() {
        for (script, want) in [
            ("niso\u{8}^5", "5ní"),
            ("niso\u{8}^a", "aní"),
            ("niso\u{8}^5Aiw9", "5Aiw9ní"),
        ] {
            for pace in [Pace::Slow, Pace::Fast] {
                assert_eq!(screen(pace, script), want, "{pace:?} {script:?}");
            }
        }
    }
}

// flow pass through folded fix
mod flow_pass_through_folded_fix {
    //! A key that passes through the wrapper while a Flow Backspace
    //! correction is waiting must append to the corrected text, not to the
    //! stale pre-correction screen.
    use super::*;

    fn screen(pace: Pace, script: &str) -> String {
        let mut app = new_app_method(
            Method::Telex,
            Mode::Flow,
            Client::Direct,
            BackspaceToneConfig::WholeCharRestore,
            false,
        );
        for c in script.chars() {
            app.key(script_key(c));
            after_key(&mut app, pace, c);
        }
        app.settle();
        app.screen()
    }

    #[test]
    fn a_pass_through_key_uses_the_pending_correction() {
        for (script, want) in [("uorw\u{8}r", "uorr"), ("thuorw\u{8}r", "thuorr")] {
            assert_eq!(screen(Pace::Fast, script), want, "{script:?}");
            assert_eq!(
                screen(Pace::Fast, script),
                screen(Pace::Slow, script),
                "{script:?}"
            );
        }
    }
}

// flow reopen after digit prefix
mod flow_reopen_after_digit_prefix {
    //! Deleting punctuation after a word that follows a digit terminator
    //! must reopen the word alone, not the digit prefix glued to it.
    use super::*;

    fn screen(pace: Pace, script: &str) -> String {
        let mut app = new_app_method(
            Method::Telex,
            Mode::Flow,
            Client::Direct,
            BackspaceToneConfig::WholeCharRestore,
            false,
        );
        for c in script.chars() {
            app.key(script_key(c));
            after_key(&mut app, pace, c);
        }
        app.settle();
        app.screen()
    }

    #[test]
    fn a_digit_before_the_word_does_not_break_reopening_after_punctuation() {
        for pace in [Pace::Slow, Pace::Fast] {
            assert_eq!(screen(pace, "9A,6\u{8}\u{8}j"), "9Ạ", "{pace:?}");
        }
    }
}

//! Retone and tone-key regressions: arm timing, word start, Flow Backspace, keep position, relay, cancelled marks and repeats.

pub(super) use super::*;

// retone after edit key
mod retone_after_edit_key {
    //! retone after edit key regression tests.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    //! An arrow key at the end of a word is the documented way to put the caret
    //! behind that word, so the next tone key repairs its mark in every mode even
    //! when the caret cannot move further. Delete is not a navigation key and
    //! still starts a new word.
    //! Run: cargo test --lib harness_test::retone_after_edit_key

    use super::*;
    use crate::config::RetoneMode;

    const ALL_MODES: [Mode; 5] = [
        Mode::Preedit,
        Mode::Surrounding,
        Mode::Flow,
        Mode::ForwardBackspace,
        Mode::Off,
    ];

    fn screen(method: Method, mode: Mode, retone: RetoneMode, script: &str) -> String {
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
            retone_committed: retone,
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
    fn an_arrow_at_the_word_end_arms_retone_in_every_mode() {
        for mode in ALL_MODES {
            for method in [Method::Telex, Method::TelexW] {
                for retone in [
                    RetoneMode::Mark,
                    RetoneMode::MarkLineEnd,
                    RetoneMode::KeepPosition,
                ] {
                    let want = if mode == Mode::Off { "chaos" } else { "cháo" };
                    assert_eq!(
                        screen(method, mode, retone, "chao>s"),
                        want,
                        "{method:?} {retone:?} in {mode:?}"
                    );
                }
            }
            let want = if mode == Mode::Off { "ayx" } else { "ãy" };
            assert_eq!(
                screen(Method::Telex, mode, RetoneMode::MarkLineEnd, "ay>x"),
                want,
                "Về cuối dòng in {mode:?}"
            );
        }
    }

    #[test]
    fn delete_does_not_arm_retone() {
        for mode in ALL_MODES {
            for retone in [
                RetoneMode::Mark,
                RetoneMode::MarkLineEnd,
                RetoneMode::KeepPosition,
            ] {
                assert_eq!(
                    screen(Method::Telex, mode, retone, "chao\u{7f}s"),
                    "chaos",
                    "{retone:?} in {mode:?}"
                );
            }
        }
    }

    /// The fix must not disarm a real caret move: after the space commits the
    /// word, Left puts the caret at its end and the tone key still repairs it in
    /// every mode.
    #[test]
    fn a_real_caret_move_still_arms_retone_in_every_mode() {
        for mode in ALL_MODES {
            for retone in [
                RetoneMode::Mark,
                RetoneMode::MarkLineEnd,
                RetoneMode::KeepPosition,
            ] {
                let want = if mode == Mode::Off {
                    "chaos "
                } else {
                    "cháo "
                };
                assert_eq!(
                    screen(Method::Telex, mode, retone, "chao <s"),
                    want,
                    "{retone:?} in {mode:?}"
                );
            }
        }
    }

    fn screen_seeded(
        method: Method,
        mode: Mode,
        retone: RetoneMode,
        seed: &str,
        cursor: usize,
        script: &str,
    ) -> String {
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
            retone_committed: retone,
            ..Config::default()
        });
        app.buf = seed.chars().collect();
        app.cursor = cursor.min(app.buf.len());
        app.report();
        for c in script.chars() {
            app.key(script_key(c));
            after_key(&mut app, Pace::Slow, c);
        }
        app.settle();
        app.screen()
    }

    /// A Backspace that empties the new word leaves the caret right after the
    /// committed word before it; the next tone key must repair that word in the
    /// inline modes too, as Flow already does (`chào` + `a` Backspace + `s` gave
    /// `chàos` in Preedit, Surrounding and Forward against `cháo` in Flow).
    #[test]
    fn a_backspace_that_erases_the_new_word_arms_retone_in_every_mode() {
        for mode in ALL_MODES {
            for retone in [
                RetoneMode::Mark,
                RetoneMode::MarkLineEnd,
                RetoneMode::KeepPosition,
            ] {
                for (method, seed, script, want) in [
                    (Method::Telex, "chào", "a\u{8}s", "cháo"),
                    (Method::Telex, "chào", "b\u{8}f", "chaof"),
                    (Method::Vni, "chào", "a\u{8}1", "cháo"),
                    (Method::Viqr, "chào", "a\u{8}?", "chảo"),
                ] {
                    let want = if mode == Mode::Off {
                        match (method, script) {
                            (Method::Telex, "a\u{8}s") => "chàos",
                            (Method::Telex, "b\u{8}f") => "chàof",
                            (Method::Vni, "a\u{8}1") => "chào1",
                            _ => "chào?",
                        }
                    } else {
                        want
                    };
                    assert_eq!(
                        screen_seeded(method, mode, retone, seed, seed.chars().count(), script),
                        want,
                        "{method:?} {retone:?} {script:?} in {mode:?}"
                    );
                }
            }
        }
    }
}

// retone at word start
mod retone_at_word_start {
    //! retone at word start regression tests.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    //! Fixing a mark only works with the caret inside or at the end of the word,
    //! never at its start: `|chao` plus a tone key types the key before the word
    //! (`schao`) in every mode and option, while `ch|ao` and `chao|` still repair
    //! the word whichever caret landing the option picks.
    //! Run: cargo test --lib harness_test::retone_at_word_start

    use super::*;
    use crate::config::RetoneMode;

    const ALL_MODES: [Mode; 5] = [
        Mode::Preedit,
        Mode::Surrounding,
        Mode::Flow,
        Mode::ForwardBackspace,
        Mode::Off,
    ];
    const RETONE_MODES: [RetoneMode; 3] = [
        RetoneMode::Mark,
        RetoneMode::MarkLineEnd,
        RetoneMode::KeepPosition,
    ];

    fn screen(mode: Mode, retone: RetoneMode, script: &str) -> String {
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
            retone_committed: retone,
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
    fn a_caret_at_the_start_of_a_word_types_normally() {
        for mode in ALL_MODES {
            for retone in RETONE_MODES {
                for (script, want) in [("chao^s", "schao"), ("xin chao<<<<s", "xin schao")] {
                    assert_eq!(
                        screen(mode, retone, script),
                        want,
                        "{retone:?} {script:?} in {mode:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn inside_and_end_of_the_word_still_repair() {
        for mode in ALL_MODES {
            for retone in RETONE_MODES {
                let inside = if mode == Mode::Off { "chaso" } else { "cháo" };
                assert_eq!(
                    screen(mode, retone, "chao<s"),
                    inside,
                    "{retone:?} inside in {mode:?}"
                );
                let end = if mode == Mode::Off { "chaos" } else { "cháo" };
                assert_eq!(
                    screen(mode, retone, "chao>s"),
                    end,
                    "{retone:?} end in {mode:?}"
                );
            }
            let two = if mode == Mode::Off { "chsao" } else { "cháo" };
            assert_eq!(
                screen(mode, RetoneMode::KeepPosition, "chao<<s"),
                two,
                "KeepPosition second inside position in {mode:?}"
            );
        }
    }
}

// retone flow backspace
mod retone_flow_backspace {
    //! retone flow backspace regression tests.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    //! Flow keeps the repaired word after the retone key and a Backspace.
    //!
    //! With the experimental retone on, "chào" + Right + `s` repairs the mark to
    //! "cháo"; a Backspace leaves "chá" and the next letter `q` must give
    //! "cháq". In Flow the Backspace re-tracked the screen as typed keys
    //! (`chas`), and `q` auto-restored those keys over the word: `chasq`.
    //! Run: cargo test --lib harness_test::retone_flow_backspace

    use super::*;
    use crate::config::RetoneMode;

    fn key_of(c: char) -> Key {
        match c {
            '>' => Key::Right,
            '<' => Key::Left,
            '\u{7f}' => Key::Delete,
            _ => script_key(c),
        }
    }

    fn seeded(method: Method, mode: Mode, retone: RetoneMode, seed: &str, script: &str) -> String {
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
            retone_committed: retone,
            ..Config::default()
        });
        app.buf = seed.chars().collect();
        app.cursor = app.buf.len();
        app.report();
        for c in script.chars() {
            app.key(key_of(c));
            after_key(&mut app, Pace::Slow, c);
        }
        app.settle();
        app.screen()
    }

    #[test]
    fn a_backspace_after_a_retone_repair_keeps_the_word_in_every_mode() {
        for mode in MODES {
            for retone in [
                RetoneMode::Mark,
                RetoneMode::KeepPosition,
                RetoneMode::MarkLineEnd,
            ] {
                for (method, seed, script, want) in [
                    (Method::Telex, "chào", ">s\u{8}q", "cháq"),
                    (Method::Vni, "chào", ">1\u{8}q", "cháq"),
                    (Method::Viqr, "chào", ">.\u{8}l", "chạl"),
                ] {
                    assert_eq!(
                        seeded(method, mode, retone, seed, script),
                        want,
                        "{method:?} {retone:?} {script:?} in {mode:?}"
                    );
                }
            }
        }
    }
}

// retone keep position
mod retone_keep_position {
    //! retone keep position regression tests.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    //! The three active retone options land the caret differently after repairing
    //! a word from inside it: "Về cuối từ" leaves it at the word's end, "Về cuối
    //! dòng" walks it to the line's end, and "Giữ vị trí" keeps it where the user
    //! typed. All three repair from inside or at the end of the word in every
    //! mode.
    //! Run: cargo test --lib harness_test::retone_keep_position

    use super::*;
    use crate::config::RetoneMode;

    const ALL_MODES: [Mode; 5] = [
        Mode::Preedit,
        Mode::Surrounding,
        Mode::Flow,
        Mode::ForwardBackspace,
        Mode::Off,
    ];
    const RETONE_MODES: [RetoneMode; 3] = [
        RetoneMode::Mark,
        RetoneMode::MarkLineEnd,
        RetoneMode::KeepPosition,
    ];

    fn screen(method: Method, mode: Mode, retone: RetoneMode, script: &str) -> String {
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
            retone_committed: retone,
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
    fn each_option_lands_the_caret_where_its_name_says() {
        for mode in ALL_MODES {
            for (retone, want) in [
                (RetoneMode::Mark, "cháok nhe"),
                (RetoneMode::MarkLineEnd, "cháo nhek"),
                (RetoneMode::KeepPosition, "chkáo nhe"),
            ] {
                let want = if mode == Mode::Off {
                    "chskao nhe"
                } else {
                    want
                };
                assert_eq!(
                    screen(Method::Telex, mode, retone, "chao nhe^>>sk"),
                    want,
                    "{retone:?} in {mode:?}"
                );
            }
        }
    }

    #[test]
    fn keep_position_works_for_a_digit_tone_key_inside_the_word() {
        for mode in ALL_MODES {
            let want = if mode == Mode::Off {
                "ch1kao"
            } else {
                "chkáo"
            };
            assert_eq!(
                screen(Method::Vni, mode, RetoneMode::KeepPosition, "chao^>>1k"),
                want,
                "{mode:?}"
            );
        }
    }

    #[test]
    fn inside_positions_keep_their_place_across_all_options() {
        for mode in ALL_MODES {
            for retone in RETONE_MODES {
                assert_eq!(
                    screen(Method::Telex, mode, retone, "chao<sk"),
                    if mode == Mode::Off {
                        "chasko".to_string()
                    } else if retone == RetoneMode::KeepPosition {
                        "cháko".to_string()
                    } else {
                        "cháok".to_string()
                    },
                    "{retone:?} one-left in {mode:?}"
                );
                let two_left = if mode == Mode::Off {
                    "chskao"
                } else if retone == RetoneMode::KeepPosition {
                    "chkáo"
                } else {
                    "cháok"
                };
                assert_eq!(
                    screen(Method::Telex, mode, retone, "chao<<sk"),
                    two_left,
                    "{retone:?} two-left in {mode:?}"
                );
            }
        }
    }

    /// A Backspace that only removes literal text still arms retone in Flow, so
    /// the next tone key repairs the word inside every mode (`bu` + Left + `$` +
    /// Backspace + `j`).
    #[test]
    fn keep_position_after_a_plain_backspace_agrees_in_every_mode() {
        for mode in ALL_MODES {
            let want = if mode == Mode::Off { "bju" } else { "bụ" };
            assert_eq!(
                screen(Method::Telex, mode, RetoneMode::KeepPosition, "bu<$\u{8}j"),
                want,
                "{mode:?}"
            );
        }
    }
}

// retone relay inside word
mod retone_relay_inside_word {
    //! retone relay inside word regression tests.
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
}

// doubled tone key raw
mod doubled_tone_key_raw {
    //! doubled tone key raw regression tests.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    //! A doubled tone key gives the raw word back when a Vietnamese mark remains.
    //!
    //! `tieengss` used to show `tiêngs`: the mark disappeared and a key was lost.
    //! When the word still carries a mark (`tiêngs`, `câuj`) and is no longer a
    //! possible Vietnamese word, it shows the raw keys at once. When the undo
    //! leaves no mark (`pus`, `tungf`), the typed-on form stays (`push`, `tungf`).
    //! Run: cargo test --lib harness_test::doubled_tone_key_raw

    use super::*;

    #[test]
    fn a_doubled_tone_key_keeps_the_mark_raw_at_once() {
        for mode in MODES {
            for (keys, want) in [
                ("tieengss", "tieengss"),
                ("tieengss ", "tieengss "),
                ("caaujj", "caaujj"),
                ("caaujj ", "caaujj "),
                ("tieengsa ", "tieengsa "),
            ] {
                assert_eq!(
                    screen_in(Method::Telex, mode, keys),
                    want,
                    "{keys:?} in {mode:?}"
                );
            }
        }
    }

    #[test]
    fn a_doubled_tone_key_that_drops_the_mark_still_loses_its_key() {
        for mode in MODES {
            for (keys, want) in [
                ("pussh", "push"),
                ("pussh ", "push "),
                ("tungff", "tungf"),
                ("tungff ", "tungf "),
                ("pass ", "pas "),
                ("coffee ", "cofee "),
            ] {
                assert_eq!(
                    screen_in(Method::Telex, mode, keys),
                    want,
                    "{keys:?} in {mode:?}"
                );
            }
        }
    }

    #[test]
    fn backspace_after_the_raw_display_matches_an_appended_letter() {
        for mode in MODES {
            for tone in [
                BackspaceToneConfig::ToneFirst,
                BackspaceToneConfig::WholeChar,
                BackspaceToneConfig::UnikeyWalk,
                BackspaceToneConfig::WholeCharRestore,
            ] {
                let appended = screen_of_tone(mode, Pace::Slow, tone, false, "tieengsa\u{8}");
                let doubled = screen_of_tone(mode, Pace::Slow, tone, false, "tieengss\u{8}");
                assert_eq!(
                    doubled, appended,
                    "tieengss + Backspace must equal tieengsa + Backspace for {mode:?} {tone:?}"
                );
            }
        }
        assert_eq!(
            screen_of_tone(
                Mode::Preedit,
                Pace::Slow,
                BackspaceToneConfig::WholeCharRestore,
                false,
                "tieengss\u{8}"
            ),
            "tiếng"
        );
    }
}

// cancelled mark literal tail
mod cancelled_mark_literal_tail {
    //! cancelled mark literal tail regression tests.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    //! A mark cancelled by its repeated key leaves the rest of the word literal.
    //!
    //! Typing the third `o` cancels the circumflex (`dooo` -> `doo`). The keys
    //! after it used to reach bamboo over the cancelled shape: the tone keys
    //! marked the plain `oo` (`booomx` -> `boõm`) and a later `d` turned the
    //! first `d` into `đ` while eating the key (`dooomday` -> `đoomay`), and the
    //! undo exemption kept the corrupted text at the word end.
    //! Run: cargo test --lib harness_test::cancelled_mark_literal_tail

    use super::*;

    #[test]
    fn the_word_after_a_cancelled_mark_stays_literal() {
        for mode in MODES {
            for (keys, want) in [
                ("dooomday ", "doomday "),
                ("dooomda ", "doomda "),
                ("dooomd ", "doomd "),
                ("dooomdy ", "doomdy "),
                ("dooomdi ", "doomdi "),
                ("dooomdu ", "doomdu "),
                ("dooomdiem ", "doomdiem "),
                ("dooomad ", "doomad "),
                ("dooomx ", "doomx "),
                ("dooomf ", "doomf "),
                ("dooomr ", "doomr "),
                ("dooomj ", "doomj "),
                ("dooomz ", "doomz "),
                ("booomsday ", "boomsday "),
                ("gooomsday ", "goomsday "),
                ("xooomsday ", "xoomsday "),
                ("dooomsday ", "doomsday "),
                ("dooomssday ", "doomssday "),
                ("ddooom ", "đoom "),
                ("ddooomday ", "đoomday "),
                ("DOOOMDAY ", "DOOMDAY "),
                ("Dooomday ", "Doomday "),
                ("doomday ", "doomday "),
            ] {
                assert_eq!(
                    screen_in(Method::Telex, mode, keys),
                    want,
                    "{keys:?} in {mode:?}"
                );
            }
        }
    }

    /// The same cancellation for `a`, `e`, `w` and `d` keeps its pair literal.
    /// A doubled tone key that leaves a vowel mark shows the raw word
    /// (`tieengss`, `caaujj`); one that drops the mark keeps its one-key loss.
    #[test]
    fn other_cancelled_marks_and_escapes_are_unchanged() {
        for mode in MODES {
            for (keys, want) in [
                ("xaaamday ", "xaamday "),
                ("xeeemsday ", "xeemsday "),
                ("dawwmday ", "dawmday "),
                ("dowwmday ", "dowmday "),
                ("duwwmday ", "duwmday "),
                ("dddmday ", "ddmday "),
                ("pass ", "pas "),
                ("coffee ", "cofee "),
                ("passport ", "pasport "),
                ("tieengss ", "tieengss "),
                ("caaujj ", "caaujj "),
                ("toool ", "tool "),
                ("tooolbox ", "toolbox "),
                ("teeen ", "teen "),
                ("nexxt ", "next "),
                ("pussh ", "push "),
            ] {
                assert_eq!(
                    screen_in(Method::Telex, mode, keys),
                    want,
                    "{keys:?} in {mode:?}"
                );
            }
        }
    }
}

// mark key repeated apart from its twin
mod mark_key_repeated_apart_from_its_twin {
    //! mark key repeated apart from its twin regression tests.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    //! docs/audit/mark-key-repeated-apart-from-its-twin/README.md.
    //!
    //! A child of the engine audit harness: copy the file to
    //! src/engine/harness_test/mark_key_repeated_apart_from_its_twin.rs, add
    //! `mod mark_key_repeated_apart_from_its_twin;` to src/engine/harness_test.rs
    //! and run `cargo test --lib harness_test::mark_key_repeated_apart_from_its_twin`.
    //! The first two tests are red until the defect is fixed; the third is green
    //! now and must stay green.

    use super::*;

    /// English words whose second tone key cannot act any more.
    const TELEX_WORDS: [&str; 10] = [
        "lists", "horses", "costs", "basis", "asks", "awkward", "misuse", "versus", "posts",
        "tests",
    ];

    /// VIQR abbreviations whose second full stop cannot act any more.
    const DOTTED: [&str; 4] = ["a.m.", "9 a.m.", "e.m.", "o.c."];

    #[test]
    fn a_tone_key_repeated_apart_from_its_twin_keeps_the_word() {
        for method in [
            Method::Telex,
            Method::Telex2,
            Method::TelexVni,
            Method::TelexVniViqr,
            Method::TelexW,
        ] {
            for mode in MODES {
                for word in TELEX_WORDS {
                    assert_eq!(
                        screen_in(method, mode, &format!("{word} ")),
                        format!("{word} "),
                        "{word} in {method:?} in {mode:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_full_stop_repeated_apart_from_its_twin_keeps_both() {
        for method in [Method::Viqr, Method::TelexVniViqr] {
            for mode in MODES {
                for text in DOTTED {
                    assert_eq!(
                        screen_in(method, mode, &format!("{text} ")),
                        format!("{text} "),
                        "{text} in {method:?} in {mode:?}"
                    );
                }
            }
        }
    }

    /// The doubled key right beside its twin is the method's own escape and
    /// keeps typing itself once.
    #[test]
    fn a_tone_key_doubled_beside_its_twin_still_escapes() {
        for mode in MODES {
            assert_eq!(
                screen_in(Method::Telex, mode, "pass "),
                "pas ",
                "pass in {mode:?}"
            );
            assert_eq!(
                screen_in(Method::Viqr, mode, "No.. "),
                "No. ",
                "No.. in {mode:?}"
            );
            assert_eq!(
                screen_in(Method::Viqr, mode, "I''m "),
                "I'm ",
                "I''m in {mode:?}"
            );
        }
    }
}

// retone line end space
mod retone_line_end_space {
    //! A retone that moves the caret to the line end must not let the word
    //! end delete the space before the repaired word in Surrounding.

    use super::*;
    use crate::config::RetoneMode;

    #[test]
    fn the_space_before_a_retone_word_survives_its_word_end() {
        for mode in MODES {
            let mut app = new_app_method(
                Method::Telex,
                mode,
                Client::Direct,
                BackspaceToneConfig::WholeCharRestore,
                true,
            );
            app.e.apply_config(&Config {
                method: method_config(Method::Telex),
                mode: mode.into(),
                backspace_tone: BackspaceToneConfig::WholeCharRestore,
                backspace_tone_follow_style: true,
                retone_committed: RetoneMode::MarkLineEnd,
                ..Config::default()
            });
            for c in "es <rf ".chars() {
                app.key(script_key(c));
                after_key(&mut app, Pace::Slow, c);
            }
            app.settle();
            assert_eq!(app.screen(), "ẻ f ", "{mode:?}");
        }
    }
}

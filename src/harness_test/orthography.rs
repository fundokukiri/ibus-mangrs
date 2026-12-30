//! Spelling and punctuation rules: capitals, double space, em dash, extended finals, brackets, restored punctuation, English words and pair rewrites.

pub(super) use super::*;

// auto capitalize
mod auto_capitalize {
    //! "Tự viết hoa đầu câu": the capital follows `. `, `! `, `? ` and Enter.
    //! Enter is forwarded to the application and ends the word in the editing-key
    //! branch, so the engine never sees its newline through `note_char` and the
    //! next sentence stayed lowercase in every mode.

    use super::*;

    fn app(mode: Mode, auto_capitalize: bool) -> App {
        app_method(Method::Telex, mode, auto_capitalize)
    }

    fn app_method(method: Method, mode: Mode, auto_capitalize: bool) -> App {
        let mut e = Engine::new(method, mode);
        e.apply_config(&Config {
            method: method_config(method),
            mode: mode.into(),
            backspace_tone: BackspaceToneConfig::WholeChar,
            auto_capitalize,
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

    fn typed(mode: Mode, auto_capitalize: bool, script: &str) -> String {
        let mut app = app(mode, auto_capitalize);
        for c in script.chars() {
            if c == '\n' {
                app.key(Key::Enter);
                continue;
            }
            app.key(script_key(c));
            after_key(&mut app, Pace::Slow, c);
        }
        app.settle();
        app.screen()
    }

    #[test]
    fn enter_starts_a_capitalized_sentence_in_every_mode() {
        for mode in MODES {
            assert_eq!(
                typed(mode, true, "chao\ntieengs "),
                "chao\nTiếng ",
                "{mode:?}"
            );
            // Off, the sentence stays lowercase.
            assert_eq!(
                typed(mode, false, "chao\ntieengs "),
                "chao\ntiếng ",
                "{mode:?}"
            );
        }
    }

    #[test]
    fn tab_after_a_sentence_end_capitalizes_in_flow() {
        for method in [Method::MsLayout, Method::Telex] {
            for mode in MODES {
                let mut app = app_method(method, mode, true);
                for c in "a!\tj".chars() {
                    app.key(script_key(c));
                    after_key(&mut app, Pace::Slow, c);
                }
                app.settle();
                assert_eq!(app.screen(), "a!\tJ", "{method:?} in {mode:?}");
            }
        }
    }

    #[test]
    fn a_sentence_end_still_starts_a_capitalized_word() {
        for mode in MODES {
            assert_eq!(
                typed(mode, true, "chao. tieengs "),
                "chao. Tiếng ",
                "{mode:?}"
            );
        }
    }

    /// Deleting a space after a sentence end leaves the punctuation before
    /// the caret: the next word still starts a sentence and takes the capital.
    /// `chao.  ` Backspace `tieengs ` must be `chao. Tiếng `, and the single
    /// space case `chao. ` Backspace `tieengs ` must be `chao.Tiếng `.
    #[test]
    fn deleting_the_space_after_a_sentence_end_keeps_the_capital() {
        for mode in MODES {
            for (script, want) in [
                ("chao.  \u{8}tieengs ", "chao. Tiếng "),
                ("chao. \u{8}tieengs ", "chao.Tiếng "),
            ] {
                assert_eq!(typed(mode, true, script), want, "{script:?} in {mode:?}");
            }
        }
    }

    /// A word closed by Enter is capitalized too: the capital is in the
    /// composition from the first letter, so Flow's parked rewrite does not have
    /// to land after the newline (`tieengs` Enter gave `tiếng` there before).
    #[test]
    fn a_word_closed_by_enter_is_capitalized_in_every_mode() {
        for mode in MODES {
            assert_eq!(
                typed(mode, true, "chao\ntieengs\nmoi"),
                "chao\nTiếng\nMoi",
                "{mode:?}"
            );
            // Mid-word the capital is visible while typing, not only at the word
            // end.
            assert_eq!(typed(mode, true, "chao. tie"), "chao. Tie", "{mode:?}");
            // A transformed first letter still capitalizes: `dd` -> `Đ`.
            assert_eq!(typed(mode, true, "chao. dd "), "chao. Đ ", "{mode:?}");
        }
    }

    /// A punctuation key that stays inside the composition (VIQR keeps `?` as
    /// the hỏi tone key when no vowel precedes it) takes the sentence-start
    /// state with it when Backspace erases it: `?` Backspace `j` gave `J` in
    /// the inline modes while Flow gave `j`.
    #[test]
    fn deleting_a_composed_question_mark_clears_the_capital() {
        for mode in MODES {
            let mut app = app_method(Method::Viqr, mode, true);
            for c in "?\u{8}chao".chars() {
                app.key(script_key(c));
                after_key(&mut app, Pace::Slow, c);
            }
            app.settle();
            assert_eq!(app.screen(), "chao", "{mode:?}");
        }
        for mode in MODES {
            let mut app = app_method(Method::Viqr, mode, true);
            for c in "? chao".chars() {
                app.key(script_key(c));
                after_key(&mut app, Pace::Slow, c);
            }
            app.settle();
            assert_eq!(app.screen(), "? Chao", "{mode:?}");
        }
    }

    /// A punctuation key that composes into a word (Microsoft layout maps `!`
    /// to ă) is restored to the typed key at the word end; the next sentence
    /// still starts capitalized in Flow, not only in the inline modes.
    #[test]
    fn a_restored_punctuation_word_keeps_the_capital_in_flow() {
        for mode in MODES {
            for (script, want) in [
                ("a ! d", "a ! D"),
                ("a ! dg", "a ! Dg"),
                ("xin ! d", "xin ! D"),
            ] {
                let mut app = app_method(Method::MsLayout, mode, true);
                for c in script.chars() {
                    app.key(script_key(c));
                    after_key(&mut app, Pace::Slow, c);
                }
                app.settle();
                assert_eq!(app.screen(), want, "{script:?} in {mode:?}");
            }
        }
    }

    /// A Preedit Backspace that shortens a word the restore gave back to its
    /// keys must update the sentence state from what stays on screen: an erased
    /// `!` stops the capital (`a!` Backspace ` o` is `a o`), a restored `.`
    /// starts it (`do.o` Backspace ` o` is `do. O`).
    #[test]
    fn backspace_in_a_restored_preedit_word_updates_the_sentence_state() {
        for mode in MODES {
            for (method, script, want) in [
                (Method::MsLayout, "a!\u{8} o", "a o"),
                (Method::MsLayout, "a!\u{8} b", "a b"),
                (Method::Viqr, "do.o\u{8} o", "do. O"),
                (Method::Viqr, "do.o\u{8} b", "do. B"),
            ] {
                let mut app = app_method(method, mode, true);
                for c in script.chars() {
                    app.key(script_key(c));
                    after_key(&mut app, Pace::Slow, c);
                }
                app.settle();
                assert_eq!(app.screen(), want, "{method:?} {script:?} in {mode:?}");
            }
        }
    }

    /// Deleting the sentence boundary and the word after it leaves the earlier
    /// word lowercase; Flow used to capitalize it retroactively on the next key.
    #[test]
    fn flow_does_not_recapitalize_an_earlier_word_after_backspace() {
        for mode in MODES {
            for (script, want) in [
                ("a.b\u{8}\u{8} ", "a "),
                ("a.b\u{8}\u{8}5", "a5"),
                ("a.b\u{8}\u{8} c", "a c"),
            ] {
                assert_eq!(typed(mode, true, script), want, "{script:?} in {mode:?}");
            }
        }
    }
}

// double space
mod double_space {
    //! "Hai dấu cách thành dấu chấm": the second space replaces the first with a
    //! period (`xin  chao` -> `xin. chao`). Flow kept the pair raw: its space ends
    //! an empty word on the word-end path, which never ran the inline rewrite.

    use super::*;

    fn app(mode: Mode, double_space: bool) -> App {
        app_caps(mode, double_space, false)
    }

    fn app_caps(mode: Mode, double_space: bool, auto_capitalize: bool) -> App {
        let mut e = Engine::new(Method::Telex, mode);
        e.apply_config(&Config {
            method: method_config(Method::Telex),
            mode: mode.into(),
            backspace_tone: BackspaceToneConfig::WholeChar,
            double_space_period: double_space,
            auto_capitalize,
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

    fn typed(mode: Mode, double_space: bool, keys: &str) -> String {
        typed_caps(mode, double_space, false, keys)
    }

    fn typed_caps(mode: Mode, double_space: bool, auto_capitalize: bool, keys: &str) -> String {
        let mut app = app_caps(mode, double_space, auto_capitalize);
        for c in keys.chars() {
            if c == '\n' {
                app.key(Key::Enter);
                continue;
            }
            app.key(script_key(c));
            after_key(&mut app, Pace::Slow, c);
        }
        app.settle();
        app.screen()
    }

    #[test]
    fn the_double_space_row_rewrites_in_every_mode() {
        for mode in MODES {
            assert_eq!(typed(mode, true, "xin  chao"), "xin. chao", "{mode:?}");
            assert_eq!(typed(mode, true, "xin  "), "xin. ", "{mode:?}");
            assert_eq!(typed(mode, true, "a  b  c"), "a. b. c", "{mode:?}");
            assert_eq!(typed(mode, true, "  x"), ". x", "{mode:?}");
            // Off, the two spaces stay.
            assert_eq!(typed(mode, false, "xin  chao"), "xin  chao", "{mode:?}");
            // A space after a sentence end takes no second period.
            assert_eq!(typed(mode, true, "a.  b"), "a.  b", "{mode:?}");
            assert_eq!(typed(mode, true, "a!  b"), "a!  b", "{mode:?}");
        }
    }

    /// Three spaces are one period and plain spaces: the pair that made the
    /// period does not fire again on a space that already follows one.
    #[test]
    fn a_third_space_stays_a_space() {
        for mode in MODES {
            assert_eq!(typed(mode, true, "xin   chao"), "xin.  chao", "{mode:?}");
        }
    }

    /// The period a double space makes starts a sentence: the next word takes the
    /// auto-capitalize its setting asks for.
    #[test]
    fn the_period_a_double_space_makes_starts_a_sentence() {
        for mode in MODES {
            let mut app = app(mode, true);
            app.e.apply_config(&Config {
                method: method_config(Method::Telex),
                mode: mode.into(),
                backspace_tone: BackspaceToneConfig::WholeChar,
                double_space_period: true,
                auto_capitalize: true,
                ..Config::default()
            });
            for c in "a  b  c ".chars() {
                app.key(script_key(c));
                after_key(&mut app, Pace::Slow, c);
            }
            app.settle();
            assert_eq!(app.screen(), "a. B. C ", "{mode:?}");
        }
    }

    /// The double space rule's own state is separate from the capitalize switch:
    /// a space after `.` or `!` takes no second period with the switch either
    /// way, and Enter does not arm that rule at all (so two spaces after Enter
    /// still give the period they gave before auto-capitalize existed).
    #[test]
    fn the_double_space_rule_ignores_the_capitalize_switch() {
        for mode in MODES {
            assert_eq!(
                typed_caps(mode, true, false, "a.  b"),
                "a.  b",
                "off: {mode:?}"
            );
            assert_eq!(
                typed_caps(mode, true, true, "a.  b"),
                "a.  B",
                "on: {mode:?}"
            );
            assert_eq!(
                typed_caps(mode, true, false, "\n  x"),
                "\n. x",
                "off: {mode:?}"
            );
            assert_eq!(
                typed_caps(mode, true, true, "\n  x"),
                "\n. X",
                "on: {mode:?}"
            );
        }
    }

    /// A word that auto-restores right after the double-space period must erase
    /// only its own characters: the committed ". " before it is not part of the
    /// word. The inline restore counted its deletes from the whole tracked tail,
    /// so `a  life ` came out `alife ` there while Preedit and Flow kept `a. life `.
    #[test]
    fn the_period_survives_an_auto_restore_right_after_it() {
        for (keys, want) in [
            ("a  life ", "a. life "),
            ("a  yes ", "a. yes "),
            ("a  life", "a. life"),
            ("a  life x ", "a. life x "),
        ] {
            for mode in MODES {
                assert_eq!(typed(mode, true, keys), want, "{keys:?} in {mode:?}");
            }
        }
    }

    /// Deleting the word between the spaces keeps them as two spaces in the
    /// inline modes; Flow used to make a period from the landed region (`" a⌫ "`
    /// gave `. ` against `  `).
    #[test]
    fn a_double_space_after_deleting_the_word_stays_two_spaces() {
        for mode in MODES {
            for (keys, want) in [(" a\u{8} ", "  "), (" e\u{8} a", "  a")] {
                assert_eq!(typed(mode, true, keys), want, "{keys:?} in {mode:?}");
            }
        }
    }

    /// The encoded VIQR question mark of `ả` is not sentence punctuation:
    /// Telex + VIQR + double space on, `ar  ` makes `a?. ` in every mode, not
    /// `a?  ` in the inline modes.
    #[test]
    fn a_viqr_hooked_letter_still_takes_the_double_space_period() {
        for mode in MODES {
            let cfg = Config {
                method: method_config(Method::Telex),
                mode: mode.into(),
                charset: crate::config::CharsetConfig::Viqr,
                double_space_period: true,
                ..Config::default()
            };
            let mut app = new_app_method(
                Method::Telex,
                mode,
                Client::Direct,
                cfg.backspace_tone,
                !cfg.backspace_tone_follow_style,
            );
            app.e.apply_config(&cfg);
            for ch in "ar  ".chars() {
                app.key(script_key(ch));
                after_key(&mut app, Pace::Slow, ch);
            }
            app.settle();
            assert_eq!(app.screen(), "a?. ", "in {mode:?}");
        }
    }
}

// em dash
mod em_dash {
    //! "Gạch ngang dài": two hyphens become one em dash (`a--b` -> `a—b`).
    //! Flow forwarded both hyphens raw: the pair rewrite sat on the inline path
    //! only, and the second hyphen reaches the uinput word end instead.

    use super::*;

    fn app(mode: Mode, em_dash: bool) -> App {
        let mut e = Engine::new(Method::Telex, mode);
        e.apply_config(&Config {
            method: method_config(Method::Telex),
            mode: mode.into(),
            backspace_tone: BackspaceToneConfig::WholeChar,
            em_dash,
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

    fn typed(mode: Mode, em_dash: bool, script: &str) -> String {
        let mut app = app(mode, em_dash);
        for c in script.chars() {
            if c == '\u{8}' {
                app.key(Key::Backspace);
                app.e.note_key_released();
                app.report();
                continue;
            }
            app.key(script_key(c));
            after_key(&mut app, Pace::Slow, c);
        }
        app.settle();
        app.screen()
    }

    #[test]
    fn the_em_dash_row_rewrites_in_every_mode() {
        for mode in MODES {
            assert_eq!(typed(mode, true, "a--b"), "a—b", "{mode:?}");
            assert_eq!(typed(mode, true, "a--"), "a—", "{mode:?}");
            assert_eq!(typed(mode, true, "--"), "—", "{mode:?}");
            // A single hyphen and the row off leave the text alone.
            assert_eq!(typed(mode, true, "a-b"), "a-b", "{mode:?}");
            assert_eq!(typed(mode, false, "a--b"), "a--b", "{mode:?}");
            // A hyphen after a Backspace is a fresh one: no rewrite.
            assert_eq!(typed(mode, true, "a-\u{8}-"), "a-", "{mode:?}");
        }
    }

    /// Flow must agree after Backspacing an em-dash rewrite: Telex 2 / Telex W,
    /// `w--0` Backspace Backspace `w` is `uw` in the inline modes, not `ưư` in
    /// Flow.
    #[test]
    fn flow_matches_after_backspacing_an_em_dash_rewrite() {
        for mode in MODES {
            for method in [Method::Telex2, Method::TelexW] {
                let cfg = Config {
                    method: method_config(method),
                    mode: mode.into(),
                    em_dash: true,
                    ..Config::default()
                };
                let mut app = new_app_method(
                    method,
                    mode,
                    Client::Direct,
                    cfg.backspace_tone,
                    !cfg.backspace_tone_follow_style,
                );
                app.e.apply_config(&cfg);
                for ch in "w--0\u{8}\u{8}w".chars() {
                    app.key(script_key(ch));
                    after_key(&mut app, Pace::Slow, ch);
                }
                app.settle();
                assert_eq!(app.screen(), "uw", "{method:?} in {mode:?}");
            }
        }
    }
}

// em dash vni french
mod em_dash_vni_french {
    //! em dash vni french regression tests.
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
}

// extended finals
mod extended_finals {
    //! "Âm cuối mở rộng": `g`, `k`, `n k`, `h` stand for `ng`, `c`, `nh` so a tone
    //! lands the same whether it comes before or after the final. bamboo-core
    //! already composes these; the engine's own restore rule read the short final
    //! as one no syllable writes and handed the keys back, so the row did nothing.

    use super::*;

    fn app(method: Method, mode: Mode, extended_finals: bool) -> App {
        let mut e = Engine::new(method, mode);
        e.apply_config(&Config {
            method: method_config(method),
            mode: mode.into(),
            backspace_tone: BackspaceToneConfig::WholeChar,
            extended_finals,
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

    fn typed(method: Method, mode: Mode, extended_finals: bool, keys: &str) -> String {
        let mut app = app(method, mode, extended_finals);
        for c in keys.chars() {
            app.key(script_key(c));
            after_key(&mut app, Pace::Slow, c);
        }
        app.settle();
        app.screen()
    }

    /// The eight rows of bamboo-core's extended finals table, in every mode.
    #[test]
    fn the_extended_finals_row_composes_in_every_mode() {
        let cases = [
            (Method::Telex, "nhuwgx", "nhữg"),
            (Method::Telex, "nhuwxg", "nhữg"),
            (Method::Telex, "khoks", "khók"),
            (Method::Telex, "khosk", "khók"),
            (Method::Telex, "minkf", "mìnk"),
            (Method::Telex, "mifnk", "mìnk"),
            (Method::Vni, "nhu7g4", "nhữg"),
            (Method::Vni, "nhu74g", "nhữg"),
            (Method::Vni, "khok1", "khók"),
            (Method::Vni, "kho1k", "khók"),
            (Method::Vni, "mink2", "mìnk"),
            (Method::Vni, "mi2nk", "mìnk"),
            (Method::Viqr, "nhu+g~", "nhữg"),
            (Method::Viqr, "nhu+~g", "nhữg"),
            (Method::Viqr, "khok'", "khók"),
            (Method::Viqr, "kho'k", "khók"),
        ];
        for (method, keys, want) in cases {
            for mode in MODES {
                assert_eq!(typed(method, mode, true, keys), want, "{keys} in {mode:?}");
            }
            // Off, the keys are what the user typed: the row is opt-in.
            for mode in MODES {
                assert_eq!(
                    typed(method, mode, false, keys),
                    keys,
                    "off: {keys} in {mode:?}"
                );
            }
        }
        // A word end lands the same word.
        assert_eq!(
            typed(Method::Telex, Mode::Preedit, true, "nhuwgx "),
            "nhữg "
        );
        // A short final that is not a stand-in still restores: `ask` ends on `k`
        // only while it stands for `c`, and `as` + `l` cannot be a word at all.
        assert_eq!(typed(Method::Telex, Mode::Preedit, true, "aslk"), "aslk");
    }

    /// A kept word is the user's own digits, and a word whose final does not stand
    /// for another one is untouched by the row.
    #[test]
    fn the_extended_finals_row_leaves_a_plain_word_alone() {
        for mode in MODES {
            assert_eq!(typed(Method::Telex, mode, true, "tung"), "tung");
            assert_eq!(typed(Method::Telex, mode, true, "tùng"), "tùng");
        }
    }
}

// bracket keys
mod bracket_keys {
    //! bracket keys regression tests.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    //! A closing bracket after a word bamboo reverted to its raw keys.
    //!
    //! With "[ ] thành ơ ư" on, `{h` shows its raw keys (`Ơ` + `h` is not a
    //! syllable), and the closing `}` made bamboo-core return an empty output for
    //! the whole composition. Preedit rendered that as an empty preedit, so the
    //! typed word vanished, and the next Backspace subtracted one from the empty
    //! output and panicked. The inline modes already landed the raw keys plus the
    //! bracket: Preedit must show the same text.
    //! Run: cargo test --lib harness_test::bracket_keys

    use super::*;

    fn bracket_app(method: Method, mode: Mode, bracket: crate::config::BracketConfig) -> App {
        let mut app = new_app_method(
            method,
            mode,
            Client::Direct,
            BackspaceToneConfig::WholeChar,
            false,
        );
        let c = Config {
            method: method_config(method),
            mode: match mode {
                Mode::Preedit => crate::config::ModeConfig::Preedit,
                Mode::Surrounding => crate::config::ModeConfig::Surrounding,
                Mode::Flow => crate::config::ModeConfig::Flow,
                Mode::ForwardBackspace => crate::config::ModeConfig::ForwardBackspace,
                Mode::Off => crate::config::ModeConfig::Off,
            },
            backspace_tone: BackspaceToneConfig::WholeChar,
            bracket,
            ..Config::default()
        };
        app.e.apply_config(&c);
        app
    }

    fn typed(
        method: Method,
        mode: Mode,
        bracket: crate::config::BracketConfig,
        script: &str,
    ) -> String {
        let mut app = bracket_app(method, mode, bracket);
        for ch in script.chars() {
            app.key(script_key(ch));
            after_key(&mut app, Pace::Slow, ch);
        }
        app.settle();
        app.screen()
    }

    /// Every display mode, OFF included: the wrapper runs in OFF too.
    const ALL_MODES: [Mode; 5] = [
        Mode::Preedit,
        Mode::Surrounding,
        Mode::Flow,
        Mode::ForwardBackspace,
        Mode::Off,
    ];

    /// The key the user typed stays on screen with the keys before it, in every
    /// mode.
    #[test]
    fn a_closing_bracket_after_a_reverted_word_keeps_the_typed_keys() {
        use crate::config::BracketConfig as B;
        for mode in ALL_MODES {
            for (method, bracket, script) in [
                (Method::Telex, B::Everywhere, "{h}"),
                (Method::Telex, B::Everywhere, "[rh]"),
                (Method::Telex, B::Everywhere, "a{r}"),
                (Method::Telex, B::NonStart, "a{r}"),
                (Method::Vni, B::Everywhere, "{h}"),
            ] {
                assert_eq!(
                    typed(method, mode, bracket, script),
                    script,
                    "{method:?} {bracket:?} {script:?} in {mode:?}"
                );
            }
        }
    }

    /// One Backspace after that word deletes one character, like any raw text.
    #[test]
    fn backspace_after_the_closing_bracket_deletes_one_character() {
        use crate::config::BracketConfig as B;
        for mode in ALL_MODES {
            for (bracket, script, want) in [
                (B::Everywhere, "{h}\u{8}", "{h"),
                (B::Everywhere, "[rh]\u{8}", "[rh"),
                (B::NonStart, "a{r}\u{8}", "a{r"),
            ] {
                assert_eq!(
                    typed(Method::Telex, mode, bracket, script),
                    want,
                    "{bracket:?} {script:?} in {mode:?}"
                );
            }
        }
    }

    /// "Trừ đầu từ": a bracket at the start of a word stays a literal character
    /// and the next letter composes after it. The cursor's forwarded literal was
    /// still in the wrapper's delta base, so the next key's edit deleted it in
    /// the committing modes (`{r` came out `r` in Surrounding).
    #[test]
    fn a_literal_bracket_at_word_start_stays_before_the_word() {
        use crate::config::BracketConfig as B;
        for mode in ALL_MODES {
            for script in [
                "{r", "}h", "[r", "]h", "{{", "a {r", "{r}", "[uysa", "[uysa ",
            ] {
                // Off never converts brackets; the other modes compose `}` as Ư.
                let want = if script == "{r}" && mode != Mode::Off {
                    "{rƯ"
                } else {
                    script
                };
                assert_eq!(
                    typed(Method::Telex, mode, B::NonStart, script),
                    want,
                    "{script:?} in {mode:?}"
                );
            }
        }
    }

    /// A Backspace inside a word that sits after a literal bracket keeps the
    /// bracket: the restored-keys path erased the whole tracked tail (bracket
    /// included) and wrote back only the word (`{ier` + Backspace gave `ie` in
    /// Surrounding and Forward Backspace against `{ie` in Preedit and Flow).
    #[test]
    fn a_backspace_in_a_restored_word_keeps_a_literal_bracket_before_it() {
        use crate::config::BracketConfig as B;
        for mode in MODES {
            for (script, want) in [
                ("{ier\u{8}", "{ie"),
                ("{ier\u{8}\u{8}", "{i"),
                ("{ier\u{8} ", "{ie "),
            ] {
                assert_eq!(
                    typed(Method::Telex, mode, B::NonStart, script),
                    want,
                    "{script:?} in {mode:?}"
                );
            }
        }
    }

    /// A bracket bamboo breaks on mid-word (an opening bracket under "not at word
    /// start", a closing bracket after a raw-reverted word under "everywhere")
    /// ends the word: the word before it stays and the next letter starts fresh
    /// instead of the old word state making the next key erase the screen tail.
    #[test]
    fn a_bracket_bamboo_breaks_on_mid_word_keeps_the_word_before_it() {
        use crate::config::BracketConfig as B;
        for mode in ALL_MODES {
            for (bracket, script) in [
                (B::NonStart, "aior{x"),
                (B::NonStart, "aidior{x"),
                (B::NonStart, "ior{e"),
                (B::NonStart, "{idior{we"),
                (B::Everywhere, "{h}x"),
                (B::Everywhere, "{h} y"),
            ] {
                assert_eq!(
                    typed(Method::Telex, mode, bracket, script),
                    script,
                    "{bracket:?} {script:?} in {mode:?}"
                );
            }
        }
    }

    /// A bracket that breaks a word ends it in every mode without losing or
    /// duplicating a character. With the bracket option on, a word the previous
    /// key restored to its raw keys (`}}`) set the wrapper's restored-keys flag;
    /// the bracket that then broke the word cleared the flag before the word end
    /// ran, so the erase width was counted from the shorter composed word while
    /// the commit held the raw keys: `}}}` came out `}}}}` in Surrounding and
    /// Forward Backspace.
    #[test]
    fn a_bracket_that_breaks_a_raw_word_ends_it_once_in_every_mode() {
        use crate::config::BracketConfig as B;
        const ALL_MODES: [Mode; 5] = [
            Mode::Preedit,
            Mode::Surrounding,
            Mode::Flow,
            Mode::ForwardBackspace,
            Mode::Off,
        ];
        let screen = |mode: Mode, keys: &str| {
            let c = Config {
                method: crate::config::MethodConfig::TelexVni,
                mode: mode.into(),
                bracket: B::Everywhere,
                ..Config::default()
            };
            let mut app = new_app_method(
                Method::TelexVni,
                mode,
                Client::Direct,
                BackspaceToneConfig::WholeChar,
                false,
            );
            app.e.apply_config(&c);
            for ch in keys.chars() {
                app.key(script_key(ch));
                after_key(&mut app, Pace::Slow, ch);
            }
            app.settle();
            app.screen()
        };
        for mode in ALL_MODES {
            for (keys, ime) in [
                ("}}}", "}}"),
                ("]]u}", "]u}"),
                ("}}tx}r[", "}tx}r["),
                ("aior{x", "aior{x"),
            ] {
                let want = if mode == Mode::Off { keys } else { ime };
                assert_eq!(screen(mode, keys), want, "{keys:?} in {mode:?}");
            }
        }
    }

    /// Typing the same bracket key again undoes the vowel it typed and leaves
    /// the literal bracket: `[[` -> `[`, `]]` -> `]`, `{{` -> `{`, `}}` -> `}`,
    /// with the rest of the word kept literal like a cancelled mark. Under "not
    /// at word start" a bracket that stayed literal at the word start stays both
    /// keys, while a bracket after a vowel still cancels the vowel.
    #[test]
    fn a_repeated_bracket_key_types_the_literal_bracket() {
        use crate::config::BracketConfig as B;
        const ALL_MODES: [Mode; 5] = [
            Mode::Preedit,
            Mode::Surrounding,
            Mode::Flow,
            Mode::ForwardBackspace,
            Mode::Off,
        ];
        let screen = |method: Method, mode: Mode, bracket: B, keys: &str| {
            let c = Config {
                method: method_config(method),
                mode: mode.into(),
                bracket,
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
            for ch in keys.chars() {
                app.key(script_key(ch));
                after_key(&mut app, Pace::Slow, ch);
            }
            app.settle();
            app.screen()
        };
        for method in [Method::Telex, Method::Vni] {
            for mode in ALL_MODES {
                for (bracket, keys, ime) in [
                    (B::Everywhere, "[[", "["),
                    (B::Everywhere, "[[ ", "[ "),
                    (B::Everywhere, "[[a", "[a"),
                    (B::Everywhere, "[[as ", "[as "),
                    (B::Everywhere, "u[[", "u["),
                    (B::Everywhere, "]]", "]"),
                    (B::Everywhere, "]] ", "] "),
                    (B::Everywhere, "{{", "{"),
                    (B::Everywhere, "}}", "}"),
                    (B::Everywhere, "}} ", "} "),
                    (B::Everywhere, "}}}", "}}"),
                    (B::Everywhere, "[[\u{8}", ""),
                    (B::NonStart, "[[", "[["),
                    (B::NonStart, "u[[", "u["),
                    (B::NonStart, "]]u}", "]]u}"),
                ] {
                    let want = if mode == Mode::Off {
                        if keys == "[[\u{8}" {
                            "["
                        } else {
                            keys
                        }
                    } else {
                        ime
                    };
                    assert_eq!(
                        screen(method, mode, bracket, keys),
                        want,
                        "{keys:?} with {method:?} {bracket:?} in {mode:?}"
                    );
                }
            }
        }
    }

    /// The abbreviation's `đ` survives a bracket that breaks its word, like it
    /// survives a space. The bracket break replays the raw keys to close the
    /// word, and the replay lost the abbreviation's override: `ddm}` came out
    /// `ddm}` in Preedit and Flow (the raw keys) while the inline modes kept the
    /// displayed `đm}`. The break now keeps the displayed word.
    #[test]
    fn an_abbreviation_keeps_its_d_when_a_bracket_breaks_the_word() {
        use crate::config::BracketConfig as B;
        const ALL_MODES: [Mode; 5] = [
            Mode::Preedit,
            Mode::Surrounding,
            Mode::Flow,
            Mode::ForwardBackspace,
            Mode::Off,
        ];
        let screen = |mode: Mode, bracket: B, keys: &str| {
            let c = Config {
                method: crate::config::MethodConfig::TelexVni,
                mode: mode.into(),
                bracket,
                ..Config::default()
            };
            let mut app = new_app_method(
                Method::TelexVni,
                mode,
                Client::Direct,
                BackspaceToneConfig::WholeChar,
                false,
            );
            app.e.apply_config(&c);
            for ch in keys.chars() {
                app.key(script_key(ch));
                after_key(&mut app, Pace::Slow, ch);
            }
            app.settle();
            app.screen()
        };
        for bracket in [B::Everywhere, B::NonStart] {
            for mode in ALL_MODES {
                for (keys, ime) in [
                    ("ddm}", "đm}"),
                    ("ddm{", "đm{"),
                    ("ddm[", "đm["),
                    ("ddm]", "đm]"),
                    ("ddc}", "đc}"),
                    ("ddk}", "đk}"),
                    ("ddm ", "đm "),
                ] {
                    let want = if mode == Mode::Off { keys } else { ime };
                    assert_eq!(
                        screen(mode, bracket, keys),
                        want,
                        "{keys:?} with {bracket:?} in {mode:?}"
                    );
                }
            }
        }
    }

    /// A key after the restore composes the word again; Backspace then has to
    /// erase only what the word occupies on screen. With VNI and "[ ] thành ơ ư"
    /// on "Mọi vị trí", the restored path erased the raw keys' two characters
    /// from a one-character composed word and took the quote before it too:
    /// `"` `{` `8` Backspace `4` Backspace gave `{` in Surrounding and Forward
    /// Backspace against `"{` in Preedit and Flow.
    #[test]
    fn backspace_after_a_restore_composes_again_keeps_the_text_before_the_word() {
        use crate::config::BracketConfig as B;
        for mode in MODES {
            for (method, bracket, script, want) in [
                (Method::Vni, B::Everywhere, "\"{8\u{8}4\u{8}", "\"{"),
                (Method::Vni, B::Everywhere, "\"[8\u{8}4\u{8}", "\"["),
                (Method::TelexVni, B::Everywhere, "\"{8\u{8}4\u{8}", "\"{"),
                (Method::Vni, B::NonStart, " x{8\u{8}4\u{8}", " x{"),
            ] {
                assert_eq!(
                    typed(method, mode, bracket, script),
                    want,
                    "{script:?} in {mode:?}"
                );
            }
        }
    }

    /// A bracket forwarded as a literal after a restored key must not stay
    /// doubled in the Preedit screen. With VNI and "[ ] thành ơ ư" on "Mọi vị
    /// trí", `}` `6` Backspace `}` leaves a literal bracket in the application
    /// while the old preedit is still shown; the next key or word end then
    /// committed one extra `}`: `}}} ` in Preedit against `}} ` elsewhere.
    #[test]
    fn a_forwarded_bracket_after_a_restored_key_stays_single_in_preedit() {
        use crate::config::BracketConfig as B;
        for mode in MODES {
            for (method, script, want) in [
                (Method::Vni, "}6\u{8}} ", "}} "),
                (Method::Vni, "}6\u{8}}a", "}}a"),
                (Method::Vni, "}6\u{8}}a ", "}}a "),
                (Method::TelexVni, "}6\u{8}} ", "}} "),
            ] {
                assert_eq!(
                    typed(method, mode, B::Everywhere, script),
                    want,
                    "{method:?} {script:?} in {mode:?}"
                );
            }
        }
    }
}

// kept word bracket break
mod kept_word_bracket_break {
    //! kept word bracket break regression tests.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    //! A kept word broken by a bracket ends once in every mode.
    //!
    //! In Telex+VNI a digit that cannot mark a complete syllable keeps the
    //! composition (`ija9` shows `ịa9`). The bracket option then breaks the word
    //! on `[`: bamboo drops its composition, and the kept override outlived it.
    //! Flow saw no composition at the next key and treated the terminator as a
    //! new word, writing the whole word again (`ịa9[ịa9[,`); Preedit and the
    //! inline modes kept the word. The kept text must close on the bracket and
    //! the next key must not repeat it.
    //! Run: cargo test --lib harness_test::kept_word_bracket_break

    use super::*;
    use crate::config::BracketConfig;

    const ALL_MODES: [Mode; 5] = [
        Mode::Preedit,
        Mode::Surrounding,
        Mode::Flow,
        Mode::ForwardBackspace,
        Mode::Off,
    ];

    fn screen_kept(mode: Mode, script: &str) -> String {
        let c = Config {
            method: crate::config::MethodConfig::TelexVni,
            mode: mode.into(),
            abbreviations: false,
            bracket: BracketConfig::NonStart,
            ..Config::default()
        };
        let mut app = new_app_method(
            Method::TelexVni,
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
    fn a_kept_word_broken_by_a_bracket_ends_once_in_every_mode() {
        for mode in ALL_MODES {
            for (keys, ime) in [
                ("ija9[,b", "ịa9[,b"),
                ("ija9[", "ịa9["),
                ("ija9[ ", "ịa9[ "),
                ("ija9[b", "ịa9[b"),
                ("ija9[,b ", "ịa9[,b "),
                ("`ija9[,b", "`ịa9[,b"),
            ] {
                let want = if mode == Mode::Off { keys } else { ime };
                assert_eq!(screen_kept(mode, keys), want, "{keys:?} in {mode:?}");
            }
        }
    }
}

// restored word word end
mod restored_word_word_end {
    //! restored word word end regression tests.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    //! docs/audit/restored-word-at-the-word-end/README.md.
    //!
    //! A Backspace inside a word the doubled key already put on its keys leaves
    //! the keys on screen. The word end must land those keys: `lists`, one
    //! Backspace and a space used to recompose the preedit into `lít`, a word the
    //! user never saw.

    use super::*;

    /// The preedit is the word on screen and Flow's application holds it, so the
    /// word end lands what is there as it stands. The two modes that write the
    /// word end to the application already did, because their text matched the
    /// keys.
    #[test]
    fn a_backspace_inside_the_keys_keeps_them_at_the_word_end() {
        for mode in MODES {
            for (script, want) in [
                ("lists\u{8} ", "list "),
                ("tests\u{8} ", "test "),
                ("horses\u{8} ", "horse "),
            ] {
                assert_eq!(
                    screen_in(Method::Telex, mode, script),
                    want,
                    "{script:?} mode={mode:?}"
                );
            }
        }
    }

    /// The keys only stand until the next key composes: a vowel after the
    /// Backspace starts the word again and takes its mark.
    #[test]
    fn a_key_after_the_backspace_composes_again() {
        for mode in MODES {
            assert_eq!(
                screen_in(Method::Telex, mode, "vie\u{8}jt "),
                "vịt ",
                "mode={mode:?}"
            );
        }
    }

    /// The keys mark belongs to the word it was set on. A key typed after it
    /// composes again, and every later word ends as it should: in Flow the mark
    /// used to outlive its word, because that path writes its keys itself and
    /// never cleared it, so one Backspace made every following word end land the
    /// composed text (`lists`, Backspace, then `guru` gave `gủu`).
    #[test]
    fn the_keys_mark_does_not_outlive_its_word() {
        for mode in MODES {
            for (script, want) in [
                ("lists\u{8} guru ", "list guru "),
                ("lists\u{8} guest ", "list guest "),
                ("lists\u{8} peru ", "list peru "),
                ("lists\u{8} lists\u{8} ", "list list "),
            ] {
                assert_eq!(
                    screen_in(Method::Telex, mode, script),
                    want,
                    "{script:?} mode={mode:?}"
                );
            }
        }
    }
}

// english word end
mod english_word_end {
    //! english word end regression tests.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    //! English words a lenient prefix verdict used to keep composed.
    //!
    //! bamboo's prefix answer is what keeps a word still being typed composed
    //! (`đuo` on its way to `được`), so the engine cannot simply require a whole
    //! syllable. A vowel group or a final no Vietnamese syllable writes is not
    //! something the next key turns into one, though, and once the word is closed
    //! the raw keys are what the user meant.

    use super::*;

    /// Every lowercase word of the machine's list that closed on a group no
    /// syllable writes: the `-ye`/`-ie` tails (`yes`, `diets`, `died`), the `ue`
    /// tail (`guest`), `k` as a final (`ask`), the `uo`/`eu`/`uu` open tails, and
    /// `girfriend`, whose `f` and `r` a tone key made redundant while a vowel
    /// followed them.
    const WORDS: [&str; 38] = [
        "ask",
        "bask",
        "buxom",
        "buyer",
        "buyers",
        "byers",
        "cask",
        "deus",
        "died",
        "diets",
        "dyed",
        "dyer",
        "dyers",
        "dyes",
        "girfriend",
        "guest",
        "guru",
        "guyer",
        "guyers",
        "huron",
        "liens",
        "lyre",
        "mask",
        "myers",
        "peru",
        "purest",
        "pyre",
        "pyrex",
        "quiets",
        "risen",
        "rufous",
        "rufus",
        "siren",
        "sirens",
        "task",
        "truest",
        "vixen",
        "yes",
    ];

    /// The word end gives the raw keys back in every display mode.
    #[test]
    fn an_english_word_comes_back_as_typed() {
        for mode in MODES {
            for w in WORDS {
                let typed = format!("{w} ");
                assert_eq!(
                    screen_in(Method::Telex, mode, &typed),
                    typed,
                    "{w} in {mode:?}"
                );
            }
        }
    }

    /// The method's own escape is a lost key the user asked for: the doubled mark
    /// key right after itself, kept composed even though `j` closes nothing.
    #[test]
    fn the_doubled_key_escape_still_loses_its_one_key() {
        for mode in MODES {
            for (typed, want) in [
                ("pass ", "pas "),
                ("coffee ", "cofee "),
                ("nexxt ", "next "),
                ("pussh ", "push "),
                ("too ", "tô "),
            ] {
                assert_eq!(
                    screen_in(Method::Telex, mode, typed),
                    want,
                    "{typed} in {mode:?}"
                );
            }
        }
    }

    /// Vietnamese words bamboo only calls a prefix stay composed: `gièm` is `gi` +
    /// `èm`, and `Đắk Lắk` is the one `k` a syllable may end on.
    #[test]
    fn a_vietnamese_word_that_is_only_a_prefix_stays_composed() {
        for mode in MODES {
            for (keys, want) in [
                ("gieesng ", "giếng "),
                ("gieengf ", "giềng "),
                ("gieeng ", "giêng "),
                ("giemf ", "gièm "),
                ("giuwowngf ", "giường "),
                ("thuowr ", "thuở "),
                ("tuaanf ", "tuần "),
                ("khuya ", "khuya "),
                ("khuyru ", "khuỷu "),
                ("quyeets ", "quyết "),
                ("nguowif ", "người "),
                ("ddawsk lawsk ", "đắk lắk "),
            ] {
                assert_eq!(
                    screen_in(Method::Telex, mode, keys),
                    want,
                    "{keys} in {mode:?}"
                );
            }
        }
    }

    /// A final consonant no syllable writes needs no space: the key that types it
    /// gives the raw word back.
    #[test]
    fn a_final_no_syllable_has_comes_back_at_once() {
        for mode in MODES {
            for w in [
                "ask", "bask", "cask", "dusk", "husk", "mask", "musk", "rusk", "task", "tusk",
            ] {
                assert_eq!(screen_in(Method::Telex, mode, w), w, "{w} in {mode:?}");
            }
        }
    }

    /// A vowel group a later key can still repair keeps the word composed until the
    /// word end: `uo` becomes `uô` by typing `o` again.
    #[test]
    fn a_group_a_later_key_repairs_waits_for_the_word_end() {
        for mode in MODES {
            assert_eq!(screen_in(Method::Telex, mode, "dduo"), "đuo", "{mode:?}");
            assert_eq!(screen_in(Method::Telex, mode, "dduo "), "dduo ", "{mode:?}");
        }
    }

    /// Enter, Tab and a caret key close the word for the committing modes too: the
    /// shape gives its keys back there exactly as it does on a space, because the
    /// reset now asks the word end the same question. `ýe` then Enter used to stay.
    #[test]
    fn the_keys_come_back_on_enter_and_tab_too() {
        for mode in MODES {
            for (script, want) in [
                ("yes\n", "yes\n"),
                ("yes\t", "yes\t"),
                ("yes>", "yes"),
                ("tiengs\n", "tiengs\n"),
            ] {
                assert_eq!(
                    screen_in(Method::Telex, mode, script),
                    want,
                    "{script:?} in {mode:?}"
                );
            }
        }
    }

    /// A word that composes normally is untouched: the reset only rewrites the
    /// shapes a space would give back as keys.
    #[test]
    fn a_valid_word_is_untouched_on_enter_and_tab() {
        for mode in MODES {
            assert_eq!(
                screen_in(Method::Telex, mode, "vieejt\n"),
                "việt\n",
                "mode={mode:?}"
            );
            assert_eq!(
                screen_in(Method::Telex, mode, "chaof\t"),
                "chào\t",
                "mode={mode:?}"
            );
        }
    }

    /// A mark that lands on the `y` of a `ye` cluster is misplaced the same way
    /// `lìe` is, so the word shows its keys while typing instead of holding `ýe`
    /// until a terminator: `yes`, `myself`, `yesterday`.
    #[test]
    fn a_mark_on_the_y_of_ye_shows_the_keys_while_typing() {
        for mode in MODES {
            for word in ["yes", "myself", "yesterday", "lyre", "pyre", "dyer"] {
                assert_eq!(
                    screen_in(Method::Telex, mode, word),
                    word,
                    "{word} in {mode:?}"
                );
                assert_eq!(
                    screen_in(Method::Telex, mode, &format!("{word} ")),
                    format!("{word} "),
                    "{word} + space in {mode:?}"
                );
            }
        }
    }

    /// A shape that only a terminator can settle still waits for it: `died` holds
    /// `đie` while typing, because `đie` is also the way to `điê` and only the next
    /// key tells them apart.
    #[test]
    fn an_untoned_group_still_waits_for_the_terminator() {
        for mode in MODES {
            assert_eq!(
                screen_in(Method::Telex, mode, "died"),
                "đie",
                "mode={mode:?}"
            );
            assert_eq!(
                screen_in(Method::Telex, mode, "died "),
                "died ",
                "mode={mode:?}"
            );
        }
    }

    /// English words whose shape no Vietnamese word begins with give their keys
    /// back on the key that creates it, not at the terminator: `guét`, `pẻu`,
    /// `puét`, `đye` and the plain letters under them belong to no word.
    #[test]
    fn a_shape_no_word_begins_with_gives_its_keys_back_at_once() {
        for mode in MODES {
            for word in [
                "guest", "guru", "peru", "purest", "truest", "rufus", "quiets", "buyer", "buyers",
                "dyed", "guyer", "guyers",
            ] {
                assert_eq!(
                    screen_in(Method::Telex, mode, word),
                    word,
                    "{word} in {mode:?}"
                );
            }
        }
    }

    /// The shapes the rule must leave alone: the abbreviation `đc` is too short,
    /// `ddroo` and `dduow` still hold a modifier key on its way to `đrô` and `đươ`,
    /// and `quet`, `ddiem`, `ruou` are on the way to real words.
    #[test]
    fn a_vietnamese_shape_keeps_its_composition() {
        for mode in MODES {
            for (script, want) in [
                ("ddc", "đc"),
                ("ddroo", "đroo"),
                ("dduow", "đươ"),
                ("quet", "quet"),
                ("ddiem", "điem"),
                ("ruou", "ruou"),
                ("quyet", "quyet"),
            ] {
                assert_eq!(
                    screen_in(Method::Telex, mode, script),
                    want,
                    "{script:?} in {mode:?}"
                );
            }
        }
    }

    /// A word the engine already gave its keys back to keeps them at the
    /// terminator, even when bamboo calls its composed shape a syllable: `perest`
    /// composes to a `pết` the shape check accepts, and the space landed `pết`
    /// under a screen holding `perest`.
    #[test]
    fn the_keys_on_screen_outlast_a_shape_the_check_would_accept() {
        for mode in MODES {
            for word in ["perest", "peest"] {
                assert_eq!(
                    screen_in(Method::Telex, mode, &format!("{word} ")),
                    format!("{word} "),
                    "{word} in {mode:?}"
                );
            }
        }
    }

    /// The "âm đầu mở rộng" row decides which rare onsets compose: off returns
    /// z and p to their keys like before the row existed, z & p lets the two
    /// loanword onsets keep their syllable, and all four adds f, j and w.
    #[test]
    fn the_onset_row_picks_which_rare_onsets_compose() {
        use crate::config::ExtendedOnsetsConfig as O;
        let screen = |mode: Mode, onsets: O, keys: &str| {
            let mut app = new_app_onsets(
                Method::Telex,
                mode,
                Client::Direct,
                BackspaceToneConfig::WholeChar,
                false,
                onsets,
            );
            for c in keys.chars() {
                app.key(script_key(c));
                after_key(&mut app, Pace::Slow, c);
            }
            app.settle();
            app.screen()
        };
        for mode in [Mode::Preedit, Mode::Flow] {
            // Off: as before the row existed, z and p go back to their keys.
            assert_eq!(screen(mode, O::Off, "zoong "), "zoong ", "{mode:?}");
            assert_eq!(screen(mode, O::Off, "puns "), "puns ", "{mode:?}");
            assert_eq!(screen(mode, O::Off, "peets "), "peets ", "{mode:?}");
            assert_eq!(screen(mode, O::Off, "fuwng "), "fuwng ", "{mode:?}");
            // z & p: the loanword onsets compose, f, j and w do not. A p word
            // with a shape key and a tone key is still two keys over its letters
            // (`peets`, `pawsk`), so the bound counts mark keys, not letters.
            assert_eq!(screen(mode, O::Zp, "zoong "), "zông ", "{mode:?}");
            assert_eq!(screen(mode, O::Zp, "puns "), "pún ", "{mode:?}");
            assert_eq!(screen(mode, O::Zp, "peets "), "pết ", "{mode:?}");
            assert_eq!(screen(mode, O::Zp, "pawsk "), "pắk ", "{mode:?}");
            assert_eq!(screen(mode, O::Zp, "puyeenr "), "puyển ", "{mode:?}");
            assert_eq!(screen(mode, O::Zp, "fuwng "), "fuwng ", "{mode:?}");
            // f, j and w only: they compose, z and p go back to their keys.
            assert_eq!(screen(mode, O::Fjw, "fuwng "), "fưng ", "{mode:?}");
            assert_eq!(screen(mode, O::Fjw, "juans "), "juán ", "{mode:?}");
            assert_eq!(screen(mode, O::Fjw, "zoong "), "zoong ", "{mode:?}");
            assert_eq!(screen(mode, O::Fjw, "peets "), "peets ", "{mode:?}");
            // All four: f, j and w compose too.
            assert_eq!(screen(mode, O::All, "zoong "), "zông ", "{mode:?}");
            assert_eq!(screen(mode, O::All, "fuwng "), "fưng ", "{mode:?}");
            assert_eq!(screen(mode, O::All, "juans "), "juán ", "{mode:?}");
            // And the English words stay as typed in every row.
            for onsets in [O::Off, O::Zp, O::Fjw, O::All] {
                assert_eq!(screen(mode, onsets, "perest "), "perest ", "{mode:?}");
                assert_eq!(screen(mode, onsets, "guest "), "guest ", "{mode:?}");
            }
        }
    }

    /// With the onset row off, a z or p word the dead-end rule would hand back
    /// still composes when its letters begin no English word Telex marks:
    /// `zậy`, `zụng`, `ziết` are Vietnamese typing, `pest`, `pens`, `zest`,
    /// `zoom` are English and stay as typed.
    #[test]
    fn the_rare_onsets_keep_the_words_no_english_word_collides_with() {
        use crate::config::ExtendedOnsetsConfig as O;
        let screen = |mode: Mode, onsets: O, keys: &str| {
            let mut app = new_app_onsets(
                Method::Telex,
                mode,
                Client::Direct,
                BackspaceToneConfig::WholeChar,
                false,
                onsets,
            );
            for c in keys.chars() {
                app.key(script_key(c));
                after_key(&mut app, Pace::Slow, c);
            }
            app.settle();
            app.screen()
        };
        for mode in [Mode::Preedit, Mode::Flow] {
            for (keys, want) in [
                ("zaayj ", "zậy "),
                ("zungj ", "zụng "),
                ("zieets ", "ziết "),
                ("zuwng ", "zưng "),
                // The p side of the same list: b written with p.
                ("puowir ", "pưởi "),
                ("puowcs ", "pước "),
            ] {
                assert_eq!(screen(mode, O::Off, keys), want, "{keys:?} off in {mode:?}");
            }
            for (keys, want) in [
                ("pest ", "pest "),
                ("pens ", "pens "),
                ("zest ", "zest "),
                ("zoom ", "zoom "),
                // p words that collide with an English word: English wins.
                ("peets ", "peets "),
                ("pawsk ", "pawsk "),
                ("pinhf ", "pinhf "),
            ] {
                assert_eq!(screen(mode, O::Off, keys), want, "{keys:?} off in {mode:?}");
            }
            // And the row still wins where it says more: zông is out of the
            // off list (an English word marks zorn), so the row turns it on.
            assert_eq!(screen(mode, O::Zp, "zoong "), "zông ", "{mode:?}");
        }
    }

    /// The shape checks read letters, not case: `LIFE` leaves `LÌE`, the same
    /// misplaced mark as `lìe`, so the keys come back while typing in either case,
    /// and a Vietnamese word in capitals stays composed.
    #[test]
    fn an_uppercase_word_gets_the_same_verdict_as_a_lowercase_one() {
        for mode in MODES {
            for (keys, want) in [
                ("LIFE", "LIFE"),
                ("Life", "Life"),
                ("lIfe", "lIfe"),
                ("YES", "YES"),
                ("TIEENGS", "TIẾNG"),
                ("Tieengs", "Tiếng"),
                ("GUEST", "GUEST"),
                ("PEREST", "PEREST"),
            ] {
                assert_eq!(
                    screen_in(Method::Telex, mode, keys),
                    want,
                    "{keys} in {mode:?}"
                );
            }
        }
        // A rare onset word in capitals composes like the lowercase one.
        use crate::config::ExtendedOnsetsConfig as O;
        let screen = |mode: Mode, onsets: O, keys: &str| {
            let mut e = Engine::new(Method::Telex, mode);
            e.apply_config(&Config {
                method: method_config(Method::Telex),
                mode: mode.into(),
                backspace_tone: BackspaceToneConfig::WholeChar,
                extended_onsets: onsets,
                ..Config::default()
            });
            e.set_client(Some("gtk4-im:test".into()));
            e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
            e.set_uinput_available(true);
            let mut app = App {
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
            };
            for c in keys.chars() {
                app.key(script_key(c));
                after_key(&mut app, Pace::Slow, c);
            }
            app.settle();
            app.screen()
        };
        for mode in MODES {
            for (keys, want) in [("PEETS", "PẾT"), ("PAWSK", "PẮK"), ("ZOONG", "ZÔNG")] {
                assert_eq!(screen(mode, O::Zp, keys), want, "{keys} in {mode:?}");
            }
            assert_eq!(screen(mode, O::Off, "PEETS"), "PEETS", "{mode:?}");
        }
    }

    /// The "âm đầu mở rộng" row widens the onset only: a word that no Vietnamese
    /// syllable could be stays English and returns its keys in every mode.
    /// `fỉe` (from `fire`) used to stay composed in Preedit because the onset
    /// guard kept any f/j/w word, while the inline modes gave `fire` back; the
    /// Microsoft layout `fi#ar@g` split the same way. A real syllable on the row
    /// (`zông`, `fưng`, `juán`, `pết`) composes in every mode that has the engine
    /// on, and OFF keeps the keys.
    #[test]
    fn the_extended_onset_composition_agrees_in_every_mode() {
        use crate::config::ExtendedOnsetsConfig as O;
        const ALL_MODES: [Mode; 5] = [
            Mode::Preedit,
            Mode::Surrounding,
            Mode::Flow,
            Mode::ForwardBackspace,
            Mode::Off,
        ];
        let screen = |method: Method, mode: Mode, onsets: O, keys: &str| {
            let mut app = new_app_onsets(
                method,
                mode,
                Client::Direct,
                BackspaceToneConfig::WholeChar,
                false,
                onsets,
            );
            for c in keys.chars() {
                app.key(script_key(c));
                after_key(&mut app, Pace::Slow, c);
            }
            app.settle();
            app.screen()
        };
        for mode in ALL_MODES {
            for (method, onsets, keys, ime) in [
                // English words stay raw on the row, as everywhere else.
                (Method::Telex, O::All, "fire", "fire"),
                (Method::Telex, O::All, "fire ", "fire "),
                (Method::TelexW, O::All, "fwjw ", "fwjw "),
                (Method::MsLayout, O::All, "fi#ar@g ", "fi#ar@g "),
                (Method::MsLayout, O::All, "fa)0s0i ", "fa)0s0i "),
                (Method::MsLayout, O::All, "fi#a ", "fi#a "),
                // An extended onset is one letter: a consonant cluster after it
                // and a second vowel group (`fdfa@h!`, `pd$iiespa`) stay raw.
                (Method::MsLayout, O::All, "fdfa@h!", "fdfa@h!"),
                (Method::MsLayout, O::All, "fdfa@h! ", "fdfa@h! "),
                (Method::MsLayout, O::All, "pd$iiespa", "pd$iiespa"),
                (Method::MsLayout, O::All, "pd$iiespa ", "pd$iiespa "),
                // A digit in the composed word is never an extended onset syllable.
                (Method::MsLayout, O::All, "ja)8", "ja)8"),
                (Method::MsLayout, O::All, "fa)8", "fa)8"),
                (Method::MsLayout, O::All, "jeex)8", "jeex)8"),
                // A syllable the row's onset can carry stays composed.
                (Method::Telex, O::All, "zoong ", "zông "),
                (Method::Telex, O::All, "fuwng ", "fưng "),
                (Method::Telex, O::All, "juans ", "juán "),
                (Method::Telex, O::Zp, "peets ", "pết "),
                (Method::Telex, O::Off, "zậy ", "zậy "),
            ] {
                let want = if mode == Mode::Off { keys } else { ime };
                assert_eq!(
                    screen(method, mode, onsets, keys),
                    want,
                    "{keys:?} with {method:?} {onsets:?} in {mode:?}"
                );
            }
        }
    }

    /// A tone that landed on a word with an extended onset and a foreign letter
    /// still in it restores the raw keys in every mode. `f}of` on Telex/Telex W
    /// with the onset row on and the bracket option on left Preedit showing
    /// `fỪo` while the inline modes restored `f}of`; the onset guard now lets an
    /// invalid tone-carrying word fall through to the same restore everywhere,
    /// while a real extended-onset syllable (`fuwaf` -> `fừa`) still composes.
    #[test]
    fn an_extended_onset_tone_with_a_foreign_letter_restores_in_every_mode() {
        use crate::config::{BracketConfig, ExtendedOnsetsConfig as O, W2uConfig};
        const ALL_MODES: [Mode; 5] = [
            Mode::Preedit,
            Mode::Surrounding,
            Mode::Flow,
            Mode::ForwardBackspace,
            Mode::Off,
        ];
        let screen = |method: Method, mode: Mode, keys: &str| {
            let c = Config {
                method: method_config(method),
                mode: mode.into(),
                bracket: BracketConfig::NonStart,
                w2u: W2uConfig::NonStart,
                extended_onsets: O::Fjw,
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
            for ch in keys.chars() {
                app.key(script_key(ch));
                after_key(&mut app, Pace::Slow, ch);
            }
            app.settle();
            app.screen()
        };
        for method in [Method::Telex, Method::TelexW] {
            for mode in ALL_MODES {
                for (keys, ime) in [("f}of", "f}of"), ("f}of ", "f}of "), ("fuwaf ", "fừa ")] {
                    let want = if mode == Mode::Off { keys } else { ime };
                    assert_eq!(
                        screen(method, mode, keys),
                        want,
                        "{keys:?} with {method:?} in {mode:?}"
                    );
                }
            }
        }
    }

    /// A Backspace that shortens a word to a shape no Vietnamese syllable writes
    /// gives the keys back on the same key, the way typing that shape does.
    /// Flow's recomposition skipped the shape check, so `đnaa` plus one
    /// Backspace showed `đna` against `ddna` in the other three modes, and the
    /// keys typed after stayed composed (`đnas`).
    #[test]
    fn a_backspace_into_an_impossible_shape_returns_the_keys() {
        for mode in MODES {
            for (keys, want) in [
                ("ddnaa\u{8}", "ddna"),
                ("ddnaa\u{8}\u{8}", "ddn"),
                ("ddnaa\u{8}s", "ddnas"),
                ("ddnaa\u{8} ", "ddna "),
                ("ddnesaa\u{8}", "ddnesa"),
                ("ddnosaa\u{8}", "ddnosa"),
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

// pair rewrite after caret key
mod pair_rewrite_after_caret_key {
    //! pair rewrite after caret key regression tests.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    //! Pair rewrites after a caret key match in every mode.
    //!
    //! With "Gạch ngang dài" on, `-`, Right, `-` gave `-—` in Flow against `—`
    //! in the other modes; with "Hai dấu cách thành dấu chấm" on, space, Right,
    //! space stayed two spaces in Flow against `. ` elsewhere. The caret key
    //! clears `tail` but keeps `last_char`, and the inline modes rewrite from
    //! `last_char` while Flow looked for the previous character in `tail`.
    //! Run: cargo test --lib harness_test::pair_rewrite_after_caret_key

    use super::*;
    use crate::config::Config;

    fn typed(mode: Mode, script: &str) -> String {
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
            em_dash: true,
            double_space_period: true,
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
    fn a_pair_rewrite_after_a_caret_key_matches_in_every_mode() {
        for mode in MODES {
            for (script, want) in [
                ("->-", "—"),
                (" > ", ". "),
                ("a > ", "a. "),
                (" \u{7f} ", ". "),
            ] {
                assert_eq!(typed(mode, script), want, "{script:?} in {mode:?}");
            }
        }
    }
}

// restored word then composed punctuation reopen
mod restored_word_then_composed {
    //! A word auto-restored mid-word and then composed by a later key must
    //! leave the composed word as its quit/reopen record, not the stale raw
    //! keys, so punctuation Backspace and a tone key still edit the word.
    use super::*;

    fn screen(mode: Mode, pace: Pace, script: &str) -> String {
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
        app.screen()
    }

    #[test]
    fn punctuation_backspace_after_a_restored_then_composed_word_reopens_it() {
        for pace in [Pace::Slow, Pace::Fast] {
            for mode in MODES {
                assert_eq!(screen(mode, pace, "uosw,\u{8}r"), "ưở", "{pace:?} {mode:?}");
            }
        }
    }
}

// direct unicode reopen
mod direct_unicode_reopen {
    //! Reopening a directly typed precomposed Vietnamese word in Flow must
    //! not turn its raw keys into Telex digraphs on the next auto-restore.
    use super::*;

    fn screen(mode: Mode, pace: Pace, script: &str) -> String {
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
        app.screen()
    }

    #[test]
    fn reopening_direct_unicode_keeps_its_precomposed_letters() {
        for pace in [Pace::Slow, Pace::Fast] {
            for mode in MODES {
                assert_eq!(
                    screen(mode, pace, "gả!:\u{8}\u{8}ợ"),
                    "gảợ",
                    "{pace:?} {mode:?}"
                );
            }
        }
    }
}

// preedit direct unicode reopen
mod preedit_direct_unicode_reopen {
    //! Reopening a directly typed precomposed Vietnamese word in Preedit
    //! and then typing a terminator must keep the screen word, not replace
    //! it with synthesized Telex raw keys.
    use super::*;

    fn screen(mode: Mode, pace: Pace, script: &str) -> String {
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
        app.screen()
    }

    #[test]
    fn a_terminator_after_reopening_direct_unicode_keeps_it_precomposed() {
        for pace in [Pace::Slow, Pace::Fast] {
            for mode in MODES {
                assert_eq!(
                    screen(mode, pace, "ẻĐ\u{8}8\u{8}'"),
                    "ẻ'",
                    "{pace:?} {mode:?}"
                );
            }
        }
    }
}

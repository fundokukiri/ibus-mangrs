//! Backspace behaviours across every mode: held key, models, encoded width, reopen and restore. Each nested module keeps the regression it guards.

pub(super) use super::*;

// raw revert restore
mod raw_revert_restore {
    //! Removing a wrong extra key that made a valid word show raw keys must
    //! bring the composed word back in the restore Backspace models.

    use super::*;
    use crate::config::BackspaceToneConfig as B;

    /// A word the stray key reverted keeps the restored word past the word
    /// end too: the preedit shows it and every terminator must commit it, not
    /// fall back to the raw keys the restore left behind.
    #[test]
    fn the_restored_word_survives_the_word_end() {
        for mode in MODES {
            for (model, follow) in [
                (B::WholeCharRestore, false),
                (B::WholeCharRestore, true),
                (B::WholeChar, true),
            ] {
                for (script, want) in [
                    ("cheese\u{8} ", "chế "),
                    ("ddod\u{8} ", "đo "),
                    ("cheese\u{8}. ", "chế. "),
                    ("cheese\u{8}\n", "chế\n"),
                ] {
                    let mut app =
                        new_app_method(Method::Telex, mode, Client::Direct, model, follow);
                    for c in script.chars() {
                        app.key(script_key(c));
                        after_key(&mut app, Pace::Slow, c);
                    }
                    app.settle();
                    assert_eq!(app.screen(), want, "{model:?} in {mode:?} for {script:?}");
                }
            }
        }
    }

    /// An English word the prediction model knows is the user's own text:
    /// Backspace deletes a character of it, it is not put back as a
    /// Vietnamese word. No model means no answer either way.
    #[test]
    fn an_english_word_is_not_put_back() {
        let path = std::path::Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/data/model-sample-v2.bin"
        ));
        let model = crate::predict::cached(path).expect("the sample model");
        assert!(crate::engine::is_english_word(
            &Some(model.clone()),
            "hello"
        ));
        assert!(crate::engine::is_english_word(&Some(model), "Hello"));
        assert!(!crate::engine::is_english_word(&None, "hello"));
        let model = crate::predict::cached(path).expect("the sample model");
        assert!(!crate::engine::is_english_word(&Some(model), "chacwsq"));
    }

    #[test]
    fn removing_the_wrong_tail_key_restores_the_word() {
        for mode in MODES {
            for (model, follow, want) in [
                (B::WholeCharRestore, false, "ác"),
                (B::WholeCharRestore, true, "ác"),
                (B::WholeChar, true, "ác"),
            ] {
                let mut app = new_app_method(Method::Telex, mode, Client::Direct, model, follow);
                for c in "acsq\u{8}".chars() {
                    app.key(script_key(c));
                    after_key(&mut app, Pace::Slow, c);
                }
                app.settle();
                assert_eq!(app.screen(), want, "{model:?} in {mode:?}");
            }
        }
    }
}

// backspace held char
mod backspace_held_char {
    //! backspace held char regression tests.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    //! A character typed while Backspace is still down lands after the release.
    //!
    //! In Flow, `ca` + `a` becomes `câ` through an injected Backspace that erases
    //! the old `a` before the `â` commit. Injected Backspaces sent while the
    //! physical Backspace key is still down never reach the application, and the
    //! parked commit lands after the stale timeout anyway: the field showed
    //! `caâ` instead of `câ` (owner log, bug C).
    //! Run: cargo test --lib harness_test::backspace_held_char

    use super::*;

    fn press_backspace_held(app: &mut App) {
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
        app.report();
    }

    fn press_char_while_backspace_held(app: &mut App, c: char) {
        let actions = app.e.process_char(c);
        // The input stack drops injected Backspaces while the physical key is down.
        let kept: Vec<Action> = actions
            .into_iter()
            .filter(|a| {
                !matches!(
                    a,
                    Action::DeleteBefore(_)
                        | Action::InjectBackspaces(_)
                        | Action::InjectMarkerBackspaces(_)
                )
            })
            .collect();
        let forwarded = kept.contains(&Action::Forward);
        app.emit(&kept);
        if forwarded {
            app.insert(&c.to_string());
        }
        app.report();
    }

    fn release_backspace(app: &mut App) {
        app.e.note_backspace_released();
        // The server's main loop wakes on the release through ms_until_tick and
        // runs the tick that replays the held character.
        for _ in 0..8 {
            let actions = app.e.tick();
            app.emit(&actions);
            app.settle();
        }
        app.report();
    }

    #[test]
    fn a_char_typed_while_backspace_is_down_lands_after_the_release() {
        let mut app = new_app_method(
            Method::Telex,
            Mode::Flow,
            Client::Direct,
            BackspaceToneConfig::WholeChar,
            false,
        );
        for c in "cac".chars() {
            app.key(script_key(c));
            after_key(&mut app, Pace::Slow, c);
        }
        app.settle();
        assert_eq!(app.screen(), "cac");
        press_backspace_held(&mut app);
        assert_eq!(app.screen(), "ca");
        press_char_while_backspace_held(&mut app, 'a');
        release_backspace(&mut app);
        assert_eq!(
            app.screen(),
            "câ",
            "the injected delete must wait for the key release"
        );
        app.key(script_key(' '));
        after_key(&mut app, Pace::Slow, ' ');
        app.settle();
        assert_eq!(app.screen(), "câ ");
    }
}

// backspace models
mod backspace_models {
    //! The six Backspace choices, through the key path the application uses.
    //!
    //! `the_six_backspace_choices_differ_where_they_should` drives `Engine::backspace`
    //! directly, which is the replay path of the inline modes. Flow's Backspace
    //! arrives through `backspace_per_key`, and "Lùi từng phím" had no arm there:
    //! it fell through to the plain delete and behaved as "Xóa & hoàn dấu"
    //! (`haj` + Backspace gave `h`, `tieengs` gave `tiến`).

    use super::*;
    use crate::config::BackspaceToneConfig as B;

    const SCRIPTS: [&str; 7] = [
        "haj\u{8}",
        "hasf\u{8}",
        "tieengs\u{8}",
        "chaoff\u{8}",
        "vieejt\u{8}\u{8}",
        "too\u{8}",
        "haj\u{8}\u{8}",
    ];

    const CHOICES: [(&str, B, bool); 6] = [
        ("Gỡ dấu trước", B::ToneFirst, true),
        ("Lùi từng phím", B::UnikeyWalk, true),
        ("Xóa từng ký tự", B::WholeChar, true),
        ("Xóa & nhả phím", B::WholeChar, false),
        ("Xóa & hoàn dấu", B::WholeCharRestore, true),
        ("Xóa đầy đủ", B::WholeCharRestore, false),
    ];

    /// Gỡ dấu strips the tone keys from the raw run; the per-key mask from
    /// the longer run must not survive into the shorter keys and make the
    /// preedit show fewer letters than the screen.
    #[test]
    fn tone_first_strips_the_tone_run_without_losing_a_letter() {
        for method in [Method::Telex, Method::TelexW] {
            for mode in MODES {
                let mut app = new_app_method(
                    method,
                    mode,
                    Client::Relay,
                    BackspaceToneConfig::ToneFirst,
                    true,
                );
                app.e.apply_config(&Config {
                    method: method_config(method),
                    mode: mode.into(),
                    backspace_tone: BackspaceToneConfig::ToneFirst,
                    backspace_tone_follow_style: true,
                    ..Config::default()
                });
                for c in "uxfru\u{8}".chars() {
                    app.key(script_key(c));
                    after_key(&mut app, Pace::Steady, c);
                }
                app.settle();
                assert_eq!(app.screen(), "uu", "{method:?} in {mode:?}");
            }
        }
    }

    /// A doubled tone key leaves the preedit on the raw keys; the first
    /// Backspace restores the mark and the second returns the tone key in
    /// Flow too (`iss` -> `is` -> `í` -> `i`).
    #[test]
    fn returning_the_tone_key_after_an_undone_mark_works_in_flow() {
        for method in [Method::Telex, Method::TelexW] {
            for mode in MODES {
                let mut app =
                    new_app_method(method, mode, Client::Relay, B::WholeCharRestore, true);
                app.e.apply_config(&Config {
                    method: method_config(method),
                    mode: mode.into(),
                    backspace_tone: B::WholeCharRestore,
                    backspace_tone_follow_style: false,
                    ..Config::default()
                });
                for c in "iss\u{8}\u{8}".chars() {
                    app.key(script_key(c));
                    after_key(&mut app, Pace::Slow, c);
                }
                app.settle();
                assert_eq!(app.screen(), "i", "{method:?} in {mode:?}");
            }
        }
    }

    /// A VIQR-style mark inside the word is not a terminator: Backspace under
    /// Gỡ dấu removes the mark in Flow too (`u?(` -> `u(`).
    #[test]
    fn a_mark_key_at_the_tail_is_not_a_terminator_in_flow() {
        for mode in MODES {
            let mut app = new_app_method(
                Method::TelexVniViqr,
                mode,
                Client::Relay,
                B::ToneFirst,
                false,
            );
            app.e.apply_config(&Config {
                method: method_config(Method::TelexVniViqr),
                mode: mode.into(),
                backspace_tone: B::ToneFirst,
                backspace_tone_follow_style: true,
                auto_correct: false,
                ..Config::default()
            });
            for c in "u?(\u{8}".chars() {
                app.key(script_key(c));
                after_key(&mut app, Pace::Slow, c);
            }
            app.settle();
            assert_eq!(app.screen(), "u(", "{mode:?}");
        }
    }

    /// Every choice reads the same in Flow as in Preedit.
    #[test]
    fn every_backspace_choice_agrees_with_preedit() {
        for (name, model, follow) in CHOICES {
            for script in SCRIPTS {
                let screen = |mode: Mode| {
                    let mut app =
                        new_app_method(Method::Telex, mode, Client::Direct, model, !follow);
                    for c in script.chars() {
                        app.key(script_key(c));
                        after_key(&mut app, Pace::Slow, c);
                    }
                    app.settle();
                    app.screen()
                };
                let preedit = screen(Mode::Preedit);
                for mode in [Mode::Surrounding, Mode::Flow, Mode::ForwardBackspace] {
                    assert_eq!(screen(mode), preedit, "{name} {script:?} in {mode:?}");
                }
            }
        }
    }

    /// The walk pops the last key and the mark comes back: `hasf` + Backspace is
    /// `há`, not the `ha` of "Gỡ dấu trước" and not the `h` of "Xóa từng ký tự".
    #[test]
    fn the_unikey_walk_gives_the_key_back_in_flow() {
        let mut app = new_app_method(
            Method::Telex,
            Mode::Flow,
            Client::Direct,
            B::UnikeyWalk,
            false,
        );
        for c in "hasf\u{8}".chars() {
            app.key(script_key(c));
            after_key(&mut app, Pace::Slow, c);
        }
        app.settle();
        assert_eq!(app.screen(), "há");
    }

    /// A word the last key reverted to its raw keys (`tùng` + `g` -> `tungfg`)
    /// is not on screen as a composition: Backspace drops the stray key and the
    /// word comes back, in the three restore models too, which otherwise delete
    /// one character of the raw text. "Xóa từng ký tự" keeps deleting it.
    #[test]
    fn a_reverted_word_comes_back_on_backspace() {
        for (name, model, follow) in CHOICES {
            if !matches!(model, B::WholeCharRestore) {
                continue;
            }
            for mode in MODES {
                let mut app = new_app_method(Method::Telex, mode, Client::Direct, model, !follow);
                for c in "tungfg\u{8}".chars() {
                    app.key(script_key(c));
                    after_key(&mut app, Pace::Slow, c);
                }
                app.settle();
                assert_eq!(app.screen(), "tùng", "{name} in {mode:?}");
            }
        }
        for mode in MODES {
            let mut app = new_app_method(Method::Telex, mode, Client::Direct, B::WholeChar, true);
            for c in "tungfg\u{8}".chars() {
                app.key(script_key(c));
                after_key(&mut app, Pace::Slow, c);
            }
            app.settle();
            assert_eq!(app.screen(), "tùng", "Xóa & nhả phím in {mode:?}");
        }
        // A half-built shape reverted by its last key is plain text: the
        // whole-character models delete its character and leave it alone.
        for (name, model, follow) in CHOICES {
            if !matches!(model, B::WholeChar | B::WholeCharRestore) {
                continue;
            }
            for mode in MODES {
                let mut app = new_app_method(Method::Telex, mode, Client::Direct, model, !follow);
                for c in "push\u{8}".chars() {
                    app.key(script_key(c));
                    after_key(&mut app, Pace::Slow, c);
                }
                app.settle();
                let want = if matches!(model, B::WholeChar) && follow {
                    "pus"
                } else {
                    "pú"
                };
                assert_eq!(app.screen(), want, "{name} in {mode:?}");
            }
        }
    }

    /// "Gỡ dấu trước" drops the tone of a word that visibly carries one, even
    /// when the word is not a valid syllable: `xuf{` shows `xuỜ` and Backspace
    /// leaves `xuƠ`. Flow required a valid syllable and released the word
    /// instead, forwarding a plain delete (`xu`).
    #[test]
    fn tone_first_drops_the_tone_of_a_word_with_a_bracket_vowel() {
        use crate::config::BracketConfig;
        for mode in MODES {
            for (script, want) in [
                ("xuf{\u{8}", "xuƠ"),
                ("xuf[\u{8}", "xuơ"),
                ("xuf{\u{8} ", "xuƠ "),
                ("xuf{\u{8}\u{8}", "xu"),
            ] {
                let mut app =
                    new_app_method(Method::Telex, mode, Client::Direct, B::ToneFirst, false);
                app.e.apply_config(&Config {
                    method: method_config(Method::Telex),
                    mode: mode.into(),
                    bracket: BracketConfig::NonStart,
                    backspace_tone: B::ToneFirst,
                    ..Config::default()
                });
                for c in script.chars() {
                    app.key(script_key(c));
                    after_key(&mut app, Pace::Slow, c);
                }
                app.settle();
                assert_eq!(app.screen(), want, "{script:?} in {mode:?}");
            }
        }
    }
}

// whole char backspace
mod whole_char_backspace {
    //! whole char backspace regression tests.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    //! "Xóa từng ký tự" deletes one character of the screen, whatever the word.
    //!
    //! The whole-char model pops raw keys until the recomposition matches the
    //! shortened text, and rebuilds the composition from re-encoded keys when no
    //! prefix does. Some words reach neither: the tone sits where this machine
    //! would not place it if typed again, so the shortened text is not typeable at
    //! all (`choác` minus `c` is `choá`, which it types `chóa`). The press used to
    //! fall back to popping the tone key, which took the mark off and left the
    //! letter: choác became choac instead of choá.

    use super::*;

    /// The syllables of the dictionary whose shortened form no key order reaches.
    const TONE_PLACED_OUT_OF_REACH: [&str; 128] = [
        "buýt", "choài", "choác", "choán", "choãi", "choạc", "choại", "choẹt", "doãn", "hoài",
        "hoàn", "hoác", "hoán", "hoáy", "hoãn", "hoét", "hoại", "hoạn", "hoạt", "hoải", "hoẹt",
        "huýt", "khoác", "khoái", "khoán", "khoát", "khoáy", "khoèo", "khoét", "khoải", "khoản",
        "khuỵu", "khuỷu", "loài", "loàn", "loát", "loét", "loại", "loạn", "loạt", "loẹt", "nghoèo",
        "ngoài", "ngoàm", "ngoác", "ngoái", "ngoáy", "ngoãn", "ngoèo", "ngoéo", "ngoét", "ngoạc",
        "ngoại", "ngoạm", "ngoạn", "ngoạy", "ngoải", "ngoảy", "ngoẹo", "ngoẻn", "ngoẻo", "nguýt",
        "nhoài", "nhoàm", "nhoáy", "nhoét", "nhoẹt", "nhoẻn", "noãn", "oài", "oàm", "oái", "oán",
        "oát", "oại", "oạp", "oải", "oản", "soài", "soàn", "soái", "soán", "soát", "soạn", "soạt",
        "soải", "suýt", "suỵt", "thoàn", "thoái", "thoán", "thoát", "thoại", "thoạt", "thoải",
        "toài", "toàn", "toác", "toái", "toán", "toát", "toét", "toạc", "toại", "toản", "toẹt",
        "tuýp", "tuýt", "xoài", "xoàm", "xoàn", "xoát", "xoáy", "xoèn", "xoét", "xoạc", "xoạt",
        "xoải", "xoẹt", "xuýt", "đoài", "đoàn", "đoác", "đoái", "đoán", "đoạn", "đoạt", "đoản",
    ];

    /// One press, one character gone: the marked letter keeps its mark while the
    /// character after it is the one that leaves.
    #[test]
    fn whole_char_backspace_deletes_one_character() {
        for mode in MODES {
            for syl in TONE_PLACED_OUT_OF_REACH {
                let Some(keys) = telex(syl, false) else {
                    panic!("{syl} has a letter Telex cannot type");
                };
                let mut app =
                    new_app_with(mode, Client::Direct, BackspaceToneConfig::WholeChar, false);
                for c in keys.chars() {
                    app.key(script_key(c));
                    app.settle();
                }
                assert_eq!(app.screen().trim_end(), syl, "{keys} in {mode:?}");
                app.key(Key::Backspace);
                app.settle();
                let want: String = syl.chars().take(syl.chars().count() - 1).collect();
                assert_eq!(app.screen().trim_end(), want, "{keys} in {mode:?}");
            }
        }
    }

    /// Flow deletes the same character: the press goes to the application, which
    /// holds the word in that mode, and the composition stops tracking it.
    #[test]
    fn flow_deletes_the_same_character() {
        for keys in ["choacs", "buyts", "yeus"] {
            let mut app = new_app_with(
                Mode::Flow,
                Client::Direct,
                BackspaceToneConfig::WholeChar,
                false,
            );
            for c in keys.chars() {
                app.key(script_key(c));
                app.settle();
            }
            let before = app.screen();
            app.key(Key::Backspace);
            app.settle();
            let want: String = before.chars().take(before.chars().count() - 1).collect();
            assert_eq!(app.screen(), want, "{keys}");
        }
    }
}

// preedit backspace shown keys
mod preedit_backspace_shown_keys {
    //! preedit backspace shown keys regression tests.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    //! Backspace in Preedit deletes the word the preedit actually shows. When
    //! bamboo left its output as the raw keys and the superseded tone keys are
    //! dropped, the preedit shows `restore_raw()` (`ifxj}` -> `ij}`); the wrapper
    //! used to stay unaware the screen held those keys, so Backspace committed
    //! the full raw word and forwarded one press, leaving `ifxj` instead of `ij`.
    //! Run: cargo test --lib harness_test::preedit_backspace_shown_keys

    use super::*;

    const ALL_MODES: [Mode; 5] = [
        Mode::Preedit,
        Mode::Surrounding,
        Mode::Flow,
        Mode::ForwardBackspace,
        Mode::Off,
    ];

    fn raw_after_backspaces(script: &str) -> String {
        let mut out = String::new();
        for c in script.chars() {
            if c == '\u{8}' {
                out.pop();
            } else {
                out.push(c);
            }
        }
        out
    }

    fn screen(mode: Mode, script: &str) -> String {
        let mut app = new_app_method(
            Method::TelexW,
            mode,
            Client::Direct,
            BackspaceToneConfig::WholeChar,
            false,
        );
        app.e.apply_config(&Config {
            method: method_config(Method::TelexW),
            mode: mode.into(),
            bracket: crate::config::BracketConfig::Everywhere,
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
    fn backspace_after_superseded_tone_keys_deletes_the_shown_word() {
        for mode in ALL_MODES {
            let script = "ifxj}\u{8}";
            let want = if mode == Mode::Off {
                raw_after_backspaces(script)
            } else {
                "ij".to_string()
            };
            assert_eq!(screen(mode, script), want, "{script:?} in {mode:?}");
        }
    }
}

// viqr backspace duplicate
mod viqr_backspace_duplicate {
    //! viqr backspace duplicate regression tests.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    //! VIQR on default settings: after an invalid key and two Backspaces, a key
    //! typed into the reopened raw word must not duplicate its leading letter in
    //! the inline modes.

    use super::*;
    use crate::config::*;

    #[test]
    fn a_key_after_reopening_the_raw_viqr_word_does_not_duplicate_it() {
        for pace in [Pace::Slow, Pace::Steady, Pace::Fast] {
            for mode in MODES {
                let cfg = Config {
                    method: method_config(Method::Viqr),
                    mode: mode.into(),
                    backspace_tone: BackspaceToneConfig::WholeChar,
                    ..Config::default()
                };
                let mut app = new_app_method(
                    Method::Viqr,
                    mode,
                    Client::Direct,
                    cfg.backspace_tone,
                    !cfg.backspace_tone_follow_style,
                );
                app.e.apply_config(&cfg);
                for ch in "u?e\u{8}6\u{8}e".chars() {
                    app.key(script_key(ch));
                    after_key(&mut app, pace, ch);
                }
                app.settle();
                assert_eq!(app.screen(), "u?e", "{pace:?} in {mode:?}");
            }
        }
    }
}

// reopen word after backspace
mod reopen_word_after_backspace {
    //! reopen word after backspace regression tests.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    //! Erasing a word terminator brings the word before it back live for
    //! editing in every display mode, as Flow's tracked region always did.
    //!
    //! `tin0` + Backspace leaves `tin`; the next key edits that word (`s` gives
    //! `tín`). Preedit, Surrounding and Forward Backspace used to start a fresh
    //! word instead (`tins`), while Flow reopened it. The reopened word keeps its
    //! tone, survives further Backspaces and ends cleanly on a terminator.
    //! Run: cargo test --lib harness_test::reopen_word_after_backspace

    use super::*;

    const ALL_MODES: [Mode; 5] = [
        Mode::Preedit,
        Mode::Surrounding,
        Mode::Flow,
        Mode::ForwardBackspace,
        Mode::Off,
    ];

    fn raw_after_backspaces(script: &str) -> String {
        let mut out = String::new();
        for c in script.chars() {
            if c == '\u{8}' {
                out.pop();
            } else {
                out.push(c);
            }
        }
        out
    }

    fn screen(method: Method, mode: Mode, script: &str) -> String {
        let mut app = new_app_method(
            method,
            mode,
            Client::Direct,
            BackspaceToneConfig::WholeChar,
            false,
        );
        for c in script.chars() {
            app.key(script_key(c));
            after_key(&mut app, Pace::Slow, c);
        }
        app.settle();
        app.screen()
    }

    /// A stray key typed on a reopened word restores the raw keys, and the
    /// Backspace that follows takes the stray key back to the word it came
    /// from, as it does on a live word. Preedit re-entered the reopened word
    /// from an empty previous screen, so it deleted one of the raw keys
    /// instead (`aa ` Backspace `g` Backspace gave `aa` against `â`).
    #[test]
    fn a_stray_key_on_a_reopened_word_is_taken_back() {
        for mode in ALL_MODES {
            for (keys, ime) in [
                ("aa \u{8}g\u{8}", "â"),
                ("aa1\u{8}g\u{8}", "â"),
                ("aa2\u{8}g\u{8}", "â"),
                ("aa \u{8}g\u{8}\u{8}", ""),
                ("ddaay1\u{8}g\u{8}", "đây"),
            ] {
                let want = if mode == Mode::Off {
                    raw_after_backspaces(keys)
                } else {
                    ime.to_string()
                };
                let mut app = new_app_method(
                    Method::Telex,
                    mode,
                    Client::Direct,
                    BackspaceToneConfig::WholeCharRestore,
                    false,
                );
                for c in keys.chars() {
                    app.key(script_key(c));
                    after_key(&mut app, Pace::Slow, c);
                }
                app.settle();
                assert_eq!(app.screen(), want, "{keys:?} in {mode:?}");
            }
        }
    }

    /// An editing key ends the reopened word: with the reopened word still on
    /// screen, Enter or Tab closes it, and the tone key typed after deleting
    /// the newline must not replay the committed word into a new composition.
    /// Preedit and Flow kept the reopened word alive across Enter and Tab, so
    /// `aa ` Backspace Enter Backspace `s` gave `ấ` against `âs`.
    #[test]
    fn an_editing_key_ends_the_reopened_word() {
        for mode in ALL_MODES {
            for (keys, ime) in [
                ("aa \u{8}\n\u{8}s", "âs"),
                ("aa \u{8}\t\u{8}s", "âs"),
                ("aa \u{8}\n\u{8}g", "âg"),
                ("aa1\u{8}\n\u{8}s", "âs"),
            ] {
                let want = if mode == Mode::Off {
                    raw_after_backspaces(keys)
                } else {
                    ime.to_string()
                };
                let mut app = new_app_method(
                    Method::Telex,
                    mode,
                    Client::Direct,
                    BackspaceToneConfig::WholeCharRestore,
                    false,
                );
                for c in keys.chars() {
                    app.key(script_key(c));
                    after_key(&mut app, Pace::Slow, c);
                }
                app.settle();
                assert_eq!(app.screen(), want, "{keys:?} in {mode:?}");
            }
        }
    }

    /// The reopen switch defaults on and controls whether reopening uses
    /// bamboo-core's last-committed transformations instead of the screen
    /// re-encoder, for every method and display mode.
    #[test]
    fn reopen_switch_uses_the_stash_when_on_and_reencodes_when_off() {
        let scene = |method: Method, mode: Mode, keys: &str, reopen: bool| {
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
                backspace_tone: BackspaceToneConfig::WholeChar,
                backspace_tone_follow_style: true,
                reopen_last_committed: reopen,
                ..Config::default()
            });
            for c in keys.chars() {
                app.key(script_key(c));
                after_key(&mut app, Pace::Slow, c);
            }
            app.settle();
            app.screen()
        };
        assert!(Config::default().reopen_last_committed);
        for mode in MODES {
            for (method, keys, want_on, want_off) in [
                (Method::MsLayout, "ti3ng8 \u{8}5", "tiềng", "tiếng5"),
                (Method::VniFrench, "aé \u{8}\"", "à", "á\""),
                (Method::Telex, "tieengs \u{8}s ", "tieengss ", "tieesngs "),
            ] {
                assert_eq!(
                    scene(method, mode, keys, true),
                    want_on,
                    "on {method:?} {keys:?} in {mode:?}"
                );
                assert_eq!(
                    scene(method, mode, keys, false),
                    want_off,
                    "off {method:?} {keys:?} in {mode:?}"
                );
            }
        }
    }

    #[test]
    fn deleting_a_terminator_reopens_the_word_in_every_mode() {
        for mode in ALL_MODES {
            for (method, keys, ime) in [
                (Method::Telex, "tin0\u{8}s", "tín"),
                (Method::Telex, "tin0\u{8}s ", "tín "),
                (Method::Telex, "tin0\u{8}\u{8}s", "tí"),
                (Method::Telex, "tin0\u{8}\u{8} ", "ti "),
                (Method::Telex, "tin0\u{8}\u{8}\u{8}s", "ts"),
                (Method::Telex, "tin0\u{8}f", "tìn"),
                (Method::Telex, "tin0\u{8}0 ", "tin0 "),
                (Method::Telex, "tin0\u{8}\u{8}\u{8}\u{8}", ""),
                (Method::Telex, "chao \u{8}s", "cháo"),
                (Method::Telex, "chao \u{8}as", "chaoas"),
                (Method::Telex, "chao \u{8}as ", "chaoas "),
                (Method::Telex, "chao \u{8}\u{8}s", "chá"),
                (Method::Telex, "chao \u{8}\u{8} ", "cha "),
                (Method::Telex, "chao \u{8}r", "chảo"),
                (Method::Telex, "chao \u{8}gs", "chaogs"),
                (Method::Telex, "chao \u{8}o", "chaoo"),
                (Method::Telex, "chao \u{8}os", "chaoos"),
                (Method::Telex, "a]\u{8}f", "à"),
                (Method::TelexW, "is0\u{8}np", "isnp"),
                (Method::TelexVni, "puj.\u{8}p", "pujp"),
            ] {
                let want = if mode == Mode::Off {
                    raw_after_backspaces(keys)
                } else {
                    ime.to_string()
                };
                assert_eq!(
                    screen(method, mode, keys),
                    want,
                    "{keys:?} with {method:?} in {mode:?}"
                );
            }
        }
    }

    #[test]
    fn the_reopened_word_follows_every_backspace_model() {
        use crate::config::BackspaceToneConfig as B;
        for (name, model, follow) in [
            ("ToneFirst", B::ToneFirst, true),
            ("Unikey", B::UnikeyWalk, true),
            ("WholeChar", B::WholeChar, true),
            ("Restore", B::WholeCharRestore, true),
            ("RestoreNoFollow", B::WholeCharRestore, false),
        ] {
            for script in [
                "tin0\u{8}s",
                "chao \u{8}s",
                "chao \u{8}as",
                "chao \u{8}\u{8}",
                "tin0\u{8}\u{8}",
                "chaof \u{8}f",
            ] {
                let mut screens = Vec::new();
                for mode in MODES {
                    let mut app =
                        new_app_method(Method::Telex, mode, Client::Direct, model, !follow);
                    for c in script.chars() {
                        app.key(script_key(c));
                        after_key(&mut app, Pace::Slow, c);
                    }
                    app.settle();
                    screens.push((mode, app.screen()));
                }
                let first = &screens[0].1;
                assert!(
                    screens.iter().all(|(_, s)| s == first),
                    "{name} {script:?}: {screens:?}"
                );
            }
        }
    }

    /// A stray key after the terminator, erased again, leaves the word and its
    /// terminator on screen, so the Backspace that then erases the terminator
    /// brings the word back live in every mode as Flow's tracked region does.
    /// Preedit, Surrounding and Forward Backspace dropped the reopen record on
    /// the first key, so `chao ` + `h` + two Backspaces + `s` gave `chaos` while
    /// Flow reopened the word (`cháo`). A literal between the terminator and the
    /// caret has to be erased first: deleting only the stray comma leaves the
    /// space, so the next key starts a new word.
    #[test]
    fn a_stray_key_erased_again_keeps_the_word_reopenable() {
        for mode in ALL_MODES {
            for (method, keys, ime) in [
                (Method::Telex, "chao h\u{8}\u{8}s", "cháo"),
                (Method::Telex, "chao h\u{8}\u{8}f", "chào"),
                (Method::Telex, "chao nhi\u{8}\u{8}\u{8}\u{8}s", "cháo"),
                (Method::Telex, "chao h\u{8}\u{8}\u{8}s", "chá"),
                (Method::Telex, "chao ,\u{8}\u{8}s", "cháo"),
                (Method::Telex, "chao ,\u{8}s", "chao s"),
                (Method::Vni, "i h\u{8}\u{8}4", "ĩ"),
            ] {
                let want = if mode == Mode::Off {
                    raw_after_backspaces(keys)
                } else {
                    ime.to_string()
                };
                assert_eq!(
                    screen(method, mode, keys),
                    want,
                    "{keys:?} with {method:?} in {mode:?}"
                );
            }
        }
    }

    /// A terminator typed right after the reopened word still sees the reopened
    /// word, exactly like the Surrounding, Flow and Forward Backspace modes whose
    /// wrapper kept it live. Preedit's re-entry skipped terminators (to protect
    /// idle-commit), so a bracket after Backspace composed from an empty word
    /// instead of staying literal (`e][` Backspace `]` gave `e]ư` against `e]]`).
    #[test]
    fn a_terminator_after_reopening_edits_the_reopened_word() {
        for mode in ALL_MODES {
            for (method, script, ime) in [
                (Method::Telex, "e][\u{8}]", "e]]"),
                (Method::Telex2, "j'\u{8}]", "j]"),
                (Method::Viqr, "a,\u{8}[", "a["),
            ] {
                let want = if mode == Mode::Off {
                    raw_after_backspaces(script)
                } else {
                    ime.to_string()
                };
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
                    bracket: crate::config::BracketConfig::Everywhere,
                    ..Config::default()
                });
                for c in script.chars() {
                    app.key(script_key(c));
                    after_key(&mut app, Pace::Slow, c);
                }
                app.settle();
                assert_eq!(app.screen(), want, "{method:?} {script:?} in {mode:?}");
            }
        }
    }

    /// A digit that closed a word is a terminator too: erasing it after another
    /// key was typed and erased gives the word back to the composition, so the
    /// next tone key marks it (`ma1 ` + two Backspaces + `r` is `mả`). Flow's
    /// reopened-word branch only knew the punctuation terminators, so the next
    /// key started a new word (`mar`) while the other modes reopened it.
    #[test]
    fn a_digit_that_closed_the_word_still_reopens_it() {
        for mode in ALL_MODES {
            for (method, keys, ime) in [
                (Method::Telex, "ma1 \u{8}\u{8}r", "mả"),
                (Method::Telex, "ma14\u{8}\u{8}r", "mả"),
                (Method::Telex, "tin0.\u{8}\u{8}s", "tín"),
                (Method::Telex, "chao1.\u{8}\u{8}s", "cháo"),
            ] {
                let want = if mode == Mode::Off {
                    raw_after_backspaces(keys)
                } else {
                    ime.to_string()
                };
                assert_eq!(
                    screen(method, mode, keys),
                    want,
                    "{keys:?} with {method:?} in {mode:?}"
                );
            }
        }
    }

    /// A word released to the application closes the reopen window: the screen
    /// holds committed text between the terminator and the caret, so a later
    /// Backspace must not reopen the word before the terminator. The record
    /// outlived the released `ixfy` (after the digit `4` ended `g`), and
    /// `g4ixfy` + two Backspaces + `g` gave Preedit `g4igg` against `g4ixg` in
    /// the other modes.
    #[test]
    fn a_released_word_drops_the_reopen_record() {
        for mode in ALL_MODES {
            for (method, keys, ime) in [
                (Method::Telex, "g4ixfy\u{8}\u{8}g", "g4ixg"),
                (Method::Telex, "g4ixfy\u{8}\u{8} ", "g4ix "),
                (Method::Telex, "g4ixfy\u{8}\u{8}a", "g4ixa"),
                (Method::Telex, "g4ixy\u{8}\u{8}g", "g4ig"),
            ] {
                let want = if mode == Mode::Off {
                    raw_after_backspaces(keys)
                } else {
                    ime.to_string()
                };
                assert_eq!(
                    screen(method, mode, keys),
                    want,
                    "{keys:?} with {method:?} in {mode:?}"
                );
            }
        }
    }

    /// Reopening a word after a terminator under a legacy charset rebuilds the
    /// composition from the Unicode word, not from its encoded screen bytes.
    /// With VNI and TCVN3, `ky2` space Backspace `q` keeps the stale encoded
    /// `kỳ` (`ku1q`) in Preedit and Flow against the raw keys `ky2q` in
    /// Surrounding and Forward Backspace.
    #[test]
    fn a_reopened_word_in_a_legacy_charset_uses_the_unicode_screen() {
        use crate::config::CharsetConfig as C;
        for mode in MODES {
            for charset in [C::Tcvn3, C::Viscii, C::Vps] {
                for (script, want) in [
                    ("ky2 \u{8}q", "ky2q"),
                    ("ky2 \u{8}q ", "ky2q "),
                    ("ky2 \u{8}e ", "ky2e "),
                ] {
                    let mut app = new_app_method(
                        Method::Vni,
                        mode,
                        Client::Direct,
                        BackspaceToneConfig::WholeChar,
                        false,
                    );
                    app.e.apply_config(&Config {
                        method: method_config(Method::Vni),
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
                    assert_eq!(
                        app.screen(),
                        want,
                        "{script:?} with {charset:?} in {mode:?}"
                    );
                }
            }
        }
    }

    /// In the inline modes the reopened word's screen region must be the
    /// encoded legacy text too, not the Unicode word: with VNI and the VNI
    /// charset, `ky2` space Backspace `q` gave `kky2q` in Surrounding and
    /// Forward Backspace against `ky2q` in Preedit and Flow.
    #[test]
    fn a_reopened_word_in_a_legacy_charset_erases_the_encoded_screen() {
        use crate::config::CharsetConfig as C;
        for mode in MODES {
            for charset in [C::Vni, C::Nfd, C::Viqr, C::Cp1258] {
                for (script, want) in [
                    ("ky2 \u{8}q", "ky2q"),
                    ("ky2 \u{8}q ", "ky2q "),
                    ("ky2 \u{8}e ", "ky2e "),
                ] {
                    let mut app = new_app_method(
                        Method::Vni,
                        mode,
                        Client::Direct,
                        BackspaceToneConfig::WholeChar,
                        false,
                    );
                    app.e.apply_config(&Config {
                        method: method_config(Method::Vni),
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
                    assert_eq!(
                        app.screen(),
                        want,
                        "{script:?} with {charset:?} in {mode:?}"
                    );
                }
            }
        }
    }

    /// Flow must reopen the word before a digit terminator when that digit is
    /// erased later too: with Telex default settings, `d2a` Backspace `g`
    /// Backspace `e` Backspace Backspace `d` gives `đ` in Preedit, Surrounding
    /// and Forward Backspace but `dd` in Flow.
    #[test]
    fn flow_reopens_a_digit_terminator_after_intervening_keys() {
        for mode in MODES {
            assert_eq!(
                screen(Method::Telex, mode, "d2a\u{8}g\u{8}e\u{8}\u{8}d"),
                "đ",
                "without trailing space, {mode:?}"
            );
            assert_eq!(
                screen(Method::Telex, mode, "d2a\u{8}g\u{8}e\u{8}\u{8}d "),
                "đ ",
                "with trailing space, {mode:?}"
            );
        }
    }

    /// Backspacing into a restored non-Vietnamese word down to its first vowel
    /// must leave that letter live for editing, as typing and deleting the
    /// terminator alone did (`u ` + Backspace + `s` gives `ú` in every mode).
    /// Preedit, Surrounding and Forward Backspace kept the restored raw state
    /// and appended `s` (`us`), while Flow recomposed (`ú`).
    #[test]
    fn deleting_into_a_restored_word_keeps_the_letter_live() {
        for mode in MODES {
            for (keys, want) in [
                ("uwuw \u{8}\u{8}\u{8}\u{8}s", "ú"),
                ("uwuw \u{8}\u{8}\u{8}\u{8}s ", "ú "),
                ("uwuw \u{8}\u{8}\u{8}\u{8}f", "ù"),
                ("eror \u{8}\u{8}\u{8}\u{8}s", "é"),
            ] {
                assert_eq!(
                    screen(Method::Telex, mode, keys),
                    want,
                    "{keys:?} in {mode:?}"
                );
            }
        }
    }

    /// Backspacing from a reopened word into a shortened screen the wrapper
    /// cannot compose (`tool` -> `too`) released the word and lost the reopen
    /// state, so `to` + `f` appended in the inline modes (`tof`) while Flow
    /// recomposed (`tò`). The raw-restored shorten path has to keep going.
    #[test]
    fn backspacing_through_an_untypeable_prefix_keeps_the_word_live() {
        for mode in MODES {
            for (keys, want) in [
                ("tool \u{8}\u{8}\u{8}f", "tò"),
                ("tool \u{8}\u{8}\u{8}s", "tó"),
                ("tool \u{8}\u{8}\u{8}x", "tõ"),
                ("toool \u{8}\u{8}\u{8}f", "tò"),
            ] {
                assert_eq!(
                    screen(Method::Telex, mode, keys),
                    want,
                    "{keys:?} in {mode:?}"
                );
            }
        }
    }

    /// Deleting the reopened word and then its preceding terminator must bring
    /// the word before that terminator back live, as Flow's tracked screen does.
    /// `xin chao ` + six Backspaces leaves `xin`; `f` used to append (`xinf`)
    /// in the inline modes against `xìn` in Flow, and `a.b ` + three Backspaces
    /// + `1` gave `a1` against `á`.
    #[test]
    fn backspacing_past_a_reopened_word_reopens_the_word_before_the_terminator() {
        for mode in MODES {
            for (method, keys, want) in [
                (
                    Method::Telex,
                    "xin chao \u{8}\u{8}\u{8}\u{8}\u{8}\u{8}f",
                    "xìn",
                ),
                (
                    Method::Telex,
                    "xin chao \u{8}\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}s",
                    "xí",
                ),
                (Method::TelexVni, "a.b \u{8}\u{8}\u{8}1", "á"),
                (Method::Vni, "a.b \u{8}\u{8}\u{8}1", "á"),
            ] {
                assert_eq!(
                    screen(method, mode, keys),
                    want,
                    "{keys:?} {method:?} in {mode:?}"
                );
            }
        }
    }

    /// The reopened word in VIQR: `đ` is encoded as two screen characters
    /// (`dd`), so `ddd`, space and two Backspaces leave `d` on screen and the
    /// following `o` makes `do` in every mode. Preedit and Flow erased the whole
    /// encoded letter (`o`).
    #[test]
    fn a_reopened_viqr_word_erases_by_screen_character() {
        use crate::config::CharsetConfig as C;
        for mode in MODES {
            for (script, want) in [
                ("ddd \u{8}\u{8}", "d"),
                ("ddd \u{8}\u{8}o", "do"),
                ("ddd \u{8}\u{8}a", "da"),
            ] {
                let cfg = Config {
                    method: method_config(Method::Telex),
                    charset: C::Viqr,
                    mode: mode.into(),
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
                for ch in script.chars() {
                    app.key(script_key(ch));
                    after_key(&mut app, Pace::Slow, ch);
                }
                app.settle();
                assert_eq!(app.screen(), want, "{script:?} in {mode:?}");
            }
        }
    }

    /// Flow must keep reopening the word as Backspace crosses more than one
    /// word boundary: default Telex, `xin chao ban` space + ten Backspaces
    /// leaves `xin`, and `s` gives `xín` in the inline modes against `xins` in
    /// Flow.
    #[test]
    fn flow_reopens_the_word_after_crossing_two_word_boundaries() {
        for mode in MODES {
            for (keys, want) in [
                (
                    "xin chao ban \u{8}\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}s",
                    "xín",
                ),
                (
                    "toi la nguoi \u{8}\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}f",
                    "tòi",
                ),
                (
                    "khong co gi \u{8}\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}s",
                    "khón",
                ),
            ] {
                assert_eq!(
                    screen(Method::Telex, mode, keys),
                    want,
                    "{keys:?} in {mode:?}"
                );
            }
        }
    }

    /// Flow keeps reopening across a third word boundary too: default Telex,
    /// `toi la nguoi viet` space + twelve Backspaces leaves `toi la`, and `a`
    /// makes `toi lâ` in every mode.
    #[test]
    fn flow_reopens_the_word_after_crossing_three_word_boundaries() {
        for mode in MODES {
            for (keys, want) in [
            (
                "toi la nguoi viet \u{8}\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}a",
                "toi lâ",
            ),
            (
                "toi la nguoi viet \u{8}\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}a ",
                "toi lâ ",
            ),
        ] {
            assert_eq!(
                screen(Method::Telex, mode, keys),
                want,
                "{keys:?} in {mode:?}"
            );
        }
        }
    }

    /// Telex 2 and Telex W reopen the remaining word after Backspace crosses
    /// several words like Telex does: default config, `hello world` space and
    /// ten Backspaces leaves `he`, and `s` makes `hé` in every mode.
    #[test]
    fn telex2_and_telex_w_reopen_after_crossing_word_boundaries() {
        for mode in MODES {
            for method in [Method::Telex2, Method::TelexW] {
                for (keys, want) in [
                    (
                        "hello world \u{8}\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}s",
                        "hé",
                    ),
                    (
                        "hello world \u{8}\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}s ",
                        "hé ",
                    ),
                ] {
                    assert_eq!(
                        screen(method, mode, keys),
                        want,
                        "{keys:?} {method:?} in {mode:?}"
                    );
                }
            }
        }
    }

    /// Backspacing a restored raw word down under the mark-first Backspace
    /// models leaves the shortened raw screen (`useo` -> `use`), not a fresh
    /// composition that gives `s` its tone (`úe`).
    #[test]
    fn a_restored_word_shortened_under_mark_first_models_keeps_the_raw_screen() {
        for mode in MODES {
            for method in [Method::Telex, Method::Telex2, Method::TelexW] {
                for tone in [
                    BackspaceToneConfig::ToneFirst,
                    BackspaceToneConfig::UnikeyWalk,
                ] {
                    let cfg = Config {
                        method: method_config(method),
                        mode: mode.into(),
                        backspace_tone: tone,
                        ..Config::default()
                    };
                    let mut app = new_app_method(
                        method,
                        mode,
                        Client::Direct,
                        tone,
                        !cfg.backspace_tone_follow_style,
                    );
                    app.e.apply_config(&cfg);
                    for ch in "useo \u{8}\u{8}".chars() {
                        app.key(script_key(ch));
                        after_key(&mut app, Pace::Slow, ch);
                    }
                    app.settle();
                    assert_eq!(app.screen(), "use", "{method:?} {tone:?} in {mode:?}");
                }
            }
        }
    }

    /// One Backspace too many at an empty line must not resurrect the first
    /// letter of the erased word in a legacy charset: Telex, TCVN3, `lists`
    /// space + seven Backspaces + `j` gives `j`, not `lj`.
    #[test]
    fn an_extra_backspace_at_an_empty_line_does_not_resurrect_a_legacy_word() {
        use crate::config::CharsetConfig as C;
        for mode in MODES {
            for method in [Method::Telex, Method::Telex2, Method::TelexW] {
                for charset in [C::Tcvn3, C::Vni, C::Viqr] {
                    for (keys, want) in [
                        ("lists \u{8}\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}j", "j"),
                        ("tests \u{8}\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}j", "j"),
                    ] {
                        let cfg = Config {
                            method: method_config(method),
                            mode: mode.into(),
                            charset,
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
                        for ch in keys.chars() {
                            app.key(script_key(ch));
                            after_key(&mut app, Pace::Slow, ch);
                        }
                        app.settle();
                        assert_eq!(
                            app.screen(),
                            want,
                            "{method:?} {charset:?} {keys:?} in {mode:?}"
                        );
                    }
                }
            }
        }
    }

    /// Backspacing an English word after a Vietnamese word leaves the earlier
    /// letter live so Telex composes it: default Telex, `a lists` + six
    /// Backspaces leaves `a`, and the next `a` makes `â` in every mode.
    #[test]
    fn a_prefix_letter_left_after_backspace_stays_live() {
        for mode in MODES {
            for method in [
                Method::Telex,
                Method::Telex2,
                Method::TelexW,
                Method::TelexVni,
            ] {
                let cfg = Config {
                    method: method_config(method),
                    mode: mode.into(),
                    backspace_tone: BackspaceToneConfig::WholeChar,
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
                for ch in "a lists\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}a".chars() {
                    app.key(script_key(ch));
                    after_key(&mut app, Pace::Slow, ch);
                }
                app.settle();
                assert_eq!(app.screen(), "â", "{method:?} in {mode:?}");
            }
        }
    }
}

// legacy midword restore
mod legacy_midword_restore {
    //! legacy midword restore regression tests.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    //! A legacy charset keeps the raw keys mid-word for a shape that cannot be
    //! Vietnamese, as Preedit and Unicode do.
    //!
    //! With Telex and a legacy charset (NFD, TCVN3, VNI, VIQR, VISCII, VPS,
    //! Windows 1258), typing `sure` shows the raw keys in Preedit but the
    //! composed encoded word (`sũe`, `sñe`, ...) in Surrounding, Flow and Forward
    //! Backspace until the terminator restores it.
    //! Run: cargo test --lib harness_test::legacy_midword_restore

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
    fn an_impossible_word_keeps_its_raw_keys_mid_word_in_every_legacy_charset() {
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
                assert_eq!(typed(mode, charset, "sure"), "sure", "{charset:?} {mode:?}");
                assert_eq!(
                    typed(mode, charset, "sure "),
                    "sure ",
                    "{charset:?} {mode:?} at word end"
                );
            }
        }
    }
}

// bracket backspace recompose
mod bracket_backspace_recompose {
    //! bracket backspace recompose regression tests.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    //! Backspace over a composition holding bracket keys recomposes the raw keys
    //! the way live typing built them: the uppercase `{` stays `Ơ` (Telex 2) and
    //! a dropped bracket word (`aaa[`) is not erased whole.

    use super::*;
    use crate::config::*;

    fn run(method: Method, mode: Mode, pace: Pace, cfg: &Config, script: &str) -> String {
        let mut c = cfg.clone();
        c.method = method_config(method);
        c.mode = mode.into();
        let mut app = new_app_method(
            method,
            mode,
            Client::Direct,
            c.backspace_tone,
            !c.backspace_tone_follow_style,
        );
        app.e.apply_config(&c);
        for ch in script.chars() {
            app.key(script_key(ch));
            after_key(&mut app, pace, ch);
        }
        app.settle();
        app.screen()
    }

    #[test]
    fn backspace_after_an_uppercase_bracket_keeps_its_case() {
        let cfg = Config {
            auto_correct: false,
            bracket: BracketConfig::NonStart,
            backspace_tone: BackspaceToneConfig::ToneFirst,
            ..Config::default()
        };
        for pace in [Pace::Slow, Pace::Steady, Pace::Fast] {
            for (script, want) in [("{a\u{8}", "Ơ"), ("{a\u{8}n", "Ơn"), ("{a\u{8} ", "Ơ ")] {
                for mode in MODES {
                    assert_eq!(
                        run(Method::Telex2, mode, pace, &cfg, script),
                        want,
                        "{pace:?} {script:?} in {mode:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn backspace_after_a_dot_in_a_bracket_composition_only_removes_the_dot() {
        let cfg = Config {
            bracket: BracketConfig::Everywhere,
            backspace_tone: BackspaceToneConfig::ToneFirst,
            ..Config::default()
        };
        for pace in [Pace::Slow, Pace::Steady, Pace::Fast] {
            for (script, want) in [("aaa[.\u{8}", "aa["), ("aaa[.\u{8} ", "aa[ ")] {
                for mode in MODES {
                    assert_eq!(
                        run(Method::TelexVniViqr, mode, pace, &cfg, script),
                        want,
                        "{pace:?} {script:?} in {mode:?}"
                    );
                }
            }
        }
    }

    /// The removed "Xóa & nhả phím" choice left old configs with
    /// wholechar + follow_style false; the row now shows Từng ký tự, so the
    /// engine must delete one character and not hand the tone key back.
    #[test]
    fn a_legacy_wholechar_false_config_deletes_one_character() {
        let cfg = Config::from_toml(
            "backspace_tone = \"wholechar\"\nbackspace_tone_follow_style = false\n",
        );
        for mode in MODES {
            assert_eq!(
                run(Method::Telex, mode, Pace::Slow, &cfg, "haj\u{8}"),
                "h",
                "{mode:?}"
            );
        }
    }

    /// Backspacing out of a released raw-restored word leaves the remaining
    /// letter live, as Flow already tracks it: `owg` + two Backspaces keeps `o`
    /// in the word, so the following `n]` is `on]` in every mode (a bracket
    /// cannot attach after the final `n`), not `onư` in the inline modes.
    #[test]
    fn a_released_word_shortened_by_backspace_stays_live_in_the_inline_modes() {
        let cfg = Config {
            bracket: BracketConfig::Everywhere,
            backspace_tone: BackspaceToneConfig::WholeChar,
            ..Config::default()
        };
        for mode in MODES {
            for (script, want) in [
                ("owg\u{8}\u{8}n]", "on]"),
                ("owg\u{8}\u{8}n}", "on}"),
                ("owg\u{8}\u{8}n{", "on{"),
            ] {
                assert_eq!(
                    run(Method::Telex, mode, Pace::Slow, &cfg, script),
                    want,
                    "{script:?} in {mode:?}"
                );
            }
        }
    }
}

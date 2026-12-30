//! Legacy charset display, encoded widths and tone removal in Flow.

pub(super) use super::*;

// charset flow tone removal
mod charset_flow_tone_removal {
    //! charset flow tone removal regression tests.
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
}

// charset flow word end
mod charset_flow_word_end {
    //! charset flow word end regression tests.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    //! A legacy charset word end in Flow lands the encoded word once.
    //!
    //! The encodings that change character counts (NFD, VNI, VIQR, Windows 1258)
    //! hold two characters for one marked letter (`e` plus a mark). Flow's
    //! per-key batch already shows those two characters, and the word end must
    //! replace or extend them, not delete by the Unicode letter count and commit
    //! the word again: `ef ` became `ee` plus the mark.
    //! Run: cargo test --lib harness_test::charset_flow_word_end

    use super::*;
    use crate::config::CharsetConfig;

    fn typed(method: Method, mode: Mode, charset: CharsetConfig, script: &str) -> String {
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
            charset,
            backspace_tone: BackspaceToneConfig::WholeChar,
            ..Config::default()
        });
        for ch in script.chars() {
            app.key(script_key(ch));
            after_key(&mut app, Pace::Slow, ch);
        }
        app.settle();
        app.screen()
    }

    #[test]
    fn a_legacy_word_end_lands_the_word_once_in_every_mode() {
        use CharsetConfig as C;
        for mode in MODES {
            for (charset, script, want) in [
                (C::Nfd, "ef ", "e\u{300} "),
                (C::Nfd, "as ", "a\u{301} "),
                (C::Vni, "ef ", "e\u{f8} "),
                (C::Vni, "as ", "a\u{f9} "),
                (C::Vni, "aa ", "a\u{e2} "),
                (C::Viqr, "ef ", "e` "),
                (C::Viqr, "as ", "a' "),
                (C::Viqr, "aa ", "a^ "),
                (C::Cp1258, "ef ", "e\u{cc} "),
                (C::Cp1258, "as ", "a\u{ec} "),
            ] {
                assert_eq!(
                    typed(Method::Telex, mode, charset, script),
                    want,
                    "{script:?} in {charset:?} {mode:?}"
                );
            }
        }
    }

    /// Backspace in Flow erases the whole letter, not one code unit of the
    /// legacy encoding: a marked letter is two characters in NFD, VNI, VIQR and
    /// Windows 1258, and one forwarded Backspace only took the mark away
    /// (`ef` Backspace left `e` in Flow against an empty field elsewhere).
    #[test]
    fn a_legacy_backspace_erases_the_whole_letter_in_every_mode() {
        use CharsetConfig as C;
        for mode in MODES {
            for (charset, script, want) in [
                (C::Nfd, "ef\u{8}", ""),
                (C::Nfd, "as\u{8}", ""),
                (C::Nfd, "ef\u{8}q", "q"),
                (C::Nfd, "ef\u{8} ", " "),
                (C::Vni, "ef\u{8}", ""),
                (C::Vni, "as\u{8}", ""),
                (C::Vni, "aa\u{8}", ""),
                (C::Viqr, "ef\u{8}", ""),
                (C::Viqr, "dd\u{8}", ""),
                (C::Cp1258, "ef\u{8}", ""),
            ] {
                assert_eq!(
                    typed(Method::Telex, mode, charset, script),
                    want,
                    "{script:?} in {charset:?} {mode:?}"
                );
            }
        }
    }
}

// preedit legacy charset display
mod preedit_legacy_charset_display {
    //! preedit legacy charset display regression tests.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    //! Preedit displays the chosen legacy charset while typing, matching the
    //! committed modes: VNI `boy1` shows `boyù` on the last key instead of the
    //! Unicode `boý`, and Telex 2 VIQR `]` shows `u+` instead of `ư`.
    //! Run: cargo test --lib harness_test::preedit_legacy_charset_display

    use super::*;
    use crate::config::*;

    fn typed(
        method: Method,
        charset: CharsetConfig,
        auto_correct: bool,
        script: &str,
    ) -> Vec<String> {
        let cfg = Config {
            method: method_config(method),
            charset,
            auto_correct,
            mode: Mode::Preedit.into(),
            ..Config::default()
        };
        let mut app = new_app_method(
            method,
            Mode::Preedit,
            Client::Direct,
            cfg.backspace_tone,
            !cfg.backspace_tone_follow_style,
        );
        app.e.apply_config(&cfg);
        let mut screens = Vec::new();
        for ch in script.chars() {
            app.key(script_key(ch));
            after_key(&mut app, Pace::Slow, ch);
            app.settle();
            screens.push(app.screen());
        }
        screens
    }

    #[test]
    fn preedit_shows_the_legacy_encoded_text_while_typing() {
        assert_eq!(
            typed(Method::TelexVni, CharsetConfig::Vni, false, "boy1"),
            vec!["b", "bo", "boy", "boyù"]
        );
        assert_eq!(
            typed(Method::TelexVni, CharsetConfig::Vni, false, "boy1\u{8}"),
            vec!["b", "bo", "boy", "boyù", "bo"]
        );
        assert_eq!(
            typed(Method::Telex2, CharsetConfig::Viqr, true, "]"),
            vec!["u+"]
        );
        assert_eq!(
            typed(Method::Telex2, CharsetConfig::Viqr, true, "w"),
            vec!["u+"]
        );
    }

    /// Backspace restoring the raw keys of a marked word must keep showing the
    /// chosen legacy charset: VNI `ddd` Backspace `0` space shows `ñ0 `, not
    /// Unicode `đ0 `, like the committed modes.
    #[test]
    fn preedit_after_backspace_uses_the_legacy_charset() {
        for (charset, script, want) in [
            (CharsetConfig::Vni, "ddd\u{8}0 ", "ñ0 "),
            (CharsetConfig::Vni, "ddd\u{8} ", "ñ "),
            (CharsetConfig::VietwareX, "ddd\u{8}? ", "â? "),
        ] {
            let screens = typed(Method::Vni, charset, true, script);
            assert_eq!(
                screens.last().map(String::as_str),
                Some(want),
                "{charset:?} {script:?}: {screens:?}"
            );
        }
    }

    /// A word stepping past the 32-slot overflow boundary commits the finished
    /// part in Preedit: with a legacy charset it must be encoded there like every
    /// other commit (VNI `dd` + 31 `a` + space commits `dd...`, not Unicode `đ...`).
    #[test]
    fn preedit_commits_the_encoded_word_at_the_overflow_boundary() {
        let script = format!("dd{} ", "a".repeat(31));
        let want = format!("dd{} ", "a".repeat(31));
        let screens = typed(Method::Vni, CharsetConfig::Viqr, true, &script);
        assert_eq!(
            screens.last().map(String::as_str),
            Some(want.as_str()),
            "{screens:?}"
        );
    }
}

mod legacy_reopened_word_restore {
    //! A reopened word followed by an impossible letter restores the raw keys
    //! in every mode under a legacy charset too.
    use super::*;
    use crate::config::{CharsetConfig, Config};

    fn screen(mode: Mode, script: &str) -> String {
        let mut app = new_app_method(
            Method::Telex,
            mode,
            Client::Direct,
            BackspaceToneConfig::WholeCharRestore,
            false,
        );
        app.e.apply_config(&Config {
            method: method_config(Method::Telex),
            mode: mode.into(),
            charset: CharsetConfig::Tcvn3,
            backspace_tone: BackspaceToneConfig::WholeCharRestore,
            backspace_tone_follow_style: true,
            ..Config::default()
        });
        for c in script.chars() {
            app.key(script_key(c));
            after_key(&mut app, Pace::Slow, c);
        }
        app.settle();
        app.screen()
    }

    /// TCVN3 encodes `Ò` as one byte (`ß`), and the reopened word after the
    /// erased space kept the composed letter in Preedit and Flow when the next
    /// key made the word impossible: `Of` Space Backspace `C` gave `ßC` against
    /// the raw `OfC` in Surrounding and Forward Backspace (and in Unicode).
    #[test]
    fn a_stray_key_on_a_reopened_word_keeps_the_raw_keys_in_every_mode() {
        for mode in MODES {
            for script in ["Of \u{8}C", "Of/\u{8}C", "Of,\u{8}C"] {
                assert_eq!(screen(mode, script), "OfC", "{script:?} in {mode:?}");
            }
        }
    }
}

mod legacy_backspace_keeps_composed_letter {
    use super::*;
    use crate::config::{CharsetConfig, Config};
    #[test]
    fn a_backspace_on_a_composed_legacy_word_keeps_the_encoded_letter() {
        for (charset, cs) in [
            (CharsetConfig::Vni, crate::bamboo_wrapper::Charset::Vni),
            (CharsetConfig::Tcvn3, crate::bamboo_wrapper::Charset::Tcvn3),
        ] {
            let want = crate::bamboo_wrapper::encode(cs, "ư");
            for mode in MODES {
                let mut app = new_app_method(
                    Method::TelexW,
                    mode,
                    Client::Direct,
                    BackspaceToneConfig::WholeCharRestore,
                    false,
                );
                app.e.apply_config(&Config {
                    method: method_config(Method::TelexW),
                    mode: mode.into(),
                    charset,
                    backspace_tone: BackspaceToneConfig::WholeCharRestore,
                    backspace_tone_follow_style: true,
                    ..Config::default()
                });
                for c in "wd\u{8}".chars() {
                    app.key(script_key(c));
                    after_key(&mut app, Pace::Slow, c);
                }
                app.settle();
                assert_eq!(app.screen(), want, "{charset:?} in {mode:?}");
            }
        }
    }

    #[test]
    fn a_restored_tone_word_recomposes_after_a_stray_key_in_every_mode() {
        let want = "chào";
        for (charset, cs) in [
            (CharsetConfig::Vni, crate::bamboo_wrapper::Charset::Vni),
            (CharsetConfig::Tcvn3, crate::bamboo_wrapper::Charset::Tcvn3),
        ] {
            let encoded = crate::bamboo_wrapper::encode(cs, want);
            for mode in MODES {
                let mut app = new_app_method(
                    Method::Telex,
                    mode,
                    Client::Relay,
                    BackspaceToneConfig::WholeCharRestore,
                    true,
                );
                app.e.apply_config(&Config {
                    method: method_config(Method::Telex),
                    mode: mode.into(),
                    charset,
                    backspace_tone: BackspaceToneConfig::WholeCharRestore,
                    backspace_tone_follow_style: true,
                    ..Config::default()
                });
                for c in "chaofq\u{8}".chars() {
                    app.key(script_key(c));
                    after_key(&mut app, Pace::Slow, c);
                }
                app.settle();
                assert_eq!(app.screen(), encoded, "{charset:?} in {mode:?}");
            }
        }
    }

    #[test]
    fn a_telex2_word_recomposes_in_preedit_with_a_legacy_charset() {
        for (charset, cs) in [
            (CharsetConfig::Vni, crate::bamboo_wrapper::Charset::Vni),
            (CharsetConfig::Tcvn3, crate::bamboo_wrapper::Charset::Tcvn3),
        ] {
            let encoded = crate::bamboo_wrapper::encode(cs, "ưc");
            for mode in MODES {
                let mut app = new_app_method(
                    Method::Telex2,
                    mode,
                    Client::Direct,
                    BackspaceToneConfig::WholeCharRestore,
                    true,
                );
                app.e.apply_config(&Config {
                    method: method_config(Method::Telex2),
                    mode: mode.into(),
                    charset,
                    backspace_tone: BackspaceToneConfig::WholeCharRestore,
                    backspace_tone_follow_style: false,
                    ..Config::default()
                });
                for c in "wc \u{8}f\u{8}".chars() {
                    app.key(script_key(c));
                    after_key(&mut app, Pace::Steady, c);
                }
                app.settle();
                assert_eq!(app.screen(), encoded, "{charset:?} in {mode:?}");
            }
        }
    }
}

// charset flow repeated w
mod charset_flow_repeated_w {
    //! Flow on a legacy charset must not duplicate a repeated w key after
    //! punctuation.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    use super::*;
    use crate::config::*;

    #[test]
    fn a_flow_legacy_word_after_punctuation_keeps_both_w_keys() {
        for method in [Method::TelexW, Method::Telex2] {
            for (script, want) in [("a:wwp", "a:wwp"), ("y:wwpx", "y:wwpx")] {
                for mode in MODES {
                    for pace in [Pace::Slow, Pace::Fast] {
                        let cfg = Config {
                            method: method_config(method),
                            mode: mode.into(),
                            charset: CharsetConfig::Tcvn3,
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
                        for ch in script.chars() {
                            app.key(script_key(ch));
                            after_key(&mut app, pace, ch);
                        }
                        app.settle();
                        assert_eq!(
                            app.screen(),
                            want,
                            "{method:?} {mode:?} {pace:?} {script:?}"
                        );
                    }
                }
            }
        }
    }
}

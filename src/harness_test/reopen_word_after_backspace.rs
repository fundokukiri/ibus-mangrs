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
                let mut app = new_app_method(Method::Telex, mode, Client::Direct, model, !follow);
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

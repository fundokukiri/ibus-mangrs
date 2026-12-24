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

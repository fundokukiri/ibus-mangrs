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

/// Every choice reads the same in Flow as in Preedit.
#[test]
fn every_backspace_choice_agrees_with_preedit() {
    for (name, model, follow) in CHOICES {
        for script in SCRIPTS {
            let screen = |mode: Mode| {
                let mut app = new_app_method(Method::Telex, mode, Client::Direct, model, !follow);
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
        assert_eq!(app.screen(), "tungf", "Xóa từng ký tự in {mode:?}");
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
            assert_eq!(app.screen(), "pus", "{name} in {mode:?}");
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
            let mut app = new_app_method(Method::Telex, mode, Client::Direct, B::ToneFirst, false);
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

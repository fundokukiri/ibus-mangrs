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
fn a_sentence_end_still_starts_a_capitalized_word() {
    for mode in MODES {
        assert_eq!(
            typed(mode, true, "chao. tieengs "),
            "chao. Tiếng ",
            "{mode:?}"
        );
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

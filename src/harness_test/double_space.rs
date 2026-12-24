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

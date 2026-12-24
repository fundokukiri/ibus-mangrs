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

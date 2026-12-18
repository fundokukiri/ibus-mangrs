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
        forwarded_backspaces: 0,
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

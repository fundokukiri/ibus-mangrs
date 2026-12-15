//! "Hai dấu cách thành dấu chấm": the second space replaces the first with a
//! period (`xin  chao` -> `xin. chao`). Flow kept the pair raw: its space ends
//! an empty word on the word-end path, which never ran the inline rewrite.

use super::*;

fn app(mode: Mode, double_space: bool) -> App {
    let mut e = Engine::new(Method::Telex, mode);
    e.apply_config(&Config {
        method: method_config(Method::Telex),
        mode: mode.into(),
        backspace_tone: BackspaceToneConfig::WholeChar,
        double_space_period: double_space,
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
    let mut app = app(mode, double_space);
    for c in keys.chars() {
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
        assert_eq!(typed(mode, true, "xin   chao"), "xin.. chao", "{mode:?}");
        // Off, the two spaces stay.
        assert_eq!(typed(mode, false, "xin  chao"), "xin  chao", "{mode:?}");
    }
    // Every mode agrees with Preedit where the screen has room for both
    // spaces; a leading pair differs elsewhere already, and Flow follows it.
    for keys in ["xin  chao", "xin  ", "xin   chao", "  x"] {
        let preedit = typed(Mode::Preedit, true, keys);
        assert_eq!(typed(Mode::Flow, true, keys), preedit, "{keys:?}");
    }
}

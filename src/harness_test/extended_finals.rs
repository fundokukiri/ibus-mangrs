//! "Âm cuối mở rộng": `g`, `k`, `n k`, `h` stand for `ng`, `c`, `nh` so a tone
//! lands the same whether it comes before or after the final. bamboo-core
//! already composes these; the engine's own restore rule read the short final
//! as one no syllable writes and handed the keys back, so the row did nothing.

use super::*;

fn app(method: Method, mode: Mode, extended_finals: bool) -> App {
    let mut e = Engine::new(method, mode);
    e.apply_config(&Config {
        method: method_config(method),
        mode: mode.into(),
        backspace_tone: BackspaceToneConfig::WholeChar,
        extended_finals,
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

fn typed(method: Method, mode: Mode, extended_finals: bool, keys: &str) -> String {
    let mut app = app(method, mode, extended_finals);
    for c in keys.chars() {
        app.key(script_key(c));
        after_key(&mut app, Pace::Slow, c);
    }
    app.settle();
    app.screen()
}

/// The eight rows of bamboo-core's extended finals table, in every mode.
#[test]
fn the_extended_finals_row_composes_in_every_mode() {
    let cases = [
        (Method::Telex, "nhuwgx", "nhữg"),
        (Method::Telex, "nhuwxg", "nhữg"),
        (Method::Telex, "khoks", "khók"),
        (Method::Telex, "khosk", "khók"),
        (Method::Telex, "minkf", "mìnk"),
        (Method::Telex, "mifnk", "mìnk"),
        (Method::Vni, "nhu7g4", "nhữg"),
        (Method::Vni, "nhu74g", "nhữg"),
        (Method::Vni, "khok1", "khók"),
        (Method::Vni, "kho1k", "khók"),
        (Method::Vni, "mink2", "mìnk"),
        (Method::Vni, "mi2nk", "mìnk"),
        (Method::Viqr, "nhu+g~", "nhữg"),
        (Method::Viqr, "nhu+~g", "nhữg"),
        (Method::Viqr, "khok'", "khók"),
        (Method::Viqr, "kho'k", "khók"),
    ];
    for (method, keys, want) in cases {
        for mode in MODES {
            assert_eq!(typed(method, mode, true, keys), want, "{keys} in {mode:?}");
        }
        // Off, the keys are what the user typed: the row is opt-in.
        for mode in MODES {
            assert_eq!(
                typed(method, mode, false, keys),
                keys,
                "off: {keys} in {mode:?}"
            );
        }
    }
    // A word end lands the same word.
    assert_eq!(
        typed(Method::Telex, Mode::Preedit, true, "nhuwgx "),
        "nhữg "
    );
    // A short final that is not a stand-in still restores: `ask` ends on `k`
    // only while it stands for `c`, and `as` + `l` cannot be a word at all.
    assert_eq!(typed(Method::Telex, Mode::Preedit, true, "aslk"), "aslk");
}

/// A kept word is the user's own digits, and a word whose final does not stand
/// for another one is untouched by the row.
#[test]
fn the_extended_finals_row_leaves_a_plain_word_alone() {
    for mode in MODES {
        assert_eq!(typed(Method::Telex, mode, true, "tung"), "tung");
        assert_eq!(typed(Method::Telex, mode, true, "tùng"), "tùng");
    }
}

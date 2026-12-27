//! Shorthand expansion across every display mode.

pub(super) use super::*;

use crate::config::{Config, MacroTimingConfig};

fn screen(mode: Mode, script: &str) -> String {
    screen_with(mode, MacroTimingConfig::Preview, script)
}

fn screen_with(mode: Mode, timing: MacroTimingConfig, script: &str) -> String {
    let mut app = new_app_method(
        Method::Telex,
        mode,
        Client::Direct,
        BackspaceToneConfig::WholeCharRestore,
        false,
    );
    app.e
        .macros
        .set_entries([("vn".to_string(), "Việt Nam".to_string())].into_iter());
    app.e.apply_config(&Config {
        method: method_config(Method::Telex),
        mode: mode.into(),
        macro_enabled: true,
        macro_timing: timing,
        ..Config::default()
    });
    for c in script.chars() {
        app.key(script_key(c));
        after_key(&mut app, Pace::Slow, c);
    }
    app.settle();
    app.screen()
}

/// A shorthand shows its expansion on its last key as a preview: a letter
/// typed right after cancels it and continues the raw keys in every mode
/// (`vn` `X` gives `vnX`), while a word end lands the expanded word.
#[test]
fn a_shorthand_preview_is_taken_back_by_the_next_key() {
    for mode in MODES {
        for (keys, want) in [("vn ", "Việt Nam "), ("vn", "Việt Nam"), ("vnX", "vnX")] {
            assert_eq!(screen(mode, keys), want, "{keys:?} in {mode:?}");
        }
    }
}

/// Backspace takes the preview back to the shorter raw keys in every mode,
/// including Flow, which waits for the key release before reverting.
#[test]
fn a_shorthand_preview_reverts_on_backspace_in_every_mode() {
    for mode in MODES {
        assert_eq!(screen(mode, "vn\u{8}"), "v", "{mode:?}");
        assert_eq!(
            screen_with(mode, MacroTimingConfig::Instant, "vn\u{8}"),
            "v",
            "{mode:?}"
        );
    }
}

/// Instant timing keeps the replacement when the next key arrives.
#[test]
fn instant_shorthand_keeps_the_replacement() {
    for mode in MODES {
        for (keys, want) in [
            ("vn ", "Việt Nam "),
            ("vn", "Việt Nam"),
            ("vnX", "Việt NamX"),
        ] {
            assert_eq!(
                screen_with(mode, MacroTimingConfig::Instant, keys),
                want,
                "{keys:?} in {mode:?}"
            );
        }
    }
}

/// Word-end timing keeps the keys raw until a terminator lands the word.
#[test]
fn word_end_shorthand_waits_for_the_terminator() {
    for mode in MODES {
        for (keys, want) in [("vn ", "Việt Nam "), ("vn", "vn"), ("vnX", "vnX")] {
            assert_eq!(
                screen_with(mode, MacroTimingConfig::WordEnd, keys),
                want,
                "{keys:?} in {mode:?}"
            );
        }
    }
}

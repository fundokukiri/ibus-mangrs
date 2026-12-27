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

/// A Backspace inside a shorthand word blocks the word-end expansion of
/// the raw keys left behind (`vna` Backspace + Space stays `vn `), except
/// under PreviewAfterBackspace which previews the expansion again.
#[test]
fn backspace_blocks_the_word_end_expansion_until_the_word_ends() {
    let terms = ["vna\u{8} ", "vna\u{8}\n", "vna\u{8}-", "vna\u{8}\t"];
    for mode in MODES {
        for timing in [MacroTimingConfig::Preview, MacroTimingConfig::WordEnd] {
            for script in terms {
                let want = match script.chars().last() {
                    Some(' ') => "vn ",
                    Some('\n') => "vn\n",
                    Some('-') => "vn-",
                    Some('\t') => "vn\t",
                    _ => unreachable!(),
                };
                assert_eq!(
                    screen_with(mode, timing, script),
                    want,
                    "{timing:?} {script:?} in {mode:?}"
                );
            }
            assert_eq!(
                screen_with(mode, timing, "vn\u{8}n "),
                "Việt Nam ",
                "{timing:?} in {mode:?}"
            );
        }
        assert_eq!(
            screen_with(mode, MacroTimingConfig::PreviewAfterBackspace, "vna\u{8} "),
            "Việt Nam ",
            "{mode:?}"
        );
    }
}

/// The optional PreviewAfterBackspace timing reopens the preview after
/// Backspace returns to the shorthand's raw keys in every mode.
#[test]
fn preview_after_backspace_reopens_in_every_mode() {
    for mode in MODES {
        assert_eq!(
            screen_with(mode, MacroTimingConfig::PreviewAfterBackspace, "vna\u{8}"),
            "Việt Nam",
            "{mode:?}"
        );
        assert_eq!(
            screen_with(
                mode,
                MacroTimingConfig::PreviewAfterBackspace,
                "vna\u{8}\u{8}"
            ),
            "v",
            "{mode:?}"
        );
        assert_eq!(
            screen_with(mode, MacroTimingConfig::PreviewAfterBackspace, "vnX"),
            "vnX",
            "{mode:?}"
        );
    }
}

/// PreviewAfterBackspace on vna Backspace emits one combined delete, not two
/// adjacent DeleteBefore actions that clients collapse to one.
#[test]
fn the_backspace_preview_rewrite_has_one_delete() {
    for mode in [Mode::Surrounding, Mode::ForwardBackspace] {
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
            macro_timing: MacroTimingConfig::PreviewAfterBackspace,
            ..Config::default()
        });
        for c in "vna".chars() {
            app.key(script_key(c));
        }
        let actions = app.e.backspace().unwrap_or_default();
        let deletes: Vec<u32> = actions
            .iter()
            .filter_map(|a| match a {
                Action::DeleteBefore(n) => Some(*n),
                _ => None,
            })
            .collect();
        assert_eq!(deletes, vec![3], "{mode:?}: {actions:?}");
        assert!(
            actions
                .iter()
                .any(|a| matches!(a, Action::Commit(t) if t == "Việt Nam")),
            "{mode:?}: {actions:?}"
        );
    }
}

/// In VIQR a dot after a shorthand's last consonant is a full stop, so the
/// shorthand expands in Preedit as it does in the other modes.
#[test]
fn viqr_dot_after_a_shorthand_expands_in_every_mode() {
    for mode in MODES {
        let mut app = new_app_method(
            Method::Viqr,
            mode,
            Client::Direct,
            BackspaceToneConfig::WholeCharRestore,
            false,
        );
        app.e
            .macros
            .set_entries([("vn".to_string(), "Việt Nam".to_string())].into_iter());
        app.e.apply_config(&Config {
            method: method_config(Method::Viqr),
            mode: mode.into(),
            macro_enabled: true,
            macro_timing: MacroTimingConfig::Preview,
            ..Config::default()
        });
        for c in "vn.".chars() {
            app.key(script_key(c));
            after_key(&mut app, Pace::Slow, c);
        }
        app.settle();
        assert_eq!(app.screen(), "Việt Nam.", "{mode:?}");
    }
}

/// In VIQR a dot after a vowel is a tone mark, not a word end, so a
/// shorthand preview is taken back and the raw word composes in every mode.
#[test]
fn viqr_dot_after_a_vowel_composes_instead_of_expanding() {
    for mode in MODES {
        let mut app = new_app_method(
            Method::Viqr,
            mode,
            Client::Direct,
            BackspaceToneConfig::WholeCharRestore,
            false,
        );
        app.e
            .macros
            .set_entries([("ko".to_string(), "không".to_string())].into_iter());
        app.e.apply_config(&Config {
            method: method_config(Method::Viqr),
            mode: mode.into(),
            macro_enabled: true,
            macro_timing: MacroTimingConfig::PreviewAfterBackspace,
            macro_expand_valid_words: true,
            ..Config::default()
        });
        for c in "ko.".chars() {
            app.key(script_key(c));
            after_key(&mut app, Pace::Slow, c);
        }
        app.settle();
        assert_eq!(app.screen(), "kọ", "{mode:?}");
    }
}

/// In VNI French a hyphen after a consonant-only shorthand is a word end,
/// not a tone mark, so the shorthand expands in Preedit too.
#[test]
fn vni_french_hyphen_after_a_shorthand_expands_in_every_mode() {
    for mode in MODES {
        let mut app = new_app_method(
            Method::VniFrench,
            mode,
            Client::Direct,
            BackspaceToneConfig::UnikeyWalk,
            false,
        );
        app.e
            .macros
            .set_entries([("vn".to_string(), "Việt Nam".to_string())].into_iter());
        app.e.apply_config(&Config {
            method: method_config(Method::VniFrench),
            mode: mode.into(),
            macro_enabled: true,
            macro_timing: MacroTimingConfig::Preview,
            ..Config::default()
        });
        for c in "vn-".chars() {
            app.key(script_key(c));
            after_key(&mut app, Pace::Slow, c);
        }
        app.settle();
        assert_eq!(app.screen(), "Việt Nam-", "{mode:?}");
    }
}

/// In Microsoft layout `!` types a letter, not a terminator, so a shorthand
/// preview either reverts (Preview) or flushes (Instant) the same in Preedit
/// as in the other modes.
#[test]
fn ms_layout_bang_after_a_shorthand_agrees_in_every_mode() {
    for mode in MODES {
        for (timing, want) in [
            (MacroTimingConfig::Preview, "vn!"),
            (MacroTimingConfig::Instant, "Việt NamĂ"),
            (MacroTimingConfig::PreviewAfterBackspace, "vn!"),
            (MacroTimingConfig::WordEnd, "vn!"),
        ] {
            let mut app = new_app_method(
                Method::MsLayout,
                mode,
                Client::Direct,
                BackspaceToneConfig::WholeCharRestore,
                false,
            );
            app.e
                .macros
                .set_entries([("vn".to_string(), "Việt Nam".to_string())].into_iter());
            app.e.apply_config(&Config {
                method: method_config(Method::MsLayout),
                mode: mode.into(),
                macro_enabled: true,
                macro_timing: timing,
                ..Config::default()
            });
            for c in "vn!".chars() {
                app.key(script_key(c));
                after_key(&mut app, Pace::Slow, c);
            }
            app.settle();
            assert_eq!(app.screen(), want, "{timing:?} in {mode:?}");
        }
    }
}

/// Backspace back to the shorthand's raw keys stays raw in Preedit too,
/// matching the inline modes (`vna` Backspace gives `vn`).
#[test]
fn backspace_to_the_raw_keys_does_not_reopen_the_preview() {
    for mode in MODES {
        assert_eq!(screen(mode, "vna\u{8}"), "vn", "{mode:?}");
    }
}

/// Cancelling the preview and typing the next letter is one commit after
/// the erase, not two: a client keeping only the last commit must still
/// show `vna`.
#[test]
fn a_preview_cancel_and_its_next_letter_are_one_commit() {
    for mode in [Mode::Surrounding, Mode::ForwardBackspace] {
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
            macro_timing: MacroTimingConfig::Preview,
            ..Config::default()
        });
        app.key(script_key('v'));
        app.key(script_key('n'));
        let actions = app.e.process_char('a');
        let commits: Vec<&str> = actions
            .iter()
            .filter_map(|a| match a {
                Action::Commit(text) => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(commits, vec!["vna"], "{mode:?}: {actions:?}");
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

//! Picking a suggestion strip candidate while a browser completion selection
//! stands (Flow mode).
// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku

use super::*;

mod flow_pick_with_completion {
    use super::*;
    use crate::config::{AutocompleteFix, Config};

    /// Chrome's inline completion selection stands while the Flow suggestion
    /// strip is up: picking the first candidate must spend one extra
    /// Backspace on that selection, as every other Flow rewrite does.
    #[test]
    fn flow_pick_pays_for_the_completion_selection() {
        for fix in [AutocompleteFix::Raw, AutocompleteFix::Marker] {
            let mut app = new_app_method(
                Method::Telex,
                Mode::Flow,
                Client::Relay,
                BackspaceToneConfig::WholeChar,
                false,
            );
            app.e.apply_config(&Config {
                method: method_config(Method::Telex),
                mode: Mode::Flow.into(),
                suggest_words: true,
                dodge_inline_autocomplete: true,
                autocomplete_fix: fix,
                ..Config::default()
            });
            app.e.set_app_name(Some("wayland:google-chrome".into()));
            app.e.model = Some(crate::engine::tests::sample_model());
            app.key(script_key('h'));
            after_key(&mut app, Pace::Slow, 'h');
            app.e.set_surrounding("h".into(), 1);
            app.e.set_surrounding_with_anchor("hello".into(), 5, 1);
            assert!(
                app.e.completion_selection_stands(),
                "{fix:?}: the completion selection is armed"
            );
            let actions = app.e.accept_candidate(0);
            assert!(!actions.is_empty(), "{fix:?}: the pick is accepted");
            match fix {
                AutocompleteFix::Raw => assert!(
                    actions
                        .iter()
                        .any(|a| matches!(a, Action::InjectBackspaces(n) if *n == 2)),
                    "{fix:?}: one delete for the selection and one for our letter: {actions:?}"
                ),
                AutocompleteFix::Marker => assert!(
                    actions
                        .iter()
                        .any(|a| matches!(a, Action::InjectMarkerBackspaces(n) if *n == 2)),
                    "{fix:?}: the marker style pays for both with the dot: {actions:?}"
                ),
            }
        }
    }
}

// pick after prefix fast
mod pick_after_prefix_fast {
    //! A fast Flow burst that offers suggestions after punctuation must
    //! accept a pick, erasing only the word and keeping the prefix.
    use super::*;
    use crate::config::Config;

    #[test]
    fn a_pick_after_punctuation_is_accepted_at_fast_pace() {
        for mode in MODES {
            let mut app = new_app_method(
                Method::Telex,
                mode,
                Client::Direct,
                BackspaceToneConfig::WholeChar,
                false,
            );
            app.e.apply_config(&Config {
                method: method_config(Method::Telex),
                mode: mode.into(),
                suggest_words: true,
                ..Config::default()
            });
            app.e.model = Some(crate::engine::tests::sample_model());
            for c in "a;h".chars() {
                app.key(script_key(c));
                after_key(&mut app, Pace::Fast, c);
            }
            let actions = app.e.accept_candidate(0);
            assert!(!actions.is_empty(), "{mode:?}: pick accepted: {actions:?}");
        }
    }
}

// pick after literal bracket
mod pick_after_literal_bracket {
    //! A suggestion pick after a literal bracket kept before the word must
    //! accept and erase only the word, keeping the bracket.
    use super::*;
    use crate::config::{BracketConfig, Config};

    #[test]
    fn a_pick_after_a_literal_bracket_is_accepted() {
        for mode in MODES {
            for pace in [Pace::Slow, Pace::Fast] {
                let mut app = new_app_method(
                    Method::Telex,
                    mode,
                    Client::Direct,
                    BackspaceToneConfig::WholeChar,
                    false,
                );
                app.e.apply_config(&Config {
                    method: method_config(Method::Telex),
                    mode: mode.into(),
                    bracket: BracketConfig::NonStart,
                    suggest_words: true,
                    ..Config::default()
                });
                app.e.model = Some(crate::engine::tests::sample_model());
                for c in "[h".chars() {
                    app.key(script_key(c));
                    after_key(&mut app, pace, c);
                }
                let actions = app.e.accept_candidate(0);
                assert!(
                    !actions.is_empty(),
                    "{mode:?} {pace:?}: pick accepted: {actions:?} screen={:?}",
                    app.screen()
                );
                app.emit(&actions);
                assert!(
                    app.screen().starts_with('['),
                    "{mode:?} {pace:?}: pick kept the bracket: {:?}",
                    app.screen()
                );
            }
        }
    }
}

// pick after reopened word
mod pick_after_reopened_word {
    //! Backspace over the space after a word reopens that word for editing
    //! in the committing modes; the strip must offer the word's own list
    //! again so a pick replaces the word instead of falling through.
    use super::*;
    use crate::config::Config;

    #[test]
    fn a_pick_after_backspacing_the_space_replaces_the_reopened_word() {
        for mode in [Mode::Surrounding, Mode::Flow, Mode::ForwardBackspace] {
            for pace in [Pace::Slow, Pace::Fast] {
                let mut app = new_app_method(
                    Method::Telex,
                    mode,
                    Client::Direct,
                    BackspaceToneConfig::WholeChar,
                    false,
                );
                app.e.apply_config(&Config {
                    method: method_config(Method::Telex),
                    mode: mode.into(),
                    suggest_words: true,
                    ..Config::default()
                });
                app.e.model = Some(crate::engine::tests::sample_model());
                for c in "l h\u{8}\u{8}".chars() {
                    app.key(script_key(c));
                    after_key(&mut app, pace, c);
                }
                let actions = app.e.accept_candidate(0);
                assert!(
                    !actions.is_empty(),
                    "{mode:?} {pace:?}: pick accepted after reopening: {:?} {:?}",
                    app.screen(),
                    actions
                );
            }
        }
    }
}

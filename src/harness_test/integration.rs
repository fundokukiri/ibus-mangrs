//! Integration paths: per-app tuning rules, inline emoji close and X11 without surrounding report.

pub(super) use super::*;

// app rule tuning
mod app_rule_tuning {
    //! app rule tuning regression tests.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    //! The per-app dialog's Backspace choice and retone choice apply to the app.
    //!
    //! The dialog stores these per app (`app_tuning.<pattern>`): the second half
    //! of "Xoá dấu bằng Backspace" (`backspace_tone_follow_style`) and the
    //! committed-word retone (`retone_committed`). Both reach the effective
    //! config but the engine's rule-override pass once missed them, so the app
    //! kept the global answer.
    //! Run: cargo test --lib harness_test::app_rule_tuning

    use super::*;

    fn app_with_rule(cfg: Config, mode: Mode) -> App {
        let mut app = new_app_method(
            Method::Telex,
            mode,
            Client::Direct,
            BackspaceToneConfig::WholeChar,
            false,
        );
        app.e.set_app_name(Some("fooapp".into()));
        app.e.apply_config(&cfg);
        app
    }

    fn rule_config(mode: Mode) -> Config {
        let mut cfg = Config {
            mode: match mode {
                Mode::Preedit => crate::config::ModeConfig::Preedit,
                Mode::Surrounding => crate::config::ModeConfig::Surrounding,
                Mode::Flow => crate::config::ModeConfig::Flow,
                Mode::ForwardBackspace => crate::config::ModeConfig::ForwardBackspace,
                Mode::Off => crate::config::ModeConfig::Off,
            },
            backspace_tone: BackspaceToneConfig::WholeChar,
            backspace_tone_follow_style: true,
            ..Config::default()
        };
        cfg.app_rules.push(crate::config::AppRule {
            pattern: "fooapp".into(),
            mode: cfg.mode,
        });
        cfg
    }

    /// "Lấy lại phím dấu" on for one app: Backspace on `tiếng` hands the `s` back
    /// (`tiêng`) instead of deleting the `g` (`tiến`).
    #[test]
    fn a_rule_takes_the_tone_key_back_in_every_mode() {
        let tuning = crate::app_tuning::Tuning {
            backspace_tone_follow_style: Some(false),
            ..Default::default()
        };
        for mode in [
            Mode::Preedit,
            Mode::Surrounding,
            Mode::Flow,
            Mode::ForwardBackspace,
        ] {
            let mut cfg = rule_config(mode);
            cfg.app_tuning.insert("fooapp".into(), tuning.clone());
            let mut app = app_with_rule(cfg, mode);
            for ch in "tieengs".chars() {
                app.key(script_key(ch));
                after_key(&mut app, Pace::Slow, ch);
            }
            app.key(Key::Backspace);
            app.settle();
            assert_eq!(app.screen(), "tiêng", "{mode:?}");
        }
    }

    /// The same dropdown through the global config is the control: it must keep
    /// the take-back answer, so the rule path is what differs.
    #[test]
    fn the_global_backspace_choice_still_takes_the_tone_key_back() {
        let mut cfg = rule_config(Mode::Preedit);
        cfg.backspace_tone_follow_style = false;
        let mut app = app_with_rule(cfg, Mode::Preedit);
        for ch in "tieengs".chars() {
            app.key(script_key(ch));
            after_key(&mut app, Pace::Slow, ch);
        }
        app.key(Key::Backspace);
        app.settle();
        assert_eq!(app.screen(), "tiêng");
    }

    /// The retone turned on for one app while the global answer is off: a tone
    /// key typed inside a committed word repairs the whole word for that app.
    /// The per-app retone is already in force when FocusIn finishes loading the
    /// config: a click (client Reset) that arrives before the first key must arm
    /// retone, or the tone key types raw and only a second try repairs the word.
    #[test]
    fn a_rule_retone_arms_on_a_click_right_after_focus_in() {
        let tuning = crate::app_tuning::Tuning {
            retone_committed: Some(crate::config::RetoneMode::KeepPosition),
            ..Default::default()
        };
        for mode in [
            Mode::Preedit,
            Mode::Surrounding,
            Mode::Flow,
            Mode::ForwardBackspace,
        ] {
            let mut cfg = rule_config(mode);
            cfg.retone_committed = crate::config::RetoneMode::Off;
            cfg.app_tuning.insert("fooapp".into(), tuning.clone());
            let mut app = app_with_rule(cfg, mode);
            app.buf = "chào".chars().collect();
            app.cursor = 2;
            app.report();
            // The click after FocusIn sends Reset before any key has resolved
            // the app's rule tuning.
            let actions = app.e.on_client_reset();
            app.emit(&actions);
            app.key(Key::Char('s'));
            app.settle();
            assert_eq!(app.screen(), "cháo", "{mode:?}");
            assert_eq!(app.cursor, 2, "{mode:?} keeps the caret");
        }
    }

    #[test]
    fn a_rule_lets_the_retone_act_inside_the_word() {
        let tuning = crate::app_tuning::Tuning {
            retone_committed: Some(crate::config::RetoneMode::Mark),
            ..Default::default()
        };
        for mode in [
            Mode::Preedit,
            Mode::Surrounding,
            Mode::Flow,
            Mode::ForwardBackspace,
        ] {
            let mut cfg = rule_config(mode);
            cfg.retone_committed = crate::config::RetoneMode::Off;
            cfg.app_tuning.insert("fooapp".into(), tuning.clone());
            let mut e = Engine::new(Method::Telex, mode);
            e.set_client(Some("gtk4-im:test".into()));
            e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
            e.set_app_name(Some("fooapp".into()));
            let _ = e.apply_config(&cfg);
            // The rule resolves on the first key path, before the caret move arms.
            let _ = e.reset();
            e.note_caret_move();
            e.set_surrounding("chào".into(), 2);
            assert_eq!(e.process_char('s'), vec![Action::Forward], "{mode:?}");
            assert_eq!(
                e.set_surrounding("chsào".into(), 3),
                vec![
                    Action::DeleteSurrounding { offset: -3, n: 5 },
                    Action::Commit("cháo".into())
                ],
                "{mode:?}"
            );
        }
    }
}

// emoji close inline
mod emoji_close_inline {
    //! emoji close inline regression tests.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    //! An emoji shortcode whose keys compose as Vietnamese still erases the
    //! leading colon in every mode.
    //!
    //! With emoji on, Telex `:ghost:` becomes `:👻` in Surrounding and Forward
    //! Backspace: the inline close counted the delete from the wrapper's
    //! composed word (`ghót`, four chars) instead of the raw keys shown on
    //! screen (`ghost`, five chars), leaving the leading colon behind.
    //! Run: cargo test --lib harness_test::emoji_close_inline

    use super::*;
    use crate::config::Config;

    fn typed(method: Method, mode: Mode, script: &str) -> String {
        let mut app = new_app_method(
            method,
            mode,
            Client::Direct,
            BackspaceToneConfig::WholeChar,
            false,
        );
        app.e.apply_config(&Config {
            method: method_config(method),
            mode: mode.into(),
            emoji_enabled: true,
            ..Config::default()
        });
        for c in script.chars() {
            app.key(script_key(c));
            after_key(&mut app, Pace::Slow, c);
        }
        app.settle();
        app.screen()
    }

    #[test]
    fn an_emoji_shortcode_whose_keys_compose_erases_the_leading_colon() {
        for mode in MODES {
            for (method, script, want) in [
                (Method::Telex, ":ghost:", "👻"),
                (Method::Telex, ":ghost:q", "👻q"),
                (Method::Telex2, ":ghost:q", "👻q"),
                (Method::Viqr, "x:dodo:", "x🦤"),
            ] {
                assert_eq!(
                    typed(method, mode, script),
                    want,
                    "{method:?} {script:?} in {mode:?}"
                );
            }
        }
    }

    /// With Emoji on and a mark-first Backspace model, Backspace inside the
    /// unfinished shortcode drops one raw key in the inline modes (`:aa⌫` gives
    /// `:a`); Flow used to drop both `a`s and leave only `:`.
    #[test]
    fn a_backspace_inside_a_shortcode_candidate_stays_in_step_in_flow() {
        for tone in [
            BackspaceToneConfig::ToneFirst,
            BackspaceToneConfig::UnikeyWalk,
        ] {
            let cfg = Config {
                method: method_config(Method::Telex),
                mode: Mode::Preedit.into(),
                emoji_enabled: true,
                backspace_tone: tone,
                ..Config::default()
            };
            for mode in MODES {
                for (script, want) in [(":aa\u{8}", ":a"), (":aa\u{8} ", ":a ")] {
                    let mut app = new_app_method(
                        Method::Telex,
                        mode,
                        Client::Direct,
                        tone,
                        !cfg.backspace_tone_follow_style,
                    );
                    let mut c = cfg.clone();
                    c.mode = mode.into();
                    app.e.apply_config(&c);
                    for ch in script.chars() {
                        app.key(script_key(ch));
                        after_key(&mut app, Pace::Slow, ch);
                    }
                    app.settle();
                    assert_eq!(app.screen(), want, "{tone:?} {script:?} in {mode:?}");
                }
            }
        }
    }

    /// A closed shortcode followed directly by text without a new opening colon
    /// keeps that text literal: `:ghost:smile:` is `👻smile:` in every mode,
    /// not `😄` in the inline modes.
    #[test]
    fn text_after_a_closed_shortcode_stays_literal_without_a_new_colon() {
        for mode in MODES {
            for (script, want) in [
                (":ghost:smile:", "👻smile:"),
                (":ghost:smile:aa", "👻smile:â"),
                (":ghost:smile: ", "👻smile: "),
            ] {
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
                    emoji_enabled: true,
                    ..Config::default()
                });
                for ch in script.chars() {
                    app.key(script_key(ch));
                    after_key(&mut app, Pace::Slow, ch);
                }
                app.settle();
                assert_eq!(app.screen(), want, "{script:?} in {mode:?}");
            }
        }
    }

    /// Closing a shortcode in Flow while a browser completion selection
    /// stands pays one extra Backspace for that selection, in both
    /// autocomplete styles, as every other Flow rewrite does.
    #[test]
    fn a_shortcode_close_in_flow_pays_for_the_completion_selection() {
        use crate::config::AutocompleteFix;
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
                emoji_enabled: true,
                dodge_inline_autocomplete: true,
                autocomplete_fix: fix,
                ..Config::default()
            });
            app.e.set_app_name(Some("wayland:google-chrome".into()));
            for ch in ":ghost".chars() {
                app.key(script_key(ch));
                after_key(&mut app, Pace::Slow, ch);
            }
            app.settle();
            let shown = app.screen();
            let start = shown.chars().count() as u32;
            let text = format!("{shown}done");
            let end = text.chars().count() as u32;
            app.e.set_surrounding_with_anchor(text, end, start);
            assert!(
                app.e.completion_selection_stands(),
                "{fix:?}: the completion selection is armed"
            );
            let actions = app.e.process_char(':');
            match fix {
                AutocompleteFix::Raw => assert!(
                    actions
                        .iter()
                        .any(|a| matches!(a, Action::InjectBackspaces(n) if *n == 7)),
                    "{fix:?}: one delete for the selection and six for the shortcode: {actions:?}"
                ),
                AutocompleteFix::Marker => assert!(
                    actions
                        .iter()
                        .any(|a| matches!(a, Action::InjectMarkerBackspaces(n) if *n == 7)),
                    "{fix:?}: the marker style pays for both with the dot: {actions:?}"
                ),
            }
        }
    }

    /// An unmatched shortcode with a legacy charset stays the raw keys:
    /// Telex + VNI charset with Emoji on, `:aa:` is `:aa:` in every mode, not
    /// `:aaa:` in the committing modes.
    #[test]
    fn an_unmatched_shortcode_with_a_legacy_charset_keeps_the_raw_keys() {
        for mode in MODES {
            for (script, want) in [(":aa:", ":aa:"), (":aa:x", ":aa:x")] {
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
                    charset: crate::config::CharsetConfig::Vni,
                    emoji_enabled: true,
                    ..Config::default()
                });
                for ch in script.chars() {
                    app.key(script_key(ch));
                    after_key(&mut app, Pace::Slow, ch);
                }
                app.settle();
                assert_eq!(app.screen(), want, "{script:?} in {mode:?}");
            }
        }
    }
}

// x11 no surrounding report
mod x11_no_surrounding_report {
    //! x11 no surrounding report regression tests.
    // SPDX-License-Identifier: GPL-3.0-or-later
    // Copyright (C) 2026 Fundoku
    //! An X11 client that advertises surrounding text but never reports it
    //! (`x11_delete_without_report`): a word rewrite at the word end must land
    //! before the terminator the user typed.
    //!
    //! With Telex and Surrounding text, typing `life ` on such a client gave
    //! ` life` (the space arrived before the restored word) while Preedit, Flow
    //! and Forward Backspace gave `life `.
    //! Run: cargo test --lib harness_test::x11_no_surrounding_report

    use super::*;
    use crate::config::*;
    use crate::engine::{CAP_PREEDIT_TEXT, CAP_SURROUNDING_TEXT};
    use std::time::{Duration, Instant};

    fn settle_no_report(app: &mut App, held: &mut Vec<Key>) {
        for _ in 0..8 {
            let mut pending = false;
            if let Some((at, _)) = app.e.per_key_park.as_mut() {
                *at = Instant::now() - Duration::from_millis(1);
                pending = true;
            }
            if let Some(at) = app.e.park_grace_until.as_mut() {
                *at = Instant::now() - Duration::from_millis(1);
                pending = true;
            }
            if let Some((at, _)) = app.e.deferred_fix.as_mut() {
                *at = Instant::now() - Duration::from_millis(1);
                pending = true;
            }
            for (at, _) in app.e.timed_commits.iter_mut() {
                *at = Instant::now() - Duration::from_millis(1);
                pending = true;
            }
            if !pending {
                break;
            }
            let actions = app.e.tick();
            app.emit(&actions);
        }
        if !app.e.has_deferred()
            && !app.e.pending_echoes()
            && app.e.timed_commits.is_empty()
            && !held.is_empty()
        {
            for key in held.drain(..) {
                match key {
                    Key::Char(c) => app.insert(&c.to_string()),
                    Key::Backspace => app.backspaces(1),
                    _ => {}
                }
            }
        }
    }

    fn key_no_report(app: &mut App, key: Key, held: &mut Vec<Key>) {
        if !held.is_empty() {
            held.push(key);
            return;
        }
        match key {
            Key::Char(c) => {
                let actions = app.e.process_char(c);
                let forwarded = actions.contains(&Action::Forward);
                app.emit(&actions);
                if forwarded {
                    if app.e.has_deferred()
                        || app.e.pending_echoes()
                        || !app.e.timed_commits.is_empty()
                    {
                        held.push(key);
                    } else {
                        app.insert(&c.to_string());
                    }
                }
            }
            Key::Backspace => {
                let actions = app.e.backspace();
                match actions {
                    Some(actions) => {
                        let forwarded = actions.contains(&Action::Forward);
                        app.emit(&actions);
                        if forwarded {
                            if app.e.has_deferred()
                                || app.e.pending_echoes()
                                || !app.e.timed_commits.is_empty()
                            {
                                held.push(key);
                            } else {
                                app.backspaces(1);
                            }
                        }
                    }
                    None => app.backspaces(1),
                }
                app.e.note_backspace_released();
            }
            Key::Left => app.cursor = app.cursor.saturating_sub(1),
            Key::Right => app.cursor = (app.cursor + 1).min(app.buf.len()),
            Key::Home => app.cursor = 0,
            _ => {}
        }
        let actions = app.e.note_human_key_released();
        app.emit(&actions);
    }

    fn x11_no_report_caps(
        method: Method,
        mode: Mode,
        pace: Pace,
        caps: u32,
        script: &str,
    ) -> String {
        let cfg = Config {
            method: method_config(method),
            mode: mode.into(),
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
        app.e.set_client(Some("x11:Sublime_text".into()));
        app.e.set_capabilities(caps);
        let mut held = Vec::new();
        for ch in script.chars() {
            key_no_report(&mut app, script_key(ch), &mut held);
            if pace != Pace::Fast || ch == ' ' {
                settle_no_report(&mut app, &mut held);
            }
        }
        settle_no_report(&mut app, &mut held);
        app.screen()
    }

    fn x11_no_report(method: Method, mode: Mode, pace: Pace, script: &str) -> String {
        x11_no_report_caps(
            method,
            mode,
            pace,
            CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT,
            script,
        )
    }

    #[test]
    fn a_restored_word_stays_before_the_terminator_without_reports() {
        for mode in MODES {
            for (method, pace, script, want) in [
                (Method::Telex, Pace::Slow, "life ", "life "),
                (Method::Telex, Pace::Fast, "as ", "á "),
                (Method::Vni, Pace::Fast, "nak8 h", "năk h"),
            ] {
                assert_eq!(
                    x11_no_report(method, mode, pace, script),
                    want,
                    "{method:?} {pace:?} {script:?} in {mode:?}"
                );
            }
        }
    }

    /// The user's full sentence on Sublime Text X11, all four modes: the last
    /// word's restore and the accented words before it must land after the
    /// word, never before or shifted.
    #[test]
    fn a_full_sentence_lands_in_order_without_reports() {
        let script = "xin chaof cacs caauj nhes life ";
        let want = "xin chào các cậu nhé life ";
        for mode in MODES {
            assert_eq!(
                x11_no_report(Method::Telex, mode, Pace::Slow, script),
                want,
                "Surrounding/X11 {mode:?}"
            );
        }
        // Sublime advertises no preedit capability, so the Preedit rule falls
        // back to commit-as-you-type; it must still land the sentence in order.
        assert_eq!(
            x11_no_report_caps(
                Method::Telex,
                Mode::Preedit,
                Pace::Slow,
                CAP_SURROUNDING_TEXT,
                script,
            ),
            want,
            "Preedit fallback on Sublime X11"
        );
    }

    /// A client with Preedit capability but no surrounding capability has no
    /// protocol delete at all: the rewrite injects Backspaces and its commit
    /// parks behind their echoes. The terminator must wait for that commit on
    /// every configured mode.
    #[test]
    fn a_restored_word_waits_for_its_commit_without_surrounding_capability() {
        for mode in MODES {
            for (method, script, want) in [
                (Method::Telex, "life ", "life "),
                (Method::MsLayout, "3 ka5", "3 kà"),
                (
                    Method::Telex,
                    "xin chaof cacs caauj nhes life ",
                    "xin chào các cậu nhé life ",
                ),
            ] {
                assert_eq!(
                    x11_no_report_caps(method, mode, Pace::Slow, CAP_PREEDIT_TEXT, script,),
                    want,
                    "{method:?} {script:?} in {mode:?}"
                );
            }
        }
    }

    /// An XIM client on X11 (caps 0, never reports surrounding text) in Preedit
    /// must reopen the word before the erased terminator like the other modes:
    /// `a` space Backspace `s` is `á` everywhere, not `as` in Preedit.
    #[test]
    fn a_xim_preedit_reopens_the_word_after_backspace_without_reports() {
        for (script, want) in [("a \u{8}s", "á"), ("a \u{8}s ", "á "), ("y \u{8}x", "ỹ")] {
            let cfg = Config {
                method: method_config(Method::Telex),
                mode: ModeConfig::Preedit,
                ..Config::default()
            };
            let mut app = new_app_method(
                Method::Telex,
                Mode::Preedit,
                Client::Direct,
                cfg.backspace_tone,
                !cfg.backspace_tone_follow_style,
            );
            app.e.apply_config(&cfg);
            app.e.set_client(Some("xim".into()));
            app.e.set_capabilities(0);
            let mut held = Vec::new();
            for ch in script.chars() {
                key_no_report(&mut app, script_key(ch), &mut held);
                settle_no_report(&mut app, &mut held);
            }
            assert_eq!(app.screen(), want, "{script:?} in XIM Preedit");
        }
    }
}

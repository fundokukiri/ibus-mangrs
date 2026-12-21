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

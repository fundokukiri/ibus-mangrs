// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! The adaptive echo wait: learning from late echoes per app and its bounds.

use super::*;

#[test]
fn the_adaptive_wait_grows_from_a_late_echo_only_when_enabled() {
    // The switch decides whether a late echo buys extra wait; with it off
    // every number stays exactly what the user set.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config {
        adaptive_wait_enabled: false,
        ..Config::default()
    });
    let base = e.echo_apply_grace_ms();
    e.add_injected(2);
    e.burst_start = Some(Instant::now() - Duration::from_millis(40));
    assert!(e.take_injected_echo());
    assert_eq!(e.echo_apply_grace_ms(), base, "off: nothing is learnt");

    e.apply_config(&Config {
        adaptive_wait_enabled: true,
        ..Config::default()
    });
    let base = e.echo_apply_grace_ms();
    e.add_injected(2);
    e.burst_start = Some(Instant::now() - Duration::from_millis(40));
    assert!(e.take_injected_echo());
    assert_eq!(
        e.echo_apply_grace_ms(),
        base + 30,
        "a 40 ms round trip buys the capped step"
    );
    assert_eq!(
        e.backspace_interval_ms(),
        Config::default().backspace_interval_ms + 3,
        "the delete gap only widens by a hair"
    );
    assert_eq!(e.post_delay_ms(), Config::default().post_delay_ms + 30);
}

#[test]
fn a_matching_rule_supplies_the_switches_for_its_app() {
    // Behaviour, not just pacing: the rule that names an app decides its
    // typing switches too, and they arrive at focus.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_capabilities(CAP_PREEDIT_TEXT);
    e.set_client(Some("gtk4-im:chrome".into()));
    let mut app_tuning = crate::app_tuning::AppTuning::new();
    app_tuning.insert(
        "chrome".into(),
        crate::app_tuning::Tuning {
            auto_capitalize: Some(false),
            macro_enabled: Some(false),
            hide_underline: Some(true),
            modern_tone_style: Some(false),
            ..Default::default()
        },
    );
    e.apply_config(&Config {
        auto_capitalize: true,
        macro_enabled: true,
        hide_underline: false,
        modern_tone_style: true,
        app_rules: vec![crate::config::AppRule {
            pattern: "chrome".into(),
            mode: crate::config::ModeConfig::Surrounding,
        }],
        app_tuning,
        ..Config::default()
    });
    let _ = e.effective_mode();
    assert!(!e.auto_capitalize, "the rule turns it off for this app");
    assert!(!e.macro_enabled);
    assert!(e.hide_underline);
    // The parser's own settings follow the rule as well: the traditional
    // placement puts the mark on the second vowel.
    assert_eq!(
        type_replay(&mut e, "hoaf "),
        "hoà ",
        "the rule's tone style reaches the parser"
    );

    // Another app keeps the global values.
    e.set_client(Some("gtk4-im:gedit".into()));
    let _ = e.effective_mode();
    assert!(e.auto_capitalize && e.macro_enabled && !e.hide_underline);
    assert_eq!(
        type_replay(&mut e, "hoaf "),
        "hòa ",
        "back to the global style"
    );
}

#[test]
fn a_rule_can_turn_on_a_trial_feature_the_gate_leaves_off() {
    // The gate keeps the shared value off; an app that says so itself is an
    // explicit answer, so it applies either way — otherwise the per-app row
    // would move and change nothing.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_capabilities(CAP_PREEDIT_TEXT);
    e.set_client(Some("gtk4-im:chrome".into()));
    let mut app_tuning = crate::app_tuning::AppTuning::new();
    app_tuning.insert(
        "chrome".into(),
        crate::app_tuning::Tuning {
            macro_expand_valid_words: Some(true),
            keep_repeats_raw: Some(true),
            ..Default::default()
        },
    );
    e.apply_config(&Config {
        experimental_features: false,
        macro_expand_valid_words: false,
        keep_repeats_raw: false,
        app_rules: vec![crate::config::AppRule {
            pattern: "chrome".into(),
            mode: crate::config::ModeConfig::Surrounding,
        }],
        app_tuning,
        ..Config::default()
    });
    let _ = e.effective_mode();
    assert!(
        e.macro_expand_valid_words,
        "the app's own answer wins over the closed gate"
    );

    // Another app falls back to the gate: off.
    e.set_client(Some("gtk4-im:gedit".into()));
    let _ = e.effective_mode();
    assert!(!e.macro_expand_valid_words);
}

#[test]
fn a_single_key_burst_is_too_noisy_to_teach_the_adaptive_wait() {
    // One injected Backspace can be late for reasons that say nothing about
    // the machine; it must neither raise the wait nor count as calm.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config {
        experimental_features: true,
        adaptive_wait_enabled: true,
        ..Config::default()
    });
    let base = e.echo_apply_grace_ms();
    e.add_injected(1);
    e.burst_start = Some(Instant::now() - Duration::from_millis(40));
    assert!(e.take_injected_echo());
    assert_eq!(e.echo_apply_grace_ms(), base, "one key teaches nothing");
}

#[test]
fn the_round_trip_is_measured_from_the_bursts_first_key() {
    // The last injected key is fresh even when the burst started long ago;
    // measuring that one hid the lag that matters.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config {
        experimental_features: true,
        adaptive_wait_enabled: true,
        ..Config::default()
    });
    let base = e.echo_apply_grace_ms();
    e.add_injected(2);
    e.burst_start = Some(Instant::now() - Duration::from_millis(40));
    e.last_inject = Some(Instant::now());
    assert!(e.take_injected_echo());
    assert_eq!(e.echo_apply_grace_ms(), base + 30);
}

#[test]
fn the_adaptive_wait_is_learnt_per_app_and_capped_by_the_total() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_capabilities(CAP_PREEDIT_TEXT);
    e.set_client(Some("gtk4-im:chrome".into()));
    e.apply_config(&Config {
        experimental_features: true,
        adaptive_wait_enabled: true,
        app_rules: vec![crate::config::AppRule {
            pattern: "chrome".into(),
            mode: crate::config::ModeConfig::Surrounding,
        }],
        ..Config::default()
    });
    let _ = e.effective_mode();
    let chrome_base = e.echo_apply_grace_ms();
    e.add_injected(2);
    e.burst_start = Some(Instant::now() - Duration::from_millis(40));
    assert!(e.take_injected_echo());
    assert_eq!(e.echo_apply_grace_ms(), chrome_base + 30);

    // Another app — one no rule covers — keeps its own, unraised wait.
    e.set_client(Some("gtk4-im:gedit".into()));
    let _ = e.effective_mode();
    assert_eq!(
        e.echo_apply_grace_ms(),
        Config::default().echo_apply_grace_ms,
        "a slow app must not slow the others"
    );

    // The total cap: 190 ms plus a learnt 30 ms would pass 200, so only 10
    // lands. Checked on the post-rewrite pause, which has no per-client
    // branch of its own.
    let c = Config {
        experimental_features: true,
        adaptive_wait_enabled: true,
        app_rules: vec![crate::config::AppRule {
            pattern: "chrome".into(),
            mode: crate::config::ModeConfig::Surrounding,
        }],
        post_delay_ms: 190,
        ..Config::default()
    };
    e.set_client(Some("gtk4-im:chrome".into()));
    e.apply_config(&c);
    let _ = e.effective_mode();
    e.add_injected(2);
    e.burst_start = Some(Instant::now() - Duration::from_millis(40));
    assert!(e.take_injected_echo());
    assert_eq!(e.post_delay_ms(), 200, "the total stops at 200 ms");
}

#[test]
fn a_matching_rule_supplies_the_timings_for_its_app() {
    // The rule that decides an app's mode decides its pacing too, and the
    // numbers arrive at focus — never from a file read on the key path.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_capabilities(CAP_PREEDIT_TEXT);
    e.set_client(Some("gtk4-im:chrome".into()));
    let mut app_tuning = crate::app_tuning::AppTuning::new();
    app_tuning.insert(
        "chrome".into(),
        crate::app_tuning::Tuning {
            post_delay_ms: Some(90),
            backspace_interval_ms: Some(25),
            ..Default::default()
        },
    );
    e.apply_config(&Config {
        app_rules: vec![crate::config::AppRule {
            pattern: "chrome".into(),
            mode: crate::config::ModeConfig::Surrounding,
        }],
        app_tuning,
        ..Config::default()
    });
    let _ = e.effective_mode();
    assert_eq!(e.post_delay_ms(), 90);
    assert_eq!(e.backspace_interval_ms(), 25);

    // Another app keeps the global values.
    e.set_client(Some("gtk4-im:gedit".into()));
    let _ = e.effective_mode();
    assert_eq!(e.post_delay_ms(), Config::default().post_delay_ms);
    assert_eq!(
        e.backspace_interval_ms(),
        Config::default().backspace_interval_ms
    );
}

#[test]
fn a_browser_reporting_another_widget_deletes_with_real_keys() {
    // Google Docs in Chrome on Wayland: the report is the tab-search box
    // (`text="_"`) while the canvas holds the typed word, so the protocol
    // delete lands in that other widget and every word stacked
    // (`Xin chaoào`). The X11 session deletes the same app with real key
    // presses (no report there at all); the relayed Wayland context must take
    // the same path instead of sending DeleteSurroundingText.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    e.set_uinput_available(true);
    e.set_client(Some("gnome-shell".into()));
    e.set_app_name(Some("wayland:google-chrome".into()));
    e.apply_config(&Config {
        mode: crate::config::ModeConfig::Surrounding,
        app_rules: vec![crate::config::AppRule {
            pattern: "google-chrome".into(),
            mode: crate::config::ModeConfig::Surrounding,
        }],
        ..Config::default()
    });

    // The report that exists when the word starts is what locks the mode.
    e.set_surrounding("_".into(), 1);
    assert!(e.may_inject(), "the key transport reaches this context");
    assert!(
        !e.protocol_delete_ok(),
        "the report describes no word of ours"
    );
    // Every mark key pays the parked-commit grace, so this context gets the
    // short one instead of the general word-end grace.
    assert_eq!(
        e.echo_apply_grace_ms(),
        Config::default().key_delete_grace_ms
    );

    let mut text = String::new();
    let mut all = Vec::new();
    for c in "chaof".chars() {
        let actions = e.process_char(c);
        all.extend(actions.iter().cloned());
        text = replay_from(&text, &actions);
        e.set_surrounding("_".into(), 1);
    }
    assert_eq!(text, "chào");
    // The engine asks for a delete the server turns into real Backspace keys;
    // the count is not clamped to the one character that report knows about.
    assert!(
        all.iter().any(|a| matches!(a, Action::DeleteBefore(_))),
        "{all:?}"
    );
    assert!(
        !all.iter().any(|a| matches!(
            a,
            Action::DeleteSurrounding { .. } | Action::RewriteByBackspace { .. }
        )),
        "{all:?}"
    );
}

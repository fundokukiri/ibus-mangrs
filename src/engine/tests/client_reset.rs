// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Client Reset after a preedit commit.

use super::*;

#[test]
fn client_reset_drops_the_pending_word_like_bamboo() {
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    type_str(&mut e, "chaof");
    assert!(e.preedit_visible);
    let actions = e.on_client_reset();
    assert!(actions.contains(&Action::HidePreedit), "{actions:?}");
    assert!(
        !actions
            .iter()
            .any(|a| matches!(a, Action::Commit(_) | Action::DeleteSurrounding { .. })),
        "a click must not commit, delete or relocate anything: {actions:?}"
    );
    assert!(!e.preedit_visible && !e.wrapper.has_composition());
}

#[test]
fn client_reset_without_a_pending_word_is_clean() {
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    type_str(&mut e, "xin ");
    let actions = e.on_client_reset();
    assert!(actions.is_empty(), "{actions:?}");
    assert!(!e.preedit_visible);
}

#[test]
fn reset_expands_a_pending_macro() {
    // A focus loss used to commit the raw keys.
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    e.macros
        .set_entries([("gs".to_string(), "giờ sáng".to_string())].into_iter());
    type_str(&mut e, "gs");
    let actions = e.reset();
    assert!(
        actions.contains(&Action::Commit("giờ sáng".into())),
        "{actions:?}"
    );
    assert!(!e.preedit_visible && !e.wrapper.has_composition());
}

#[test]
fn focus_out_drops_the_word_without_touching_the_preedit_signal() {
    // FocusOut/Disable: the client commits the preedit itself
    // (PREEDIT_COMMIT) and clears its own display; our HidePreedit could
    // arrive before that commit in clients that handle FocusOut first and
    // would wipe the word they are about to commit.
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    type_str(&mut e, "tung");
    assert!(e.preedit_visible);
    let actions = e.focus_out();
    assert!(actions.is_empty(), "{actions:?}");
    assert!(!e.preedit_visible && !e.wrapper.has_composition());
    // A client Reset still hides the preedit (the client cleared its own
    // display before sending Reset).
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    type_str(&mut e, "tung");
    assert!(e.on_client_reset().contains(&Action::HidePreedit));
}

#[test]
fn abbreviation_keeps_its_d_in_the_preedit_and_on_caret_move() {
    // `ddc` ("đc") is reverted by bamboo's auto_correct and the wrapper
    // re-applies dd→đ. The preedit must show `đc` — a click commits the
    // preedit — and a caret move (`Engine::reset`) must commit `đc`, not
    // the raw `ddc`: both live validity queries used to ignore
    // `abbrev_fixed` and auto-restored the abbreviation to its raw keys.
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    let actions = type_str(&mut e, "ddc");
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::UpdatePreedit { text, .. } if text == "đc")),
        "{actions:?}"
    );
    let actions = e.reset();
    assert!(
        actions.contains(&Action::Commit("đc".into())),
        "{actions:?}"
    );

    // The commit-as-you-type mode expands abbreviations at the word end
    // like preedit does.
    assert_eq!(
        type_replay(&mut engine(Mode::Surrounding, Config::default()), "ddc "),
        "đc "
    );
}

#[test]
fn config_reload_expands_a_pending_macro() {
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    e.macros
        .set_entries([("gs".to_string(), "giờ sáng".to_string())].into_iter());
    type_str(&mut e, "gs");
    let actions = e.apply_config(&Config {
        mode: ModeConfig::Preedit,
        ..Config::default()
    });
    assert!(
        actions.contains(&Action::Commit("giờ sáng".into())),
        "{actions:?}"
    );
}

#[test]
fn macro_key_shows_its_expansion_in_the_preedit() {
    // The preedit carries IBUS_ENGINE_PREEDIT_COMMIT, so the client commits
    // whatever it displays when it resets the context (a click, a focus
    // change). Showing the raw keys would commit them raw; the expansion
    // must be visible instead (ibus-bamboo shows it for the same reason).
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    e.macros
        .set_entries([("gs".to_string(), "giờ sáng".to_string())].into_iter());
    let actions = type_str(&mut e, "gs");
    let shown: Vec<&str> = actions
        .iter()
        .filter_map(|a| match a {
            Action::UpdatePreedit { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(
        shown.contains(&"giờ sáng"),
        "the expansion must be shown in the preedit: {shown:?}"
    );
    // The terminator still commits the expansion, not the raw keys.
    let actions = type_str(&mut e, " ");
    assert!(
        actions.contains(&Action::Commit("giờ sáng".into())),
        "{actions:?}"
    );
}

#[test]
fn preedit_shows_the_restored_raw_keys_for_a_non_vietnamese_word() {
    // The client commits what the preedit shows, so a word that will be
    // restored to its raw keys must already show them (a click would
    // otherwise commit the composed form).
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    e.apply_config(&Config::default());
    let actions = type_str(&mut e, "windowf");
    let last = actions
        .iter()
        .rev()
        .find_map(|a| match a {
            Action::UpdatePreedit { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .expect("a preedit update");
    assert_eq!(last, "windowf", "{actions:?}");
}

#[test]
fn app_rule_wins_over_the_global_mode() {
    // A rule pins the client to preedit; the global mode must not run even
    // though the client could not render preedit without the rule. Off is
    // the global mode (the config must carry it — apply_config resets the
    // mode to its own otherwise): an inert engine would leave every key raw.
    let mut e = Engine::new(Method::Telex, Mode::Off);
    e.set_client(Some("gtk4-im:ruleclient".into()));
    e.set_capabilities(0);
    e.apply_config(&Config {
        mode: ModeConfig::Off,
        app_rules: vec![crate::config::AppRule {
            pattern: "ruleclient".into(),
            mode: ModeConfig::Preedit,
        }],
        ..Config::default()
    });
    // The rule requests Preedit; without preedit caps the hard fallback
    // still applies (the rule does not bypass physics) and the word rides
    // the walk's terminal transport — the global mode, on the other hand,
    // is never consulted: raw keys, no commit.
    let actions: Vec<Action> = "vieetj ".chars().flat_map(|c| e.process_char(c)).collect();
    assert_eq!(
        replay(&actions),
        "việt",
        "a pinned rule must bypass the global mode: {actions:?}"
    );
}

/// The rule resolution is cached per client; a config reload with different
/// rules must invalidate it or the old mode sticks until the app refocuses.
#[test]
fn app_rule_cache_follows_a_config_reload() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_client(Some("gtk4-im:chrome".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    // The built-in safety net pins chrome to Preedit.
    assert_eq!(e.effective_mode(), Mode::Preedit);
    // Rewriting the rules must reach the next resolution, not the cache.
    e.apply_config(&Config {
        app_rules: vec![crate::config::AppRule {
            pattern: "chrome".into(),
            mode: ModeConfig::Off,
        }],
        ..Config::default()
    });
    assert_eq!(e.effective_mode(), Mode::Off);
    // Same client, no rule change: the cache serves the repeated call.
    assert_eq!(e.effective_mode(), Mode::Off);
}

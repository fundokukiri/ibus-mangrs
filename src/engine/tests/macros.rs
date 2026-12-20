// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Macros: expansion, word macros and the backspace over an expansion.

use super::*;

#[test]
fn macro_expands_on_word_end() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config {
        time_format: "%H".into(),
        ..Config::default()
    });
    // Inject a macro by writing through the same path apply_config reads.
    // (Macros::load reads the user file, so expand through a test hook:
    // use the public expand path with a fake table.)
    e.macros
        .set_entries([("gs".to_string(), "giờ sáng".to_string())].into_iter());
    assert_eq!(type_replay(&mut e, "gs "), "giờ sáng ");
}

#[test]
fn macro_key_matches_the_word_as_shown() {
    // A doubled tone key drops its key (`coffee` shows `cofee`), so the
    // shorthand keyed on what the user sees must still fire.
    for mode in INLINE_MODES {
        let mut e = engine(mode, Config::default());
        e.macros
            .set_entries([("cofee".to_string(), "coffee".to_string())].into_iter());
        assert_eq!(type_replay(&mut e, "coffee "), "coffee ", "{mode:?}");
    }
}

#[test]
fn macro_can_be_disabled() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config {
        macro_enabled: false,
        ..Config::default()
    });
    e.macros
        .set_entries([("gs".to_string(), "giờ sáng".to_string())].into_iter());
    assert_eq!(type_replay(&mut e, "gs "), "gs ");
}

#[test]
fn macro_on_valid_word_is_opt_in() {
    // Default: a shorthand keyed like a real word ("cam") never expands —
    // the word itself wins, in every core mode.
    for mode in [Mode::Preedit, Mode::Surrounding] {
        let mut e = engine(mode, Config::default());
        e.macros
            .set_entries([("cam".to_string(), "cảm ơn".to_string())].into_iter());
        assert_eq!(type_replay(&mut e, "cam "), "cam ", "{mode:?}");
    }
    // Opt in (`macro_expand_valid_words`): the same key expands, with the
    // experimental gate closed — it is a normal setting now.
    for mode in [Mode::Preedit, Mode::Surrounding] {
        let mut e = engine(
            mode,
            Config {
                experimental_features: false,
                macro_expand_valid_words: true,
                ..Config::default()
            },
        );
        e.macros
            .set_entries([("cam".to_string(), "cảm ơn".to_string())].into_iter());
        assert_eq!(type_replay(&mut e, "cam "), "cảm ơn ", "{mode:?}");
    }
}

#[test]
fn the_experimental_gate_leaves_the_shorthand_switch_alone() {
    // The shorthand priority left the gate: with the gate closed its saved
    // switch still expands, and the parked-echo wait stays its own setting.
    let mut e = engine(
        Mode::Surrounding,
        Config {
            experimental_features: false,
            macro_expand_valid_words: true,
            echo_stale_enabled: true,
            echo_stale_ms: 400,
            ..Config::default()
        },
    );
    e.macros
        .set_entries([("cam".to_string(), "cảm ơn".to_string())].into_iter());
    assert_eq!(type_replay(&mut e, "cam "), "cảm ơn ");
    assert_eq!(e.echo_stale(), Duration::from_millis(400), "the saved wait");
    assert!(e.macro_expand_valid_words);
    assert_eq!(type_replay(&mut e, "`vieejt` "), "`việt` ", "composition");
}

#[test]
fn echo_stale_window_is_flag_gated() {
    // Default: the built-in 150 ms, whatever a hand edit put in the value.
    let e = engine(Mode::Surrounding, Config::default());
    assert_eq!(e.echo_stale(), Duration::from_millis(150));
    let e = engine(
        Mode::Surrounding,
        Config {
            echo_stale_enabled: false,
            echo_stale_ms: 400,
            ..Config::default()
        },
    );
    assert_eq!(
        e.echo_stale(),
        Duration::from_millis(150),
        "the switch off must ignore the stored value"
    );
    // Switch on: the custom window applies.
    let e = engine(
        Mode::Surrounding,
        Config {
            experimental_features: true,
            echo_stale_enabled: true,
            echo_stale_ms: 400,
            ..Config::default()
        },
    );
    assert_eq!(e.echo_stale(), Duration::from_millis(400));
}

#[test]
fn idle_commit_commits_a_paused_preedit_word() {
    let mut e = engine(
        Mode::Preedit,
        Config {
            experimental_features: true,
            idle_commit_enabled: true,
            idle_commit_ms: 700,
            ..Config::default()
        },
    );
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    for c in "viet".chars() {
        e.process_char(c);
    }
    // Backdate the clock: the pause is far past the configured window.
    e.last_key_at = Some(Instant::now() - Duration::from_millis(2000));
    let actions = e.tick();
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::Commit(t) if t == "viet")),
        "the tick must commit the paused word: {actions:?}"
    );
    // The client reports the buffer holding the committed word — the proof
    // the re-entry delete needs before it may erase it again.
    e.set_surrounding("viet".into(), 4);
    // Re-entry: the next word character un-commits (the committed word is
    // 4 chars) and restores the composition as preedit.
    let actions = e.process_char('n');
    assert!(
        actions.iter().any(|a| matches!(a, Action::DeleteBefore(4))),
        "the committed word must be erased back: {actions:?}"
    );
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::UpdatePreedit { .. })),
        "the word must live again as preedit: {actions:?}"
    );
}

#[test]
fn idle_commit_reentry_replays_the_raw_keys() {
    // The tick must store the raw keys for re-entry while the wrapper still
    // holds them: reset() clears them, so a raw read after it saves an empty
    // string and the re-entry deletes the committed word without ever
    // putting it back into the composition (the word was lost).
    let mut e = engine(
        Mode::Preedit,
        Config {
            experimental_features: true,
            idle_commit_enabled: true,
            idle_commit_ms: 700,
            ..Config::default()
        },
    );
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    for c in "viet".chars() {
        e.process_char(c);
    }
    e.last_key_at = Some(Instant::now() - Duration::from_secs(2));
    let actions = e.tick();
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::Commit(t) if t == "viet")),
        "the tick must commit the paused word: {actions:?}"
    );
    e.set_surrounding("viet".into(), 4);
    let actions = e.process_char('n');
    assert!(
        actions.iter().any(|a| matches!(a, Action::DeleteBefore(4))),
        "the committed word must be erased back: {actions:?}"
    );
    // The word continues as if the pause never happened: the composition
    // holds the raw keys again (viet plus the new n), so the preedit shows
    // the whole word, not the fresh key alone.
    assert_eq!(
        e.wrapper.raw(),
        "vietn",
        "re-entry must replay the raw keys"
    );
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::UpdatePreedit { text, .. } if text == "vietn")),
        "the preedit must show the continued word: {actions:?}"
    );
}

#[test]
fn idle_commit_disabled_by_default_and_terminators_reset_reentry() {
    // Off (the default): the tick never commits.
    let mut e = engine(Mode::Preedit, Config::default());
    for c in "viet".chars() {
        e.process_char(c);
    }
    e.last_key_at = Some(Instant::now() - Duration::from_secs(5));
    assert!(
        e.tick().is_empty(),
        "the default must leave the word pending"
    );
    // A terminator after an idle commit starts a fresh word instead of
    // re-entering the committed one.
    let mut e = engine(
        Mode::Preedit,
        Config {
            experimental_features: true,
            idle_commit_enabled: true,
            idle_commit_ms: 700,
            ..Config::default()
        },
    );
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    for c in "viet".chars() {
        e.process_char(c);
    }
    e.last_key_at = Some(Instant::now() - Duration::from_secs(2));
    let actions = e.tick();
    assert!(actions.iter().any(|a| matches!(a, Action::Commit(_))));
    let actions = e.process_char(' ');
    assert!(
        !actions.iter().any(|a| matches!(a, Action::DeleteBefore(_))),
        "a terminator must not un-commit: {actions:?}"
    );
    // A report that never saw the committed word (stale, 1 char): the
    // un-commit delete cannot be proven in range, so no re-entry.
    e.set_surrounding("v".into(), 1);
    e.idle_committed = Some(("viet".into(), "viet".into()));
    let actions = e.process_char('n');
    assert!(
        !actions.iter().any(|a| matches!(a, Action::DeleteBefore(_))),
        "a stale report must keep the commit final: {actions:?}"
    );
}

#[test]
fn macro_rewrite_never_deletes_past_the_text() {
    // `ttlt` → "Tôi tên là Tùng": the expansion used to stay in `tail`
    // after the word ended, so backspacing part of it and typing the key
    // again made the next word end ask the client to delete more
    // characters than it held — mutter aborts on that ("before >= start")
    // and the desktop hangs until a hard reset.
    for mode in [Mode::Preedit, Mode::Surrounding] {
        let mut e = engine(mode, Config::default());
        e.macros
            .set_entries([("ttlt".to_string(), "Tôi tên là Tùng".to_string())].into_iter());
        let (text, out_of_range) = type_replay_backspaces(&mut e, "ttlt \u{8}\u{8}ttlt ");
        assert!(!out_of_range, "{mode:?}: delete past the text that exists");
        assert_eq!(text, "Tôi tên là TùnTôi tên là Tùng ", "{mode:?}");
    }
}

#[test]
fn protocol_delete_is_clamped_to_the_last_report() {
    // Hard rule: a protocol delete may never reach past what the last
    // SetSurroundingText says exists, whatever the engine believes.
    let mut e = engine(Mode::Surrounding, Config::default());
    e.macros
        .set_entries([("ttlt".to_string(), "Tôi tên là Tùng".to_string())].into_iter());
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    // A real client reports at focus-in, before the first key: the word
    // resolves through the walk's protocol-delete row, whose delete the
    // clamp below guards.
    e.set_surrounding(String::new(), 0);
    for c in "ttlt".chars() {
        e.process_char(c);
    }
    // The client only reports two characters before the caret.
    e.set_surrounding("tt".into(), 2);
    let actions = e.process_char(' ');
    let deletes: Vec<u32> = actions
        .iter()
        .filter_map(|a| match a {
            Action::DeleteBefore(n) => Some(*n),
            _ => None,
        })
        .collect();
    assert_eq!(deletes, vec![2], "{actions:?}");
}

#[test]
fn macro_in_off_mode() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config {
        macro_in_off_mode: true,
        ..Config::default()
    });
    e.macros
        .set_entries([("ddq".to_string(), "đại đội".to_string())].into_iter());
    e.set_enabled(false);
    assert_eq!(type_replay(&mut e, "ddq "), "đại đội ");
    // English letters still pass through when not a macro.
    assert_eq!(type_replay(&mut e, "ab "), "ab ");
}

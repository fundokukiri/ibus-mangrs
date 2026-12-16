// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Early preedit and Backspace behaviour: commit on reset, surround fallbacks, terminator forwarding.

use super::*;

#[test]
fn surrounding_commits_and_rewrites() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    let actions = type_str(&mut e, "tieengs");
    // Each key is committed as it arrives; the tone key then rewrites the
    // unaccented tail in place.
    assert!(actions.contains(&Action::Commit("e".into())), "{actions:?}");
    assert!(actions
        .iter()
        .any(|a| matches!(a, Action::DeleteBefore(n) if *n > 0)));
    assert!(
        actions.contains(&Action::Commit("ếng".into())),
        "{actions:?}"
    );
    // Replaying the actions against a fake application buffer must
    // reproduce the typed word exactly.
    assert_eq!(replay(&actions), "tiếng");
}

#[test]
fn a_released_word_never_reaches_another_word_in_any_mode() {
    // The live log: a Flow press handed "toool" over, nothing read the released
    // text, and 42 minutes later — another app, the configured Preedit mode —
    // a Backspace committed it into the document out of nowhere. Every display
    // mode and every Backspace model must drop a parked word: when typing
    // carries on, and when the press comes straight after the mode switch.
    for mode in [
        Mode::Preedit,
        Mode::Surrounding,
        Mode::Flow,
        Mode::ForwardBackspace,
        Mode::Off,
    ] {
        for tone in [
            BackspaceToneConfig::ToneFirst,
            BackspaceToneConfig::WholeChar,
            BackspaceToneConfig::UnikeyWalk,
            BackspaceToneConfig::WholeCharRestore,
        ] {
            // Park a released word the way the Flow transport does: the press
            // hands it over and nobody reads the text.
            let park = |tone| {
                let mut e = engine(
                    Mode::Flow,
                    Config {
                        backspace_tone: tone,
                        ..Config::default()
                    },
                );
                type_str(&mut e, "tooool");
                e.wrapper.set_backspace_tone(tone);
                assert!(e.wrapper.backspace().is_none(), "the press is handed over");
                e
            };
            let switch = |e: &mut Engine| {
                e.apply_config(&Config {
                    mode: mode.into(),
                    backspace_tone: tone,
                    ..Config::default()
                });
            };

            let mut e = park(tone);
            switch(&mut e);
            let actions = format!("{:?}", e.backspace());
            assert!(
                !actions.contains("toool") && !actions.contains("toooo"),
                "{mode:?} {tone:?}: the parked word came back right after the switch: {actions}"
            );

            let mut e = park(tone);
            switch(&mut e);
            type_str(&mut e, "core ");
            let actions = format!("{:?}", e.backspace());
            assert!(
                !actions.contains("toool") && !actions.contains("toooo"),
                "{mode:?} {tone:?}: the parked word came back after a new word: {actions}"
            );
        }
    }
}

#[test]
fn preedit_never_commits_mid_word() {
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    e.set_capabilities(CAP_PREEDIT_TEXT);
    let actions = type_str(&mut e, "tieeng");
    assert!(
        !actions.iter().any(|a| matches!(a, Action::Commit(_))),
        "{actions:?}"
    );
    assert!(actions
        .iter()
        .any(|a| matches!(a, Action::UpdatePreedit { text, .. } if text == "tiêng")));
}

#[test]
fn preedit_commit_on_reset() {
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    e.set_capabilities(CAP_PREEDIT_TEXT);
    type_str(&mut e, "vieejt");
    let actions = e.reset();
    assert!(
        actions.contains(&Action::Commit("việt".into())),
        "{actions:?}"
    );
    assert!(actions.contains(&Action::HidePreedit));
}

#[test]
fn preedit_mode_falls_back_without_client_support() {
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    // No CAP_PREEDIT_TEXT reported (raw loop — no simulated client).
    let actions: Vec<Action> = "as".chars().flat_map(|c| e.process_char(c)).collect();
    assert!(actions.iter().any(|a| matches!(a, Action::Commit(_))));
    assert!(!actions
        .iter()
        .any(|a| matches!(a, Action::UpdatePreedit { .. })));
}

#[test]
fn stale_surrounding_text_does_not_tear_down_the_word() {
    // Regression: typing fast around Chrome suggestions, a
    // SetSurroundingText report that predates our last commit used to be
    // treated as an app-side edit — the composition was torn down and
    // characters were eaten (`tùng` -> `tungf`). A stale report must be
    // ignored; the fresh one (sent right before the next keystroke) is
    // what verify works on.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    type_str(&mut e, "tie");

    // The tone key turns "tie" into "tiê" (delete 1 + commit); then a
    // STALE report from before that commit arrives, but no fresh one.
    let actions = e.process_char('e');
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::Commit(t) if t.contains('ê'))),
        "{actions:?}"
    );
    e.set_surrounding("tie".into(), 3); // stale
    let actions = e.process_char('n');
    // The composition must survive: no resync to the stale "tie".
    assert_eq!(replay_from("tiê", &actions), "tiên");
    assert_eq!(e.wrapper.output(), "tiên");

    // A FRESH report (client acknowledged everything) enables verify
    // again, and a real app-side edit is still adopted.
    e.set_surrounding("tiên".into(), 4);
    let actions = e.process_char('g');
    assert_eq!(replay(&actions), "g");
    assert_eq!(e.wrapper.output(), "tiêng");
}

#[test]
fn no_surrounding_data_never_produces_a_delete() {
    // Regression for the mutter segfault: a client without preedit
    // support that has not reported SetSurroundingText yet must never
    // receive DeleteSurroundingText — mutter crashes applying a delete
    // to a buffer it never saw. The rewrites ride the forwarded
    // key-event transport instead, which needs no report.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    // Raw loop: no capabilities, no SetSurroundingText ever.
    let actions: Vec<Action> = "tieengs".chars().flat_map(|c| e.process_char(c)).collect();
    assert!(
        !actions.iter().any(|a| matches!(
            a,
            Action::DeleteBefore(_) | Action::DeleteSurrounding { .. }
        )),
        "{actions:?}"
    );
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::ForwardBackspaces(_))),
        "the forwarded transport rewrites: {actions:?}"
    );
    assert_eq!(replay(&actions), "tiếng");
}

#[test]
fn preedit_commits_the_word_before_the_terminator() {
    // Regression: the terminator used to clear the composition without
    // committing it, so every word typed in preedit mode vanished when the
    // user pressed space.
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    e.set_capabilities(CAP_PREEDIT_TEXT);
    type_str(&mut e, "vieejt");
    assert_eq!(
        e.process_char(' '),
        vec![
            Action::HidePreedit,
            Action::Commit("việt".into()),
            Action::Forward
        ]
    );
}

#[test]
fn terminator_forwards_and_does_not_delete() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    type_str(&mut e, "vieejt");
    let actions = e.process_char(' ');
    assert!(actions.contains(&Action::Forward));
    assert!(
        !actions.iter().any(|a| matches!(a, Action::DeleteBefore(_))),
        "{actions:?}"
    );
}

#[test]
fn backspace_then_type_does_not_eat_a_letter() {
    // Regression: bamboo-core's EditDelta is relative to a stale
    // prev_preedit after remove_last_output_char, so the next keystroke
    // deleted an already-removed character ("tin" came out as "tn").
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    type_str(&mut e, "tie");
    e.backspace().expect("backspace");
    // The client's next SetSurroundingText reflects the deletion.
    e.set_surrounding("ti".into(), 2);
    let actions = e.process_char('n');
    // The app buffer held "ti" after the backspace; the new key must
    // only add its own character, not re-delete an old one.
    assert_eq!(replay_from("ti", &actions), "tin", "{actions:?}");
}

#[test]
fn backspace_then_tone_key_rewrites_correctly() {
    // unikey convention: the Backspace undoes the last KEY — here the
    // tone key "s" — and retyping it restores the word.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    // Pinned: the shipped default is WholeChar, this case is the tone-first skip.
    e.apply_config(&Config {
        mode: Mode::Surrounding.into(),
        backspace_tone: BackspaceToneConfig::ToneFirst,
        ..Config::default()
    });
    let mut actions = type_str(&mut e, "tieengs"); // tiếng
    actions.extend(e.backspace().expect("backspace")); // tiêng
    e.set_surrounding("tiêng".into(), 5);
    actions.extend(e.process_char('s'));
    assert_eq!(replay(&actions), "tiếng");
}

#[test]
fn backspace_on_empty_composition_forwards() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    assert!(e.backspace().is_none());
}

#[test]
fn backspace_deletes_one_char() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config {
        mode: Mode::Surrounding.into(),
        backspace_tone: BackspaceToneConfig::UnikeyWalk,
        ..Config::default()
    });
    type_str(&mut e, "vieejt");
    assert_eq!(e.backspace(), Some(vec![Action::DeleteBefore(1)]));
}

#[test]
fn backspace_replays_when_the_tone_moves() {
    // unikey convention: each Backspace pops the last raw KEY and the
    // word recomposes ("hoàng" -> "hoang" -> "hoan" -> "hoa").
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config {
        mode: Mode::Surrounding.into(),
        backspace_tone: BackspaceToneConfig::ToneFirst,
        ..Config::default()
    });
    let mut actions = type_str(&mut e, "hoangf");
    assert_eq!(replay(&actions), "hoàng");
    for expected in ["hoang", "hoan", "hoa"] {
        actions.extend(e.backspace().expect("backspace"));
        e.set_surrounding(expected.to_string(), expected.chars().count() as u32);
        assert_eq!(replay(&actions), expected);
    }
}

#[test]
fn chromium_falls_back_to_preedit() {
    // Chrome drops DeleteSurroundingText and matches the default app
    // rule, so the word is shown inline instead of being rewritten.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_capabilities(CAP_PREEDIT_TEXT);
    e.set_client(Some("gtk4-im:chrome".into()));
    let actions = type_str(&mut e, "tieengs");
    assert!(
        !actions.iter().any(|a| matches!(a, Action::DeleteBefore(_))),
        "{actions:?}"
    );
    assert!(actions
        .iter()
        .any(|a| matches!(a, Action::UpdatePreedit { text, .. } if text == "tiếng")));
    assert_eq!(
        e.reset(),
        vec![Action::HidePreedit, Action::Commit("tiếng".into())]
    );
}

#[test]
fn focus_change_drops_stale_surrounding_data() {
    // Regression for the GNOME Shell search-bar logout: the previous
    // client's surrounding data and caps must not leak into the next
    // context. Without the clear, the engine sent protocol
    // DeleteSurroundingText to a context whose buffer mutter never saw.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    // Pinned: the case walks the tone-first mark rewrite on purpose.
    e.apply_config(&Config {
        mode: Mode::Surrounding.into(),
        backspace_tone: BackspaceToneConfig::ToneFirst,
        // The switch ships on now; this case documents the walk's path.
        x11_delete_without_report: false,
        ..Config::default()
    });
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    for c in "tieng".chars() {
        e.process_char(c);
    }
    e.set_surrounding("tieng".into(), 5);
    assert!(e.surrounding_data_ok());
    // New focus: FocusIn clears the buffer data, the new context reports
    // caps without SURROUNDING_TEXT (e.g. mutter's own search entry).
    e.clear_buffer_state();
    e.set_capabilities(CAP_PREEDIT_TEXT);
    assert!(!e.surrounding_data_ok());
    // With no uinput the protocol delete must be skipped entirely, never
    // sent. The word rides its locked forwarded transport: the mark
    // rewrite erases with forwarded Backspace key events.
    let actions = e.process_char('s');
    assert_eq!(
        actions,
        vec![Action::ForwardBackspaces(3), Action::Commit("éng".into())],
        "{actions:?}"
    );
}

#[test]
fn fake_client_context_drops_buffer_state_but_keeps_name() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_client(Some("gtk4-im:chrome".into()));
    type_str(&mut e, "tieng");
    assert!(e.surrounding_data_ok());
    e.set_client(Some("fake".into()));
    assert!(
        !e.surrounding_data_ok(),
        "fake context must drop buffer data"
    );
    assert_eq!(e.client(), Some("gtk4-im:chrome"), "app-rule name kept");
}

#[test]
fn stale_echoes_are_dropped_and_deferred_flushed() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.add_injected(2);
    e.defer_commit(2, "word".into());
    // Fresh injection: echoes still expected.
    assert!(!e.take_stale_injection(Duration::from_secs(10)));
    assert!(e.pending_echoes());
    // Past the stale window: pending dropped, commit deliverable.
    assert!(e.take_stale_injection(Duration::ZERO));
    assert!(
        !e.pending_echoes(),
        "real Backspaces must not be eaten as echoes"
    );
    assert_eq!(e.flush_deferred(), vec!["word".to_string()]);
}

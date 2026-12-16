// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! OFF mode, default typing and the uinput-mode fallbacks.

use super::*;

#[test]
fn off_mode_forwards_raw_keys_but_keeps_macros() {
    let mut e = Engine::new(Method::Telex, Mode::Off);
    // apply_config would reset the mode to the config's, so carry it here.
    e.apply_config(&Config {
        macro_in_off_mode: true,
        mode: ModeConfig::Off,
        ..Config::default()
    });
    e.macros
        .set_entries([("gs".to_string(), "giờ sáng".to_string())].into_iter());
    assert_eq!(type_replay(&mut e, "vieetj "), "vieetj ");
    assert_eq!(type_replay(&mut e, "gs "), "giờ sáng ");
}

#[test]
fn off_mode_backspace_belongs_to_the_app() {
    let mut e = Engine::new(Method::Telex, Mode::Off);
    assert_eq!(type_replay(&mut e, "vieetj"), "vieetj");
    assert!(e.backspace().is_none());
}

#[test]
fn flow_without_backend_types_through_forward_backspace() {
    // Flow without /dev/uinput: the walk downgrades to the forwarded
    // transport — commit-as-you-type with the tone rewrites erasing
    // through forwarded Backspaces; preedit never stands in. The guard
    // keeps this test's own fallback log line out of the counting test's
    // redirected log file (they share the process-wide log globals).
    let _guard = crate::debug_log::test_guard();
    let mut e = Engine::new(Method::Telex, Mode::Flow);
    e.set_uinput_available(false);
    e.set_capabilities(CAP_PREEDIT_TEXT);
    let actions = type_str(&mut e, "vieetj");
    assert!(
        actions.iter().any(|a| matches!(
            a,
            Action::ForwardBackspaces(_)
                | Action::DeleteBefore(_)
                | Action::DeleteSurrounding { .. }
        )),
        "the downgrade must serve the word: {actions:?}"
    );
    assert!(
        !actions
            .iter()
            .any(|a| matches!(a, Action::UpdatePreedit { .. })),
        "no backend never renders preedit: {actions:?}"
    );
    assert!(e.flow_needs_backend());
    assert_eq!(replay(&actions), "việt");
}

#[test]
fn flow_runs_on_the_relay() {
    // The 31/10 belief ("injection never reaches a relayed app") was
    // refuted by the 08/11 re-measurement: injection, echoes, deletes and
    // commits all land on a mutter relay — what raced was the ordering,
    // fixed by the parked batch. A relayed context now types through the
    // uinput mode like a direct one.
    let mut e = Engine::new(Method::Telex, Mode::Flow);
    e.set_uinput_available(true);
    // A mutter-owned IBus context (type_str would replace None).
    e.set_client(Some("gnome-shell:gnome-shell".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT);
    let actions = type_str(&mut e, "vieetj ");
    assert!(
        !actions
            .iter()
            .any(|a| matches!(a, Action::UpdatePreedit { .. })),
        "{actions:?}"
    );
    let batch = e
        .per_key_park
        .as_ref()
        .map(|(_, t)| t.clone())
        .expect("the relay must run the per-key rewrite");
    assert_eq!(
        batch, "việt ",
        "the word and its terminator coalesce into the parked batch"
    );
    assert!(
        !actions.iter().any(|a| matches!(a, Action::Forward)),
        "no forwarded key races the parked batch: {actions:?}"
    );
}

#[test]
fn parked_commit_flushes_only_past_its_deadline() {
    // Measured on a mutter relay (08/11): the app applies the forwarded
    // Backspaces a beat behind the commit channel, and a commit emitted
    // with the last echo overtook the final deletes ("titiến"). The
    // server parks it; the main-loop tick delivers it past the deadline.
    let mut e = Engine::new(Method::Telex, Mode::Flow);
    e.park_commit(
        "tiếng".into(),
        Duration::from_millis(Config::default().echo_apply_grace_ms),
    );
    assert!(e.has_deferred());
    assert!(
        e.tick().is_empty(),
        "before the deadline nothing is deliverable"
    );
    assert!(
        e.ms_until_tick().is_some(),
        "the loop must wake for the deadline"
    );
    // Backdate the park deadline instead of sleeping through it.
    let parked = std::mem::take(&mut e.timed_commits);
    e.timed_commits = parked
        .into_iter()
        .map(|(_, text)| (Instant::now() - Duration::from_millis(10), text))
        .collect();
    assert_eq!(
        e.tick(),
        vec![Action::Commit("tiếng".into())],
        "past the deadline the tick delivers the commit"
    );
    assert!(!e.has_deferred());
}

#[test]
fn parked_commit_flushes_when_forced() {
    // A focus change must not strand the parked commit: delivering late
    // beats never (the same rule as the echo deferral).
    let mut e = Engine::new(Method::Telex, Mode::Flow);
    e.park_commit("việt".into(), Duration::from_secs(60));
    assert_eq!(e.flush_deferred(), vec!["việt".to_string()]);
    assert!(!e.has_deferred());
}

// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! The server's guard for `CommitNow` after injected Backspaces.
//!
//! Echoes prove the injected keys reached IBus, not that the application
//! applied the last one before a D-Bus commit overtakes it. Pending echoes
//! defer the commit behind their threshold, and the echo-apply grace parks
//! it until the application has had time to apply them unless a report
//! already confirmed the deletes landed.

use super::*;

fn flow_engine() -> Engine {
    let mut e = Engine::new(Method::Telex, Mode::Flow);
    e.apply_config(&Config {
        mode: Mode::Flow.into(),
        experimental_features: true,
        flow_report_wait: true,
        flow_per_key_delay_ms: 0,
        echo_apply_grace_ms: 5,
        adaptive_wait_enabled: false,
        ..Config::default()
    });
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(32); // CAP_SURROUNDING_TEXT
    e.set_uinput_available(true);
    e.set_surrounding(String::new(), 0);
    e
}

#[test]
fn commit_now_waits_behind_pending_echoes_then_their_grace() {
    let mut e = flow_engine();
    e.add_injected(2);
    let mut out = Vec::new();
    emit_with(
        &mut e,
        &[Action::CommitNow("x".into())],
        &mut out,
        &fake_transports(&|_, _| true),
    );
    assert!(
        member_names(&out).iter().all(|m| m != "CommitText"),
        "a commit must not overtake pending echoes: {:?}",
        member_names(&out)
    );
    assert!(e.has_deferred());
    assert!(e.tick().is_empty(), "echoes still owed");

    // Both echoes arrive: the deferred text moves to the timed grace park.
    for _ in 0..2 {
        assert!(e.take_injected_echo());
        for text in e.note_echo_forwarded() {
            let grace = Duration::from_millis(e.echo_apply_grace_ms());
            e.park_commit(text, grace);
        }
    }
    assert!(e.tick().is_empty(), "the grace has not elapsed");
    std::thread::sleep(Duration::from_millis(8));
    let actions = e.tick();
    assert_eq!(actions, vec![Action::Commit("x".into())]);
    let mut out = Vec::new();
    emit_with(&mut e, &actions, &mut out, &fake_transports(&|_, _| true));
    assert_eq!(member_names(&out), vec!["CommitText".to_string()]);
    let variant = out[0]
        .read1::<dbus::arg::Variant<Box<dyn dbus::arg::RefArg>>>()
        .expect("CommitText carries one variant");
    assert_eq!(
        crate::ibus_text::text_from_variant(&variant).as_deref(),
        Some("x")
    );
}

#[test]
fn commit_now_after_the_last_echo_waits_out_the_grace() {
    let mut e = flow_engine();
    e.add_injected(1);
    assert!(e.take_injected_echo(), "echoes are consumed one by one");
    assert!(!e.pending_echoes());
    assert!(e.echo_grace_remaining().is_some());

    let mut out = Vec::new();
    emit_with(
        &mut e,
        &[Action::CommitNow("y".into())],
        &mut out,
        &fake_transports(&|_, _| true),
    );
    assert!(
        member_names(&out).iter().all(|m| m != "CommitText"),
        "the D-Bus commit overtook the last delete: {:?}",
        member_names(&out)
    );
    assert_eq!(e.timed_commits.len(), 1);
    assert!(e.tick().is_empty());
    for (deadline, _) in e.timed_commits.iter_mut() {
        *deadline = Instant::now() - Duration::from_millis(1);
    }
    assert_eq!(e.tick(), vec![Action::Commit("y".into())]);
}

#[test]
fn commit_now_on_a_text_typing_transport_uses_its_channel() {
    let mut e = flow_engine();
    e.set_transport_types_text(true);
    let typed = std::cell::RefCell::new(Vec::new());
    let t = Transports {
        backspaces: &|_, _| true,
        type_text: &|text| {
            typed.borrow_mut().push(text.to_string());
            true
        },
        send_now: &|_| {},
    };
    let mut out = Vec::new();
    let injected = emit_with(
        &mut e,
        &[Action::InjectBackspaces(1), Action::CommitNow("z".into())],
        &mut out,
        &t,
    );
    assert_eq!(injected, 1);
    assert_eq!(typed.borrow().clone(), vec!["z".to_string()]);
    assert!(member_names(&out).iter().all(|m| m != "CommitText"));
}

#[test]
fn an_atomic_restore_commit_goes_out_without_the_echo_grace() {
    let mut e = Engine::new(Method::Telex, Mode::Flow);
    e.apply_config(&Config {
        mode: Mode::Flow.into(),
        experimental_features: true,
        flow_atomic_rewrite: true,
        flow_report_wait: true,
        backspace_tone: crate::config::BackspaceToneConfig::WholeCharRestore,
        flow_per_key_delay_ms: 0,
        echo_apply_grace_ms: 60,
        adaptive_wait_enabled: false,
        ..Config::default()
    });
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(32);
    e.set_uinput_available(true);
    e.set_surrounding(String::new(), 0);
    for c in "chaoff".chars() {
        let _ = e.process_char(c);
        let seen = e.tail.clone();
        e.set_surrounding(seen.clone(), seen.chars().count() as u32);
    }
    e.add_injected(1);
    assert!(e.take_injected_echo(), "one echo arrived");
    assert!(e.echo_grace_remaining().is_some(), "the grace is armed");
    let actions = e.backspace().expect("the restore belongs to us");
    assert!(
        e.echo_grace_remaining().is_none(),
        "the atomic restore clears the earlier grace"
    );
    let mut out = Vec::new();
    let injected = emit_with(&mut e, &actions, &mut out, &fake_transports(&|_, _| true));
    assert_eq!(injected, 0);
    assert!(!e.has_deferred(), "the commit must not wait for echoes");
    assert!(e.timed_commits.is_empty(), "the commit must not park");
    let names = member_names(&out);
    assert!(
        names.contains(&"DeleteSurroundingText".to_string()),
        "{names:?}"
    );
    assert!(names.contains(&"CommitText".to_string()), "{names:?}");
}

#[test]
fn commit_now_goes_straight_out_when_the_wait_is_off() {
    let mut e = Engine::new(Method::Telex, Mode::Flow);
    e.apply_config(&Config {
        mode: Mode::Flow.into(),
        experimental_features: true,
        flow_report_wait: false,
        flow_per_key_delay_ms: 0,
        echo_apply_grace_ms: 60,
        ..Config::default()
    });
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(32);
    e.set_uinput_available(true);
    assert!(!e.flow_report_wait());
    e.add_injected(2);
    let mut out = Vec::new();
    emit_with(
        &mut e,
        &[Action::CommitNow("x".into())],
        &mut out,
        &fake_transports(&|_, _| true),
    );
    assert_eq!(member_names(&out), vec!["CommitText".to_string()]);
    assert!(!e.has_deferred());
    assert!(e.timed_commits.is_empty());
}

// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Flow's per-key commit waits for the screen, not only for IBus echoes.
//!
//! Echoes prove the injected Backspaces reached IBus, not that the
//! application applied them before a D-Bus CommitNow overtakes the last one.
//! A client report that shows the post-delete prefix releases the commit at
//! once; without one the echo-apply grace is the fallback bound.

use super::*;

fn flow_engine() -> Engine {
    let mut e = engine(
        Mode::Flow,
        Config {
            experimental_features: true,
            flow_report_wait: true,
            flow_per_key_delay_ms: 0,
            echo_apply_grace_ms: 60,
            adaptive_wait_enabled: false,
            flow_backspace_restore_delay_ms: 150,
            backspace_tone: BackspaceToneConfig::WholeCharRestore,
            flow_atomic_rewrite: false,
            ..Config::default()
        },
    );
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    e.set_uinput_available(true);
    e.set_surrounding(String::new(), 0);
    e
}

fn apply_screen(screen: &mut String, actions: &[Action]) {
    for action in actions {
        match action {
            Action::Commit(t) | Action::CommitNow(t) => screen.push_str(t),
            Action::InjectBackspaces(n)
            | Action::InjectMarkerBackspaces(n)
            | Action::DeleteBefore(n)
            | Action::ForwardBackspaces(n) => {
                let keep = screen.chars().count().saturating_sub(*n as usize);
                *screen = screen.chars().take(keep).collect();
            }
            _ => {}
        }
    }
}

fn type_landed(e: &mut Engine, keys: &str) -> String {
    let mut screen = String::new();
    for c in keys.chars() {
        let actions = e.process_char(c);
        apply_screen(&mut screen, &actions);
        let flushed = flush_per_key(e);
        apply_screen(&mut screen, &flushed);
        e.set_surrounding(screen.clone(), screen.chars().count() as u32);
    }
    screen
}

#[test]
fn a_report_showing_the_deletes_landed_releases_the_flow_commit() {
    let mut e = flow_engine();
    assert_eq!(type_landed(&mut e, "chao"), "chao");
    let actions = e.process_char('f');
    assert!(
        actions.contains(&Action::InjectBackspaces(2)),
        "{actions:?}"
    );
    assert_eq!(e.park_after_delete.as_deref(), Some("ch"));
    e.add_injected(2);
    assert!(flush_per_key(&mut e).is_empty(), "echoes still owed");
    assert!(e.take_injected_echo() && e.take_injected_echo());
    assert!(e.park_grace_until.is_some(), "the fallback grace is armed");
    assert!(e.tick().is_empty(), "no report yet: wait for the grace");

    // The first Backspace landed only: the report says `chà`, not `ch`.
    let actions = e.set_surrounding("xin chà".into(), 7);
    assert!(actions.is_empty(), "one delete is not enough: {actions:?}");
    assert!(!e.park_applied);

    // The second Backspace landed: the report ends with the prefix the
    // deletes leave behind, so the commit goes out before the grace.
    let echo_at = Instant::now();
    let actions = e.set_surrounding("xin ch".into(), 6);
    assert_eq!(actions, vec![Action::CommitNow("ào".into())]);
    assert!(
        echo_at.elapsed() < Duration::from_millis(e.echo_apply_grace_ms()),
        "the report released the commit before the fallback grace"
    );
    assert!(e.per_key_park.is_none());
    assert!(e.echo_grace_remaining().is_none(), "server guard is clear");
    assert!(e.tick().is_empty());
}

#[test]
fn without_a_report_the_flow_commit_waits_out_the_echo_grace() {
    let mut e = flow_engine();
    assert_eq!(type_landed(&mut e, "chao"), "chao");
    let actions = e.process_char('f');
    assert!(
        actions.contains(&Action::InjectBackspaces(2)),
        "{actions:?}"
    );
    e.add_injected(2);
    assert!(e.take_injected_echo() && e.take_injected_echo());
    assert!(flush_per_key(&mut e).is_empty());
    assert!(e.tick().is_empty());
    let wait = e
        .ms_until_tick()
        .expect("the tick loop wakes for the grace deadline");
    assert!(wait <= e.echo_apply_grace_ms(), "wait={wait}");
    if let Some(until) = e.park_grace_until.as_mut() {
        *until = Instant::now() - Duration::from_millis(1);
    }
    assert_eq!(
        e.tick(),
        vec![Action::CommitNow("ào".into())],
        "past the grace the commit lands without a report"
    );
}

#[test]
fn a_flow_backspace_restore_waits_for_the_report_too() {
    let mut e = flow_engine();
    type_str(&mut e, "chaoff");
    flush_per_key(&mut e);
    assert_eq!(e.tail, "chaof");
    assert_eq!(e.backspace(), Some(Vec::new()));
    assert!(e.deferred_fix.is_some());
    e.note_backspace_released();
    if let Some((deadline, _)) = e.deferred_fix.as_mut() {
        *deadline = Instant::now() - Duration::from_millis(1);
    }
    let actions = e.tick();
    assert_eq!(actions, vec![Action::InjectBackspaces(3)]);
    e.add_injected(3);
    assert!(e.take_injected_echo() && e.take_injected_echo() && e.take_injected_echo());
    assert!(flush_per_key(&mut e).is_empty());
    let actions = e.set_surrounding("ch".into(), 2);
    assert_eq!(actions, vec![Action::CommitNow("ào".into())]);
}

#[test]
fn a_reset_after_flow_backspace_waits_for_the_report_too() {
    let mut e = flow_engine();
    type_str(&mut e, "chaoff");
    flush_per_key(&mut e);
    assert_eq!(e.backspace(), Some(Vec::new()));
    e.note_backspace_released();
    let actions = e.reset();
    assert_eq!(actions, vec![Action::InjectBackspaces(3)]);
    assert!(e.per_key_park.is_some());
    e.add_injected(3);
    assert!(e.take_injected_echo() && e.take_injected_echo() && e.take_injected_echo());
    assert!(flush_per_key(&mut e).is_empty());
    let actions = e.set_surrounding("ch".into(), 2);
    assert_eq!(actions, vec![Action::CommitNow("ào".into())]);
}

#[test]
fn a_delayed_last_backspace_cannot_corrupt_the_word() {
    // The owner's log: after the second `f` the cleanup rewrites `chào` to
    // `chaof` with two injected Backspaces. The application applied the
    // first, the D-Bus commit used to arrive before the second and became
    // `chàaof`, then the last Backspace erased the fresh `f` into `chàao`.
    // The report between the deletes now holds the commit, and the final
    // screen is the text the user typed.
    let mut e = flow_engine();
    let mut screen = type_landed(&mut e, "chao");
    assert_eq!(screen, "chao");

    // First `f`: `chao` -> `chào`.
    let actions = e.process_char('f');
    assert!(actions.contains(&Action::InjectBackspaces(2)));
    e.add_injected(2);
    // The app applies both Backspaces, then reports, then gets the commit.
    apply_screen(&mut screen, &[Action::InjectBackspaces(2)]);
    assert_eq!(screen, "ch");
    assert!(e.take_injected_echo() && e.take_injected_echo());
    let actions = e.set_surrounding(screen.clone(), screen.chars().count() as u32);
    assert_eq!(actions, vec![Action::CommitNow("ào".into())]);
    apply_screen(&mut screen, &actions);
    assert_eq!(screen, "chào");

    // Second `f`: `chào` -> `chaof`.
    let actions = e.process_char('f');
    assert!(actions.contains(&Action::InjectBackspaces(2)));
    e.add_injected(2);
    assert!(e.take_injected_echo() && e.take_injected_echo());
    // Only the first Backspace applied; the commit must wait.
    apply_screen(&mut screen, &[Action::InjectBackspaces(1)]);
    assert_eq!(screen, "chà");
    let actions = e.set_surrounding(screen.clone(), screen.chars().count() as u32);
    assert!(actions.is_empty(), "one delete is not enough: {actions:?}");
    assert!(e.tick().is_empty(), "no commit before the second delete");
    // The second Backspace applied: the report releases the commit `aof`.
    apply_screen(&mut screen, &[Action::InjectBackspaces(1)]);
    assert_eq!(screen, "ch");
    let actions = e.set_surrounding(screen.clone(), screen.chars().count() as u32);
    assert_eq!(actions, vec![Action::CommitNow("aof".into())]);
    apply_screen(&mut screen, &actions);
    assert_eq!(screen, "chaof");
}

#[test]
fn turning_the_report_wait_off_commits_without_the_grace() {
    let mut e = engine(
        Mode::Flow,
        Config {
            experimental_features: true,
            flow_report_wait: false,
            flow_per_key_delay_ms: 0,
            echo_apply_grace_ms: 60,
            adaptive_wait_enabled: false,
            flow_atomic_rewrite: false,
            ..Config::default()
        },
    );
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    e.set_uinput_available(true);
    e.set_surrounding(String::new(), 0);
    assert!(!e.flow_report_wait());
    assert_eq!(type_landed(&mut e, "chao"), "chao");
    let actions = e.process_char('f');
    assert!(
        actions.contains(&Action::InjectBackspaces(2)),
        "{actions:?}"
    );
    assert!(
        e.park_after_delete.is_none(),
        "the old route records no post-delete prefix"
    );
    e.add_injected(2);
    assert!(e.tick().is_empty(), "the pending echo still holds it");
    assert!(e.take_injected_echo() && e.take_injected_echo());
    assert_eq!(e.tick(), vec![Action::CommitNow("ào".into())]);
}

#[test]
fn the_experimental_gate_locks_the_report_wait_off() {
    let e = engine(
        Mode::Flow,
        Config {
            experimental_features: false,
            flow_report_wait: true,
            ..Config::default()
        },
    );
    assert!(!e.flow_report_wait());
}

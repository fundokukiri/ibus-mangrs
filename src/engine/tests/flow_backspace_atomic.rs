// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Flow's mark restore on Backspace takes the atomic route when the client
//! reports our word and accepts protocol deletes.

use super::*;

fn engine_with(tone: BackspaceToneConfig, follow_style: bool, atomic: bool) -> Engine {
    let mut e = engine(
        Mode::Flow,
        Config {
            mode: Mode::Flow.into(),
            experimental_features: true,
            flow_atomic_rewrite: atomic,
            backspace_tone: tone,
            backspace_tone_follow_style: follow_style,
            flow_per_key_delay_ms: 0,
            adaptive_wait_enabled: false,
            ..Config::default()
        },
    );
    e.set_uinput_available(true);
    e
}

fn atomic_engine(tone: BackspaceToneConfig, follow_style: bool) -> Engine {
    engine_with(tone, follow_style, true)
}

fn apply_screen(screen: &mut String, actions: &[Action]) {
    for action in actions {
        match action {
            Action::DeleteBefore(n)
            | Action::ForwardBackspaces(n)
            | Action::InjectBackspaces(n)
            | Action::InjectMarkerBackspaces(n) => {
                let keep = screen.chars().count().saturating_sub(*n as usize);
                *screen = screen.chars().take(keep).collect();
            }
            Action::DeleteSurrounding { offset, n } => {
                let mut chars: Vec<char> = screen.chars().collect();
                let start = (chars.len() as i64 + *offset as i64).max(0) as usize;
                let end = (start + *n as usize).min(chars.len());
                if start < chars.len() {
                    chars.drain(start..end);
                    *screen = chars.into_iter().collect();
                }
            }
            Action::Commit(t) | Action::CommitNow(t) => screen.push_str(t),
            _ => {}
        }
    }
}

/// Type with a client reporting after every landed batch the way a direct
/// reporting app does.
fn type_landed(e: &mut Engine, keys: &str) -> String {
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    e.set_surrounding(String::new(), 0);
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

fn assert_atomic_restore(e: &mut Engine, want: &str) {
    let base = e.tail.clone();
    let actions = e.backspace().expect("the key belongs to us");
    assert!(
        actions.iter().any(|a| matches!(
            a,
            Action::DeleteBefore(_) | Action::DeleteSurrounding { .. }
        )),
        "protocol delete expected: {actions:?}"
    );
    assert!(!actions.contains(&Action::Forward), "{actions:?}");
    assert!(
        !actions.iter().any(|a| matches!(
            a,
            Action::InjectBackspaces(_)
                | Action::InjectMarkerBackspaces(_)
                | Action::ForwardBackspaces(_)
        )),
        "no key deletes on the atomic route: {actions:?}"
    );
    assert!(e.deferred_fix.is_none(), "no deferred correction");
    assert!(e.per_key_park.is_none(), "nothing parks");
    assert_eq!(e.tail, want);
    let mut screen = base;
    apply_screen(&mut screen, &actions);
    assert_eq!(screen, want, "{actions:?}");
}

#[test]
fn tone_first_restore_is_atomic_on_backspace() {
    let mut e = atomic_engine(BackspaceToneConfig::ToneFirst, true);
    assert_eq!(type_landed(&mut e, "tungf"), "tùng");
    assert_atomic_restore(&mut e, "tung");
}

#[test]
fn reverted_restore_is_atomic_on_backspace() {
    let mut e = atomic_engine(BackspaceToneConfig::WholeCharRestore, true);
    assert_eq!(type_landed(&mut e, "tungfg"), "tungfg");
    assert_atomic_restore(&mut e, "tùng");
}

#[test]
fn mark_take_back_is_atomic_on_backspace() {
    let mut e = atomic_engine(BackspaceToneConfig::WholeChar, false);
    assert_eq!(type_landed(&mut e, "tieengs"), "tiếng");
    assert_atomic_restore(&mut e, "tiêng");
}

#[test]
fn recompose_restore_is_atomic_on_backspace() {
    let mut e = atomic_engine(BackspaceToneConfig::ToneFirst, true);
    assert_eq!(type_landed(&mut e, "push"), "push");
    assert_atomic_restore(&mut e, "pú");
}

#[test]
fn rejected_atomic_attempt_leaves_the_fallback_unchanged() {
    let mut e = atomic_engine(BackspaceToneConfig::WholeCharRestore, true);
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    for c in "chaoff".chars() {
        let _ = e.process_char(c);
        let _ = flush_per_key(&mut e);
    }
    assert_eq!(e.tail, "chaof");
    e.atomic_word = None;
    // A report from another widget is no proof the delete reaches our word.
    let _ = e.set_surrounding("other".into(), 5);
    let actions = e.backspace().expect("handled");
    assert!(!actions.contains(&Action::Forward), "{actions:?}");
    assert!(e.deferred_fix.is_some());
    assert!(
        !actions.iter().any(|a| matches!(
            a,
            Action::DeleteBefore(_) | Action::DeleteSurrounding { .. }
        )),
        "{actions:?}"
    );
    assert!(e.atomic_word.is_none(), "rejection must not lock the word");
    assert_eq!(e.tail, "chaof", "fallback tail unchanged");
}

#[test]
fn a_swallowed_delete_keeps_the_release_wait() {
    let mut e = atomic_engine(BackspaceToneConfig::WholeCharRestore, true);
    assert_eq!(type_landed(&mut e, "chaoff"), "chaof");
    e.note_delete_verdict(true);
    let actions = e.backspace().expect("handled");
    assert!(!actions.contains(&Action::Forward), "{actions:?}");
    assert!(e.deferred_fix.is_some());
    assert!(
        !actions.iter().any(|a| matches!(
            a,
            Action::DeleteBefore(_) | Action::DeleteSurrounding { .. }
        )),
        "a dropped-delete client must not get a protocol delete: {actions:?}"
    );
    assert_eq!(e.tail, "chaof");
}

#[test]
fn restore_branches_keep_the_release_wait_with_the_switch_off() {
    for (tone, follow, keys, want) in [
        (BackspaceToneConfig::ToneFirst, true, "tungf", "tung"),
        (
            BackspaceToneConfig::WholeCharRestore,
            true,
            "tungfg",
            "tùng",
        ),
        (BackspaceToneConfig::WholeChar, false, "tieengs", "tiêng"),
        (BackspaceToneConfig::ToneFirst, true, "push", "pú"),
    ] {
        let mut e = engine_with(tone, follow, false);
        let _ = type_landed(&mut e, keys);
        let actions = e.backspace().expect("handled");
        assert!(
            !actions.iter().any(|a| matches!(
                a,
                Action::DeleteBefore(_) | Action::DeleteSurrounding { .. }
            )),
            "{keys}: no protocol delete with the switch off: {actions:?}"
        );
        assert_eq!(
            e.deferred_fix.as_ref().map(|(_, t)| t.as_str()),
            Some(want),
            "{keys}: the release wait still owns the correction"
        );
    }
}

#[test]
fn no_report_keeps_the_release_wait() {
    let mut e = atomic_engine(BackspaceToneConfig::WholeCharRestore, true);
    assert_eq!(type_landed(&mut e, "chaoff"), "chaof");
    e.clear_buffer_state();
    let actions = e.backspace().expect("handled");
    assert!(!actions.contains(&Action::Forward), "{actions:?}");
    assert!(e.deferred_fix.is_some());
    assert!(
        !actions.iter().any(|a| matches!(
            a,
            Action::DeleteBefore(_) | Action::DeleteSurrounding { .. }
        )),
        "{actions:?}"
    );
}

#[test]
fn pending_echoes_keep_the_release_wait() {
    let mut e = atomic_engine(BackspaceToneConfig::ToneFirst, true);
    assert_eq!(type_landed(&mut e, "tungf"), "tùng");
    e.add_injected(1);
    let actions = e.backspace().expect("handled");
    assert!(actions.contains(&Action::Forward), "{actions:?}");
    assert!(e.deferred_fix.is_some());
    assert!(
        !actions.iter().any(|a| matches!(
            a,
            Action::DeleteBefore(_) | Action::DeleteSurrounding { .. }
        )),
        "an echo still in flight is no base for a protocol delete: {actions:?}"
    );
}

#[test]
fn atomic_restore_clears_a_recent_echo_grace() {
    let mut e = engine(
        Mode::Flow,
        Config {
            mode: Mode::Flow.into(),
            experimental_features: true,
            flow_atomic_rewrite: true,
            flow_report_wait: true,
            backspace_tone: BackspaceToneConfig::ToneFirst,
            flow_per_key_delay_ms: 0,
            adaptive_wait_enabled: false,
            ..Config::default()
        },
    );
    e.set_uinput_available(true);
    assert_eq!(type_landed(&mut e, "tungf"), "tùng");
    e.add_injected(1);
    assert!(e.take_injected_echo(), "one echo arrived");
    assert!(e.echo_grace_remaining().is_some(), "the grace is armed");
    assert_atomic_restore(&mut e, "tung");
    assert!(
        e.echo_grace_remaining().is_none(),
        "the atomic commit must not park behind the earlier echo grace"
    );
}

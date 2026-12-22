// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Delete transports, forwarded key channels and inject failures.

use super::*;

#[test]
fn forward_key_event_emits_backspace_press_and_release() {
    // The wire contract every ibus client expects: clients add 8 to the
    // keycode themselves, so it must be the evdev scancode 14 — sending
    // the X keycode 22 made them use evdev KEY_U and type a `u` per
    // forwarded Backspace.
    let mut e = Engine::new(Method::Telex, Mode::ForwardBackspace);
    e.set_client(Some("gnome-shell".into()));
    let mut out = Vec::new();
    emit_with(
        &mut e,
        &[Action::ForwardBackspaces(2)],
        &mut out,
        &fake_transports(&|_, _| true),
    );
    let keys: Vec<(u32, u32, u32)> = out
        .iter()
        .filter(|m| m.member().map(|x| x == "ForwardKeyEvent").unwrap_or(false))
        .filter_map(|m| m.read3::<u32, u32, u32>().ok())
        .collect();
    assert_eq!(keys.len(), 4, "press and release per Backspace: {keys:?}");
    assert_eq!(
        keys.iter().filter(|(_, _, state)| *state == 0).count(),
        2,
        "two presses: {keys:?}"
    );
    assert!(
        keys.iter()
            .all(|(keyval, keycode, _)| *keyval == 0xff08 && *keycode == 14),
        "Backspace keyval with the evdev scancode: {keys:?}"
    );
}

#[test]
fn a_transport_that_types_the_word_keeps_the_rewrite_on_one_channel() {
    // The wlroots virtual keyboard types the word itself, so the deletes and
    // the text share one channel: the deletes stop being forwarded key events
    // (which a client may drop) and the text stops being a CommitText (which
    // could overtake them). Every other transport keeps the shipped path.
    for typed in [false, true] {
        let mut e = Engine::new(Method::Telex, Mode::ForwardBackspace);
        e.set_client(Some("gtk4-im:test".into()));
        e.set_uinput_available(true);
        e.set_transport_types_text(typed);
        let base = fake_transports(&|_, _| true);
        let typed_text: std::cell::RefCell<Vec<String>> = std::cell::RefCell::new(Vec::new());
        let t = Transports {
            backspaces: base.backspaces,
            type_text: &|text| {
                typed_text.borrow_mut().push(text.to_string());
                true
            },
            send_now: &|_| {},
        };
        let mut out = Vec::new();
        emit_with(
            &mut e,
            &[Action::ForwardBackspaces(2), Action::Commit("chào".into())],
            &mut out,
            &t,
        );
        let names = |want: &str| {
            out.iter()
                .filter(|m| m.member().map(|n| &*n == want).unwrap_or(false))
                .count()
        };
        assert_eq!(
            names("ForwardKeyEvent"),
            if typed { 0 } else { 4 },
            "typed={typed}: the delete transport"
        );
        assert_eq!(
            names("CommitText"),
            if typed { 0 } else { 1 },
            "typed={typed}: the word transport"
        );
        assert_eq!(
            typed_text.borrow().clone(),
            if typed {
                vec!["chào".to_string()]
            } else {
                vec![]
            },
            "typed={typed}: the word reaches the transport"
        );
    }
}

#[test]
fn the_marker_fix_commits_a_dot_before_the_deletes() {
    // R6: the dot goes out on its own, before the keys, and one extra press
    // removes it again — the browser drops its inline completion in between.
    for marker in [false, true] {
        let (_injection, ops) = recorded_injection();
        let fix = if marker {
            crate::config::AutocompleteFix::Marker
        } else {
            crate::config::AutocompleteFix::Raw
        };
        let mut e = Engine::new(Method::Telex, Mode::ForwardBackspace);
        e.apply_config(&Config {
            experimental_features: true,
            dodge_inline_autocomplete: true,
            autocomplete_fix: fix,
            ..Config::default()
        });
        e.set_mode(Mode::ForwardBackspace);
        // A direct client so the injected path is reachable; the browser name
        // is what turns the marker on.
        e.set_client(Some("gtk4-im:test".into()));
        e.set_app_name(Some("wayland:google-chrome".into()));
        e.set_uinput_available(true);
        // The dot belongs to the browser's completion selection, so the engine
        // has to have seen one: a report of our own word, then the selection
        // running to the end of the line.
        e.set_capabilities(64 | 32); // CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT
        e.set_surrounding("o".into(), 1);
        e.process_char('o');
        e.set_surrounding("opencode.ai".into(), 1);
        e.set_surrounding_with_anchor("opencode.ai".into(), 11, 1);
        let sent = std::cell::RefCell::new(Vec::new());
        let base = fake_transports(&|_, _| true);
        let t = Transports {
            backspaces: base.backspaces,
            type_text: &|_| false,
            send_now: &|m| sent.borrow_mut().push(m),
        };
        let mut out = Vec::new();
        emit_with(&mut e, &[Action::ForwardBackspaces(2)], &mut out, &t);
        assert_eq!(
            sent.borrow().len(),
            usize::from(marker),
            "marker={marker}: one immediate commit"
        );
        assert!(
            ops.lock().unwrap().is_empty(),
            "marker={marker}: this arm forwards the keys, it does not press them"
        );
        let keys = out
            .iter()
            .filter(|m| {
                m.member()
                    .map(|n| &*n == "ForwardKeyEvent")
                    .unwrap_or(false)
            })
            .count();
        assert_eq!(
            keys,
            if marker { 6 } else { 4 },
            "marker={marker}: press and release per Backspace, plus the dot's"
        );
    }
}

#[test]
fn x11_delete_opt_in_reaches_the_wire_without_a_report() {
    // The emit guard follows the engine's own rule: with the opt-in on, a
    // direct client that advertises surrounding text gets the protocol
    // delete even though it never reported its buffer. Without the switch
    // the same action is dropped (raw keystrokes instead).
    for (enabled, want_delete) in [(false, false), (true, true)] {
        let mut e = Engine::new(Method::Telex, Mode::Surrounding);
        e.apply_config(&Config {
            x11_delete_without_report: enabled,
            ..Config::default()
        });
        e.set_mode(Mode::Surrounding);
        e.set_client(Some("gtk3-im:sublime_text".into()));
        e.set_capabilities(1 << 5); // IBUS_CAP_SURROUNDING_TEXT
        let mut out = Vec::new();
        emit_with(
            &mut e,
            &[Action::DeleteBefore(2)],
            &mut out,
            &fake_transports(&|_, _| false),
        );
        let deleted = out.iter().any(|m| {
            m.member()
                .map(|x| x == "DeleteSurroundingText")
                .unwrap_or(false)
        });
        assert_eq!(deleted, want_delete, "switch={enabled}: {out:?}");
    }
}

#[test]
fn forced_flush_delivers_lost_echo_commits() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.defer_commit(2, "word".into());
    assert!(e.has_deferred());
    // One echo arrives, one is lost: a focus change forces delivery.
    e.note_echo_forwarded();
    assert!(e.has_deferred(), "threshold not reached yet");
    assert_eq!(e.flush_deferred(), vec!["word".to_string()]);
    assert!(!e.has_deferred());
}

#[test]
fn dead_device_on_delete_dropping_client_keeps_raw() {
    // The uinput device died mid-session on a client already proven to
    // swallow protocol deletes: the protocol fallback lands nowhere and
    // the paired commit would duplicate the raw keys ("aê"). Both are
    // suppressed, and the engine is told the device is gone so the
    // following words resolve to preedit.
    let mut e = delete_dropped_engine();
    let fail = |_: u32, _: u64| false;
    let t = fake_transports(&fail);
    let mut out = Vec::new();
    emit_with(
        &mut e,
        &[Action::DeleteBefore(1), Action::Commit("ê".into())],
        &mut out,
        &t,
    );
    assert!(
        out.is_empty(),
        "no protocol delete, no paired commit: {:?}",
        out.iter()
            .map(|m| m.member().map(|m| m.to_string()))
            .collect::<Vec<_>>()
    );
    assert!(!e.uinput_available(), "device death must reach the engine");
}

#[test]
fn dead_device_suppresses_rewrite_by_backspace_on_swallowers() {
    // Same as above for RewriteByBackspace: its commit rides inside the
    // action, so a failed injection must not fall back to the protocol
    // delete + commit pair the client drops anyway.
    let mut e = delete_dropped_engine();
    let fail = |_: u32, _: u64| false;
    let t = fake_transports(&fail);
    let mut out = Vec::new();
    emit_with(
        &mut e,
        &[Action::RewriteByBackspace {
            backspaces: 2,
            commit: "ê".into(),
        }],
        &mut out,
        &t,
    );
    assert!(out.is_empty(), "no protocol fallback pair: {out:?}");
}

#[test]
fn inject_failure_keeps_the_protocol_fallback_for_healthy_clients() {
    // A client that has never swallowed a delete honors the protocol:
    // when injection fails, the protocol delete is the correct fallback.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(32);
    e.set_uinput_available(true);
    e.set_surrounding("abc".into(), 3);
    let fail = |_: u32, _: u64| false;
    let t = fake_transports(&fail);
    let mut out = Vec::new();
    emit_with(&mut e, &[Action::DeleteBefore(1)], &mut out, &t);
    assert!(
        out.iter().any(|m| m
            .member()
            .map(|m| m == "DeleteSurroundingText")
            .unwrap_or(false)),
        "protocol fallback must stay for healthy clients"
    );
    assert!(
        e.uinput_available(),
        "healthy clients keep injection marked"
    );
}

#[test]
fn x11_no_report_delete_prefers_protocol_over_injection() {
    // With uinput available and no surrounding report, the engine's x11
    // opt-in allows the protocol delete; it must reach the wire instead of
    // injecting backspaces and parking the commit behind them.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config::default());
    e.set_mode(Mode::Surrounding);
    e.set_client(Some("gtk3-im:sublime_text".into()));
    e.set_capabilities(1 << 5);
    e.set_uinput_available(true);
    let calls = std::cell::Cell::new(0);
    let count = |_: u32, _: u64| {
        calls.set(calls.get() + 1);
        true
    };
    let t = fake_transports(&count);
    let mut out = Vec::new();
    emit_with(
        &mut e,
        &[Action::DeleteBefore(4), Action::Commit("life".into())],
        &mut out,
        &t,
    );
    assert!(
        out.iter().any(|m| {
            m.member()
                .map(|x| x == "DeleteSurroundingText")
                .unwrap_or(false)
        }),
        "protocol delete on the wire: {out:?}"
    );
    assert_eq!(calls.get(), 0, "no injected backspaces");
    assert!(
        out.iter()
            .any(|m| { m.member().map(|x| x == "CommitText").unwrap_or(false) }),
        "commit lands in order: {out:?}"
    );
}

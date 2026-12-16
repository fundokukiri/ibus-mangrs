// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! The mode resolution walk.

use super::*;

#[test]
fn preedit_without_capability_walks_to_surrounding() {
    // caps without CAP_PREEDIT_TEXT, requested Preedit: the walk moves on
    // to the commit-as-you-type contract (Surrounding) instead of dropping
    // to raw keystrokes, and the words still commit — through the protocol
    // delete the report proves, like a real client's report at focus-in.
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_SURROUNDING_TEXT);
    e.set_surrounding(String::new(), 0);
    assert_eq!(e.effective_mode(), Mode::Surrounding);
    let mut buf: Vec<char> = Vec::new();
    for c in "tieengs".chars() {
        for a in e.process_char(c) {
            match a {
                Action::DeleteBefore(n) => buf.truncate(buf.len().saturating_sub(n as usize)),
                Action::Commit(t) => buf.extend(t.chars()),
                Action::UpdatePreedit { .. } => {
                    panic!("no preedit without the capability: {a:?}")
                }
                _ => {}
            }
        }
        let text: String = buf.iter().collect();
        e.set_surrounding(text, buf.len() as u32);
    }
    assert_eq!(buf.iter().collect::<String>(), "tiếng");
}

#[test]
fn surrounding_without_report_uses_injected_deletes_when_a_backend_exists() {
    // No ST report but a backend: the walk keeps Surrounding and the
    // rewrites go through the no-ST injection path — the DeleteBefore
    // actions the server delivers as real Backspace key presses.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_client(Some("gtk4-im:test".into()));
    e.set_uinput_available(true);
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    assert_eq!(e.effective_mode(), Mode::Surrounding);
    let actions = type_raw(&mut e, "tieengs");
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::DeleteBefore(n) if *n > 0)),
        "the no-ST rewrite path: {actions:?}"
    );
    assert!(!actions
        .iter()
        .any(|a| matches!(a, Action::UpdatePreedit { .. })));
    assert_eq!(replay(&actions), "tiếng");
}

#[test]
fn surrounding_on_a_capability_less_client_forwards_backspaces() {
    // No ST report and no backend: the walk terminates on the forwarded
    // transport — Surrounding is served by ForwardBackspaces, it does not
    // fall back to preedit.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_client(Some("gnome-shell".into()));
    e.set_capabilities(0);
    assert_eq!(e.effective_mode(), Mode::ForwardBackspace);
    let actions = type_raw(&mut e, "tieengs");
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::ForwardBackspaces(_))),
        "terminal transport: {actions:?}"
    );
    assert_eq!(replay(&actions), "tiếng");
}

#[test]
fn caps0_uinput_auto_resolves_to_forward() {
    // A caps-0 context (a real XIM client) under auto, with an injection
    // backend present: the backend proves nothing about an inline rewrite
    // the client renders no preedit for, so the walk still terminates on the
    // forwarded transport — the one that reaches every client by contract.
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    e.set_capabilities(0);
    e.set_uinput_available(true);
    assert_eq!(e.effective_mode(), Mode::ForwardBackspace);
    let actions = type_raw(&mut e, "tieengs");
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::ForwardBackspaces(_))),
        "the forwarded transport serves the caps-0 client: {actions:?}"
    );
    assert!(
        !actions.iter().any(|a| matches!(a, Action::DeleteBefore(_))),
        "no injected rewrite without a preedit-capable client: {actions:?}"
    );
    assert_eq!(replay(&actions), "tiếng");
}

#[test]
fn flow_without_backend_serves_forward_backspace_and_logs_once() {
    // Flow without a backend: the walk downgrades to the forwarded
    // transport and logs the fallback once per session — two resolutions,
    // one line.
    let _guard = crate::debug_log::test_guard();
    let dir = crate::debug_log::TempLogDir::new("walk-log");
    let path = dir.dir().join("debug.log");
    *crate::debug_log::PATH_OVERRIDE.lock().unwrap() = Some(path.clone());
    crate::debug_log::set_enabled(true);
    let mut e = Engine::new(Method::Telex, Mode::Flow);
    e.set_uinput_available(false);
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT);
    assert_eq!(e.effective_mode(), Mode::ForwardBackspace);
    assert!(e.flow_needs_backend());
    // A second resolution must not log the fallback again.
    assert_eq!(e.effective_mode(), Mode::ForwardBackspace);
    crate::debug_log::test_reset();
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    assert_eq!(
        text.lines()
            .filter(|l| l.contains("del mode=forward why=no_backend"))
            .count(),
        1,
        "one fallback line for two resolutions: {text}"
    );
    assert_eq!(
        replay(&type_raw(&mut e, "tieengs")),
        "tiếng",
        "the downgrade serves the word"
    );
}

#[test]
fn forward_backspace_never_falls_back() {
    // caps 0, no ST report, no backend: the ForwardBackspace request is
    // terminal — the walk keeps it, nothing stands in.
    let mut e = Engine::new(Method::Telex, Mode::ForwardBackspace);
    e.set_client(Some("gnome-shell".into()));
    e.set_capabilities(0);
    e.set_uinput_available(false);
    assert_eq!(e.effective_mode(), Mode::ForwardBackspace);
    let actions = type_raw(&mut e, "tieengs");
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::ForwardBackspaces(_))),
        "{actions:?}"
    );
    assert!(!actions
        .iter()
        .any(|a| matches!(a, Action::UpdatePreedit { .. })));
    assert_eq!(replay(&actions), "tiếng");
}

#[test]
fn listed_delete_dropping_clients_keep_the_preedit_outcome() {
    // Matrix row: a listed delete-dropping client with preedit capability
    // keeps today's outcome — the word shows inline instead of being
    // rewritten with a delete the client drops. The Surrounding request
    // runs the commit-as-you-type walk, whose first stop is this preedit
    // stand-in.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_capabilities(CAP_PREEDIT_TEXT);
    e.set_client(Some("gtk4-im:chrome".into()));
    assert_eq!(e.effective_mode(), Mode::Preedit);
    let actions = type_str(&mut e, "tieengs");
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::UpdatePreedit { text, .. } if text == "tiếng")),
        "{actions:?}"
    );
}

#[test]
fn compositor_routed_backend_is_exempt_from_the_relay_ban() {
    // The relay ban exists because uinput keys never reach a relayed
    // context; a compositor-routed backend (Libei / wlr virtual keyboard)
    // rides the compositor's own routing, so its deletes are allowed —
    // symmetrically on both ban consumers: the deletes_allowed gate and
    // the may_inject gate the server's inject routing reads. Without the
    // exemption the same context forwards instead.
    for (safe, want_delete) in [(false, false), (true, true)] {
        let mut e = Engine::new(Method::Telex, Mode::Surrounding);
        e.set_client(Some("gnome-shell".into()));
        e.set_uinput_available(true);
        e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
        e.set_injection_relay_safe(safe);
        assert_eq!(e.deletes_allowed(), want_delete, "safe={safe}");
        // No report on this client, so the second may_inject condition
        // (delete proof or no report) holds and the exemption decides.
        assert_eq!(e.may_inject(), want_delete, "safe={safe}");
        let actions = type_raw(&mut e, "tiee");
        assert_eq!(
            actions
                .iter()
                .any(|a| matches!(a, Action::DeleteBefore(n) if *n > 0)),
            want_delete,
            "safe={safe}: {actions:?}"
        );
    }
}

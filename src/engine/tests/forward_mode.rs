// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! ForwardBackspace and the experimental forward-key delete transport, plus XIM and heuristic fallbacks.

use super::*;

#[test]
fn preedit_for_xim_is_opt_in() {
    // XIM clients report no preedit capability even though the XIM server
    // draws the preedit itself; without the switch our preedit is
    // downgraded and every mark key is raw-forwarded ("tungf").
    for (enabled, want_preedit) in [(false, false), (true, true)] {
        let mut e = engine(
            Mode::Preedit,
            Config {
                preedit_for_xim: enabled,
                ..Config::default()
            },
        );
        e.set_client(Some("xim".into()));
        e.set_capabilities(0);
        let actions = type_raw(&mut e, "tieengs");
        assert_eq!(
            actions
                .iter()
                .any(|a| matches!(a, Action::UpdatePreedit { .. })),
            want_preedit,
            "switch={enabled}: {actions:?}"
        );
    }
    // A GTK client that truly cannot show a preedit keeps the fallback.
    let mut e = engine(
        Mode::Preedit,
        Config {
            preedit_for_xim: true,
            ..Config::default()
        },
    );
    e.set_client(Some("gtk3-im:someapp".into()));
    e.set_capabilities(CAP_SURROUNDING_TEXT);
    let actions = type_raw(&mut e, "tieengs");
    assert!(
        !actions
            .iter()
            .any(|a| matches!(a, Action::UpdatePreedit { .. })),
        "the switch is XIM-only: {actions:?}"
    );
}

#[test]
fn forward_key_event_mode_deletes_by_forwarding_backspaces() {
    // The mode's point: a mutter-relayed client with no surrounding-text
    // report and no usable /dev/uinput path still rewrites correctly,
    // because the deletes are Backspace key events sent through IBus.
    let mut e = Engine::new(Method::Telex, Mode::ForwardBackspace);
    e.set_client(Some("gnome-shell".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT); // no ST capability at all
                                          // A client that reports gets the protocol delete (see the test below), so
                                          // this one keeps the report empty on every key.
    let actions: Vec<Action> = "tieengs"
        .chars()
        .flat_map(|c| {
            e.set_surrounding(String::new(), 0);
            e.process_char(c)
        })
        .collect();
    assert!(
        !actions.iter().any(|a| matches!(
            a,
            Action::DeleteBefore(_) | Action::DeleteSurrounding { .. }
        )),
        "no protocol delete in ForwardBackspace mode: {actions:?}"
    );
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::ForwardBackspaces(_))),
        "the tone rewrite must forward Backspace events: {actions:?}"
    );
    assert_eq!(replay(&actions), "tiếng");
}

#[test]
fn forward_key_event_mode_survives_the_preedit_heuristics() {
    // The heuristics that push delete-dropping clients back to preedit
    // (inline suggestions, the known-client list, a proven swallowed
    // delete) must not apply: this mode was chosen precisely because
    // preedit is unusable in the app.
    let mut e = Engine::new(Method::Telex, Mode::ForwardBackspace);
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    e.set_client(Some("gnome-shell".into()));
    e.set_suggestions(true);
    let actions = type_str(&mut e, "tieengs");
    assert!(
        !actions
            .iter()
            .any(|a| matches!(a, Action::UpdatePreedit { .. })),
        "ForwardBackspace never falls back to preedit: {actions:?}"
    );
    assert_eq!(replay(&actions), "tiếng");
}

#[test]
fn inline_suggestion_passthrough_is_gated() {
    // The experimental switch keeps Vietnamese typing alive in a browser
    // address bar. Chrome reports its inline completion as a selection that
    // starts at the caret the engine left behind (`anchor=1 cursor=11` behind
    // `opencode.ai`). A completion is a selection, so *any* delete aimed at the
    // caret removes that selection, not our character — the protocol delete
    // does too (`del mode=protocol n=1` then `st text … text="dđ"`, log 09/12
    // 08:31). The marker strategy is the one that works: `·` drops the
    // completion first and the deletes then land on real text.
    for mode in [Mode::ForwardBackspace, Mode::Flow] {
        let mut e = engine(
            mode,
            Config {
                experimental_features: true,
                dodge_inline_autocomplete: true,
                ..Config::default()
            },
        );
        e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
        e.set_client(Some("gnome-shell".into()));
        e.set_surrounding("o".into(), 1);
        e.process_char('o');
        e.set_surrounding_with_anchor("opencode.ai".into(), 11, 1);
        // The default style ("Xoá thẳng") types nothing and presses two keys:
        // the first takes Chrome's completion selection, the second our own
        // character (log 09/12 09:52).
        let actions = e.process_char('r');
        assert!(
            actions.iter().any(|a| matches!(
                a,
                Action::ForwardBackspaces(2) | Action::InjectBackspaces(2)
            )),
            "{mode:?}: one delete for the selection, one for our character: {actions:?}"
        );
        // The protocol delete stays out of it: a newer Chrome applies it to its
        // own completion selection instead of our characters.
        assert!(
            !actions.iter().any(|a| matches!(a, Action::DeleteBefore(_))),
            "{mode:?}: no protocol delete while the completion stands: {actions:?}"
        );
        // The word keeps its mark, and a terminator ends the evidence so the
        // next word picks its own transport again.
        assert!(
            replay(&actions).contains('ỏ'),
            "{mode:?}: the mark must land: {actions:?}"
        );
        e.process_char(' ');
        assert!(!e.suggestions, "{mode:?}: a terminator ends the evidence");
    }

    // A selection that does not start at our caret is a real user selection,
    // not a completion: the transport stays as it was.
    let mut e = engine(
        Mode::ForwardBackspace,
        Config {
            experimental_features: true,
            dodge_inline_autocomplete: true,
            ..Config::default()
        },
    );
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    e.set_client(Some("gnome-shell".into()));
    e.set_surrounding("o".into(), 1);
    e.process_char('o');
    e.set_surrounding_with_anchor("opencode.ai".into(), 11, 7);
    let actions = e.process_char('r');
    assert!(
        actions
            .iter()
            .all(|a| !matches!(a, Action::DeleteBefore(_))),
        "a user selection keeps the mode's transport: {actions:?}"
    );

    // The address-bar fix is a shipped setting: the experimental gate no
    // longer turns it off (its row left that tab, and a closed gate used to
    // lock the picker on "Tắt").
    // Flow would delete through the protocol; the fix moves it to keys, so the
    // transport is what proves the fix ran with the gate closed.
    let mut e = engine(
        Mode::Flow,
        Config {
            dodge_inline_autocomplete: true,
            ..Config::default()
        },
    );
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    e.set_client(Some("gnome-shell".into()));
    e.set_surrounding("o".into(), 1);
    e.process_char('o');
    e.set_surrounding_with_anchor("opencode.ai".into(), 11, 1);
    let actions = e.process_char('r');
    assert!(
        actions.iter().any(|a| matches!(
            a,
            Action::ForwardBackspaces(2) | Action::InjectBackspaces(2)
        )),
        "the fix runs with the gate closed: {actions:?}"
    );
}

#[test]
fn xim_clients_report_no_usable_application_name() {
    // ibus-x11 names every input context `xim`, so an app rule can only
    // match one by accident; the server must name the app from the
    // compositor extension or xprop for rules to work there.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_client(Some("xim".into()));
    assert!(e.client_name_is_opaque());
    e.set_client(Some("gtk3-im:sublime_text".into()));
    assert!(!e.client_name_is_opaque());
}

#[test]
fn forward_key_event_backspace_never_deletes_by_protocol() {
    let mut e = Engine::new(Method::Telex, Mode::ForwardBackspace);
    e.set_client(Some("gnome-shell".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT);
    for c in "tiee".chars() {
        e.set_surrounding(String::new(), 0);
        e.process_char(c);
    }
    let Some(actions) = e.backspace() else {
        panic!("a composition is in flight");
    };
    assert!(
        !actions.iter().any(|a| matches!(
            a,
            Action::DeleteBefore(_) | Action::DeleteSurrounding { .. }
        )),
        "backspace must use the forwarded transport: {actions:?}"
    );
}

#[test]
fn forward_mode_deletes_by_protocol_for_a_client_that_reports() {
    // The forward mode presses keys only for a client that never reports its
    // buffer. A report means the protocol delete has a target and no wait: the
    // key transport is the one GTK4 discards (Ubuntu 26.04: the raw word stayed
    // and the marked word was appended on top of it).
    let mut e = Engine::new(Method::Telex, Mode::ForwardBackspace);
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    let actions = type_str(&mut e, "tieengs");
    assert!(
        !actions
            .iter()
            .any(|a| matches!(a, Action::ForwardBackspaces(_))),
        "a reporting client gets no forwarded keys: {actions:?}"
    );
    assert!(
        actions.iter().any(|a| matches!(
            a,
            Action::DeleteBefore(_) | Action::DeleteSurrounding { .. }
        )),
        "the rewrite deletes by protocol: {actions:?}"
    );
    assert_eq!(replay(&actions), "tiếng");
}

#[test]
fn forward_mode_presses_keys_for_a_client_that_never_reports() {
    // Terminal and XIM contexts report nothing: there the forwarded keys are
    // the only transport, which is what the mode exists for.
    let mut e = Engine::new(Method::Telex, Mode::ForwardBackspace);
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT);
    e.set_surrounding(String::new(), 0);
    let actions: Vec<Action> = "tieengs"
        .chars()
        .flat_map(|c| {
            e.set_surrounding(String::new(), 0);
            e.process_char(c)
        })
        .collect();
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::ForwardBackspaces(_))),
        "a silent client keeps the forwarded transport: {actions:?}"
    );
    assert_eq!(replay(&actions), "tiếng");
}

#[test]
fn forward_mode_presses_keys_for_a_browser_that_drops_protocol_deletes() {
    // Google Docs in Chrome reports its buffer and then drops the protocol
    // delete, which duplicated every word (`chao` + mark -> `chaoào`). The
    // browser and Electron family keeps the forwarded keys; the list is the
    // one the walk already uses for the same behaviour.
    let mut e = Engine::new(Method::Telex, Mode::ForwardBackspace);
    e.set_client(Some("gtk4-im:chrome".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    let actions = type_str(&mut e, "tieengs");
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::ForwardBackspaces(_))),
        "a browser keeps the forwarded transport: {actions:?}"
    );
    assert!(
        !actions.iter().any(|a| matches!(
            a,
            Action::DeleteBefore(_) | Action::DeleteSurrounding { .. }
        )),
        "no protocol delete for that family: {actions:?}"
    );
    assert_eq!(replay(&actions), "tiếng");
}

#[test]
fn forward_mode_finds_a_relayed_browser_by_its_app_name() {
    // On Wayland the IBus client is `gnome-shell` for every app; only the focus
    // extension names the browser. Chrome must still be recognised as a client
    // that drops the protocol delete, or Google Docs duplicates every word
    // (`chao` plus a mark -> `chaoào`, measured on the owner's Arch log).
    let mut e = Engine::new(Method::Telex, Mode::ForwardBackspace);
    e.set_client(Some("gnome-shell".into()));
    e.set_app_name(Some("wayland:google-chrome".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    let actions = type_str(&mut e, "tieengs");
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::ForwardBackspaces(_))),
        "the relayed browser keeps the forwarded transport: {actions:?}"
    );
    assert!(
        !actions.iter().any(|a| matches!(
            a,
            Action::DeleteBefore(_) | Action::DeleteSurrounding { .. }
        )),
        "no protocol delete for it: {actions:?}"
    );
    assert_eq!(replay(&actions), "tiếng");
}

#[test]
fn a_proven_delete_dropper_is_remembered_across_focus_changes() {
    // R5: the first rewrite in an app that swallows the protocol delete costs
    // that word, but walking back into the same app must not cost another one.
    // A client reset (the click signal) forgets the verdict.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_client(Some("gtk4-im:matrix".into()));
    e.set_app_name(Some("wayland:org.example.App".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);

    let actions = type_str(&mut e, "tie");
    assert_eq!(replay(&actions), "tie");
    e.set_surrounding("tie".into(), 3);
    let actions = e.process_char('e').into_iter().collect::<Vec<_>>();
    assert!(actions.contains(&Action::Commit("ê".into())), "{actions:?}");
    // The client shows `tieê`: the delete missing, the insert landed. One
    // report is not proof — GTK often reports the intermediate state and the
    // next report carries the real text — so the shape has to repeat.
    e.set_surrounding("tieê".into(), 4);
    assert!(!e.delete_dropped(), "one report is not proof");
    e.set_surrounding("tieê".into(), 4);
    assert!(e.delete_dropped(), "the repeated report proved the drop");

    // Another app is unmeasured; the first one is remembered.
    e.set_app_name(Some("wayland:org.example.Other".into()));
    assert!(!e.drops_deletes(), "a fresh context is unmeasured");
    e.set_app_name(Some("wayland:org.example.App".into()));
    assert!(e.drops_deletes(), "the verdict survives a focus round-trip");

    // The click signal forgets every verdict.
    e.forget_delete_verdicts();
    e.set_app_name(Some("wayland:org.example.Other".into()));
    e.set_app_name(Some("wayland:org.example.App".into()));
    assert!(!e.drops_deletes(), "a reset forgets the verdict");
}

#[test]
fn config_rule_bypasses_the_delete_fallback() {
    // An explicit rule pins the mode for its client, skipping the runtime
    // fallback that would otherwise force preedit on delete-dropping
    // clients such as chrome.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_capabilities(CAP_PREEDIT_TEXT);
    e.set_client(Some("gtk4-im:chrome".into()));
    e.apply_config(&Config {
        app_rules: vec![crate::config::AppRule {
            pattern: "chrome".into(),
            mode: crate::config::ModeConfig::Surrounding,
        }],
        ..Config::default()
    });
    let actions = type_str(&mut e, "tieengs");
    assert_eq!(replay(&actions), "tiếng");
    assert!(!actions
        .iter()
        .any(|a| matches!(a, Action::UpdatePreedit { .. })));
}

#[test]
fn the_adaptive_wait_logs_why_it_moved() {
    // A report has to be able to say whether the machine lagged or the wait
    // was simply given back, so each move is one line carrying both.
    let _guard = crate::debug_log::test_guard();
    let dir = crate::debug_log::TempLogDir::new("adapt-log");
    let path = dir.dir().join("debug.log");
    *crate::debug_log::PATH_OVERRIDE.lock().unwrap() = Some(path.clone());
    crate::debug_log::set_enabled(true);
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config {
        experimental_features: true,
        adaptive_wait_enabled: true,
        ..Config::default()
    });
    e.add_injected(2);
    e.burst_start = Some(Instant::now() - Duration::from_millis(40));
    assert!(e.take_injected_echo());
    crate::debug_log::test_reset();
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        text.lines()
            .any(|l| l.contains(" adapt extra=30 ") && l.contains("why=roundtrip")),
        "{text}"
    );
}

#[test]
fn forward_commit_waits_for_the_surrounding_report() {
    // A browser applies forwarded Backspaces asynchronously. Sending the
    // paired CommitText in the same key lets it overtake them, and Chrome
    // drops the marked word (`tung` + `f` left `t`). The commit has to wait
    // until a report shows the deletes landed.
    let mut e = engine(Mode::ForwardBackspace, Config::default());
    e.set_client(Some("gtk4-im:chrome".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    assert_eq!(type_replay(&mut e, "tung"), "tung");
    let actions = e.process_char('f');
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::ForwardBackspaces(_))),
        "the transport stays forwarded: {actions:?}"
    );
    assert!(
        !actions.iter().any(|a| matches!(a, Action::Commit(_))),
        "the commit must wait for the report: {actions:?}"
    );
    let released = e.set_surrounding("t".into(), 1);
    assert!(
        released
            .iter()
            .any(|a| matches!(a, Action::Commit(t) if t == "ùng")),
        "the report releases the commit: {released:?}"
    );
}

#[test]
fn forward_commit_leaves_after_the_fallback_without_a_report() {
    // A client that never reports surrounding text (a terminal or XIM) still
    // gets its word: the held commit is released by the fallback deadline.
    let mut e = engine(Mode::ForwardBackspace, Config::default());
    e.set_client(Some("gtk4-im:chrome".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    assert_eq!(type_replay(&mut e, "tung"), "tung");
    let actions = e.process_char('f');
    assert!(!actions.iter().any(|a| matches!(a, Action::Commit(_))));
    std::thread::sleep(std::time::Duration::from_millis(60));
    let actions = e.tick();
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::Commit(t) if t == "ùng")),
        "the fallback must release the commit: {actions:?}"
    );
}

#[test]
fn forward_commit_waits_for_the_first_word_before_any_report() {
    // The first word after focus has an empty report. The browser family
    // still holds its commit, so the same ordering protection covers it.
    let mut e = engine(Mode::ForwardBackspace, Config::default());
    e.set_client(Some("gtk4-im:chrome".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    e.set_surrounding(String::new(), 0);
    for c in "tung".chars() {
        e.process_char(c);
    }
    let actions = e.process_char('f');
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::ForwardBackspaces(_))),
        "the first word stays forwarded: {actions:?}"
    );
    assert!(
        !actions.iter().any(|a| matches!(a, Action::Commit(_))),
        "the first word's commit waits too: {actions:?}"
    );
    let released = e.set_surrounding("t".into(), 1);
    assert!(
        released
            .iter()
            .any(|a| matches!(a, Action::Commit(t) if t == "ùng")),
        "the first report releases it: {released:?}"
    );
}

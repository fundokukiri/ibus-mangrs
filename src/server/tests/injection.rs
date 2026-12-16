// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Emit over the selected injection backend and the watchdog deadline.

use super::*;

#[test]
fn emit_uses_the_selected_backend_not_uinput_statics() {
    // emit builds its transports over the server's Injection: a rewrite
    // whose delete succeeds on the selected backend must reach the
    // application as exactly that Backspace batch and never ALSO as a
    // protocol delete of the same region (double deletion erased words).
    let (injection, ops) = recorded_injection();
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_client(Some("gtk4-im:test".into()));
    e.set_uinput_available(true);
    let mut out = Vec::new();
    let injected = emit(
        &mut e,
        &injection,
        &[Action::RewriteByBackspace {
            backspaces: 2,
            commit: "ê".into(),
        }],
        &mut out,
    );
    assert_eq!(injected, 2, "the batch counts toward the echo deferral");
    assert_eq!(
        *ops.lock().unwrap(),
        vec![RecordedOp::Backspaces(2)],
        "exactly one Backspace batch through the selected backend"
    );
    assert!(
        !out.iter().any(|m| m
            .member()
            .map(|m| m == "DeleteSurroundingText")
            .unwrap_or(false)),
        "the same region must not also be protocol-deleted: {:?}",
        member_names(&out)
    );
}

#[test]
fn emit_rewrite_by_backspace_types_the_suffix_back() {
    // `RewriteByBackspace` is one repair in two halves: the real presses
    // remove the drift and the common suffix, and `commit` types that suffix
    // again (`surrounding::verify_surrounding`). With a working backend the
    // presses go out — and the suffix has to reach the application with them,
    // directly or held behind their echoes like any commit after injected
    // Backspaces. Found by the four-mode audit: the presses went out and
    // `toool` + Backspace + space on a delete-swallowing client in
    // Surrounding ended as a blank instead of `too `.
    let (injection, ops) = recorded_injection();
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_client(Some("gtk4-im:test".into()));
    e.set_uinput_available(true);
    let mut out = Vec::new();
    let injected = emit(
        &mut e,
        &injection,
        &[Action::RewriteByBackspace {
            backspaces: 2,
            commit: "ê".into(),
        }],
        &mut out,
    );
    assert_eq!(injected, 2, "the batch counts toward the echo deferral");
    assert_eq!(
        *ops.lock().unwrap(),
        vec![RecordedOp::Backspaces(2)],
        "exactly one Backspace batch through the selected backend"
    );
    let mut typed: Vec<String> = out.iter().filter_map(committed_text).collect();
    // Held behind the echoes: once they are accounted for it comes out.
    for _ in 0..injected {
        if e.take_injected_echo() {
            typed.extend(e.note_echo_forwarded());
        }
    }
    typed.extend(e.flush_deferred());
    assert_eq!(
        typed,
        vec!["ê".to_string()],
        "the suffix the presses removed is never typed back: {:?}",
        member_names(&out)
    );
}

#[test]
fn relay_context_never_attempts_injection() {
    // Relayed Wayland clients lose injected keys; the engine bans
    // injection there (injection_forbidden). Even with a backend selected
    // and the availability flag fed, emit must not find a way around the
    // ban: the record stays empty while the commit still lands.
    let (injection, ops) = recorded_injection();
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_client(Some("gnome-shell".into()));
    e.set_uinput_available(true);
    let mut out = Vec::new();
    emit(
        &mut e,
        &injection,
        &[Action::DeleteBefore(2), Action::Commit("tiếng".into())],
        &mut out,
    );
    assert!(
        ops.lock().unwrap().is_empty(),
        "no injection may be attempted on a relayed client"
    );
    assert!(
        out.iter()
            .any(|m| m.member().map(|m| m == "CommitText").unwrap_or(false)),
        "the commit still lands: {:?}",
        member_names(&out)
    );
}

#[test]
fn compositor_routed_backend_injects_on_a_relayed_context() {
    // The ban's reason is device-injected (uinput/XTest) keys getting
    // lost between the compositor and a relayed client. A compositor-
    // routed backend delivers through the compositor itself, so the
    // exemption must hold on the inject path too: the DeleteBefore the
    // engine emits on the no-report path is served by real Backspace
    // presses through the selected backend, with the commit parked
    // behind the echoes like on any injected path. Without the
    // exemption the same batch stays banned (relay ban test above).
    let (injection, ops) = recorded_injection();
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_client(Some("gnome-shell".into()));
    e.set_uinput_available(true);
    e.set_injection_relay_safe(true);
    let mut out = Vec::new();
    let injected = emit(
        &mut e,
        &injection,
        &[Action::DeleteBefore(2), Action::Commit("tiếng".into())],
        &mut out,
    );
    assert_eq!(injected, 2, "the exempt backend serves the delete");
    assert_eq!(
        *ops.lock().unwrap(),
        vec![RecordedOp::Backspaces(2)],
        "real Backspace presses through the compositor-routed backend"
    );
    assert!(
        !out.iter().any(|m| m
            .member()
            .map(|m| m == "DeleteSurroundingText")
            .unwrap_or(false)),
        "no protocol delete on the no-report path: {:?}",
        member_names(&out)
    );
    assert!(e.has_deferred(), "the commit waits for the echoes");

    // Without the exemption the relay ban holds: the same batch is not
    // injected and the commit lands ungated.
    let (injection, ops) = recorded_injection();
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_client(Some("gnome-shell".into()));
    e.set_uinput_available(true);
    let mut out = Vec::new();
    emit(
        &mut e,
        &injection,
        &[Action::DeleteBefore(2), Action::Commit("tiếng".into())],
        &mut out,
    );
    assert!(
        ops.lock().unwrap().is_empty(),
        "no injection without the compositor-routed exemption"
    );
    assert!(
        out.iter()
            .any(|m| m.member().map(|m| m == "CommitText").unwrap_or(false)),
        "the commit still lands: {:?}",
        member_names(&out)
    );
}

#[test]
fn stale_echo_flushes_parked_commit() {
    // A rewrite's echo never comes back (injection lost) and no key
    // arrives: the main-loop tick must still deliver the parked commit
    // through emit, without attempting another injection on the way out.
    let (injection, ops) = recorded_injection();
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config {
        experimental_features: true,
        echo_stale_enabled: true,
        echo_stale_ms: 1,
        ..Config::default()
    });
    e.set_client(Some("gtk4-im:test".into()));
    e.set_uinput_available(true);
    e.defer_commit(2, "tiếng".into());
    e.add_injected(2);
    assert!(e.take_injected_echo(), "the first echo arrives");
    assert!(
        e.note_echo_forwarded().is_empty(),
        "the second echo never comes: the commit stays parked"
    );
    assert!(e.has_deferred());
    std::thread::sleep(Duration::from_millis(5)); // past the 1ms stale window
    let actions = e.tick();
    assert_eq!(
        actions,
        vec![Action::Commit("tiếng".into())],
        "the stale tick hands the parked commit to emit: {actions:?}"
    );
    let mut out = Vec::new();
    emit(&mut e, &injection, &actions, &mut out);
    assert!(
        out.iter()
            .any(|m| m.member().map(|m| m == "CommitText").unwrap_or(false)),
        "the parked commit lands: {:?}",
        member_names(&out)
    );
    assert!(
        ops.lock().unwrap().is_empty(),
        "the flush must not inject anything"
    );
    assert!(!e.has_deferred() && !e.pending_echoes());
}

#[test]
fn watchdog_flushes_a_lost_burst_after_the_deadline() {
    // A rewrite burst on a client without surrounding data: the deletes
    // are injected and the commit parks behind their echoes. When the
    // echoes never come back (the relay ate the batch), the burst
    // watchdog declares the burst lost on its deadline — the parked
    // commit flushes and the counters clear — while a burst whose echoes
    // keep arriving is never tripped: each echo re-arms the deadline.
    let _guard = crate::debug_log::test_guard();
    // Clear the log globals first: LOG_FILE caches the open handle for
    // the process lifetime, and a handle left over from a parallel test
    // (opened against the real cache file) would swallow every line this
    // test's machinery writes — the override is only consulted on open.
    crate::debug_log::test_reset();
    let dir = crate::debug_log::TempLogDir::new("watchdog-log");
    let path = dir.dir().join("debug.log");
    let _ = std::fs::remove_file(&path);
    *crate::debug_log::PATH_OVERRIDE.lock().unwrap() = Some(path.clone());
    crate::debug_log::set_enabled(true);

    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_client(Some("gtk4-im:test".into()));
    e.set_uinput_available(true); // no surrounding data → injection
    let bs = |_: u32, _: u64| true;
    let t = fake_transports(&bs);
    let mut burst = BurstWatch::default();

    // Lost burst: the batch is injected, no echo ever arrives.
    let mut out = Vec::new();
    let injected = emit_with(
        &mut e,
        &[Action::DeleteBefore(2), Action::Commit("tiếng".into())],
        &mut out,
        &t,
    );
    add_injected_batch(&mut e, &mut burst, injected);
    assert_eq!(injected, 2);
    assert!(burst.in_flight(), "the burst is armed");
    assert!(
        !out.iter()
            .any(|m| m.member().map(|m| m == "CommitText").unwrap_or(false)),
        "the commit parks behind the echoes: {:?}",
        member_names(&out)
    );
    assert!(e.has_deferred());
    // Well past the deadline (one pacing gap + the grace).
    std::thread::sleep(Duration::from_millis(190));
    let mut out = Vec::new();
    burst_watch_pass(&mut e, &mut burst, &mut out);
    assert!(
        out.iter()
            .any(|m| m.member().map(|m| m == "CommitText").unwrap_or(false)),
        "the parked commit lands: {:?}",
        member_names(&out)
    );
    assert!(!burst.in_flight(), "the burst is settled");
    assert!(!e.pending_echoes(), "counters cleared");
    assert!(!e.has_deferred());
    // A pass after settling emits nothing and logs nothing: the disarm
    // is the log-once gate.
    let mut out = Vec::new();
    burst_watch_pass(&mut e, &mut burst, &mut out);
    assert!(out.is_empty());

    // Healthy burst: the echoes arrive, each re-arms the deadline.
    let mut out = Vec::new();
    let injected = emit_with(
        &mut e,
        &[Action::DeleteBefore(2), Action::Commit("tiếng".into())],
        &mut out,
        &t,
    );
    add_injected_batch(&mut e, &mut burst, injected);
    assert_eq!(injected, 2);
    // The first echo arrives near the end of the original window: the
    // deadline moves out and the burst survives its old deadline.
    std::thread::sleep(Duration::from_millis(100));
    assert!(
        note_burst_echo(&mut e, &mut burst),
        "the first echo arrives"
    );
    std::thread::sleep(Duration::from_millis(60)); // past the old deadline
    let mut out = Vec::new();
    burst_watch_pass(&mut e, &mut burst, &mut out);
    assert!(
        out.is_empty(),
        "the re-armed deadline holds: {:?}",
        member_names(&out)
    );
    assert!(burst.in_flight(), "one echo is still expected");
    // The second echo settles the burst; nothing flushes behind it.
    assert!(note_burst_echo(&mut e, &mut burst));
    assert!(!burst.in_flight());
    let mut out = Vec::new();
    burst_watch_pass(&mut e, &mut burst, &mut out);
    assert!(out.is_empty());

    crate::debug_log::test_reset();
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    assert_eq!(
        text.lines()
            .filter(|l| l.contains("ins ok=0 why=burst_lost"))
            .count(),
        1,
        "one watchdog line for one lost burst: {text}"
    );
}

#[test]
fn watchdog_rearms_the_deadline_on_each_arriving_echo() {
    // The deadline is echo-anchored, not arming-anchored: an echo
    // arriving near the end of the window moves it out and the burst
    // survives its old deadline; only a window that passes with echoes
    // still expected aborts the burst.
    // The expiry logs: hold the debug-log guard so parallel tests that
    // assert log lines never see this test's lines (process-wide state),
    // and start from cleared globals so this test's own lines can never
    // land in a handle a previous test left open.
    let _guard = crate::debug_log::test_guard();
    crate::debug_log::test_reset();
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_client(Some("gtk4-im:test".into()));
    e.set_uinput_available(true);
    let bs = |_: u32, _: u64| true;
    let t = fake_transports(&bs);
    let mut burst = BurstWatch::default();
    let mut out = Vec::new();
    let injected = emit_with(
        &mut e,
        &[Action::DeleteBefore(2), Action::Commit("tiếng".into())],
        &mut out,
        &t,
    );
    add_injected_batch(&mut e, &mut burst, injected);
    assert!(burst.in_flight());
    std::thread::sleep(Duration::from_millis(100));
    assert!(note_burst_echo(&mut e, &mut burst), "the echo arrives");
    std::thread::sleep(Duration::from_millis(80)); // past the old deadline
    let mut out = Vec::new();
    burst_watch_pass(&mut e, &mut burst, &mut out);
    assert!(
        out.is_empty(),
        "the re-armed deadline holds: {:?}",
        member_names(&out)
    );
    assert!(burst.in_flight(), "one echo is still expected");
    // No further echo: the re-armed deadline passes and the burst is
    // declared lost after all.
    std::thread::sleep(Duration::from_millis(100));
    let mut out = Vec::new();
    burst_watch_pass(&mut e, &mut burst, &mut out);
    assert!(
        out.iter()
            .any(|m| m.member().map(|m| m == "CommitText").unwrap_or(false)),
        "the parked commit still lands once the re-armed window passes: {:?}",
        member_names(&out)
    );
    assert!(!burst.in_flight());
    assert!(!e.pending_echoes() && !e.has_deferred());
}

#[test]
fn watchdog_window_follows_the_custom_stale_window() {
    // Built-in: one pacing gap plus the grace constant. A custom
    // lost-echo window (experimental gate) replaces the grace with the
    // user's value — the same fold `Engine::echo_stale` applies.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    assert_eq!(
        burst_watch_window(&e),
        Duration::from_millis(e.backspace_interval_ms() + ECHO_WATCHDOG_GRACE_MS)
    );
    e.apply_config(&Config {
        experimental_features: true,
        echo_stale_enabled: true,
        echo_stale_ms: 900,
        ..Config::default()
    });
    assert_eq!(
        burst_watch_window(&e),
        Duration::from_millis(e.backspace_interval_ms() + 900)
    );
}

#[test]
fn watchdog_pass_settles_a_burst_the_stale_flush_already_ended() {
    // The engine's arm-anchored stale pass (inside tick, and on the key
    // paths) can drop the pending echoes before the watchdog deadline;
    // the watchdog pass must reconcile instead of flushing a second time.
    // The machinery logs: hold the debug-log guard (see the re-arm test).
    let _guard = crate::debug_log::test_guard();
    crate::debug_log::test_reset();
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_client(Some("gtk4-im:test".into()));
    e.set_uinput_available(true);
    let bs = |_: u32, _: u64| true;
    let t = fake_transports(&bs);
    let mut burst = BurstWatch::default();
    let mut out = Vec::new();
    let injected = emit_with(
        &mut e,
        &[Action::DeleteBefore(2), Action::Commit("tiếng".into())],
        &mut out,
        &t,
    );
    add_injected_batch(&mut e, &mut burst, injected);
    assert!(burst.in_flight());
    // The stale window elapsed: tick's stale block drops the pending
    // echoes and flushes the parked commits (replicated here).
    std::thread::sleep(Duration::from_millis(190));
    assert!(e.take_stale_injection(e.echo_stale()));
    assert!(e.flush_deferred().len() == 1, "tick's flush delivered it");
    // The watchdog pass sees the burst already ended: disarm, no output.
    let mut out = Vec::new();
    burst_watch_pass(&mut e, &mut burst, &mut out);
    assert!(out.is_empty(), "no double flush: {:?}", member_names(&out));
    assert!(!burst.in_flight());
    assert!(!e.pending_echoes());
}

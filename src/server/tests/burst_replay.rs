// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Keys held during a burst, replayed on completion.

use super::*;

#[test]
fn keys_during_a_burst_replay_in_order_after_it() {
    // Keys typed while a rewrite burst is in flight must not process
    // against the mid-rewrite screen: they hold in the burst buffer and
    // replay through process_key in arrival order once the burst fully
    // completes (echo settled, parked insert delivered). The replayed
    // keys join the locked Flow word — the word-mode lock outlives the
    // burst, so u, o, c compose onto đ instead of starting new words.
    let (mut injection, ops) = recorded_injection();
    let mut e = Engine::new(Method::Telex, Mode::Flow);
    e.set_client(Some("gtk4-im:test".into()));
    e.set_uinput_available(true);
    let mut burst = BurstWatch::default();
    let mut buffer = BurstBuffer::default();
    let mut out = Vec::new();

    // Start the Flow word: 'd' parks its per-key insert, no batch yet.
    assert!(press_key(
        &mut e,
        &mut injection,
        &mut burst,
        &mut buffer,
        'd' as u32,
        30,
        &mut out
    ));
    assert!(
        buffer.keys.is_empty(),
        "idle typing never holds: {:?}",
        buffer.keys
    );
    // The pass lands the park: the arming 'd' can only inject once the
    // screen holds the landed 'd' (a pending park is swapped, not deleted).
    std::thread::sleep(e.per_key_delay() + Duration::from_millis(20));
    burst_pass(&mut e, &mut injection, &mut burst, &mut buffer, &mut out);
    assert!(!e.has_deferred(), "the park landed");

    // Arm the rewrite batch: the second 'd' composes đ — one injected
    // Backspace erases the landed 'd', the insert parks behind the echo.
    assert!(press_key(
        &mut e,
        &mut injection,
        &mut burst,
        &mut buffer,
        'd' as u32,
        30,
        &mut out
    ));
    assert!(burst.in_flight(), "the rewrite batch is armed");
    assert_eq!(burst.expected_echoes(), 1);

    // Three keys typed mid-burst: held in order, nothing processed.
    for c in ['u', 'o', 'c'] {
        assert!(
            press_key(
                &mut e,
                &mut injection,
                &mut burst,
                &mut buffer,
                c as u32,
                30,
                &mut out
            ),
            "a held key is swallowed"
        );
    }
    assert_eq!(
        buffer.keys,
        vec![
            ('u' as u32, 30, 0),
            ('o' as u32, 30, 0),
            ('c' as u32, 30, 0)
        ],
        "the three keys hold in arrival order"
    );
    assert_eq!(e.tail(), "đ", "nothing may process mid-burst: {}", e.tail());

    // Settle: the injected Backspace's echo comes back through
    // ProcessKeyEvent and is forwarded untouched — never held.
    assert!(
        !press_key(
            &mut e,
            &mut injection,
            &mut burst,
            &mut buffer,
            keymap::BACKSPACE,
            14,
            &mut out
        ),
        "the echo is forwarded to the application"
    );
    assert!(!burst.in_flight(), "the echo settled the burst");
    assert_eq!(buffer.keys.len(), 3, "the echo is not a keystroke");

    // The burst completes when the parked insert lands: the pass delivers
    // "đ" and the buffer replays in one sweep, in order.
    std::thread::sleep(e.per_key_delay() + Duration::from_millis(20));
    expire_per_key_grace(&mut e);
    burst_pass(&mut e, &mut injection, &mut burst, &mut buffer, &mut out);
    assert!(buffer.keys.is_empty(), "the buffer cleared");
    assert_eq!(
        e.tail(),
        "đuoc",
        "the three keys composed onto the word in order: {}",
        e.tail()
    );

    // The final insert lands on the next pass: the word is complete and
    // the replay armed no new batch (u, o, c were plain appends).
    std::thread::sleep(e.per_key_delay() + Duration::from_millis(20));
    expire_per_key_grace(&mut e);
    burst_pass(&mut e, &mut injection, &mut burst, &mut buffer, &mut out);
    assert!(
        !e.has_deferred(),
        "every insert landed: {:?}",
        member_names(&out)
    );
    assert_eq!(
        *ops.lock().unwrap(),
        vec![RecordedOp::Backspaces(1)],
        "exactly the arming batch was injected"
    );
}

#[test]
fn keys_buffered_during_a_burst_replay_after_the_watchdog_expiry() {
    // The second completion route: the echoes never come back, the
    // watchdog declares the burst lost and flushes the parked commit —
    // the held keys then replay in the same pass. Keys the engine passes
    // through are forwarded explicitly: the replay rides the tick path,
    // so there is no ProcessKeyEvent reply to hand them over. The burst
    // state is constructed directly here (the machinery is mode
    // independent); Off mode makes the replayed letters pass through, so
    // their arrival order is visible on the wire.
    let _guard = crate::debug_log::test_guard();
    crate::debug_log::test_reset();
    let (mut injection, ops) = recorded_injection();
    let mut e = Engine::new(Method::Telex, Mode::Off);
    e.set_client(Some("gtk4-im:test".into()));
    e.set_uinput_available(true);
    let mut burst = BurstWatch::default();
    let mut buffer = BurstBuffer::default();
    let mut out = Vec::new();

    // Arm a rewrite batch: deletes injected, commit parked behind echoes.
    let injected = emit(
        &mut e,
        &injection,
        &[Action::DeleteBefore(2), Action::Commit("tiếng".into())],
        &mut out,
    );
    add_injected_batch(&mut e, &mut burst, injected);
    assert_eq!(injected, 2);
    assert!(burst.in_flight());

    // Three keys mid-burst: held in order, no processing.
    for (keyval, keycode) in [('u' as u32, 30), ('o' as u32, 32), ('c' as u32, 33)] {
        assert!(
            press_key(
                &mut e,
                &mut injection,
                &mut burst,
                &mut buffer,
                keyval,
                keycode,
                &mut out
            ),
            "a held key is swallowed"
        );
    }
    assert_eq!(buffer.keys.len(), 3);

    // The watchdog window passes with no echo: the expiry pass completes
    // the burst (parked commit flushed) and the replay follows in it.
    std::thread::sleep(Duration::from_millis(190));
    burst_pass(&mut e, &mut injection, &mut burst, &mut buffer, &mut out);
    assert!(buffer.keys.is_empty(), "the buffer cleared");
    assert!(!burst.in_flight() && !e.pending_echoes() && !e.has_deferred());
    let members = member_names(&out);
    assert!(
        members.iter().any(|m| m == "CommitText"),
        "the parked commit landed on the expiry: {members:?}"
    );
    let forwards: Vec<(u32, u32, u32)> = out
        .iter()
        .filter(|m| m.member().map(|m| m == "ForwardKeyEvent").unwrap_or(false))
        .filter_map(|m| m.read3::<u32, u32, u32>().ok())
        .filter(|(_, _, state)| state & keymap::RELEASE_MASK == 0)
        .collect();
    assert_eq!(
        forwards,
        vec![
            ('u' as u32, 30, 0),
            ('o' as u32, 32, 0),
            ('c' as u32, 33, 0)
        ],
        "the held keys land in original order: {forwards:?}"
    );
    assert_eq!(
        *ops.lock().unwrap(),
        vec![RecordedOp::Backspaces(2)],
        "the replay armed no new batch"
    );
}

#[test]
fn burst_buffer_cap_drops_the_newest_and_logs_once() {
    // A stuck burst must not accumulate without limit: past the cap the
    // newest key drops and the overflow logs ONCE per episode — the gate
    // resets when the buffer drains, so a fresh episode logs again.
    let _guard = crate::debug_log::test_guard();
    crate::debug_log::test_reset();
    let dir = crate::debug_log::TempLogDir::new("burst-buffer-log");
    let path = dir.dir().join("debug.log");
    let _ = std::fs::remove_file(&path);
    *crate::debug_log::PATH_OVERRIDE.lock().unwrap() = Some(path.clone());
    crate::debug_log::set_enabled(true);

    let mut buffer = BurstBuffer::default();
    for i in 0..BURST_BUFFER_CAP as u32 {
        buffer.push(0x61 + i, 30, 0);
    }
    assert_eq!(buffer.keys.len(), BURST_BUFFER_CAP);
    buffer.push(0x99, 31, 0);
    assert_eq!(
        buffer.keys.len(),
        BURST_BUFFER_CAP,
        "the newest key is the drop"
    );
    assert_eq!(
        buffer.keys.last().map(|k| k.0),
        Some(0x60 + BURST_BUFFER_CAP as u32),
        "the earliest keys survive"
    );
    for _ in 0..10 {
        buffer.push(0x99, 31, 0);
    }
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    assert_eq!(
        text.lines()
            .filter(|l| l.contains("buf ok=0 why=burst_full"))
            .count(),
        1,
        "one line per overflow episode: {text}"
    );

    // The drain resets the gate: a fresh overflow logs again.
    buffer.take();
    // `rep=` folds consecutive twins only, so whether the second episode is
    // written fresh or counted onto the first depends on whether anything else
    // logged in between. This line makes that interleaving deterministic
    // instead of left to timing, and both shapes mean the gate re-armed.
    crate::debug_log::log("st cur=0 len=0 comp=true");
    for i in 0..=BURST_BUFFER_CAP as u32 {
        buffer.push(0x61 + i, 30, 0);
    }
    crate::debug_log::log("ctx step=closes-the-run");
    crate::debug_log::test_reset();
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let episodes = text
        .lines()
        .filter(|l| l.contains("buf ok=0 why=burst_full"))
        .count();
    assert!(
        episodes >= 2
            || text
                .lines()
                .any(|l| l.contains("buf ok=0 why=burst_full") && l.ends_with("rep=2")),
        "a fresh episode logs again: {text}"
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn idle_typing_never_buffers() {
    // No burst armed, nothing parked: every key processes immediately —
    // the hold check is the hot path's only cost when nothing is armed.
    let mut injection = Injection::new();
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    e.set_capabilities(1);
    let mut burst = BurstWatch::default();
    let mut buffer = BurstBuffer::default();
    let mut out = Vec::new();
    for c in ['t', 'i', 'e'] {
        assert!(
            press_key(
                &mut e,
                &mut injection,
                &mut burst,
                &mut buffer,
                c as u32,
                30,
                &mut out
            ),
            "the key composes the preedit"
        );
    }
    assert!(buffer.keys.is_empty(), "nothing held");
    assert!(!burst.in_flight() && !e.has_deferred());
    assert_eq!(
        member_names(&out)
            .iter()
            .filter(|m| *m == "UpdatePreeditText")
            .count(),
        3,
        "each key processed at once: {:?}",
        member_names(&out)
    );
}

#[test]
fn a_flow_reset_rewrite_holds_the_editing_key_until_it_lands() {
    // Enter after `chaoff` + Backspace ends a Flow word while the deferred
    // mark restore is still pending. The reset turns that into a parked
    // rewrite; the Enter key must wait behind its echoes and commit instead
    // of reaching the application before the corrected word.
    let (mut injection, ops) = recorded_injection();
    let mut e = Engine::new(Method::Telex, Mode::Flow);
    e.apply_config(&crate::config::Config {
        mode: Mode::Flow.into(),
        flow_per_key_delay_ms: 0,
        flow_backspace_restore_delay_ms: 150,
        backspace_tone: crate::config::BackspaceToneConfig::WholeCharRestore,
        ..crate::config::Config::default()
    });
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(32); // CAP_SURROUNDING_TEXT
    e.set_uinput_available(true);
    let mut burst = BurstWatch::default();
    let mut buffer = BurstBuffer::default();
    let mut out = Vec::new();

    for c in "chaoff".chars() {
        assert!(press_key(
            &mut e,
            &mut injection,
            &mut burst,
            &mut buffer,
            c as u32,
            30,
            &mut out
        ));
        while e.pending_echoes() {
            assert!(!press_key(
                &mut e,
                &mut injection,
                &mut burst,
                &mut buffer,
                keymap::BACKSPACE,
                14,
                &mut out
            ));
        }
        expire_per_key_grace(&mut e);
        burst_pass(&mut e, &mut injection, &mut burst, &mut buffer, &mut out);
    }
    assert!(
        !e.has_deferred(),
        "the word landed before the Backspace: buffer={:?} out={:?} pending_echoes={} park={:?} burst={}",
        buffer.keys,
        member_names(&out),
        e.pending_echoes(),
        e.per_key_park.as_ref().map(|(_, t)| t.clone()),
        burst.in_flight()
    );

    assert!(
        !press_key(
            &mut e,
            &mut injection,
            &mut burst,
            &mut buffer,
            keymap::BACKSPACE,
            14,
            &mut out
        ),
        "the Backspace deletes the last letter"
    );
    e.note_backspace_released();
    assert!(e.deferred_fix.is_some(), "the mark restore is waiting");

    ops.lock().unwrap().clear();
    out.clear();
    assert!(
        press_key(
            &mut e,
            &mut injection,
            &mut burst,
            &mut buffer,
            keymap::RETURN,
            28,
            &mut out
        ),
        "the editing key is held behind the rewrite"
    );
    assert_eq!(
        buffer.keys,
        vec![(keymap::RETURN, 28, 0)],
        "Enter waits in the burst buffer"
    );
    assert_eq!(burst.expected_echoes(), 2, "the reset's two deletes arm");
    assert_eq!(*ops.lock().unwrap(), vec![RecordedOp::Backspaces(2)]);
    assert!(
        member_names(&out).iter().all(|m| m != "ForwardKeyEvent"),
        "Enter must not reach the wire yet: {:?}",
        member_names(&out)
    );

    // Both injected Backspaces echo back; the next pass lands the parked
    // correction and only then replays Enter as a forwarded key.
    for _ in 0..2 {
        assert!(!press_key(
            &mut e,
            &mut injection,
            &mut burst,
            &mut buffer,
            keymap::BACKSPACE,
            14,
            &mut out
        ));
    }
    expire_per_key_grace(&mut e);
    burst_pass(&mut e, &mut injection, &mut burst, &mut buffer, &mut out);
    assert!(buffer.keys.is_empty(), "Enter replayed after the rewrite");
    let members = member_names(&out);
    let commit_at = members
        .iter()
        .position(|m| m == "CommitText")
        .expect("the corrected suffix lands");
    let forward_at = members
        .iter()
        .position(|m| m == "ForwardKeyEvent")
        .expect("Enter is forwarded after it");
    assert!(
        commit_at < forward_at,
        "commit stays ahead of Enter: {members:?}"
    );
}

#[test]
fn forwarded_terminator_waits_behind_injected_delete_commit() {
    // A client with no surrounding capability and uinput available rewrites
    // through injected Backspaces; the commit parks behind their echoes. The
    // terminator key of that same rewrite must wait for the commit instead of
    // reaching the application first (`life ` -> ` life` on X11).
    let (mut injection, ops) = recorded_injection();
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config {
        mode: Mode::Surrounding.into(),
        ..Config::default()
    });
    e.set_client(Some("gtk3-im:gedit".into()));
    e.set_capabilities(1); // CAP_PREEDIT_TEXT: no surrounding capability
    e.set_uinput_available(true);
    let mut burst = BurstWatch::default();
    let mut buffer = BurstBuffer::default();
    let mut out = Vec::new();
    for c in "life".chars() {
        assert!(
            press_key(
                &mut e,
                &mut injection,
                &mut burst,
                &mut buffer,
                c as u32,
                30,
                &mut out
            ),
            "{c:?} is forwarded or consumed"
        );
        while burst.expected_echoes() > 0 {
            assert!(
                !press_key(
                    &mut e,
                    &mut injection,
                    &mut burst,
                    &mut buffer,
                    keymap::BACKSPACE,
                    14,
                    &mut out
                ),
                "an echo is forwarded to the application"
            );
        }
        for (at, _) in e.timed_commits.iter_mut() {
            *at = Instant::now() - Duration::from_millis(1);
        }
        burst_pass(&mut e, &mut injection, &mut burst, &mut buffer, &mut out);
    }
    let held = press_key(
        &mut e,
        &mut injection,
        &mut burst,
        &mut buffer,
        ' ' as u32,
        57,
        &mut out,
    );
    assert!(held, "the terminator is held until its commit lands");
    assert_eq!(
        *ops.lock().unwrap(),
        vec![
            RecordedOp::Backspaces(1),
            RecordedOp::Backspaces(2),
            RecordedOp::Backspaces(4)
        ],
        "each rewrite injected its deletes"
    );
    assert_eq!(buffer.keys.len(), 1, "one key held");
    assert!(
        !out.iter()
            .any(|m| { m.member().map(|n| n == "ForwardKeyEvent").unwrap_or(false) }),
        "the terminator must not be forwarded before the commit: {:?}",
        member_names(&out)
    );
    out.clear();
    for _ in 0..4 {
        assert!(
            !press_key(
                &mut e,
                &mut injection,
                &mut burst,
                &mut buffer,
                keymap::BACKSPACE,
                14,
                &mut out
            ),
            "an echo is forwarded to the application"
        );
    }
    for (at, _) in e.timed_commits.iter_mut() {
        *at = Instant::now() - Duration::from_millis(1);
    }
    burst_pass(&mut e, &mut injection, &mut burst, &mut buffer, &mut out);
    let commit_at = out
        .iter()
        .position(|m| committed_text(m).as_deref() == Some("life"))
        .expect("the restored word commit reaches the app");
    let space_at = out
        .iter()
        .position(|m| {
            m.member().map(|n| n == "ForwardKeyEvent").unwrap_or(false)
                && m.read3::<u32, u32, u32>()
                    .map(|(keyval, _, _)| keyval == ' ' as u32)
                    .unwrap_or(false)
        })
        .expect("the held terminator is forwarded after the commit");
    assert!(
        commit_at < space_at,
        "commit before terminator: {:?}",
        member_names(&out)
    );
    assert!(buffer.keys.is_empty(), "the held key replayed");
}

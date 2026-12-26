// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Engine focus state and the IBus message shapes, including the ContentType gate.

use super::*;

#[test]
fn focus_out_keeps_the_engine_enabled_only_disable_turns_it_off() {
    // Regression: FocusOut used to call set_enabled(false), and focus
    // events get coalesced (a FocusOut whose FocusIn never arrives) —
    // every later key then came back PassThrough: raw Latin typing until
    // the engine was toggled or restarted. Only `Disable` (the panel
    // toggle) may switch the wrapper off.
    let engine: SharedEngine = Arc::new(Mutex::new(Engine::new(Method::Telex, Mode::Preedit)));
    // The daemon sends SetCapabilities before any key; without
    // CAP_PREEDIT_TEXT the engine resolves Preedit down to the
    // commit-as-you-type walk.
    lock_engine(&engine).set_capabilities(1);
    let mut handler = EngineHandler {
        engine: Arc::clone(&engine),
        injection: Injection::new(),
        // Fresh clock: maybe_reload_config stays inside its 1s gate, so
        // the test never touches the real config file.
        last_config_check: Instant::now(),
        last_config_mtime: None,
        hotkeys: Vec::new(),
        last_fire: Vec::new(),
        picker: None,
        emoji_picker: None,
        burst: BurstWatch::default(),
        burst_buffer: BurstBuffer::default(),
        bounce_deadline: None,
        stash: None,
        focus_ext: None,
        props: Vec::new(),
    };
    let press = |handler: &mut EngineHandler, keyval: u32| {
        let msg = engine_msg("ProcessKeyEvent").append3(keyval, 0u32, 0u32);
        let mut out = Vec::new();
        let reply = handler.process_key_call(None, &msg, &mut out);
        let consumed = reply.read1::<bool>().expect("bool reply");
        (consumed, out)
    };

    let (consumed, out) = press(&mut handler, 116); // 't'
    assert!(
        consumed
            && out
                .iter()
                .any(|m| &*m.member().unwrap() == "UpdatePreeditText")
    );

    // The context loses focus and no FocusIn ever comes back.
    let mut out = Vec::new();
    handler.engine_call(None, &engine_msg("FocusOut"), "FocusOut", &mut out);
    assert!(
        lock_engine(&engine).is_enabled(),
        "FocusOut must not disable the wrapper"
    );
    let (consumed, out) = press(&mut handler, 117); // 'u'
    assert!(
        consumed
            && out
                .iter()
                .any(|m| &*m.member().unwrap() == "UpdatePreeditText"),
        "keys after a FocusOut without FocusIn must still compose"
    );

    // The panel toggle still disables, and keys then pass through.
    let mut out = Vec::new();
    handler.engine_call(None, &engine_msg("Disable"), "Disable", &mut out);
    assert!(!lock_engine(&engine).is_enabled());
    let (consumed, _) = press(&mut handler, 110); // 'n'
    assert!(!consumed, "a disabled engine forwards keys to the app");
}

#[test]
fn poisoned_engine_mutex_still_locks() {
    // A panic while holding the engine mutex poisons it; unwrapping
    // would then panic on every later key event (typing dead until IBus
    // restarts). lock_engine must recover instead.
    let engine: SharedEngine = Arc::new(Mutex::new(Engine::new(Method::Telex, Mode::Preedit)));
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _guard = lock_engine(&engine);
        panic!("poison the mutex");
    }));
    let mut engine = lock_engine(&engine);
    engine.set_capabilities(1); // any mutation proves the guard works
}

#[test]
fn commit_text_is_one_ibus_text_variant() {
    // Regression: the old helper wrapped this variant in a second one, so
    // the daemon received a variant instead of an IBusText struct.
    let msgs = emitted(&[Action::Commit("tiếng".into())]);
    assert_eq!(&*msgs[0].member().unwrap(), "CommitText");
    let text = msgs[0]
        .read1::<Variant<Box<dyn RefArg>>>()
        .expect("IBusText variant");
    assert_eq!(text.0.signature().to_string(), "(sa{sv}sv)");
}

#[test]
fn preedit_signal_is_vubu() {
    // Regression: the old helper produced (vvvv); ibus-daemon dropped it,
    // so preedit text only appeared when the word was committed.
    let msgs = emitted(&[Action::UpdatePreedit {
        text: "tiếng".into(),
        cursor: 5,
    }]);
    assert_eq!(&*msgs[0].member().unwrap(), "UpdatePreeditText");
    let (text, cursor, visible, mode) = msgs[0]
        .read4::<Variant<Box<dyn RefArg>>, u32, bool, u32>()
        .expect("(vubu) arguments");
    assert_eq!(text.0.signature().to_string(), "(sa{sv}sv)");
    // 1 = IBUS_ENGINE_PREEDIT_COMMIT: when the client resets the input
    // context (mouse click, focus change) it commits this preedit itself
    // instead of clearing it, so a pending word is never lost.
    assert_eq!((cursor, visible, mode), (5, true, 1));
}

#[test]
fn hide_preedit_reuses_the_preedit_signal() {
    let msgs = emitted(&[Action::HidePreedit]);
    assert_eq!(&*msgs[0].member().unwrap(), "UpdatePreeditText");
    let (_, cursor, visible, mode) = msgs[0]
        .read4::<Variant<Box<dyn RefArg>>, u32, bool, u32>()
        .expect("(vubu) arguments");
    // 0 = IBUS_ENGINE_PREEDIT_CLEAR: hiding must never commit the word.
    assert_eq!((cursor, visible, mode), (0, false, 0));
}

#[test]
fn hide_underline_sends_a_no_underline_attribute() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config {
        hide_underline: true,
        ..Config::default()
    });
    let mut out = Vec::new();
    emit(
        &mut e,
        &Injection::new(),
        &[Action::UpdatePreedit {
            text: "tiếng".into(),
            cursor: 5,
        }],
        &mut out,
    );
    let (text, ..) = out[0]
        .read4::<Variant<Box<dyn RefArg>>, u32, bool, u32>()
        .expect("(vubu) arguments");
    // An explicit no-underline attribute (type 1, value 0): an empty list
    // leaves the client on its own default, which underlines the preedit.
    let rendered = format!("{:?}", text.0);
    assert!(
        rendered.contains("1, 0, 0, 5"),
        "the preedit must carry a no-underline attribute: {rendered}"
    );
}

#[test]
fn delete_surrounding_text_is_plain_int_uint() {
    let msgs = emitted(&[Action::DeleteBefore(3)]);
    assert_eq!(msgs[0].read2::<i32, u32>().unwrap(), (-3, 3));
}

#[test]
fn no_surrounding_data_routes_deletes_to_injection() {
    // A client without surrounding data must never see a protocol
    // DeleteSurroundingText (mutter segfaults on contexts whose buffer it
    // never saw — the search-bar logout); uinput is the delete transport.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    // Pin the X11 direct-client opt-in off: this is the default client whose
    // buffer mutter never saw, so injection is its only safe transport.
    e.apply_config(&Config {
        mode: Mode::Surrounding.into(),
        x11_delete_without_report: false,
        ..Config::default()
    });
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(32); // CAP_SURROUNDING_TEXT, but no data reported
    e.set_uinput_available(true);
    let mut out = Vec::new();
    let bs = |_: u32, _: u64| true;
    let t = fake_transports(&bs);
    let injected = emit_with(
        &mut e,
        &[
            Action::DeleteBefore(2),
            Action::DeleteSurrounding { offset: -3, n: 1 },
        ],
        &mut out,
        &t,
    );
    assert_eq!(injected, 5, "2 + |offset| Backspaces");
    assert!(
        out.iter().all(|m| m
            .member()
            .map(|mem| mem != "DeleteSurroundingText")
            .unwrap_or(true)),
        "{:?}",
        out.iter()
            .map(|m| m.member().map(|m| m.to_string()))
            .collect::<Vec<_>>()
    );
}

#[test]
fn unknown_client_routes_deletes_to_injection() {
    // Sublime Text / JetBrains XToolkit never send FocusInId. Their
    // injected keys do arrive, so a client-less context uses the same
    // Backspace transport instead of raw-forwarding the tone keys.
    let mut e = Engine::new(
        crate::bamboo_wrapper::Method::Telex,
        crate::engine::Mode::Surrounding,
    );
    e.set_capabilities(1);
    e.set_uinput_available(true);
    let mut out = Vec::new();
    let bs = |_: u32, _: u64| true;
    let t = fake_transports(&bs);
    let injected = emit_with(&mut e, &[Action::DeleteBefore(2)], &mut out, &t);
    assert_eq!(injected, 2);
    assert!(
        out.iter().all(|m| m
            .member()
            .map(|mem| mem != "DeleteSurroundingText")
            .unwrap_or(true)),
        "{:?}",
        out.iter()
            .map(|m| m.member().map(|m| m.to_string()))
            .collect::<Vec<_>>()
    );
}

#[test]
fn commit_after_injection_waits_for_backspace_echoes() {
    // Regression: a synchronous CommitText after injected Backspaces
    // outruns the compositor round trip — the echo then deletes the
    // freshly committed word ("accent flashes and reverts"). The commit
    // must be deferred until the last echo is forwarded.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_client(Some("gtk4-im:test".into()));
    e.set_uinput_available(true); // no surrounding data → injection
    let mut out = Vec::new();
    let bs = |_: u32, _: u64| true;
    let t = fake_transports(&bs);
    let injected = emit_with(
        &mut e,
        &[Action::DeleteBefore(1), Action::Commit("ế".into())],
        &mut out,
        &t,
    );
    e.add_injected(injected);
    assert_eq!(injected, 1);
    assert!(
        !out.iter()
            .any(|m| m.member().map(|m| m == "CommitText").unwrap_or(false)),
        "commit must be deferred, got {:?}",
        out.iter()
            .map(|m| m.member().map(|m| m.to_string()))
            .collect::<Vec<_>>()
    );
    assert!(e.has_deferred());
    // The single Backspace echo is forwarded → the commit is ready.
    assert!(e.take_injected_echo());
    let ready = e.note_echo_forwarded();
    assert_eq!(ready, vec!["ế".to_string()]);
    assert!(!e.has_deferred());
}

#[test]
fn active_window_id_and_class_parse_xprop_output() {
    assert_eq!(
        active_window_id("_NET_ACTIVE_WINDOW(WINDOW): window id # 0x2c00007\n"),
        Some("0x2c00007".to_string())
    );
    assert_eq!(active_window_id("no id here\n"), None);
    assert_eq!(
        window_class("WM_CLASS(STRING) = \"code\", \"Code\"\n"),
        Some("Code".to_string())
    );
    // A single-string value stands in for the class.
    assert_eq!(
        window_class("WM_CLASS(STRING) = \"foo\"\n"),
        Some("foo".to_string())
    );
    assert_eq!(window_class("WM_CLASS: not found."), None);
}

#[test]
fn content_type_set_gates_password_fields() {
    // The daemon's ContentType write is the only purpose channel: PASSWORD
    // and PIN quiet the engine, TERMINAL (10) and FREE_FORM (0) do not, and
    // a Set of another property leaves the flag alone.
    let engine: SharedEngine = Arc::new(Mutex::new(Engine::new(Method::Telex, Mode::Preedit)));
    let mut handler = EngineHandler {
        engine: Arc::clone(&engine),
        injection: Injection::new(),
        last_config_check: Instant::now(),
        last_config_mtime: None,
        hotkeys: Vec::new(),
        last_fire: Vec::new(),
        picker: None,
        emoji_picker: None,
        burst: BurstWatch::default(),
        burst_buffer: BurstBuffer::default(),
        bounce_deadline: None,
        stash: None,
        focus_ext: None,
        props: Vec::new(),
    };
    handler.properties_call(&properties_set_msg("ContentType", 8u32, 0u32), "Set");
    assert!(lock_engine(&engine).password_quiet(), "PASSWORD quiets");
    handler.properties_call(&properties_set_msg("ContentType", 9u32, 0u32), "Set");
    assert!(lock_engine(&engine).password_quiet(), "PIN quiets too");
    handler.properties_call(&properties_set_msg("ContentType", 10u32, 0u32), "Set");
    assert!(
        !lock_engine(&engine).password_quiet(),
        "TERMINAL keeps ordinary typing"
    );
    handler.properties_call(&properties_set_msg("ContentType", 0u32, 0u32), "Set");
    assert!(
        !lock_engine(&engine).password_quiet(),
        "FREE_FORM opens again"
    );
    handler.properties_call(&properties_set_msg("Capabilities", 0u32, 0u32), "Set");
    assert!(
        !lock_engine(&engine).password_quiet(),
        "a Set of another property is inert"
    );
}

// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Shared builders, message helpers and test doubles for the server tests.

use super::*;

/// The shipped focus-bounce window, read once per wait.
pub(super) fn bounce_ms() -> u64 {
    crate::config::Config::default().focus_bounce_ms
}

/// Build an `org.freedesktop.IBus.Engine` method-call message for `member`.
pub(super) fn engine_msg(member: &str) -> Message {
    // Test-only unwraps: these names are constants from this file.
    use dbus::strings::{BusName, Interface, Member, Path};
    // libdbus asserts on method_return() of a serial-less message.
    let mut msg = Message::method_call(
        &BusName::new(BUS_NAME).unwrap(),
        &Path::new(ENGINE_PATH).unwrap(),
        &Interface::new(ENGINE_IFACE).unwrap(),
        &Member::new(member).unwrap(),
    );
    msg.set_serial(1);
    msg
}

pub(super) fn emitted(actions: &[Action]) -> Vec<Message> {
    // An engine with surrounding data + capability uses the protocol
    // delete; anything else falls back to key injection (no D-Bus signal).
    let mut e = crate::engine::Engine::new(
        crate::bamboo_wrapper::Method::Telex,
        crate::engine::Mode::Surrounding,
    );
    e.set_capabilities(32); // CAP_SURROUNDING_TEXT
    e.set_surrounding("word".into(), 4);
    let mut out = Vec::new();
    emit(&mut e, &Injection::new(), actions, &mut out);
    out
}

/// The injected ops, recorded by [`RecordingBackend`]. One entry per call,
/// so `Backspaces(2)` is one paced batch, not two presses.
#[derive(Debug, PartialEq)]
pub(super) enum RecordedOp {
    Backspaces(u32),
}

/// Test double for the backend the server's `Injection` selects: records
/// every op into a log shared with the test, which cannot read the backend
/// back out of the holder.
pub(super) struct RecordingBackend {
    kind: Kind,
    ops: Arc<Mutex<Vec<RecordedOp>>>,
}

impl BackendOps for RecordingBackend {
    fn kind(&self) -> Kind {
        self.kind
    }

    fn available(&self) -> bool {
        true
    }

    fn backspaces(&self, n: u32, _gap_ms: u64) -> bool {
        self.ops.lock().unwrap().push(RecordedOp::Backspaces(n));
        true
    }

    // Whitelist surface: Delete stays a backend op, but no engine action
    // reaches it anymore, so there is nothing to record.
    fn delete(&self, _n: u32) -> bool {
        true
    }
}

/// An `Injection` holding a [`RecordingBackend`], built through the real
/// `select_with` seam (the holder itself is the test setter), plus the
/// shared op log.
///
/// The routing tests drive production `emit` through this holder: if routing
/// ever regressed to the uinput statics, the failing test would inject real
/// Backspaces into whatever window is focused — that failure mode is the
/// point of the pin, but be aware of it when running these alone.
pub(super) fn recorded_injection() -> (Injection, Arc<Mutex<Vec<RecordedOp>>>) {
    let ops = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&ops);
    let mut injection = Injection::new();
    let stub = |kind: Kind| -> Option<Box<dyn BackendOps>> {
        Some(Box::new(RecordingBackend {
            kind,
            ops: Arc::clone(&ops),
        }))
    };
    assert_eq!(
        injection.select_with(&[Kind::XTest], &stub),
        Some(Kind::XTest)
    );
    (injection, log)
}

/// The text a `CommitText` message carries: the IBusText's first field.
pub(super) fn committed_text(m: &Message) -> Option<String> {
    let variant = m.read1::<Variant<Box<dyn RefArg>>>().ok()?;
    let text = variant.0.as_iter()?.next()?.as_str().map(str::to_string);
    text
}

/// Make the echo-apply grace due now, as the main loop's tick would after
/// the wall-clock wait. Server tests that do not model a reporting client
/// still land the parked per-key commit without sleeping out the grace.
pub(super) fn expire_per_key_grace(e: &mut Engine) {
    if let Some(at) = e.park_grace_until.as_mut() {
        *at = Instant::now() - Duration::from_millis(1);
    }
}

/// One run-loop pass over the burst state, mirroring `run`: the watchdog
/// pass, the tick, the emit and the replay. The tests drive the same
/// sequence the live loop executes (the loop itself needs a bus).
pub(super) fn burst_pass(
    e: &mut Engine,
    injection: &mut Injection,
    burst: &mut BurstWatch,
    buffer: &mut BurstBuffer,
    out: &mut Vec<Message>,
) {
    bounce_pass(e, injection, burst, buffer, &mut None, &mut None, out);
}

/// The full run-loop pass, bounce state included: bounce resolution (an
/// expired window aborts before anything can deliver), the freeze while the
/// window is open (watchdog, tick and the held-key replay all skipped — the
/// parked commits belong to the bounce and a mid-window burst completion
/// must not send the held keys to the wire), the burst sequence, the replay
/// and the stash expiry. No bounce pending behaves exactly like
/// `burst_pass`.
pub(super) fn bounce_pass(
    e: &mut Engine,
    injection: &mut Injection,
    burst: &mut BurstWatch,
    buffer: &mut BurstBuffer,
    bounce_deadline: &mut Option<Instant>,
    stash: &mut Option<StashedRewrite>,
    out: &mut Vec<Message>,
) {
    if bounce_deadline.is_some_and(|d| Instant::now() >= d) {
        *bounce_deadline = None;
        abort_deferred_focus_out(e, burst, buffer);
    }
    if bounce_deadline.is_none() {
        burst_watch_pass(e, burst, out);
        let actions = e.tick();
        let injected = emit(e, injection, &actions, out);
        add_injected_batch(e, burst, injected);
        replay_buffered_keys(e, injection, burst, buffer, out);
    }
    if let Some(s) = stash {
        if Instant::now() >= s.deadline {
            debug_log::log("st stash=drop why=no_report");
            *stash = None;
        }
    }
}

/// One keystroke through the real `process_key` path.
pub(super) fn press_key(
    e: &mut Engine,
    injection: &mut Injection,
    burst: &mut BurstWatch,
    buffer: &mut BurstBuffer,
    keyval: u32,
    keycode: u32,
    out: &mut Vec<Message>,
) -> bool {
    process_key(
        e,
        injection,
        burst,
        buffer,
        KeyEvent {
            keyval,
            keycode,
            state: 0,
        },
        out,
        None,
    )
}

/// An engine proven (report proof) to talk to a delete-swallowing client.
#[cfg(test)]
pub(super) fn delete_dropped_engine() -> Engine {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(32); // CAP_SURROUNDING_TEXT
    e.set_uinput_available(true);
    e.set_surrounding("a".into(), 1);
    let _ = e.process_char('a'); // buffer "a"
                                 // The second `a` is a rewrite: delete 1 + commit "â" — this arms
                                 // the delete-delivery proof.
    let _ = e.process_char('a');
    // The swallowed shape has to repeat: one report can be a frame of
    // latency (the commit landed, the delete still pending).
    e.set_surrounding("aâ".into(), 2);
    e.set_surrounding("aâ".into(), 2);
    assert!(e.delete_dropped());
    e
}

/// Type "tung" into a relayed Preedit engine configured with `value`.
pub(super) fn pending_preedit_engine(value: &str) -> Engine {
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    e.apply_config(&Config {
        nav_key_while_preedit: value.into(),
        ..Config::default()
    });
    e.set_client(Some("gnome-shell".into()));
    e.set_capabilities(0b101001);
    for c in "tung".chars() {
        process_key(
            &mut e,
            &mut Injection::new(),
            &mut BurstWatch::default(),
            &mut BurstBuffer::default(),
            KeyEvent {
                keyval: c as u32,
                keycode: 0,
                state: 0,
            },
            &mut Vec::new(),
            None,
        );
    }
    e
}

pub(super) fn member_names(out: &[Message]) -> Vec<String> {
    out.iter()
        .map(|m| m.member().map(|m| m.to_string()).unwrap_or_default())
        .collect()
}

pub(super) const RETRY_CHILD_ENV: &str = "MANGRS_PICKER_RETRY_CHILD_PROBE";

/// A unix socket nothing listens on, the libei deny probe's: the host's shell
/// hands the test binary the desktop's live session bus, where the installed
/// focus extension answers with the real focused window.
pub(super) const DEAD_BUS_ADDRESS: &str = "unix:path=/tmp/ibus-mangrs-test-no-bus";

/// The `s` key's keyval, so the test reads as the key not the number.
pub(super) fn state_key_s() -> super::picker::PickerKey {
    super::picker::PickerState::new("e2epick".into(), 0).on_key(0x73)
}

/// Twelve fake rows: enough for two pages, blobs fold diacritics away.
pub(super) fn emoji_rows() -> Vec<crate::emoji::SearchRow> {
    const BASE: [(&str, &str, &str); 12] = [
        ("smile", "😄", "vui cuoi face"),
        ("fire", "🔥", "lua hot"),
        ("turtle", "🐢", "rua"),
        ("cat", "🐱", "meo"),
        ("dog", "🐶", "cho puppy"),
        ("rocket", "🚀", "ten lua"),
        ("heart", "❤️", "tim yeu"),
        ("star", "⭐", "ngoi sao"),
        ("pizza", "🍕", "banh"),
        ("coffee", "☕", "ca phe"),
        ("moon", "🌙", "mat trang"),
        ("sun", "☀️", "mat troi"),
    ];
    BASE.into_iter()
        .map(|(name, glyph, keywords)| crate::emoji::SearchRow {
            name: name.into(),
            glyph: glyph.into(),
            blob: crate::emoji::fold_ascii(&format!("{name} {keywords}")),
        })
        .collect()
}

/// The seven-item strip list the paging tests share: two pages, the second
/// holding two entries — the partial last page the labels must survive.
pub(super) fn strip_items() -> Vec<String> {
    ["một", "hai", "ba", "bốn", "năm", "sáu", "bảy"]
        .iter()
        .map(|s| s.to_string())
        .collect()
}

/// The decoded `IBusLookupTable` payload a strip table carries — page size,
/// cursor, cursor visible, round, orientation, candidate texts, label
/// texts. A table read back off the wire arrives as a `VecDeque` of boxed
/// fields: [type tag, property map, page size, cursor, cursor visible,
/// round, orientation, candidates, labels]; the first two lead and are
/// dropped.
pub(super) fn table_parts(
    table: &Variant<Box<dyn RefArg>>,
) -> (u64, u64, bool, bool, i64, Vec<String>, Vec<String>) {
    /// The IBusText payloads of one av field of a wire-decoded table.
    fn texts(field: &(dyn RefArg + 'static)) -> Vec<String> {
        let list = field
            .as_any()
            .downcast_ref::<Vec<Variant<Box<dyn RefArg>>>>()
            .expect("av field");
        list.iter()
            .map(|v| text_from_variant(v).expect("IBusText"))
            .collect()
    }
    let fields = table
        .0
        .as_any()
        .downcast_ref::<std::collections::VecDeque<Box<dyn RefArg>>>()
        .unwrap_or_else(|| panic!("IBusLookupTable fields: {:?}", table.0));
    let flag = |i: usize| {
        fields[i]
            .as_any()
            .downcast_ref::<bool>()
            .copied()
            .expect("bool field")
    };
    (
        fields[2].as_u64().expect("page size"),
        fields[3].as_u64().expect("cursor"),
        flag(4),
        flag(5),
        fields[6].as_i64().expect("orientation"),
        texts(&fields[7]),
        texts(&fields[8]),
    )
}

/// The members of one outgoing batch, for shape assertions.
pub(super) fn members(out: &[Message]) -> Vec<String> {
    out.iter()
        .filter_map(|m| m.member().map(|m| m.to_string()))
        .collect()
}

/// The strip state is per-thread; reset it so a test that needs a closed
/// strip starts from one regardless of test order.
pub(super) fn strip_reset_for_test() {
    STRIP.with(|cell| *cell.borrow_mut() = None);
}

/// A handler over a plain Telex/Preedit engine with the preedit capability.
/// The config stays at its defaults unless the test applies its own: the
/// strip's `suggest_words` switch rides the experimental master gate (the
/// engine bakes `experimental && suggest_words`), so a test that turns the
/// strip on turns the gate on with it.
pub(super) fn strip_handler(suggest_words: bool) -> (SharedEngine, EngineHandler) {
    let engine: SharedEngine = Arc::new(Mutex::new(Engine::new(Method::Telex, Mode::Preedit)));
    {
        let mut e = lock_engine(&engine);
        e.apply_config(&Config {
            mode: Mode::Preedit.into(),
            suggest_words,
            experimental_features: suggest_words,
            ..Config::default()
        });
        e.set_method(Method::Telex);
        e.set_capabilities(1);
        if suggest_words {
            // The strip opens only with a model now (the dictionary left it):
            // pin the committed fixture instead of apply_config's auto-load —
            // that one picks up whatever file the host carries and would
            // make these shapes machine-dependent.
            e.model = Some(crate::engine::tests::sample_model());
        }
    }
    let handler = EngineHandler {
        engine: Arc::clone(&engine),
        injection: Injection::new(),
        // The hot-reload check stays past the horizon: the gui sandbox test
        // swaps XDG_CONFIG_HOME process-wide while running, and a reload
        // mid-test would swap this engine's switches under its own asserts.
        last_config_check: Instant::now() + std::time::Duration::from_secs(3600),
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
    (engine, handler)
}

/// One ProcessKeyEvent press through the handler: (consumed, signals).
pub(super) fn press(handler: &mut EngineHandler, keyval: u32) -> (bool, Vec<Message>) {
    press_with_state(handler, keyval, 0)
}

/// One ProcessKeyEvent press with a modifier state (Ctrl combos).
pub(super) fn press_with_state(
    handler: &mut EngineHandler,
    keyval: u32,
    state: u32,
) -> (bool, Vec<Message>) {
    let msg = engine_msg("ProcessKeyEvent").append3(keyval, 0u32, state);
    let mut out = Vec::new();
    let reply = handler.process_key_call(None, &msg, &mut out);
    (reply.read1::<bool>().expect("bool reply"), out)
}

/// A `org.freedesktop.DBus.Properties.Set` call for one engine property,
/// the wire shape ibus-daemon uses for ContentType: (interface, name, (uu)).
pub(super) fn properties_set_msg(prop: &str, purpose: u32, hints: u32) -> Message {
    use dbus::strings::{BusName, Interface, Member, Path};
    let mut msg = Message::method_call(
        &BusName::new(BUS_NAME).unwrap(),
        &Path::new(ENGINE_PATH).unwrap(),
        &Interface::new("org.freedesktop.DBus.Properties").unwrap(),
        &Member::new("Set").unwrap(),
    );
    msg.set_serial(1);
    msg.append3(
        ENGINE_IFACE.to_string(),
        prop.to_string(),
        dbus::arg::Variant(Box::new((purpose, hints))),
    )
}

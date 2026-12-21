// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Navigation keys while a preedit is pending.

use super::*;

#[test]
fn first_navigation_key_with_pending_preedit_is_swallowed_on_relays() {
    // The preedit commit and the forwarded key travel different
    // transports on mutter-relayed contexts; a burst of arrows used to
    // move the caret before the commit landed ("em tên tùng" → "etùngm
    // tên"). The `swallow` value consumes the first navigation key so
    // the commit lands while the caret is still in place — the safe
    // opt-in next to the shipped `forward` default.
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    e.apply_config(&Config {
        nav_key_while_preedit: "swallow".into(),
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
    let mut out = Vec::new();
    assert!(
        process_key(
            &mut e,
            &mut Injection::new(),
            &mut BurstWatch::default(),
            &mut BurstBuffer::default(),
            KeyEvent {
                keyval: 0xff51,
                keycode: 0,
                state: 0,
            },
            &mut out,
            None
        ),
        "Left must be consumed"
    );
    assert!(
        out.iter()
            .any(|m| m.member().map(|m| m == "CommitText").unwrap_or(false)),
        "the pending word must be committed: {:?}",
        out.iter()
            .map(|m| m.member().map(|m| m.to_string()))
            .collect::<Vec<_>>()
    );
    // The composition is gone: the next arrow is forwarded normally.
    let mut out = Vec::new();
    assert!(!process_key(
        &mut e,
        &mut Injection::new(),
        &mut BurstWatch::default(),
        &mut BurstBuffer::default(),
        KeyEvent {
            keyval: 0xff51,
            keycode: 0,
            state: 0,
        },
        &mut out,
        None
    ));
}

#[test]
fn first_navigation_key_commits_preedit_even_after_a_capability_flip() {
    // The daemon flips capabilities mid-word. The preedit is already on
    // screen (word-mode lock), so a navigation key must still commit it;
    // with `swallow` that one press is consumed to keep the text from
    // landing at the moved caret.
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    e.apply_config(&Config {
        nav_key_while_preedit: "swallow".into(),
        ..Config::default()
    });
    e.set_client(Some("gnome-shell".into()));
    e.set_capabilities(0b100001); // PREEDIT|SURROUNDING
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
    e.set_capabilities(0b100000); // preedit bit gone, preedit still visible
    let mut out = Vec::new();
    assert!(process_key(
        &mut e,
        &mut Injection::new(),
        &mut BurstWatch::default(),
        &mut BurstBuffer::default(),
        KeyEvent {
            keyval: 0xff51,
            keycode: 0,
            state: keymap::SHIFT_MASK,
        },
        &mut out,
        None
    ));
    assert!(
        out.iter()
            .any(|m| m.member().map(|m| m == "CommitText").unwrap_or(false)),
        "the visible preedit must be committed: {:?}",
        out.iter()
            .map(|m| m.member().map(|m| m.to_string()))
            .collect::<Vec<_>>()
    );
}

#[test]
fn navigation_key_forwards_normally_without_pending_preedit() {
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    e.set_client(Some("gnome-shell".into()));
    e.set_capabilities(0b101001);
    let mut out = Vec::new();
    assert!(!process_key(
        &mut e,
        &mut Injection::new(),
        &mut BurstWatch::default(),
        &mut BurstBuffer::default(),
        KeyEvent {
            keyval: 0xff51,
            keycode: 0,
            state: 0,
        },
        &mut out,
        None
    ));
}

#[test]
fn in_process_clients_keep_navigation_keys_forwarded() {
    // Only relayed contexts need the swallow: in-process IM clients
    // apply the commit and the key in order themselves.
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    e.set_client(Some("gtk4-im:test".into()));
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
    let mut out = Vec::new();
    assert!(!process_key(
        &mut e,
        &mut Injection::new(),
        &mut BurstWatch::default(),
        &mut BurstBuffer::default(),
        KeyEvent {
            keyval: 0xff51,
            keycode: 0,
            state: 0,
        },
        &mut out,
        None
    ));
}

#[test]
fn forward_mode_commits_and_forwards_the_first_navigation_key() {
    // The forward value: commit and key ride one reply — ibus-bamboo's
    // sequence. The caret moves on the first press.
    let mut e = pending_preedit_engine("forward");
    let mut out = Vec::new();
    assert!(
        !process_key(
            &mut e,
            &mut Injection::new(),
            &mut BurstWatch::default(),
            &mut BurstBuffer::default(),
            KeyEvent {
                keyval: 0xff51,
                keycode: 0,
                state: 0,
            },
            &mut out,
            None
        ),
        "Left must be forwarded"
    );
    let members = member_names(&out);
    assert!(
        members.iter().any(|m| m == "CommitText"),
        "the pending word must be committed: {members:?}"
    );
    // The second press is still a plain forward (nothing pending).
    let mut out = Vec::new();
    assert!(!process_key(
        &mut e,
        &mut Injection::new(),
        &mut BurstWatch::default(),
        &mut BurstBuffer::default(),
        KeyEvent {
            keyval: 0xff51,
            keycode: 0,
            state: 0,
        },
        &mut out,
        None
    ));
}

#[test]
fn replay_mode_re_emits_the_navigation_key_after_the_commit() {
    // The replay value: the key is consumed and re-emitted as a
    // ForwardKeyEvent press+release pair AFTER the commit signals, so the
    // caret still moves on the first physical press.
    let mut e = pending_preedit_engine("replay");
    let mut out = Vec::new();
    assert!(
        process_key(
            &mut e,
            &mut Injection::new(),
            &mut BurstWatch::default(),
            &mut BurstBuffer::default(),
            KeyEvent {
                keyval: 0xff51,
                keycode: 0,
                state: 0,
            },
            &mut out,
            None
        ),
        "Left must be consumed"
    );
    let members = member_names(&out);
    let commit = members
        .iter()
        .position(|m| m == "CommitText")
        .expect("the pending word must be committed");
    let press = members
        .iter()
        .position(|m| m == "ForwardKeyEvent")
        .expect("the key must be replayed");
    assert!(commit < press, "commit must land first: {members:?}");
    let keys: Vec<(u32, u32, u32)> = out
        .iter()
        .filter(|m| m.member().map(|x| x == "ForwardKeyEvent").unwrap_or(false))
        .filter_map(|m| m.read3::<u32, u32, u32>().ok())
        .collect();
    assert_eq!(
        keys,
        vec![(0xff51, 105, 0), (0xff51, 105, keymap::RELEASE_MASK)],
        "one press and one release at the evdev scancode: {keys:?}"
    );
}

#[test]
fn replay_falls_back_to_swallow_for_a_modified_navigation_key() {
    // The relay drops modifier state on forwarded keys: a replayed
    // Shift+Left would move instead of select, so the swallow stands.
    let mut e = pending_preedit_engine("replay");
    let mut out = Vec::new();
    assert!(process_key(
        &mut e,
        &mut Injection::new(),
        &mut BurstWatch::default(),
        &mut BurstBuffer::default(),
        KeyEvent {
            keyval: 0xff51,
            keycode: 0,
            state: keymap::SHIFT_MASK,
        },
        &mut out,
        None
    ));
    let members = member_names(&out);
    assert!(
        members.iter().all(|m| m != "ForwardKeyEvent"),
        "no key may be replayed: {members:?}"
    );
    assert!(
        members.iter().any(|m| m == "CommitText"),
        "the pending word must still be committed: {members:?}"
    );
}

#[test]
fn the_nav_key_choice_applies_without_the_experimental_gate() {
    // Graduated: the choice applies like every config value, no master
    // gate needed. The default forward sends the first key in the reply;
    // a saved swallow still consumes it.
    let mut e = pending_preedit_engine("forward");
    let mut out = Vec::new();
    assert!(
        !process_key(
            &mut e,
            &mut Injection::new(),
            &mut BurstWatch::default(),
            &mut BurstBuffer::default(),
            KeyEvent {
                keyval: 0xff51,
                keycode: 0,
                state: 0,
            },
            &mut out,
            None
        ),
        "Left must be forwarded without the gate"
    );
    let members = member_names(&out);
    assert!(
        members.iter().any(|m| m == "CommitText"),
        "the pending word must still be committed: {members:?}"
    );
    let mut e = pending_preedit_engine("swallow");
    let mut out = Vec::new();
    assert!(
        process_key(
            &mut e,
            &mut Injection::new(),
            &mut BurstWatch::default(),
            &mut BurstBuffer::default(),
            KeyEvent {
                keyval: 0xff51,
                keycode: 0,
                state: 0,
            },
            &mut out,
            None
        ),
        "Left must be consumed with a saved swallow"
    );
    let members = member_names(&out);
    assert!(
        members.iter().any(|m| m == "CommitText"),
        "the pending word must still be committed: {members:?}"
    );
}

#[test]
fn hotkey_registry_maps_assigned_specs_in_page_order() {
    let mut config = Config {
        enabled_hotkey: "Control+Alt+h".into(),
        cycle_mode_hotkey: "Control+Alt+v".into(),
        app_rule_hotkey: "Control+Alt+p".into(),
        // The shipped emoji shortcut would add a fourth entry.
        emoji_hotkey: String::new(),
        ..Config::default()
    };
    let reg = hotkey_registry(&config);
    assert_eq!(reg.len(), 3);
    assert_eq!(reg[0].2, HotkeyAction::ToggleEnabled);
    assert_eq!(reg[0].0, keymap::CONTROL_MASK | keymap::MOD1_MASK);
    assert_eq!(reg[0].1, 0x68); // 'h'
    assert_eq!(reg[1].2, HotkeyAction::CycleMode);
    assert_eq!(reg[2].2, HotkeyAction::AppRulePicker);
    // A same-combo collision keeps every entry; the first match wins.
    config.cycle_mode_hotkey = "Control+Alt+h".into();
    let reg = hotkey_registry(&config);
    assert_eq!(
        reg.len(),
        3,
        "the registry does not dedupe - page order rules"
    );
    // The shipped defaults register the app-rule picker and the emoji
    // picker; nothing else.
    assert_eq!(hotkey_registry(&Config::default()).len(), 2);
    config.enabled_hotkey = "Control".into();
    config.cycle_mode_hotkey = "Shift+x".into();
    config.app_rule_hotkey = String::new();
    assert!(
        hotkey_registry(&config).is_empty(),
        "parse_hotkey rejects these"
    );
}

/// A shell that answers late is not a shell without the extension: the
/// extension hotkeys try once more before giving up, and both attempts are
/// logged so a report can tell the two apart. Without the extension the
/// caret gets a notice saying why instead of the menu.
///
/// The scenario needs a process without a session bus: libdbus caches the
/// well-known bus address for the process lifetime (see the libei deny probe),
/// and on the host the test binary inherits the desktop's live bus.
#[test]
fn extension_hotkeys_retry_then_show_a_notice_without_the_extension() {
    let exe = std::env::current_exe().expect("test binary path");
    let output = std::process::Command::new(exe)
        .args([
            "--quiet",
            "--exact",
            "server::tests::picker_retry_child_probe",
        ])
        .env(RETRY_CHILD_ENV, "1")
        .env("DBUS_SESSION_BUS_ADDRESS", DEAD_BUS_ADDRESS)
        .output()
        .expect("spawn picker retry child");
    assert!(
        output.status.success(),
        "picker retry child failed: {}\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
}

/// The scenario of the test above, in a fresh process against the dead bus
/// address. Skipped in the normal suite (no marker), exactly like the libei
/// deny probe: run directly it passes vacuously.
#[test]
fn picker_retry_child_probe() {
    if std::env::var_os(RETRY_CHILD_ENV).is_none() {
        return;
    }
    let _guard = crate::debug_log::test_guard();
    let dir = crate::debug_log::TempLogDir::new("picker-ext-retry");
    let path = dir.dir().join("debug.log");
    let _ = std::fs::remove_file(&path);
    *crate::debug_log::PATH_OVERRIDE.lock().unwrap() = Some(path.clone());
    crate::debug_log::set_enabled(true);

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
        // The child runs against the dead bus address: the call cannot be
        // answered, which is the timeout path without waiting for one.
        focus_ext: None,
        props: Vec::new(),
    };
    let mut out = Vec::new();
    handler.open_app_rule_picker(&mut out);

    crate::debug_log::test_reset();
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        text.contains("ext picker=retry answered=0"),
        "the retry is logged: {text}"
    );
    assert!(
        text.contains("ext ok=0 why=timeout"),
        "the failure is logged as one: {text}"
    );
    assert!(
        text.contains("ext picker=hotkey notice="),
        "the notice follows both attempts: {text}"
    );
    assert!(
        handler
            .picker
            .as_ref()
            .is_some_and(|state| state.notice_state().is_some()),
        "the caret shows the extension notice, not the mode menu"
    );
    let members = member_names(&out);
    assert!(members.iter().any(|m| m == "UpdateLookupTable"));
    assert!(!members.iter().any(|m| m == "UpdateAuxiliaryText"));

    let mut out = Vec::new();
    handler.open_app_tuning(&mut out);
    assert!(
        handler
            .picker
            .as_ref()
            .is_some_and(|state| state.notice_state().is_some()),
        "the tuning hotkey shows the same notice"
    );
    let members = member_names(&out);
    assert!(members.iter().any(|m| m == "UpdateLookupTable"));
    assert!(!members.iter().any(|m| m == "UpdateAuxiliaryText"));
    let mut dismiss = Vec::new();
    assert!(
        handler.picker_key(65307, 0, &mut dismiss),
        "a notice key is consumed to dismiss it"
    );
    assert!(handler.picker.is_none(), "the notice closes");
    let members = member_names(&dismiss);
    assert!(members.iter().any(|m| m == "HideLookupTable"));
    assert!(members.iter().any(|m| m == "HideAuxiliaryText"));
    let _ = std::fs::remove_file(&path);
}

#[test]
fn every_extension_state_has_a_short_one_line_notice_in_both_languages() {
    use super::picker::{extension_notice_line, PickerState};
    use crate::focus_extension::Status;
    for status in [
        Status::Missing,
        Status::Stale,
        Status::Disabled,
        Status::NeedsLogout,
    ] {
        let vi = extension_notice_line(status, false);
        let en = extension_notice_line(status, true);
        assert!(
            !vi.is_empty() && vi.chars().count() <= 40,
            "{status:?}: {vi}"
        );
        assert!(
            !en.is_empty() && en.chars().count() <= 40,
            "{status:?}: {en}"
        );
        assert_ne!(vi, en, "{status:?}");
        assert!(PickerState::notice(status).notice_state() == Some(status));
    }
}

#[test]
fn picker_keys_map_onto_entries() {
    use super::picker::{picker_entries, PickerKey, PickerState};
    let all = crate::config::ModeConfig::ALL;
    let len = picker_entries(&all, ModeConfig::Preedit, false).len();
    assert_eq!(len, all.len() + 1, "the modes plus the tune row");
    assert_eq!(
        picker_entries(&all, ModeConfig::Preedit, false)
            .last()
            .map(String::as_str),
        Some("Tùy chỉnh"),
        "the last row opens the timing window, with no key hint"
    );
    assert_eq!(
        state_key_s(),
        PickerKey::Tune,
        "`s` reaches the tune row without a digit"
    );
    let state = PickerState::new("e2epick".into(), 1);
    // Digits 1..9 pick entries 1..9, 0 picks the last mode; Enter picks the
    // highlighted entry; Up/Down move the highlight.
    assert_eq!(state.on_key(0x31), PickerKey::Select(0));
    assert_eq!(state.on_key(0x39), PickerKey::Select(8));
    assert_eq!(state.on_key(0x30), PickerKey::SelectLast);
    assert_eq!(
        state.on_key(65293),
        PickerKey::Select(1),
        "Enter picks the highlight"
    );
    assert_eq!(state.on_key(65307), PickerKey::Cancel);
    assert_eq!(state.on_key(65362), PickerKey::Move(-1)); // Up
    assert_eq!(state.on_key(65364), PickerKey::Move(1)); // Down
    assert_eq!(state.on_key(0x76), PickerKey::Ignore);
    // The current mode's entry carries the dot marker (Preedit is first in
    // the default visible order).
    let entries = picker_entries(&all, ModeConfig::Preedit, false);
    assert!(
        entries[0].starts_with("● "),
        "preedit is first in the mode order: {}",
        entries[0]
    );
    assert!(!entries[1].starts_with("● "));
    // A shorter list renders exactly its entries and marks the current one.
    let short = vec![ModeConfig::Preedit, ModeConfig::Off];
    let entries = picker_entries(&short, ModeConfig::Off, true);
    assert_eq!(entries, vec!["Underline", "● OFF", "Customize"]);
}

#[test]
fn picker_cursor_moves_with_wrap() {
    // The same arithmetic the Move arm runs: wrapping over the rows the menu
    // draws, the tune row included.
    let len = (crate::config::ModeConfig::ALL.len() + 1) as i32;
    let mut cursor = 2usize;
    for delta in [1, -1, -1] {
        cursor = (cursor as i32 + delta).rem_euclid(len) as usize;
    }
    assert_eq!(cursor, 1, "down then up twice: 2 -> 3 -> 2 -> 1");
    cursor = 0;
    cursor = (cursor as i32 - 1).rem_euclid(len) as usize;
    assert_eq!(
        cursor as i32,
        len - 1,
        "Up from the first wraps to the last"
    );
    cursor = (len - 1) as usize;
    cursor = (cursor as i32 + 1).rem_euclid(len) as usize;
    assert_eq!(cursor, 0, "Down from the last wraps to the first");
}

#[test]
fn lookup_table_variant_has_the_wire_signature() {
    // Captured from libibus 1.5.34's own serialization (GI): the candidate
    // popup refuses to render anything else.
    let table = ibus_prop::lookup_table_variant(
        9,
        2,
        &["a".into(), "b".into()],
        &ibus_prop::picker_labels(1),
    );
    assert_eq!(table.0.signature(), "(sa{sv}uubbiavav)");
}

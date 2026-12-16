// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! The emoji picker state machine.

use super::*;

#[test]
fn emoji_menu_opens_on_the_recents_page() {
    use crate::server::emoji_picker::EmojiPickerState;
    // No recents: the table head leads (the common smileys).
    let empty = EmojiPickerState::with(emoji_rows(), Vec::new());
    let labels = empty.page_labels();
    assert_eq!(labels.len(), 10, "one flat page of ten");
    assert!(labels[0].starts_with("😄"), "{labels:?}");
    // With recents: the picks lead, newest first.
    let state = EmojiPickerState::with(
        emoji_rows(),
        vec![("fire".into(), "🔥".into()), ("smile".into(), "😄".into())],
    );
    let labels = state.page_labels();
    assert_eq!(labels[0], "🔥 fire", "{labels:?}");
    assert_eq!(labels[1], "😄 smile", "{labels:?}");
}

#[test]
fn emoji_menu_search_folds_diacritics() {
    use crate::server::emoji_picker::EmojiPickerState;
    let mut state = EmojiPickerState::with(emoji_rows(), Vec::new());
    for c in "lua".chars() {
        state.query.push(c);
    }
    state.page = 0;
    let labels = state.page_labels();
    // fire ("lua hot") and rocket ("ten lua") both carry the word.
    assert_eq!(
        labels,
        vec!["🔥 fire".to_string(), "🚀 rocket".to_string()],
        "lua finds both lua rows"
    );
    // The query keeps what the user typed for the auxiliary line.
    assert!(state.auxiliary().contains("\"lua\""));
}

#[test]
fn emoji_menu_ranks_the_closest_match_first() {
    use crate::server::emoji_picker::EmojiPickerState;
    // The keyword-only row leads the table; the name match must still come
    // first, the way `meo` should lead with the cat faces.
    let rows = vec![
        crate::emoji::SearchRow {
            name: "distorted_face".into(),
            glyph: "🫪".into(),
            blob: crate::emoji::fold_ascii("distorted_face meo"),
        },
        crate::emoji::SearchRow {
            name: "meowing_cat".into(),
            glyph: "🐱".into(),
            blob: crate::emoji::fold_ascii("meowing_cat"),
        },
    ];
    let mut state = EmojiPickerState::with(rows, Vec::new());
    for c in "meo".chars() {
        state.query.push(c);
    }
    assert_eq!(
        state.page_labels(),
        vec!["🐱 meowing cat".to_string(), "🫪 distorted face".to_string()]
    );
}

#[test]
fn emoji_menu_auxiliary_counts_pages_and_names_an_empty_search() {
    use crate::server::emoji_picker::EmojiPickerState;
    let mut state = EmojiPickerState::with(emoji_rows(), Vec::new());
    state.query.push('a');
    let aux = state.auxiliary();
    assert!(aux.contains("trang 1/2"), "{aux}");
    assert!(aux.contains("11 kết quả"), "{aux}");
    state.query.push('z');
    let aux = state.auxiliary();
    assert!(aux.contains("Không khớp \"az\""), "{aux}");
    assert!(aux.contains("Backspace"), "{aux}");
}

#[test]
fn emoji_menu_pages_and_picks() {
    use crate::server::emoji_picker::EmojiPickerState;
    let mut state = EmojiPickerState::with(emoji_rows(), Vec::new());
    assert_eq!(state.page_labels().len(), 10);
    assert_eq!(
        state.pick(9).map(|(_, g)| g),
        Some("☕".into()),
        "0 picks the tenth entry"
    );
    assert_eq!(state.pick(10), None, "only ten per page");
    state.page_down();
    assert_eq!(state.page_labels().len(), 2, "twelve rows, second page two");
    assert_eq!(state.pick(0).map(|(_, g)| g), Some("🌙".into()));
    state.page_down();
    assert_eq!(state.page_labels().len(), 2, "the last page stays");
    state.page_up();
    state.page_up();
    state.page_up();
    assert!(state.page_labels().len() == 10, "back at the first page");
    // A fresh query resets the page.
    state.page_down();
    state.query.push('r');
    state.page = 0;
    assert!(state.page_labels().len() >= 2, "filtered rows");
}

#[test]
fn emoji_menu_backspace_returns_to_the_recents() {
    use crate::server::emoji_picker::EmojiPickerState;
    let mut state = EmojiPickerState::with(emoji_rows(), vec![("fire".into(), "🔥".into())]);
    state.query.push('x');
    state.query.pop();
    // The query is empty again: the recents page is back.
    assert_eq!(state.page_labels(), vec!["🔥 fire".to_string()]);
}

#[test]
fn emoji_menu_arrows_wrap_within_the_page() {
    use crate::server::emoji_picker::EmojiPickerState;
    let mut state = EmojiPickerState::with(emoji_rows(), Vec::new());
    assert_eq!(state.cursor, 0, "the first row starts highlighted");
    state.cursor_down();
    state.cursor_down();
    assert_eq!(state.cursor, 2);
    assert_eq!(
        state.pick(state.cursor).map(|(_, g)| g),
        Some("🐢".into()),
        "Enter will commit exactly the highlighted row"
    );
    // Up past the page's top wraps to the page's last row, same page.
    state.cursor_up();
    state.cursor_up();
    state.cursor_up();
    assert_eq!(state.page, 0);
    assert_eq!(state.cursor, 9);
    assert_eq!(state.pick(9).map(|(_, g)| g), Some("☕".into()));
    // Down past the page's end wraps back to the first row — the arrows
    // never turn a page (< > do).
    state.cursor_down();
    assert_eq!(state.page, 0);
    assert_eq!(state.cursor, 0);
    // Page turns keep the slot but clamp it to a short page.
    state.cursor = 9;
    state.page_down();
    assert_eq!(state.page, 1);
    assert_eq!(state.cursor, 1, "the last page holds two rows");
    state.page_up();
    assert_eq!(state.page, 0);
    assert_eq!(state.cursor, 1);
}

#[test]
fn emoji_menu_keys_map_onto_actions() {
    use crate::server::emoji_picker::{EmojiKey, EmojiPickerState};
    let state = EmojiPickerState::with(emoji_rows(), Vec::new());
    let map = |kv| state.on_key(kv);
    assert_eq!(map(0x31), EmojiKey::Select(0), "'1' picks the first");
    assert_eq!(map(0x39), EmojiKey::Select(8));
    assert_eq!(map(0x30), EmojiKey::Select(9), "'0' picks the tenth");
    assert_eq!(map(0xffb1), EmojiKey::Select(0), "KP_1 picks the first");
    assert_eq!(map(0xffb0), EmojiKey::Select(9), "KP_0 picks the tenth");
    assert_eq!(
        map(65293),
        EmojiKey::Select(state.cursor),
        "Enter picks the highlighted row"
    );
    assert_eq!(map(65421), EmojiKey::Select(state.cursor), "KP_Enter too");
    assert_eq!(map(65307), EmojiKey::Cancel);
    assert_eq!(map(65288), EmojiKey::Backspace);
    assert_eq!(map(65361), EmojiKey::PageLeft, "Left turns the page back");
    assert_eq!(map(65363), EmojiKey::PageRight, "Right turns the page");
    assert_eq!(map(65362), EmojiKey::CursorUp, "Up moves the highlight");
    assert_eq!(map(65364), EmojiKey::CursorDown, "Down moves the highlight");
    assert_eq!(map(65365), EmojiKey::PageUp);
    assert_eq!(map(65366), EmojiKey::PageDown);
    assert_eq!(map(0x61), EmojiKey::Query('a'), "letters search");
    assert_eq!(map(0x20), EmojiKey::Query(' '), "space searches");
    assert_eq!(map(0x5f), EmojiKey::Query('_'), "underscore searches");
    assert_eq!(map(0x3b), EmojiKey::Ignore, "punctuation closes");
    assert_eq!(map(0xff51), EmojiKey::PageLeft, "arrows navigate now");
}

/// The auxiliary hint line under the emoji popup follows the engine
/// language — the owner found it Vietnamese after switching to English.
#[test]
fn emoji_menu_auxiliary_follows_the_language() {
    use crate::server::emoji_picker::EmojiPickerState;
    let mut en = EmojiPickerState::with_lang(emoji_rows(), Vec::new(), true);
    assert!(
        en.auxiliary().contains("type to search"),
        "{}",
        en.auxiliary()
    );
    for c in "lua".chars() {
        en.query.push(c);
    }
    assert!(en.auxiliary().contains("results"), "{}", en.auxiliary());
    let vi = EmojiPickerState::with(emoji_rows(), Vec::new());
    assert!(vi.auxiliary().contains("gõ để tìm"), "{}", vi.auxiliary());
}

/// The panel refreshes when the config file changes, on the engine's own
/// loop pass — no key event or IBus restart needed (a GUI toggle reaches
/// the panel within a second). GNOME applies only per-item UpdateProperty
/// mid-session; a full RegisterProperties re-register is ignored there.
#[test]
fn a_reload_pushes_only_the_properties_a_change_touched() {
    let updates = |out: &[Message]| {
        out.iter()
            .filter(|m| m.member().map(|m| m.to_string()).as_deref() == Some("UpdateProperty"))
            .count()
    };
    let mut last: Vec<ibus_prop::Prop> = Vec::new();
    let mut first = Vec::new();
    crate::server::prop::update_all_properties(&Config::default(), &mut last, &mut first);
    assert!(
        updates(&first) >= 5,
        "the first push sends the whole list: {}",
        updates(&first)
    );

    // A knob no menu shows must not make the panel walk its items at all.
    let mut knob = Config::default();
    knob.backspace_interval_ms += 5;
    let mut out = Vec::new();
    crate::server::prop::update_all_properties(&knob, &mut last, &mut out);
    assert_eq!(
        updates(&out),
        0,
        "a knob change pushed {} items",
        updates(&out)
    );

    // One toggle is the item plus its containing folder, not the whole list.
    let mut toggle = knob.clone();
    toggle.abbreviations = !toggle.abbreviations;
    let mut out = Vec::new();
    crate::server::prop::update_all_properties(&toggle, &mut last, &mut out);
    assert!(
        updates(&out) <= 2 && updates(&out) >= 1,
        "a toggle change pushed {} of {} items",
        updates(&out),
        updates(&first)
    );
}

#[test]
fn config_reload_refreshes_the_panel_without_a_key_event() {
    let config_path = Config::path().expect("a config path");
    // The scenario watches a file change: a missing file is written, not
    // skipped — the fenced config dir starts empty on a fresh machine.
    if !config_path.exists() {
        Config::default().save().expect("a config.toml to watch");
    }
    // maybe_reload_config flips the process-wide debug-log state (it
    // mirrors the config): hold the same guard the log-asserting tests
    // hold, or a parallel test's log capture gets clobbered mid-flight.
    let _guard = crate::debug_log::test_guard();
    let engine: SharedEngine = Arc::new(Mutex::new(Engine::new(Method::Telex, Mode::Preedit)));
    lock_engine(&engine).set_capabilities(1);
    let mut handler = EngineHandler {
        engine: Arc::clone(&engine),
        injection: Injection::new(),
        // A stale clock: maybe_reload_config gets past its 1s gate.
        last_config_check: Instant::now() - Duration::from_secs(2),
        // Older than the real file's mtime: the first pass sees a change.
        last_config_mtime: Some(SystemTime::UNIX_EPOCH),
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
    let mut out = Vec::new();
    handler.maybe_reload_config(&mut out);
    let members: Vec<String> = out
        .iter()
        .map(|m| m.member().map(|m| m.to_string()).unwrap_or_default())
        .collect();
    // String::as_str via UFCS: `m.as_str()` with m: &&String resolves to
    // dbus's RefArg::as_str (impl for &T, returns Option<&str>) before the
    // autoderef chain reaches the inherent method — RefArg is in scope here.
    let updates = members
        .iter()
        .filter(|m| String::as_str(m) == "UpdateProperty")
        .count();
    assert!(
        updates >= 5,
        "the panel gets per-item UpdateProperty on the loop pass: {members:?}"
    );
    assert!(
        !members
            .iter()
            .any(|m| String::as_str(m) == "RegisterProperties"),
        "a mid-session re-register is ignored by GNOME — per-item updates only: {members:?}"
    );
}

#[test]
fn self_heal_picks_uinput_up_mid_session() {
    // The Task 3 ruling's binding deliverable at the wiring level: a
    // keystroke must retry the Uinput denial and re-select through the
    // holder — the old static probe's mid-session ACL pickup, restored.
    // The real constructor runs, so skip on uinput-less machines like the
    // device probe test does.
    if !crate::uinput::Uinput::available() {
        return;
    }
    let mut engine = Engine::new(Method::Telex, Mode::Preedit);
    engine.set_uinput_available(false);
    let mut injection = Injection::new();
    // Everything denied, nothing held: the shape left by an environment
    // where every constructor failed once.
    injection.select_with(&[Kind::Uinput], &|_: Kind| None);
    let mut out = Vec::new();
    assert!(super::process_key(
        &mut engine,
        &mut injection,
        &mut BurstWatch::default(),
        &mut BurstBuffer::default(),
        KeyEvent {
            keyval: 0x61,
            keycode: 0,
            state: 0,
        },
        &mut out,
        None
    ));
    assert_eq!(injection.current(), Some(Kind::Uinput));
    assert!(engine.uinput_available());
}

#[test]
fn flow_fallback_re_requests_the_backend_on_later_words() {
    // The paced re-request walks the real constructor table, so the story
    // only completes where a constructor can answer — the same skip the
    // self-heal test uses. The flag is raised at the engine level and the
    // arm is driven directly: inside process_key the top self-heal would
    // heal the real device before any word could resolve downgraded.
    if !crate::uinput::Uinput::available() {
        return;
    }
    let _guard = crate::debug_log::test_guard();
    let mut engine = Engine::new(Method::Telex, Mode::Flow);
    engine.set_client(Some("gtk4-im:test".into()));
    engine.set_capabilities(1); // CAP_PREEDIT_TEXT
    engine.set_uinput_available(false);
    let mut injection = Injection::new();
    // Word 1 starts with no backend: the walk downgrades Flow to the
    // forwarded transport and raises the flag the re-request reads.
    let _ = engine.process_char('v');
    assert!(engine.flow_needs_backend(), "word 1 resolved downgraded");
    // A later Flow word re-requests the backend; the flags follow the
    // holder's answer whichever kind the environment offers.
    flow_fallback_re_request(&mut engine, &mut injection);
    assert!(
        injection.current().is_some(),
        "the re-request built a backend"
    );
    assert!(
        engine.uinput_available(),
        "flags refreshed from the holder's answer"
    );
    assert_eq!(
        engine.injection_relay_safe(),
        matches!(
            injection.current(),
            Some(Kind::Libei | Kind::WlrVirtualKeyboard)
        ),
        "relay-safe must track the built kind"
    );
    // The arm must not clear the flag itself: the word in flight rides its
    // locked downgrade until the next resolution.
    assert!(engine.flow_needs_backend());
    let _ = engine.process_char(' ');
    let _ = engine.process_char('n');
    assert!(
        !engine.flow_needs_backend(),
        "the next word resolves through the walk with the backend"
    );
}

#[test]
fn preferred_kind_maps_the_config_variants() {
    let mut c = crate::config::Config::default();
    assert_eq!(preferred_kind(&c), None, "auto is the environment matrix");
    for (value, want) in [
        (
            crate::config::PreferredBackendConfig::Uinput,
            Some(Kind::Uinput),
        ),
        (
            crate::config::PreferredBackendConfig::XTest,
            Some(Kind::XTest),
        ),
        (
            crate::config::PreferredBackendConfig::WlrVirtualKeyboard,
            Some(Kind::WlrVirtualKeyboard),
        ),
        (
            crate::config::PreferredBackendConfig::Libei,
            Some(Kind::Libei),
        ),
    ] {
        c.preferred_backend = value;
        assert_eq!(preferred_kind(&c), want);
    }
}

#[test]
fn backend_selection_log_names_the_role() {
    assert_eq!(
        backend_selection_log(Some(Kind::Uinput), None),
        "ctx backend=uinput pref=none why=matrix"
    );
    assert_eq!(
        backend_selection_log(Some(Kind::XTest), Some(Kind::XTest)),
        "ctx backend=xtest pref=xtest why=preferred"
    );
    assert_eq!(
        backend_selection_log(Some(Kind::Uinput), Some(Kind::XTest)),
        "ctx backend=uinput pref=xtest why=denied"
    );
    assert_eq!(
        backend_selection_log(None, Some(Kind::XTest)),
        "ctx backend=none pref=xtest why=denied"
    );
}

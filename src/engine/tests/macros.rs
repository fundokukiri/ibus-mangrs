// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Macros: expansion, word macros and the backspace over an expansion.

use super::*;

/// Replay one script on a stand-in screen: Flow's parked batch flushes after
/// every key, so the screen matches a slow typist's app, and `\u{8}` is the
/// user's Backspace.
fn replay_screen(actions: &[Action], buf: &mut Vec<char>, preedit: &mut String, step: char) {
    let forwarded = actions.contains(&Action::Forward);
    for a in actions {
        match a {
            Action::DeleteBefore(n)
            | Action::ForwardBackspaces(n)
            | Action::InjectBackspaces(n) => buf.truncate(buf.len().saturating_sub(*n as usize)),
            Action::DeleteSurrounding { offset, n } => {
                let start = ((buf.len() as i64 + *offset as i64).max(0) as usize).min(buf.len());
                let end = (start + *n as usize).min(buf.len());
                buf.drain(start..end);
            }
            Action::Commit(t) | Action::CommitNow(t) => buf.extend(t.chars()),
            Action::UpdatePreedit { text, .. } => *preedit = text.clone(),
            Action::HidePreedit => preedit.clear(),
            _ => {}
        }
    }
    if forwarded {
        if step == '\u{8}' {
            buf.pop();
        } else {
            buf.push(step);
        }
    }
}

fn screen_with(mode: Mode, entries: &[(&str, &str)], script: &str) -> String {
    let mut e = engine(mode, Config::default());
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    e.set_uinput_available(true);
    e.macros
        .set_entries(entries.iter().map(|(k, v)| (k.to_string(), v.to_string())));
    let mut buf: Vec<char> = Vec::new();
    let mut preedit = String::new();
    e.set_surrounding(String::new(), 0);
    for step in script.chars() {
        let actions = if step == '\u{8}' {
            let actions = e.backspace().unwrap_or_else(|| vec![Action::Forward]);
            // The user lets the key up straight away; a revert waiting for
            // the release lands on the next tick.
            e.note_backspace_released();
            actions
        } else {
            e.process_char(step)
        };
        replay_screen(&actions, &mut buf, &mut preedit, step);
        let flushed = flush_per_key(&mut e);
        replay_screen(&flushed, &mut buf, &mut preedit, '\0');
        let text: String = buf.iter().collect();
        e.set_surrounding(text, buf.len() as u32);
    }
    format!("{}{preedit}", buf.into_iter().collect::<String>())
}

fn screen_off(entries: &[(&str, &str)], script: &str) -> String {
    let mut e = engine(
        Mode::Off,
        Config {
            macro_in_off_mode: true,
            ..Config::default()
        },
    );
    e.set_enabled(false);
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    e.macros
        .set_entries(entries.iter().map(|(k, v)| (k.to_string(), v.to_string())));
    let mut buf: Vec<char> = Vec::new();
    let mut preedit = String::new();
    e.set_surrounding(String::new(), 0);
    for step in script.chars() {
        let actions = if step == '\u{8}' {
            e.backspace().unwrap_or_else(|| vec![Action::Forward])
        } else {
            e.process_char(step)
        };
        replay_screen(&actions, &mut buf, &mut preedit, step);
        let text: String = buf.iter().collect();
        e.set_surrounding(text, buf.len() as u32);
    }
    buf.into_iter().collect()
}

#[test]
fn a_shorthand_lands_on_its_last_key_in_off_mode() {
    for (entries, keys, want) in [
        (&[("tks", "thanks")][..], "tks", "thanks"),
        (&[("tks", "thanks")][..], "tks\u{8}", "tk"),
        (&[("tks", "thanks")][..], "tks\u{8}s", "thanks"),
        (&[("tk", "thank"), ("tks", "thanks")][..], "tk ", "thank "),
    ] {
        assert_eq!(screen_off(entries, keys), want, "{keys:?}");
    }
}

#[test]
fn a_shorthand_lands_on_its_last_key() {
    for mode in INLINE_MODES {
        for (entries, keys, want) in [
            (&[("tks", "thanks")][..], "tks", "thanks"),
            (&[("tks", "thanks")][..], "tks ", "thanks "),
            (&[("cofee", "coffee")][..], "coffee ", "coffee "),
        ] {
            assert_eq!(
                screen_with(mode, entries, keys),
                want,
                "{keys:?} in {mode:?}"
            );
        }
    }
}

#[test]
fn a_key_that_starts_a_longer_shorthand_waits() {
    for mode in INLINE_MODES {
        for (keys, want) in [("tk", "tk"), ("tk ", "thank "), ("tks", "thanks")] {
            assert_eq!(
                screen_with(mode, &[("tk", "thank"), ("tks", "thanks")], keys),
                want,
                "{keys:?} in {mode:?}"
            );
        }
    }
}

#[test]
fn backspace_after_an_instant_expansion_returns_the_raw_prefix() {
    for mode in INLINE_MODES {
        for (keys, want) in [
            ("tks\u{8}", "tk"),
            ("tks\u{8}s", "thanks"),
            // A space closes the word: the Backspace then deletes the space.
            ("tks \u{8}", "thanks"),
            // Twice removes the restored key too.
            ("tks\u{8}\u{8}", "t"),
        ] {
            assert_eq!(
                screen_with(mode, &[("tks", "thanks")], keys),
                want,
                "{keys:?} in {mode:?}"
            );
        }
    }
}

#[test]
fn a_restored_prefix_shows_the_typed_keys_and_keeps_typing() {
    for mode in INLINE_MODES {
        for (entries, keys, want) in [
            // The keys `cofe` read as `cofe`, not the composed `còe`.
            (&[("cofee", "coffee")][..], "cofee\u{8}", "cofe"),
            (&[("cofee", "coffee")][..], "cofee\u{8}e", "coffee"),
            // Clearing the restored word and typing the key again works.
            (
                &[("cofee", "coffee")][..],
                "cofee\u{8}\u{8}\u{8}\u{8}\u{8}cofee",
                "coffee",
            ),
            (&[("sdt", "số điện thoại")][..], "sdt\u{8}", "sd"),
            (
                &[("sdt", "số điện thoại")][..],
                "sdt\u{8}t",
                "số điện thoại",
            ),
        ] {
            assert_eq!(
                screen_with(mode, entries, keys),
                want,
                "{keys:?} in {mode:?}"
            );
        }
    }
}

#[test]
fn a_backspace_revert_waits_for_the_release_when_deletes_are_injected() {
    for mode in [Mode::Flow, Mode::Surrounding] {
        let rule_mode = match mode {
            Mode::Flow => ModeConfig::Flow,
            _ => ModeConfig::Surrounding,
        };
        // Google Docs in Chrome: the report is the hidden textarea's `_`, so
        // the deletes are injected Backspace presses.
        let mut e = engine(
            mode,
            Config {
                app_rules: vec![crate::config::AppRule {
                    pattern: "google-chrome".into(),
                    mode: rule_mode,
                }],
                ..Config::default()
            },
        );
        e.set_client(Some("gnome-shell".into()));
        e.set_app_name(Some("wayland:google-chrome".into()));
        e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
        e.set_uinput_available(true);
        e.set_surrounding("_".into(), 1);
        e.macros
            .set_entries([("tks".to_string(), "thanks".to_string())].into_iter());
        for c in "tks".chars() {
            let _ = e.process_char(c);
            let _ = flush_per_key(&mut e);
        }
        let during = e.backspace().unwrap_or_default();
        assert!(
            during.is_empty(),
            "{mode:?}: nothing is injected while the key is down: {during:?}"
        );
        let still_down = e.tick();
        assert!(still_down.is_empty(), "{mode:?}: {still_down:?}");
        e.note_backspace_released();
        let after = e.tick();
        if mode == Mode::Flow {
            assert!(
                after
                    .iter()
                    .any(|a| matches!(a, Action::InjectBackspaces(5))),
                "the revert is injected after the release: {after:?}"
            );
            let flushed = flush_per_key(&mut e);
            assert!(
                flushed
                    .iter()
                    .any(|a| matches!(a, Action::CommitNow(t) if t == "k")),
                "{flushed:?}"
            );
        } else {
            assert!(
                after.iter().any(|a| matches!(a, Action::DeleteBefore(6))),
                "the revert is emitted after the release: {after:?}"
            );
            assert!(
                after
                    .iter()
                    .any(|a| matches!(a, Action::Commit(t) if t == "tk")),
                "{after:?}"
            );
        }
    }
}

#[test]
fn a_key_before_the_release_lands_the_revert_first() {
    let mut e = engine(
        Mode::Flow,
        Config {
            app_rules: vec![crate::config::AppRule {
                pattern: "google-chrome".into(),
                mode: ModeConfig::Flow,
            }],
            ..Config::default()
        },
    );
    e.set_client(Some("gnome-shell".into()));
    e.set_app_name(Some("wayland:google-chrome".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    e.set_uinput_available(true);
    e.set_surrounding("_".into(), 1);
    e.macros
        .set_entries([("tks".to_string(), "thanks".to_string())].into_iter());
    for c in "tks".chars() {
        let _ = e.process_char(c);
        let _ = flush_per_key(&mut e);
    }
    assert!(e.backspace().unwrap_or_default().is_empty());
    // The next key arrives before the Backspace release.
    let _ = e.process_char('x');
    let _ = flush_per_key(&mut e);
    assert_eq!(e.tail, "tkx", "the key continued the restored word");
}

#[test]
fn surrounding_restores_an_undone_mark_on_docs_after_the_release() {
    // On Google Docs (key_delete_only) a plain Backspace is forwarded as the
    // app's own key. A Backspace with a mark to restore («Xoá & hoàn dấu»)
    // has to rewrite the word, and the injected deletes cannot run during the
    // press, so it waits for the release.
    let mut e = engine(
        Mode::Surrounding,
        Config {
            backspace_tone: BackspaceToneConfig::WholeCharRestore,
            backspace_tone_follow_style: true,
            app_rules: vec![crate::config::AppRule {
                pattern: "google-chrome".into(),
                mode: ModeConfig::Surrounding,
            }],
            ..Config::default()
        },
    );
    e.set_client(Some("gnome-shell".into()));
    e.set_app_name(Some("wayland:google-chrome".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    e.set_uinput_available(true);
    e.set_surrounding("_".into(), 1);
    let mut buf: Vec<char> = Vec::new();
    let mut preedit = String::new();
    for c in "tungff".chars() {
        let actions = e.process_char(c);
        replay_screen(&actions, &mut buf, &mut preedit, c);
        e.set_surrounding("_".into(), 1);
    }
    assert_eq!(buf.iter().collect::<String>(), "tungf");
    let during = e.backspace().unwrap_or_default();
    assert!(
        during.is_empty(),
        "the mark-restoring rewrite waits for the release: {during:?}"
    );
    e.note_backspace_released();
    let after = e.tick();
    assert!(
        after.iter().any(|a| matches!(a, Action::DeleteBefore(_))),
        "the rewrite erases the raw word: {after:?}"
    );
    assert!(
        after
            .iter()
            .any(|a| matches!(a, Action::Commit(t) if t == "tùng")),
        "the rewrite restores the mark: {after:?}"
    );
    replay_screen(&after, &mut buf, &mut preedit, '\0');
    assert_eq!(buf.iter().collect::<String>(), "tùng");
}

#[test]
fn a_shrinking_report_window_does_not_claim_the_client_swallows_deletes() {
    let mut e = engine(Mode::Flow, Config::default());
    e.set_client(Some("gnome-shell".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    e.set_uinput_available(true);
    e.macros
        .set_entries([("sdt".to_string(), "số điện thoại".to_string())].into_iter());
    let mut doc = String::from("ra coffee \n\n");
    e.set_surrounding(doc.clone(), doc.chars().count() as u32);
    for c in "sdt".chars() {
        let _ = e.process_char(c);
        let _ = flush_per_key(&mut e);
        doc = format!(
            "ra coffee \n\n{}",
            e.tail.trim_start_matches("ra coffee \n\n")
        );
        let cursor = doc.chars().count() as u32;
        e.set_surrounding(doc.clone(), cursor);
    }
    // The app reports the current line only: 13 characters, cursor at its end.
    e.set_surrounding("số điện thoại".into(), 13);
    let _ = e.backspace().unwrap_or_default();
    e.note_backspace_released();
    let actions = e.tick();
    assert!(
        actions.iter().any(|a| matches!(a, Action::DeleteBefore(_))),
        "the protocol delete is still the route: {actions:?}"
    );
    // The report after the rewrite carries the whole document again: 14
    // characters ending in our word. It must read as a landed delete.
    e.set_surrounding("ra coffee \n\nsd".into(), 14);
    e.set_surrounding("ra coffee \n\nsd".into(), 14);
    assert!(!e.delete_dropped(), "the client did not swallow the delete");
    // The restored word continues: the last key again lands the shorthand
    // through the protocol delete, not an injected burst.
    let actions = e.process_char('t');
    assert!(
        actions.iter().any(|a| matches!(a, Action::DeleteBefore(1))),
        "a protocol delete, not an injected burst: {actions:?}"
    );
}

#[test]
fn macro_expands_on_word_end() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config {
        time_format: "%H".into(),
        ..Config::default()
    });
    // Inject a macro by writing through the same path apply_config reads.
    // (Macros::load reads the user file, so expand through a test hook:
    // use the public expand path with a fake table.)
    e.macros
        .set_entries([("gs".to_string(), "giờ sáng".to_string())].into_iter());
    assert_eq!(type_replay(&mut e, "gs "), "giờ sáng ");
}

#[test]
fn macro_key_matches_the_word_as_shown() {
    // A doubled tone key drops its key (`coffee` shows `cofee`), so the
    // shorthand keyed on what the user sees must still fire.
    for mode in INLINE_MODES {
        let mut e = engine(mode, Config::default());
        e.macros
            .set_entries([("cofee".to_string(), "coffee".to_string())].into_iter());
        assert_eq!(type_replay(&mut e, "coffee "), "coffee ", "{mode:?}");
    }
}

#[test]
fn macro_can_be_disabled() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config {
        macro_enabled: false,
        ..Config::default()
    });
    e.macros
        .set_entries([("gs".to_string(), "giờ sáng".to_string())].into_iter());
    assert_eq!(type_replay(&mut e, "gs "), "gs ");
}

#[test]
fn macro_on_valid_word_is_opt_in() {
    // Default: a shorthand keyed like a real word ("cam") never expands —
    // the word itself wins, in every core mode.
    for mode in [Mode::Preedit, Mode::Surrounding] {
        let mut e = engine(mode, Config::default());
        e.macros
            .set_entries([("cam".to_string(), "cảm ơn".to_string())].into_iter());
        assert_eq!(type_replay(&mut e, "cam "), "cam ", "{mode:?}");
    }
    // Opt in (`macro_expand_valid_words`): the same key expands, with the
    // experimental gate closed — it is a normal setting now.
    for mode in [Mode::Preedit, Mode::Surrounding] {
        let mut e = engine(
            mode,
            Config {
                experimental_features: false,
                macro_expand_valid_words: true,
                ..Config::default()
            },
        );
        e.macros
            .set_entries([("cam".to_string(), "cảm ơn".to_string())].into_iter());
        assert_eq!(type_replay(&mut e, "cam "), "cảm ơn ", "{mode:?}");
    }
}

#[test]
fn the_experimental_gate_leaves_the_shorthand_switch_alone() {
    // The shorthand priority left the gate: with the gate closed its saved
    // switch still expands, and the parked-echo wait stays its own setting.
    let mut e = engine(
        Mode::Surrounding,
        Config {
            experimental_features: false,
            macro_expand_valid_words: true,
            echo_stale_enabled: true,
            echo_stale_ms: 400,
            ..Config::default()
        },
    );
    e.macros
        .set_entries([("cam".to_string(), "cảm ơn".to_string())].into_iter());
    assert_eq!(type_replay(&mut e, "cam "), "cảm ơn ");
    assert_eq!(e.echo_stale(), Duration::from_millis(400), "the saved wait");
    assert!(e.macro_expand_valid_words);
    assert_eq!(type_replay(&mut e, "`vieejt` "), "`việt` ", "composition");
}

#[test]
fn echo_stale_window_is_flag_gated() {
    // Default: the built-in 150 ms, whatever a hand edit put in the value.
    let e = engine(Mode::Surrounding, Config::default());
    assert_eq!(e.echo_stale(), Duration::from_millis(150));
    let e = engine(
        Mode::Surrounding,
        Config {
            echo_stale_enabled: false,
            echo_stale_ms: 400,
            ..Config::default()
        },
    );
    assert_eq!(
        e.echo_stale(),
        Duration::from_millis(150),
        "the switch off must ignore the stored value"
    );
    // Switch on: the custom window applies.
    let e = engine(
        Mode::Surrounding,
        Config {
            experimental_features: true,
            echo_stale_enabled: true,
            echo_stale_ms: 400,
            ..Config::default()
        },
    );
    assert_eq!(e.echo_stale(), Duration::from_millis(400));
}

#[test]
fn idle_commit_commits_a_paused_preedit_word() {
    let mut e = engine(
        Mode::Preedit,
        Config {
            experimental_features: true,
            idle_commit_enabled: true,
            idle_commit_ms: 700,
            ..Config::default()
        },
    );
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    for c in "viet".chars() {
        e.process_char(c);
    }
    // Backdate the clock: the pause is far past the configured window.
    e.last_key_at = Some(Instant::now() - Duration::from_millis(2000));
    let actions = e.tick();
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::Commit(t) if t == "viet")),
        "the tick must commit the paused word: {actions:?}"
    );
    // The client reports the buffer holding the committed word — the proof
    // the re-entry delete needs before it may erase it again.
    e.set_surrounding("viet".into(), 4);
    // Re-entry: the next word character un-commits (the committed word is
    // 4 chars) and restores the composition as preedit.
    let actions = e.process_char('n');
    assert!(
        actions.iter().any(|a| matches!(a, Action::DeleteBefore(4))),
        "the committed word must be erased back: {actions:?}"
    );
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::UpdatePreedit { .. })),
        "the word must live again as preedit: {actions:?}"
    );
}

#[test]
fn idle_commit_reentry_replays_the_raw_keys() {
    // The tick must store the raw keys for re-entry while the wrapper still
    // holds them: reset() clears them, so a raw read after it saves an empty
    // string and the re-entry deletes the committed word without ever
    // putting it back into the composition (the word was lost).
    let mut e = engine(
        Mode::Preedit,
        Config {
            experimental_features: true,
            idle_commit_enabled: true,
            idle_commit_ms: 700,
            ..Config::default()
        },
    );
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    for c in "viet".chars() {
        e.process_char(c);
    }
    e.last_key_at = Some(Instant::now() - Duration::from_secs(2));
    let actions = e.tick();
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::Commit(t) if t == "viet")),
        "the tick must commit the paused word: {actions:?}"
    );
    e.set_surrounding("viet".into(), 4);
    let actions = e.process_char('n');
    assert!(
        actions.iter().any(|a| matches!(a, Action::DeleteBefore(4))),
        "the committed word must be erased back: {actions:?}"
    );
    // The word continues as if the pause never happened: the composition
    // holds the raw keys again (viet plus the new n), so the preedit shows
    // the whole word, not the fresh key alone.
    assert_eq!(
        e.wrapper.raw(),
        "vietn",
        "re-entry must replay the raw keys"
    );
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::UpdatePreedit { text, .. } if text == "vietn")),
        "the preedit must show the continued word: {actions:?}"
    );
}

#[test]
fn idle_commit_disabled_by_default_and_terminators_reset_reentry() {
    // Off (the default): the tick never commits.
    let mut e = engine(Mode::Preedit, Config::default());
    for c in "viet".chars() {
        e.process_char(c);
    }
    e.last_key_at = Some(Instant::now() - Duration::from_secs(5));
    assert!(
        e.tick().is_empty(),
        "the default must leave the word pending"
    );
    // A terminator after an idle commit starts a fresh word instead of
    // re-entering the committed one.
    let mut e = engine(
        Mode::Preedit,
        Config {
            experimental_features: true,
            idle_commit_enabled: true,
            idle_commit_ms: 700,
            ..Config::default()
        },
    );
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    for c in "viet".chars() {
        e.process_char(c);
    }
    e.last_key_at = Some(Instant::now() - Duration::from_secs(2));
    let actions = e.tick();
    assert!(actions.iter().any(|a| matches!(a, Action::Commit(_))));
    let actions = e.process_char(' ');
    assert!(
        !actions.iter().any(|a| matches!(a, Action::DeleteBefore(_))),
        "a terminator must not un-commit: {actions:?}"
    );
    // A report that never saw the committed word (stale, 1 char): the
    // un-commit delete cannot be proven in range, so no re-entry.
    e.set_surrounding("v".into(), 1);
    e.idle_committed = Some(("viet".into(), "viet".into(), false));
    let actions = e.process_char('n');
    assert!(
        !actions.iter().any(|a| matches!(a, Action::DeleteBefore(_))),
        "a stale report must keep the commit final: {actions:?}"
    );
}

#[test]
fn macro_rewrite_never_deletes_past_the_text() {
    // `ttlt` → "Tôi tên là Tùng": the expansion used to stay in `tail`
    // after the word ended, so backspacing part of it and typing the key
    // again made the next word end ask the client to delete more
    // characters than it held — mutter aborts on that ("before >= start")
    // and the desktop hangs until a hard reset.
    for mode in [Mode::Preedit, Mode::Surrounding] {
        let mut e = engine(mode, Config::default());
        e.macros
            .set_entries([("ttlt".to_string(), "Tôi tên là Tùng".to_string())].into_iter());
        let (text, out_of_range) = type_replay_backspaces(&mut e, "ttlt \u{8}\u{8}ttlt ");
        assert!(!out_of_range, "{mode:?}: delete past the text that exists");
        assert_eq!(text, "Tôi tên là TùnTôi tên là Tùng ", "{mode:?}");
    }
}

#[test]
fn protocol_delete_is_clamped_to_the_last_report() {
    // Hard rule: a protocol delete may never reach past what the last
    // SetSurroundingText says exists, whatever the engine believes.
    let mut e = engine(Mode::Surrounding, Config::default());
    e.macros
        .set_entries([("ttlt".to_string(), "Tôi tên là Tùng".to_string())].into_iter());
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    // A real client reports at focus-in, before the first key: the word
    // resolves through the walk's protocol-delete row, whose delete the
    // clamp below guards.
    e.set_surrounding(String::new(), 0);
    for c in "ttl".chars() {
        e.process_char(c);
    }
    // The client only reports two characters before the caret when the last
    // key completes the shorthand and its rewrite fires.
    e.set_surrounding("tt".into(), 2);
    let actions = e.process_char('t');
    let deletes: Vec<u32> = actions
        .iter()
        .filter_map(|a| match a {
            Action::DeleteBefore(n) => Some(*n),
            _ => None,
        })
        .collect();
    assert_eq!(deletes, vec![2], "{actions:?}");
}

#[test]
fn macro_in_off_mode() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config {
        macro_in_off_mode: true,
        ..Config::default()
    });
    e.macros
        .set_entries([("ddq".to_string(), "đại đội".to_string())].into_iter());
    e.set_enabled(false);
    assert_eq!(type_replay(&mut e, "ddq "), "đại đội ");
    // English letters still pass through when not a macro.
    assert_eq!(type_replay(&mut e, "ab "), "ab ");
}

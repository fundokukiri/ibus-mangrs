// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Delete transports: reports, forwarded keys, stale echoes, undo marks, VIQR and MS bracket presets.

use super::*;

#[test]
fn capability_flip_does_not_change_delete_transport() {
    // Regression for the "xin chaà" session: the daemon re-sends caps
    // WITHOUT the surrounding bit on quick refocus (0b1001 in the logs)
    // while the ST reports keep flowing. The report — not the bit —
    // proves mutter has the buffer, so the rewrite stays on the protocol
    // delete; treating the bit as authoritative routed every rewrite to
    // injection, whose backspaces never arrive on a relay.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_client(Some("gnome-shell".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    // In the real session the report channel works from the first key on.
    e.set_surrounding(String::new(), 0);
    for c in "tun".chars() {
        e.process_char(c);
    }
    e.set_surrounding("tun".into(), 3);
    // The flip seen in the logs: same context, caps now without the bit.
    e.set_capabilities(CAP_PREEDIT_TEXT);
    e.set_surrounding("tung".into(), 4);
    assert!(e.surrounding_data_ok(), "a report makes the transport safe");
    let actions = e.process_char('f');
    assert!(
        actions.iter().any(|a| matches!(a, Action::DeleteBefore(2))),
        "protocol delete stays: {actions:?}"
    );
}

#[test]
fn stale_pending_without_deferred_unsticks_backspace() {
    // A bare injection (Backspace while composing) leaves pending echoes
    // even with nothing deferred; without the stale drop every later
    // real Backspace would be eaten as an echo forever.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.add_injected(1);
    assert!(e.pending_echoes());
    assert!(e.take_stale_injection(Duration::ZERO));
    assert!(!e.pending_echoes());
    assert!(
        !e.take_injected_echo(),
        "the real Backspace is no longer eaten"
    );
}

#[test]
fn digits_terminate_the_word_and_are_forwarded() {
    // Regression: bamboo clears its whole composition when a digit
    // arrives in Telex — the engine replayed that as "delete everything"
    // and the user's characters vanished when typing numbers.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_client(Some("gtk4-im:test".into()));
    assert_eq!(type_replay(&mut e, "abc123"), "abc123");
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    e.set_client(Some("gtk4-im:test".into()));
    // Preedit: the word commits when the digit ends it, the digit follows.
    assert_eq!(type_replay(&mut e, "x1"), "x1");
    // Vietnamese word + digit.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_client(Some("gtk4-im:test".into()));
    assert_eq!(type_replay(&mut e, "tieeng2"), "tiêng2");
}

#[test]
fn lost_echoes_flush_in_the_main_loop_tick() {
    // A uinput rewrite defers its commit behind 2 injected Backspace
    // echoes; one echo is lost. With no further key arriving, the
    // main-loop tick must flush the deferred commit after the stale
    // window — previously it sat until the next keystroke, leaving the
    // erased word as raw latin for as long as the user paused.
    let mut e = Engine::new(Method::Telex, Mode::Flow);
    e.set_client(Some("gtk4-im:test".into()));
    e.set_uinput_available(true);
    e.defer_commit(2, "tiếng".into());
    e.add_injected(2);
    assert!(e.take_injected_echo(), "first echo arrives");
    let _ = e.note_echo_forwarded();
    // Inside the stale window: nothing to do yet.
    assert!(e.tick().is_empty());
    // The loop must be scheduled to wake for the stale deadline.
    assert!(e.ms_until_tick().is_some());
    // The lost echo goes stale: the tick delivers the commit.
    e.last_inject = Some(Instant::now() - Duration::from_millis(200));
    let actions = e.tick();
    assert_eq!(actions, vec![Action::Commit("tiếng".into())], "{actions:?}");
    assert!(!e.has_deferred() && !e.pending_echoes());
}

#[test]
fn backspace_honors_the_word_mode_lock_across_an_inline_suggestion() {
    // A Surrounding word in flight; the app appends suggestion text after
    // the caret, so effective_mode() now resolves to Preedit. The
    // Backspace must follow the locked mode — a phantom preedit over the
    // per-key-committed text is exactly the mid-word flip the lock
    // exists to prevent.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_client(Some("gnome-shell".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    assert_eq!(type_replay(&mut e, "tie"), "tie");
    e.set_suggestions(true);
    let actions = e.backspace().expect("backspace over the committed word");
    assert!(
        !actions
            .iter()
            .any(|a| matches!(a, Action::UpdatePreedit { .. })),
        "the locked Surrounding word must not turn into a preedit: {actions:?}"
    );
}

#[test]
fn no_report_no_backend_rewrites_through_forward_backspace() {
    // Surrounding without a surrounding report and without uinput: the
    // walk's terminal transport rewrites the word with forwarded Backspace
    // key events instead of leaving the raw keys on screen.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    assert_eq!(
        type_replay_with_reports(&mut e, "tieengs ", false),
        "tiếng "
    );
}

#[test]
fn no_report_no_backend_macro_expands_through_the_forward_transport() {
    // A macro expansion rewrites committed text; the walk's terminal
    // transport supplies the delete, so the expansion lands instead of
    // being held back.
    let mut e = engine(
        Mode::Surrounding,
        Config {
            time_format: "%H".into(),
            ..Config::default()
        },
    );
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    e.macros
        .set_entries([("gs".to_string(), "giờ sáng".to_string())].into_iter());
    assert_eq!(type_replay_with_reports(&mut e, "gs ", false), "giờ sáng ");
}

#[test]
fn no_report_no_backend_backspace_rides_the_forward_transport() {
    // Without a report and without a backend the walk still hands the
    // edit a transport: the forwarded Backspace key event erases the
    // character, like any ForwardBackspace word edit.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    // Pinned off: the shipped default now sends the delete without a report,
    // which is the other arm of this contract.
    e.apply_config(&Config {
        mode: Mode::Surrounding.into(),
        x11_delete_without_report: false,
        ..Config::default()
    });
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    assert_eq!(type_replay_with_reports(&mut e, "ab", false), "ab");
    let actions = e.backspace().expect("backspace over a committed word");
    assert!(
        actions.contains(&Action::ForwardBackspaces(1)),
        "the forwarded transport erases: {actions:?}"
    );
}

#[test]
fn no_report_no_backend_legacy_charset_rewrites_forwarded() {
    // Legacy rewrite deletes the whole tail every key; the walk's
    // terminal transport supplies it, so the VNI output lands exactly
    // like on the protocol path.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    e.set_charset(Charset::Vni);
    assert_eq!(
        type_replay_with_reports(&mut e, "viee", false),
        encode(Charset::Vni, "viê")
    );
}

#[test]
fn no_report_no_backend_rewrites_em_dash_and_double_space() {
    // The walk's terminal transport gives the rewrite features a working
    // delete: `--` becomes an em dash and the double space inserts the
    // period through forwarded Backspaces.
    let mut e = engine(
        Mode::Surrounding,
        Config {
            em_dash: true,
            double_space_period: true,
            ..Config::default()
        },
    );
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    assert_eq!(type_replay_with_reports(&mut e, "a--", false), "a—");
    assert_eq!(type_replay_with_reports(&mut e, "b  ", false), "b. ");
}

#[test]
fn viqr_marks_apply_in_every_display_mode() {
    // The VIQR mark keys are punctuation keys: they must compose instead
    // of ending the word (BUG: they used to be intercepted as word
    // terminators, so VIQR could not type any mark at all).
    for mode in [Mode::Preedit, Mode::Surrounding] {
        let mut e = engine(
            mode,
            Config {
                method: crate::config::MethodConfig::Viqr,
                ..Config::default()
            },
        );
        // Preedit only delivers at the terminator.
        let (keys, want) = match mode {
            Mode::Preedit => ("hoi? ", "hỏi "),
            _ => ("hoi?", "hỏi"),
        };
        assert_eq!(type_replay(&mut e, keys), want, "{mode:?}");
    }
}

#[test]
fn viqr_non_mark_digits_still_terminate_and_stay_literal() {
    // VIQR uses `0` as its only digit mark (remove tone); the other
    // digits end the word and are kept as data.
    let mut e = engine(
        Mode::Surrounding,
        Config {
            method: crate::config::MethodConfig::Viqr,
            ..Config::default()
        },
    );
    assert_eq!(type_replay(&mut e, "to5i"), "to5i");
}

#[test]
fn viqr_punctuation_stays_literal_where_no_mark_applies() {
    // unikey convention: a mark key that cannot transform anything stays
    // literal, and a doubled mark key yields the literal character.
    let mut e = engine(
        Mode::Surrounding,
        Config {
            method: crate::config::MethodConfig::Viqr,
            ..Config::default()
        },
    );
    assert_eq!(type_replay(&mut e, "ok?"), "ok?");
    assert_eq!(type_replay(&mut e, " "), " ");
    assert_eq!(type_replay(&mut e, "hoi.."), "hoi.");
}

#[test]
fn microsoft_brackets_type_horn_in_every_display_mode() {
    // The Microsoft layout types ư/ơ only on the bracket keys; they must
    // reach the engine even with the bracket option off (BUG: the keys
    // used to end the word, so ư/ơ were untypeable on this layout).
    for mode in [Mode::Preedit, Mode::Surrounding] {
        let mut e = engine(
            mode,
            Config {
                method: crate::config::MethodConfig::Microsoft,
                ..Config::default()
            },
        );
        let (keys, want) = match mode {
            Mode::Preedit => ("t[ ", "tư "),
            _ => ("t[", "tư"),
        };
        assert_eq!(type_replay(&mut e, keys), want, "{mode:?}");
    }
}

#[test]
fn undo_mark_then_consonant_stays_raw_tool() {
    // Regression: "tô" + 'o' undoes the mark ("too"), then 'l' made
    // bamboo resurface a hidden extra 'o' ("toool") which replayed into
    // the application. The poisoned composition must never win: the
    // output can never be longer than the raw keystrokes.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_client(Some("gtk4-im:test".into()));
    assert_eq!(type_replay(&mut e, "tool"), "tool");
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_client(Some("gtk4-im:test".into()));
    assert_eq!(type_replay(&mut e, "toool"), "tool");
    // Vietnamese words keep working.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_client(Some("gtk4-im:test".into()));
    assert_eq!(type_replay(&mut e, "xin chaof "), "xin chào ");
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_client(Some("gtk4-im:test".into()));
    assert_eq!(type_replay(&mut e, "tieengs "), "tiếng ");
}

#[test]
fn forward_backspace_resyncs_the_mark_undo_toool() {
    // Regression: "toool" (English) — the third 'o' undoes the
    // circumflex inside bamboo. Without any delete transport the mark
    // keys used to pass through raw while the tracker kept believing the
    // transformed text — a later key then committed garbage ("tooool"
    // with an extra 'o'). The walk's forwarded transport makes the undo
    // rewrites land, so the visible text behaves as "too" + 'l' → "tool"
    // (bamboo's hidden extra 'o' must never resurface), exactly like on
    // the protocol path.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT); // no ST report, no uinput
    let mut buf: Vec<char> = Vec::new();
    let mut all = Vec::new();
    for c in "toool".chars() {
        let actions = e.process_char(c);
        let forwarded = actions.contains(&Action::Forward);
        for a in &actions {
            match a {
                Action::DeleteBefore(n) => buf.truncate(buf.len().saturating_sub(*n as usize)),
                // ForwardBackspace mode: real Backspace key events, same net effect on
                // the buffer as a protocol delete.
                Action::ForwardBackspaces(n) => buf.truncate(buf.len().saturating_sub(*n as usize)),
                Action::Commit(t) => buf.extend(t.chars()),
                _ => {}
            }
        }
        if forwarded {
            buf.push(c);
        }
        all.extend(actions);
    }
    assert!(
        !all.iter().any(|a| matches!(
            a,
            Action::DeleteBefore(_) | Action::DeleteSurrounding { .. }
        )),
        "no protocol delete transport: {all:?}"
    );
    assert!(
        all.iter()
            .any(|a| matches!(a, Action::ForwardBackspaces(_))),
        "the forwarded transport rewrites: {all:?}"
    );
    let text: String = buf.into_iter().collect();
    assert_eq!(
        text, "tool",
        "the forwarded undo must not resurface raw keys"
    );
}

#[test]
fn toool_with_protocol_delete_undoes_the_circumflex() {
    // With a delete transport the Telex mark-undo works: the third 'o'
    // turns "tô" back into "to", and "toool" comes out exactly as typed.
    // "toool" (5 keys — the 3rd 'o' undid the circumflex): the visible
    // text behaves as "too" + 'l' → "tool"; bamboo's hidden extra 'o'
    // must never resurface.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_client(Some("gtk4-im:test".into()));
    assert_eq!(type_replay(&mut e, "toool"), "tool");
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_client(Some("gtk4-im:test".into()));
    assert_eq!(type_replay(&mut e, "too"), "tô");
}

#[test]
fn word_mode_locks_across_config_changes() {
    // Mid-word mode changes (config reload, capability flips) must not
    // toggle preedit under the user's hands; the lock releases at the
    // word boundary.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    let first = e.process_char('t');
    assert!(first.contains(&Action::Commit("t".into())), "{first:?}");
    // Mid-word: switch the configured mode to preedit.
    e.apply_config(&Config {
        mode: ModeConfig::Preedit,
        ..Config::default()
    });
    let mid = e.process_char('u');
    assert!(
        mid.contains(&Action::Commit("u".into())) || mid.contains(&Action::Forward),
        "word stays non-preedit: {mid:?}"
    );
    // Word ends: the next word resolves fresh — preedit now.
    let _ = e.process_char(' ');
    let next = e.process_char('c');
    assert!(
        next.iter()
            .any(|a| matches!(a, Action::UpdatePreedit { .. })),
        "new word uses the new mode: {next:?}"
    );
}

#[test]
fn mutter_relayed_clients_skip_repair_deletes_but_rewrite_normally() {
    // The 02:37 gnome-shell segfault came from a REPAIR delete sent after
    // the application rewrote its own buffer (Chrome omnibox autocomplete)
    // — mutter applies it against a buffer it has not caught up with.
    // Normal rewrite deletes work on this path (whole sessions of correct
    // text in the debug log), so only the repair is suppressed; the drift
    // is accepted instead of risking the compositor.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_client(Some("gnome-shell".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    // A real client reports at focus-in, before the first key: word one
    // resolves through the walk's protocol-delete row.
    e.set_surrounding(String::new(), 0);
    for c in "chan".chars() {
        e.process_char(c);
    }
    e.set_surrounding("chanhdai.com".into(), 12);
    // A normal tone rewrite still uses the protocol delete.
    let actions = e.process_char('s');
    assert!(
        actions.iter().any(|a| matches!(a, Action::DeleteBefore(_))),
        "rewrite deletes stay protocol: {actions:?}"
    );
    // The application rewrote its buffer (autocomplete): the report no
    // longer ends with the tail and the extra part is NOT a swallowed
    // delete we can recognise — the repair must be skipped, never sent.
    e.set_surrounding("chanán".into(), 6);
    let actions = e.process_char('x');
    assert!(
        !actions
            .iter()
            .any(|a| matches!(a, Action::DeleteSurrounding { .. })),
        "no REPAIR delete may reach a mutter-relayed client: {actions:?}"
    );
}

#[test]
fn heuristic_clients_fall_back_to_preedit() {
    // Clients on the engine's FALLBACK_NO_DELETE_SURROUNDING list ignore
    // DeleteSurroundingText; non-preedit would append the rewrite and
    // duplicate the word, so keep it inline instead.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_capabilities(CAP_PREEDIT_TEXT);
    e.set_client(Some("gtk3-im:code".into()));
    let actions = type_str(&mut e, "tieengs");
    assert!(
        !actions.iter().any(|a| matches!(a, Action::DeleteBefore(_))),
        "{actions:?}"
    );
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::UpdatePreedit { text, .. } if text == "tiếng")),
        "{actions:?}"
    );
}

#[test]
fn x11_delete_without_report_is_opt_in() {
    // A direct GTK client that advertises surrounding text but never
    // reports it: raw keystrokes by default, protocol deletes once the
    // switch is on (that is what makes Sublime work, like ibus-bamboo).
    for (enabled, want_delete) in [(false, false), (true, true)] {
        let mut e = engine(
            Mode::Surrounding,
            Config {
                x11_delete_without_report: enabled,
                ..Config::default()
            },
        );
        e.set_client(Some("gtk3-im:sublime_text".into()));
        e.set_capabilities(CAP_SURROUNDING_TEXT);
        let actions = type_raw(&mut e, "tieengs");
        assert_eq!(
            actions.iter().any(|a| matches!(a, Action::DeleteBefore(_))),
            want_delete,
            "switch={enabled}: {actions:?}"
        );
    }
    // A mutter relay still needs a report: the switch must never lift the
    // rule that keeps the compositor alive.
    let mut e = engine(
        Mode::Surrounding,
        Config {
            x11_delete_without_report: true,
            ..Config::default()
        },
    );
    e.set_client(Some("gnome-shell".into()));
    e.set_capabilities(CAP_SURROUNDING_TEXT);
    let actions = type_raw(&mut e, "tieengs");
    assert!(
        !actions.iter().any(|a| matches!(a, Action::DeleteBefore(_))),
        "relay contexts keep the report rule: {actions:?}"
    );
    // Without the surrounding capability there is nothing to delete with.
    let mut e = engine(
        Mode::Surrounding,
        Config {
            x11_delete_without_report: true,
            ..Config::default()
        },
    );
    e.set_client(Some("xim".into()));
    e.set_capabilities(0);
    let actions = type_raw(&mut e, "tieengs");
    assert!(
        !actions.iter().any(|a| matches!(a, Action::DeleteBefore(_))),
        "XIM clients report no capabilities: {actions:?}"
    );
}

#[test]
fn x11_no_report_forward_backspace_takes_the_protocol_delete() {
    // The direct-client opt-in applies to ForwardBackspace too: with no
    // surrounding report, a rewrite on Sublime-style X11 uses the protocol
    // delete instead of forwarded Backspaces, so the commit never races
    // the forwarded key events. The Wayland relay keeps forwarded keys.
    for mode in [Mode::Surrounding, Mode::ForwardBackspace] {
        let mut e = Engine::new(Method::Telex, mode);
        e.apply_config(&Config {
            mode: mode.into(),
            ..Config::default()
        });
        e.set_uinput_available(true);
        e.set_client(Some("x11:Sublime_text".into()));
        e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
        let actions = type_raw(&mut e, "chaof life ");
        assert!(
            actions.iter().any(|a| matches!(a, Action::DeleteBefore(_))),
            "{mode:?} must use the protocol delete: {actions:?}"
        );
        assert!(
            !actions
                .iter()
                .any(|a| matches!(a, Action::ForwardBackspaces(_))),
            "{mode:?} must not forward Backspaces: {actions:?}"
        );
    }
    let mut relay = Engine::new(Method::Telex, Mode::ForwardBackspace);
    relay.apply_config(&Config {
        mode: Mode::ForwardBackspace.into(),
        ..Config::default()
    });
    relay.set_uinput_available(true);
    relay.set_client(Some("gnome-shell".into()));
    relay.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    let actions = type_raw(&mut relay, "chaof");
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::ForwardBackspaces(_))),
        "relay still forwards keys: {actions:?}"
    );
}

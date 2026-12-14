// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
use super::*;
use crate::config::{Config, MethodConfig, ModeConfig, RetoneMode};

/// Feed keystrokes like a real client: it reports capabilities and a
/// SetSurroundingText update after every visible change. The first report
/// lands at focus-in (the server sends RequireSurroundingText there), so
/// the walk's protocol-delete row serves the very first word too.
fn type_str(e: &mut Engine, s: &str) -> Vec<Action> {
    if e.client().is_none() {
        // Engine tests exercise the in-process-IM (non-relayed) path; the
        // relayed path has its own tests.
        e.set_client(Some("gtk4-im:test".into()));
    }
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    e.set_surrounding(String::new(), 0);
    let mut buf: Vec<char> = Vec::new();
    let mut all = Vec::new();
    for c in s.chars() {
        let actions = e.process_char(c);
        for a in &actions {
            match a {
                Action::DeleteBefore(n) => {
                    buf.truncate(buf.len().saturating_sub(*n as usize));
                }
                Action::DeleteSurrounding { offset, n } => {
                    let start = (buf.len() as i64 + *offset as i64).max(0) as usize;
                    let end = (start + *n as usize).min(buf.len());
                    buf.drain(start..end);
                }
                Action::Commit(t) => buf.extend(t.chars()),
                Action::CommitNow(t) => buf.extend(t.chars()),
                _ => {}
            }
        }
        let text: String = buf.iter().collect();
        e.set_surrounding(text, buf.len() as u32);
        all.extend(actions);
    }
    all
}

#[test]
fn surrounding_commits_and_rewrites() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    let actions = type_str(&mut e, "tieengs");
    // Each key is committed as it arrives; the tone key then rewrites the
    // unaccented tail in place.
    assert!(actions.contains(&Action::Commit("e".into())), "{actions:?}");
    assert!(actions
        .iter()
        .any(|a| matches!(a, Action::DeleteBefore(n) if *n > 0)));
    assert!(
        actions.contains(&Action::Commit("ếng".into())),
        "{actions:?}"
    );
    // Replaying the actions against a fake application buffer must
    // reproduce the typed word exactly.
    assert_eq!(replay(&actions), "tiếng");
}

/// Apply actions to a stand-in for the application's text field.
fn replay(actions: &[Action]) -> String {
    let mut buf: Vec<char> = Vec::new();
    for a in actions {
        match a {
            Action::DeleteBefore(n) => buf.truncate(buf.len().saturating_sub(*n as usize)),
            // ForwardBackspace mode: real Backspace key events, same net effect on
            // the buffer as a protocol delete.
            Action::ForwardBackspaces(n) => buf.truncate(buf.len().saturating_sub(*n as usize)),
            // IBus semantics: delete n chars starting at cursor+offset.
            Action::DeleteSurrounding { offset, n } => {
                let start = (buf.len() as i64 + *offset as i64).max(0) as usize;
                let end = (start + *n as usize).min(buf.len());
                buf.drain(start..end);
            }
            Action::Commit(s) => buf.extend(s.chars()),
            _ => {}
        }
    }
    buf.into_iter().collect()
}

/// Engine with a config whose mode matches the constructor argument.
/// `apply_config` would otherwise silently reset the mode to the config's
/// default (preedit), making a Surrounding test exercise preedit.
fn engine(mode: Mode, config: Config) -> Engine {
    let mut e = Engine::new(Method::Telex, mode);
    e.apply_config(&Config {
        mode: mode.into(),
        ..config
    });
    e
}

#[test]
fn a_released_word_never_reaches_another_word_in_any_mode() {
    // The live log: a Flow press handed "toool" over, nothing read the released
    // text, and 42 minutes later — another app, the configured Preedit mode —
    // a Backspace committed it into the document out of nowhere. Every display
    // mode and every Backspace model must drop a parked word: when typing
    // carries on, and when the press comes straight after the mode switch.
    for mode in [
        Mode::Preedit,
        Mode::Surrounding,
        Mode::Flow,
        Mode::ForwardBackspace,
        Mode::Off,
    ] {
        for tone in [
            BackspaceToneConfig::ToneFirst,
            BackspaceToneConfig::WholeChar,
            BackspaceToneConfig::UnikeyWalk,
            BackspaceToneConfig::WholeCharRestore,
        ] {
            // Park a released word the way the Flow transport does: the press
            // hands it over and nobody reads the text.
            let park = |tone| {
                let mut e = engine(
                    Mode::Flow,
                    Config {
                        backspace_tone: tone,
                        ..Config::default()
                    },
                );
                type_str(&mut e, "tooool");
                e.wrapper.set_backspace_tone(tone);
                assert!(e.wrapper.backspace().is_none(), "the press is handed over");
                e
            };
            let switch = |e: &mut Engine| {
                e.apply_config(&Config {
                    mode: mode.into(),
                    backspace_tone: tone,
                    ..Config::default()
                });
            };

            let mut e = park(tone);
            switch(&mut e);
            let actions = format!("{:?}", e.backspace());
            assert!(
                !actions.contains("toool") && !actions.contains("toooo"),
                "{mode:?} {tone:?}: the parked word came back right after the switch: {actions}"
            );

            let mut e = park(tone);
            switch(&mut e);
            type_str(&mut e, "core ");
            let actions = format!("{:?}", e.backspace());
            assert!(
                !actions.contains("toool") && !actions.contains("toooo"),
                "{mode:?} {tone:?}: the parked word came back after a new word: {actions}"
            );
        }
    }
}

fn typed(mode: Mode, keys: &str) -> String {
    let mut e = engine(mode, Config::default());
    type_replay(&mut e, keys)
}

/// Feed a whole string, simulating the application buffer: a key whose
/// actions contain `Forward` inserts the raw character, everything else
/// applies the emitted commit/delete actions.
fn type_replay(e: &mut Engine, s: &str) -> String {
    type_replay_with_reports(e, s, true)
}

/// Like `type_replay`, with `\u{8}` meaning Backspace, and reporting
/// whether any delete asked for more characters than the buffer held —
/// the out-of-range delete that aborts mutter and hangs the desktop.
fn type_replay_backspaces(e: &mut Engine, script: &str) -> (String, bool) {
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    let mut buf: Vec<char> = Vec::new();
    let mut out_of_range = false;
    for step in script.chars() {
        let actions = if step == '\u{8}' {
            match e.backspace() {
                Some(actions) => actions,
                None => {
                    buf.pop();
                    e.set_surrounding(buf.iter().collect(), buf.len() as u32);
                    continue;
                }
            }
        } else {
            e.process_char(step)
        };
        let forwarded = actions.contains(&Action::Forward);
        for action in &actions {
            match action {
                Action::DeleteBefore(n) | Action::DeleteSurrounding { n, .. } => {
                    out_of_range |= *n as usize > buf.len();
                    buf.truncate(buf.len().saturating_sub(*n as usize));
                }
                Action::ForwardBackspaces(n) => {
                    out_of_range |= *n as usize > buf.len();
                    buf.truncate(buf.len().saturating_sub(*n as usize));
                }
                Action::Commit(text) => buf.extend(text.chars()),
                _ => {}
            }
        }
        if forwarded {
            // A forwarded Backspace deletes the application's last char —
            // a ForwardBackspaces action carried its own count above.
            if step == '\u{8}' {
                buf.pop();
            } else {
                buf.push(step);
            }
        }
        e.set_surrounding(buf.iter().collect(), buf.len() as u32);
    }
    (buf.into_iter().collect(), out_of_range)
}

/// Same, with `reports = false` for the no-transport environment
/// (Sublime/JetBrains-style clients that never send
/// SetSurroundingText; uinput is unavailable in tests, so the engine
/// has no way to delete and must keep the raw text).
fn type_replay_with_reports(e: &mut Engine, s: &str, reports: bool) -> String {
    if e.client().is_none() {
        e.set_client(Some("gtk4-im:test".into()));
    }
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    let mut buf: Vec<char> = Vec::new();
    for c in s.chars() {
        let actions = e.process_char(c);
        let forwarded = actions.contains(&Action::Forward);
        for a in &actions {
            match a {
                Action::DeleteBefore(n) => buf.truncate(buf.len().saturating_sub(*n as usize)),
                // ForwardBackspace mode: real Backspace key events, same net effect on
                // the buffer as a protocol delete.
                Action::ForwardBackspaces(n) => buf.truncate(buf.len().saturating_sub(*n as usize)),
                // IBus semantics: delete n chars starting at cursor+offset.
                Action::DeleteSurrounding { offset, n } => {
                    let start = (buf.len() as i64 + *offset as i64).max(0) as usize;
                    let end = (start + *n as usize).min(buf.len());
                    buf.drain(start..end);
                }
                Action::Commit(t) => buf.extend(t.chars()),
                _ => {}
            }
        }
        if forwarded {
            buf.push(c);
        }
        // Real clients report surrounding text after every change.
        if reports {
            let text: String = buf.iter().collect();
            e.set_surrounding(text, buf.len() as u32);
        }
    }
    buf.into_iter().collect()
}

/// Feed timed keystrokes like a real hold: sleep `ms` before each char,
/// replay the actions like `type_replay_with_reports` does. `\u{8}` means
/// Backspace. Returns the committed buffer and the last preedit text.
fn type_timed(e: &mut Engine, script: &[(u64, char)]) -> (String, String) {
    if e.client().is_none() {
        e.set_client(Some("gtk4-im:test".into()));
    }
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    let mut buf: Vec<char> = Vec::new();
    let mut preedit = String::new();
    for (ms, c) in script {
        std::thread::sleep(std::time::Duration::from_millis(*ms));
        let actions = if *c == '\u{8}' {
            match e.backspace() {
                Some(actions) => actions,
                None => {
                    buf.pop();
                    e.set_surrounding(buf.iter().collect(), buf.len() as u32);
                    continue;
                }
            }
        } else {
            e.process_char(*c)
        };
        let forwarded = actions.contains(&Action::Forward);
        for a in &actions {
            match a {
                Action::DeleteBefore(n) => buf.truncate(buf.len().saturating_sub(*n as usize)),
                Action::ForwardBackspaces(n) => buf.truncate(buf.len().saturating_sub(*n as usize)),
                Action::DeleteSurrounding { offset, n } => {
                    let start = (buf.len() as i64 + *offset as i64).max(0) as usize;
                    let end = (start + *n as usize).min(buf.len());
                    buf.drain(start..end);
                }
                Action::Commit(t) | Action::CommitNow(t) => buf.extend(t.chars()),
                Action::UpdatePreedit { text, .. } => preedit = text.clone(),
                Action::HidePreedit => preedit.clear(),
                _ => {}
            }
        }
        if forwarded {
            if *c == '\u{8}' {
                buf.pop();
            } else {
                buf.push(*c);
            }
        }
        let text: String = buf.iter().collect();
        e.set_surrounding(text, buf.len() as u32);
    }
    (buf.into_iter().collect(), preedit)
}

#[test]
fn preedit_never_commits_mid_word() {
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    e.set_capabilities(CAP_PREEDIT_TEXT);
    let actions = type_str(&mut e, "tieeng");
    assert!(
        !actions.iter().any(|a| matches!(a, Action::Commit(_))),
        "{actions:?}"
    );
    assert!(actions
        .iter()
        .any(|a| matches!(a, Action::UpdatePreedit { text, .. } if text == "tiêng")));
}

#[test]
fn preedit_commit_on_reset() {
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    e.set_capabilities(CAP_PREEDIT_TEXT);
    type_str(&mut e, "vieejt");
    let actions = e.reset();
    assert!(
        actions.contains(&Action::Commit("việt".into())),
        "{actions:?}"
    );
    assert!(actions.contains(&Action::HidePreedit));
}

#[test]
fn preedit_mode_falls_back_without_client_support() {
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    // No CAP_PREEDIT_TEXT reported (raw loop — no simulated client).
    let actions: Vec<Action> = "as".chars().flat_map(|c| e.process_char(c)).collect();
    assert!(actions.iter().any(|a| matches!(a, Action::Commit(_))));
    assert!(!actions
        .iter()
        .any(|a| matches!(a, Action::UpdatePreedit { .. })));
}

#[test]
fn stale_surrounding_text_does_not_tear_down_the_word() {
    // Regression: typing fast around Chrome suggestions, a
    // SetSurroundingText report that predates our last commit used to be
    // treated as an app-side edit — the composition was torn down and
    // characters were eaten (`tùng` -> `tungf`). A stale report must be
    // ignored; the fresh one (sent right before the next keystroke) is
    // what verify works on.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    type_str(&mut e, "tie");

    // The tone key turns "tie" into "tiê" (delete 1 + commit); then a
    // STALE report from before that commit arrives, but no fresh one.
    let actions = e.process_char('e');
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::Commit(t) if t.contains('ê'))),
        "{actions:?}"
    );
    e.set_surrounding("tie".into(), 3); // stale
    let actions = e.process_char('n');
    // The composition must survive: no resync to the stale "tie".
    assert_eq!(replay_from("tiê", &actions), "tiên");
    assert_eq!(e.wrapper.output(), "tiên");

    // A FRESH report (client acknowledged everything) enables verify
    // again, and a real app-side edit is still adopted.
    e.set_surrounding("tiên".into(), 4);
    let actions = e.process_char('g');
    assert_eq!(replay(&actions), "g");
    assert_eq!(e.wrapper.output(), "tiêng");
}

#[test]
fn no_surrounding_data_never_produces_a_delete() {
    // Regression for the mutter segfault: a client without preedit
    // support that has not reported SetSurroundingText yet must never
    // receive DeleteSurroundingText — mutter crashes applying a delete
    // to a buffer it never saw. The rewrites ride the forwarded
    // key-event transport instead, which needs no report.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    // Raw loop: no capabilities, no SetSurroundingText ever.
    let actions: Vec<Action> = "tieengs".chars().flat_map(|c| e.process_char(c)).collect();
    assert!(
        !actions.iter().any(|a| matches!(
            a,
            Action::DeleteBefore(_) | Action::DeleteSurrounding { .. }
        )),
        "{actions:?}"
    );
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::ForwardBackspaces(_))),
        "the forwarded transport rewrites: {actions:?}"
    );
    assert_eq!(replay(&actions), "tiếng");
}

#[test]
fn preedit_commits_the_word_before_the_terminator() {
    // Regression: the terminator used to clear the composition without
    // committing it, so every word typed in preedit mode vanished when the
    // user pressed space.
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    e.set_capabilities(CAP_PREEDIT_TEXT);
    type_str(&mut e, "vieejt");
    assert_eq!(
        e.process_char(' '),
        vec![
            Action::HidePreedit,
            Action::Commit("việt".into()),
            Action::Forward
        ]
    );
}

/// Apply actions to a buffer that already holds `prefix` (the client's
/// text before the key).
fn replay_from(prefix: &str, actions: &[Action]) -> String {
    let mut buf: Vec<char> = prefix.chars().collect();
    for a in actions {
        match a {
            Action::DeleteBefore(n) => buf.truncate(buf.len().saturating_sub(*n as usize)),
            // ForwardBackspace mode: real Backspace key events, same net effect on
            // the buffer as a protocol delete.
            Action::ForwardBackspaces(n) => buf.truncate(buf.len().saturating_sub(*n as usize)),
            // IBus semantics: delete n chars starting at cursor+offset.
            Action::DeleteSurrounding { offset, n } => {
                let start = (buf.len() as i64 + *offset as i64).max(0) as usize;
                let end = (start + *n as usize).min(buf.len());
                buf.drain(start..end);
            }
            // Real Backspace keys delete from the cursor, then the
            // commit re-types the common suffix.
            Action::RewriteByBackspace { backspaces, commit } => {
                buf.truncate(buf.len().saturating_sub(*backspaces as usize));
                buf.extend(commit.chars());
            }
            Action::Commit(t) => buf.extend(t.chars()),
            _ => {}
        }
    }
    buf.into_iter().collect()
}

#[test]
fn terminator_forwards_and_does_not_delete() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    type_str(&mut e, "vieejt");
    let actions = e.process_char(' ');
    assert!(actions.contains(&Action::Forward));
    assert!(
        !actions.iter().any(|a| matches!(a, Action::DeleteBefore(_))),
        "{actions:?}"
    );
}

#[test]
fn backspace_then_type_does_not_eat_a_letter() {
    // Regression: bamboo-core's EditDelta is relative to a stale
    // prev_preedit after remove_last_output_char, so the next keystroke
    // deleted an already-removed character ("tin" came out as "tn").
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    type_str(&mut e, "tie");
    e.backspace().expect("backspace");
    // The client's next SetSurroundingText reflects the deletion.
    e.set_surrounding("ti".into(), 2);
    let actions = e.process_char('n');
    // The app buffer held "ti" after the backspace; the new key must
    // only add its own character, not re-delete an old one.
    assert_eq!(replay_from("ti", &actions), "tin", "{actions:?}");
}

#[test]
fn backspace_then_tone_key_rewrites_correctly() {
    // unikey convention: the Backspace undoes the last KEY — here the
    // tone key "s" — and retyping it restores the word.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    // Pinned: the shipped default is WholeChar, this case is the tone-first skip.
    e.apply_config(&Config {
        mode: Mode::Surrounding.into(),
        backspace_tone: BackspaceToneConfig::ToneFirst,
        ..Config::default()
    });
    let mut actions = type_str(&mut e, "tieengs"); // tiếng
    actions.extend(e.backspace().expect("backspace")); // tiêng
    e.set_surrounding("tiêng".into(), 5);
    actions.extend(e.process_char('s'));
    assert_eq!(replay(&actions), "tiếng");
}

#[test]
fn backspace_on_empty_composition_forwards() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    assert!(e.backspace().is_none());
}

#[test]
fn backspace_deletes_one_char() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config {
        mode: Mode::Surrounding.into(),
        backspace_tone: BackspaceToneConfig::UnikeyWalk,
        ..Config::default()
    });
    type_str(&mut e, "vieejt");
    assert_eq!(e.backspace(), Some(vec![Action::DeleteBefore(1)]));
}

#[test]
fn backspace_replays_when_the_tone_moves() {
    // unikey convention: each Backspace pops the last raw KEY and the
    // word recomposes ("hoàng" -> "hoang" -> "hoan" -> "hoa").
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config {
        mode: Mode::Surrounding.into(),
        backspace_tone: BackspaceToneConfig::ToneFirst,
        ..Config::default()
    });
    let mut actions = type_str(&mut e, "hoangf");
    assert_eq!(replay(&actions), "hoàng");
    for expected in ["hoang", "hoan", "hoa"] {
        actions.extend(e.backspace().expect("backspace"));
        e.set_surrounding(expected.to_string(), expected.chars().count() as u32);
        assert_eq!(replay(&actions), expected);
    }
}

#[test]
fn chromium_falls_back_to_preedit() {
    // Chrome drops DeleteSurroundingText and matches the default app
    // rule, so the word is shown inline instead of being rewritten.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_capabilities(CAP_PREEDIT_TEXT);
    e.set_client(Some("gtk4-im:chrome".into()));
    let actions = type_str(&mut e, "tieengs");
    assert!(
        !actions.iter().any(|a| matches!(a, Action::DeleteBefore(_))),
        "{actions:?}"
    );
    assert!(actions
        .iter()
        .any(|a| matches!(a, Action::UpdatePreedit { text, .. } if text == "tiếng")));
    assert_eq!(
        e.reset(),
        vec![Action::HidePreedit, Action::Commit("tiếng".into())]
    );
}

#[test]
fn focus_change_drops_stale_surrounding_data() {
    // Regression for the GNOME Shell search-bar logout: the previous
    // client's surrounding data and caps must not leak into the next
    // context. Without the clear, the engine sent protocol
    // DeleteSurroundingText to a context whose buffer mutter never saw.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    // Pinned: the case walks the tone-first mark rewrite on purpose.
    e.apply_config(&Config {
        mode: Mode::Surrounding.into(),
        backspace_tone: BackspaceToneConfig::ToneFirst,
        // The switch ships on now; this case documents the walk's path.
        x11_delete_without_report: false,
        ..Config::default()
    });
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    for c in "tieng".chars() {
        e.process_char(c);
    }
    e.set_surrounding("tieng".into(), 5);
    assert!(e.surrounding_data_ok());
    // New focus: FocusIn clears the buffer data, the new context reports
    // caps without SURROUNDING_TEXT (e.g. mutter's own search entry).
    e.clear_buffer_state();
    e.set_capabilities(CAP_PREEDIT_TEXT);
    assert!(!e.surrounding_data_ok());
    // With no uinput the protocol delete must be skipped entirely, never
    // sent. The word rides its locked forwarded transport: the mark
    // rewrite erases with forwarded Backspace key events.
    let actions = e.process_char('s');
    assert_eq!(
        actions,
        vec![Action::ForwardBackspaces(3), Action::Commit("éng".into())],
        "{actions:?}"
    );
}

#[test]
fn fake_client_context_drops_buffer_state_but_keeps_name() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_client(Some("gtk4-im:chrome".into()));
    type_str(&mut e, "tieng");
    assert!(e.surrounding_data_ok());
    e.set_client(Some("fake".into()));
    assert!(
        !e.surrounding_data_ok(),
        "fake context must drop buffer data"
    );
    assert_eq!(e.client(), Some("gtk4-im:chrome"), "app-rule name kept");
}

#[test]
fn stale_echoes_are_dropped_and_deferred_flushed() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.add_injected(2);
    e.defer_commit(2, "word".into());
    // Fresh injection: echoes still expected.
    assert!(!e.take_stale_injection(Duration::from_secs(10)));
    assert!(e.pending_echoes());
    // Past the stale window: pending dropped, commit deliverable.
    assert!(e.take_stale_injection(Duration::ZERO));
    assert!(
        !e.pending_echoes(),
        "real Backspaces must not be eaten as echoes"
    );
    assert_eq!(e.flush_deferred(), vec!["word".to_string()]);
}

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

/// Type through `process_char` without the helpers' forced capabilities.
fn type_raw(e: &mut Engine, s: &str) -> Vec<Action> {
    let mut actions = Vec::new();
    for c in s.chars() {
        actions.extend(e.process_char(c));
    }
    actions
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
fn the_adaptive_wait_grows_from_a_late_echo_only_when_enabled() {
    // The switch decides whether a late echo buys extra wait; with it off
    // every number stays exactly what the user set.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config {
        adaptive_wait_enabled: false,
        ..Config::default()
    });
    let base = e.echo_apply_grace_ms();
    e.add_injected(2);
    e.burst_start = Some(Instant::now() - Duration::from_millis(40));
    assert!(e.take_injected_echo());
    assert_eq!(e.echo_apply_grace_ms(), base, "off: nothing is learnt");

    e.apply_config(&Config {
        adaptive_wait_enabled: true,
        ..Config::default()
    });
    let base = e.echo_apply_grace_ms();
    e.add_injected(2);
    e.burst_start = Some(Instant::now() - Duration::from_millis(40));
    assert!(e.take_injected_echo());
    assert_eq!(
        e.echo_apply_grace_ms(),
        base + 30,
        "a 40 ms round trip buys the capped step"
    );
    assert_eq!(
        e.backspace_interval_ms(),
        Config::default().backspace_interval_ms + 3,
        "the delete gap only widens by a hair"
    );
    assert_eq!(e.post_delay_ms(), Config::default().post_delay_ms + 30);
}

#[test]
fn a_matching_rule_supplies_the_switches_for_its_app() {
    // Behaviour, not just pacing: the rule that names an app decides its
    // typing switches too, and they arrive at focus.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_capabilities(CAP_PREEDIT_TEXT);
    e.set_client(Some("gtk4-im:chrome".into()));
    let mut app_tuning = crate::app_tuning::AppTuning::new();
    app_tuning.insert(
        "chrome".into(),
        crate::app_tuning::Tuning {
            auto_capitalize: Some(false),
            macro_enabled: Some(false),
            hide_underline: Some(true),
            modern_tone_style: Some(false),
            ..Default::default()
        },
    );
    e.apply_config(&Config {
        auto_capitalize: true,
        macro_enabled: true,
        hide_underline: false,
        modern_tone_style: true,
        app_rules: vec![crate::config::AppRule {
            pattern: "chrome".into(),
            mode: crate::config::ModeConfig::Surrounding,
        }],
        app_tuning,
        ..Config::default()
    });
    let _ = e.effective_mode();
    assert!(!e.auto_capitalize, "the rule turns it off for this app");
    assert!(!e.macro_enabled);
    assert!(e.hide_underline);
    // The parser's own settings follow the rule as well: the traditional
    // placement puts the mark on the second vowel.
    assert_eq!(
        type_replay(&mut e, "hoaf "),
        "hoà ",
        "the rule's tone style reaches the parser"
    );

    // Another app keeps the global values.
    e.set_client(Some("gtk4-im:gedit".into()));
    let _ = e.effective_mode();
    assert!(e.auto_capitalize && e.macro_enabled && !e.hide_underline);
    assert_eq!(
        type_replay(&mut e, "hoaf "),
        "hòa ",
        "back to the global style"
    );
}

#[test]
fn a_rule_can_turn_on_a_trial_feature_the_gate_leaves_off() {
    // The gate keeps the shared value off; an app that says so itself is an
    // explicit answer, so it applies either way — otherwise the per-app row
    // would move and change nothing.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_capabilities(CAP_PREEDIT_TEXT);
    e.set_client(Some("gtk4-im:chrome".into()));
    let mut app_tuning = crate::app_tuning::AppTuning::new();
    app_tuning.insert(
        "chrome".into(),
        crate::app_tuning::Tuning {
            macro_expand_valid_words: Some(true),
            keep_repeats_raw: Some(true),
            ..Default::default()
        },
    );
    e.apply_config(&Config {
        experimental_features: false,
        macro_expand_valid_words: false,
        keep_repeats_raw: false,
        app_rules: vec![crate::config::AppRule {
            pattern: "chrome".into(),
            mode: crate::config::ModeConfig::Surrounding,
        }],
        app_tuning,
        ..Config::default()
    });
    let _ = e.effective_mode();
    assert!(
        e.macro_expand_valid_words,
        "the app's own answer wins over the closed gate"
    );

    // Another app falls back to the gate: off.
    e.set_client(Some("gtk4-im:gedit".into()));
    let _ = e.effective_mode();
    assert!(!e.macro_expand_valid_words);
}

#[test]
fn a_single_key_burst_is_too_noisy_to_teach_the_adaptive_wait() {
    // One injected Backspace can be late for reasons that say nothing about
    // the machine; it must neither raise the wait nor count as calm.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config {
        experimental_features: true,
        adaptive_wait_enabled: true,
        ..Config::default()
    });
    let base = e.echo_apply_grace_ms();
    e.add_injected(1);
    e.burst_start = Some(Instant::now() - Duration::from_millis(40));
    assert!(e.take_injected_echo());
    assert_eq!(e.echo_apply_grace_ms(), base, "one key teaches nothing");
}

#[test]
fn the_round_trip_is_measured_from_the_bursts_first_key() {
    // The last injected key is fresh even when the burst started long ago;
    // measuring that one hid the lag that matters.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config {
        experimental_features: true,
        adaptive_wait_enabled: true,
        ..Config::default()
    });
    let base = e.echo_apply_grace_ms();
    e.add_injected(2);
    e.burst_start = Some(Instant::now() - Duration::from_millis(40));
    e.last_inject = Some(Instant::now());
    assert!(e.take_injected_echo());
    assert_eq!(e.echo_apply_grace_ms(), base + 30);
}

#[test]
fn the_adaptive_wait_is_learnt_per_app_and_capped_by_the_total() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_capabilities(CAP_PREEDIT_TEXT);
    e.set_client(Some("gtk4-im:chrome".into()));
    e.apply_config(&Config {
        experimental_features: true,
        adaptive_wait_enabled: true,
        app_rules: vec![crate::config::AppRule {
            pattern: "chrome".into(),
            mode: crate::config::ModeConfig::Surrounding,
        }],
        ..Config::default()
    });
    let _ = e.effective_mode();
    let chrome_base = e.echo_apply_grace_ms();
    e.add_injected(2);
    e.burst_start = Some(Instant::now() - Duration::from_millis(40));
    assert!(e.take_injected_echo());
    assert_eq!(e.echo_apply_grace_ms(), chrome_base + 30);

    // Another app — one no rule covers — keeps its own, unraised wait.
    e.set_client(Some("gtk4-im:gedit".into()));
    let _ = e.effective_mode();
    assert_eq!(
        e.echo_apply_grace_ms(),
        Config::default().echo_apply_grace_ms,
        "a slow app must not slow the others"
    );

    // The total cap: 190 ms plus a learnt 30 ms would pass 200, so only 10
    // lands. Checked on the post-rewrite pause, which has no per-client
    // branch of its own.
    let c = Config {
        experimental_features: true,
        adaptive_wait_enabled: true,
        app_rules: vec![crate::config::AppRule {
            pattern: "chrome".into(),
            mode: crate::config::ModeConfig::Surrounding,
        }],
        post_delay_ms: 190,
        ..Config::default()
    };
    e.set_client(Some("gtk4-im:chrome".into()));
    e.apply_config(&c);
    let _ = e.effective_mode();
    e.add_injected(2);
    e.burst_start = Some(Instant::now() - Duration::from_millis(40));
    assert!(e.take_injected_echo());
    assert_eq!(e.post_delay_ms(), 200, "the total stops at 200 ms");
}

#[test]
fn a_matching_rule_supplies_the_timings_for_its_app() {
    // The rule that decides an app's mode decides its pacing too, and the
    // numbers arrive at focus — never from a file read on the key path.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_capabilities(CAP_PREEDIT_TEXT);
    e.set_client(Some("gtk4-im:chrome".into()));
    let mut app_tuning = crate::app_tuning::AppTuning::new();
    app_tuning.insert(
        "chrome".into(),
        crate::app_tuning::Tuning {
            post_delay_ms: Some(90),
            backspace_interval_ms: Some(25),
            ..Default::default()
        },
    );
    e.apply_config(&Config {
        app_rules: vec![crate::config::AppRule {
            pattern: "chrome".into(),
            mode: crate::config::ModeConfig::Surrounding,
        }],
        app_tuning,
        ..Config::default()
    });
    let _ = e.effective_mode();
    assert_eq!(e.post_delay_ms(), 90);
    assert_eq!(e.backspace_interval_ms(), 25);

    // Another app keeps the global values.
    e.set_client(Some("gtk4-im:gedit".into()));
    let _ = e.effective_mode();
    assert_eq!(e.post_delay_ms(), Config::default().post_delay_ms);
    assert_eq!(
        e.backspace_interval_ms(),
        Config::default().backspace_interval_ms
    );
}

#[test]
fn a_browser_reporting_another_widget_deletes_with_real_keys() {
    // Google Docs in Chrome on Wayland: the report is the tab-search box
    // (`text="_"`) while the canvas holds the typed word, so the protocol
    // delete lands in that other widget and every word stacked
    // (`Xin chaoào`). The X11 session deletes the same app with real key
    // presses (no report there at all); the relayed Wayland context must take
    // the same path instead of sending DeleteSurroundingText.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    e.set_uinput_available(true);
    e.set_client(Some("gnome-shell".into()));
    e.set_app_name(Some("wayland:google-chrome".into()));
    e.apply_config(&Config {
        mode: crate::config::ModeConfig::Surrounding,
        app_rules: vec![crate::config::AppRule {
            pattern: "google-chrome".into(),
            mode: crate::config::ModeConfig::Surrounding,
        }],
        ..Config::default()
    });

    // The report that exists when the word starts is what locks the mode.
    e.set_surrounding("_".into(), 1);
    assert!(e.may_inject(), "the key transport reaches this context");
    assert!(
        !e.protocol_delete_ok(),
        "the report describes no word of ours"
    );
    // Every mark key pays the parked-commit grace, so this context gets the
    // short one instead of the word-end 60 ms.
    assert_eq!(
        e.echo_apply_grace_ms(),
        Config::default().key_delete_grace_ms
    );

    let mut text = String::new();
    let mut all = Vec::new();
    for c in "chaof".chars() {
        let actions = e.process_char(c);
        all.extend(actions.iter().cloned());
        text = replay_from(&text, &actions);
        e.set_surrounding("_".into(), 1);
    }
    assert_eq!(text, "chào");
    // The engine asks for a delete the server turns into real Backspace keys;
    // the count is not clamped to the one character that report knows about.
    assert!(
        all.iter().any(|a| matches!(a, Action::DeleteBefore(_))),
        "{all:?}"
    );
    assert!(
        !all.iter().any(|a| matches!(
            a,
            Action::DeleteSurrounding { .. } | Action::RewriteByBackspace { .. }
        )),
        "{all:?}"
    );
}

#[test]
fn the_held_backspace_repeat_is_sent_by_the_engine() {
    // Measured on the owner's machine, twice: a held Backspace in a window the
    // compositor relays (a terminal, Firefox in three modes) deletes one
    // character and then nothing — 86 presses, one deletion — because the
    // session's pass-through of a repeat never reaches the window. A key the
    // engine sends itself does, so the repeat carries it. The first press of
    // the hold, and a window that is not relayed, stay untouched.
    let build = |client: &str, report: bool| {
        let mut e = Engine::new(Method::Telex, Mode::ForwardBackspace);
        e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
        e.set_uinput_available(true);
        e.set_client(Some(client.into()));
        e.set_app_name(Some("wayland:firefox".into()));
        e.apply_config(&Config {
            mode: crate::config::ModeConfig::ForwardBackspace,
            ..Config::default()
        });
        if report {
            e.set_surrounding("Xin chào".into(), 8);
        }
        e
    };

    let mut relayed = build("gnome-shell", false);
    assert!(
        relayed.backspace().is_none(),
        "the first press keeps pass-through"
    );
    let repeat = relayed.backspace().expect("the repeat is sent");
    assert!(
        matches!(
            repeat.as_slice(),
            [Action::ForwardBackspaces(1)] | [Action::InjectBackspaces(1)]
        ),
        "a real key event, never Action::Forward (which emits nothing): {repeat:?}"
    );

    // A window that reports its text loses the same pass-through, so it is
    // covered too — its report is not proof that the press arrived.
    let mut reporting = build("gnome-shell", true);
    assert!(reporting.backspace().is_none(), "first press");
    assert!(
        reporting.backspace().is_some(),
        "a reported window gets the repeat from the engine as well"
    );

    // Not relayed (X11 names its own program): the app handles its own keys.
    let mut x11 = build("Alacritty", false);
    assert!(x11.backspace().is_none(), "first press");
    assert!(x11.backspace().is_none(), "X11 keeps the pass-through");
}

#[test]
fn a_terminal_behind_the_relay_gets_the_forwarded_transport() {
    // A terminal reports no surrounding text and renders no preedit; on a
    // mutter relay the injected keys never reach it either. Surrounding used
    // to be chosen anyway because a backend existed, so every mark key fell
    // back to forwarding its raw key and the terminal showed `chaof`.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    // mutter advertises the preedit capability for every client it relays,
    // which is exactly what made the walk pick Surrounding here.
    e.set_capabilities(CAP_PREEDIT_TEXT);
    e.set_uinput_available(true);
    e.set_injection_relay_safe(false);
    e.set_client(Some("gnome-shell".into()));
    e.set_app_name(Some("wayland:Alacritty".into()));
    e.apply_config(&Config {
        mode: crate::config::ModeConfig::Surrounding,
        ..Config::default()
    });
    assert_eq!(
        e.effective_mode(),
        Mode::ForwardBackspace,
        "no report and no injection that reaches it: the terminal transport"
    );

    // The same client off the relay (X11 names its own program) keeps the
    // injected-keys transport Surrounding needs.
    let mut plain = Engine::new(Method::Telex, Mode::Surrounding);
    plain.set_capabilities(0);
    plain.set_uinput_available(true);
    plain.set_client(Some("Alacritty".into()));
    plain.apply_config(&Config {
        mode: crate::config::ModeConfig::Surrounding,
        ..Config::default()
    });
    assert_eq!(plain.effective_mode(), Mode::ForwardBackspace);

    // A client that renders preedit keeps Surrounding when injection reaches
    // it, which is the case the walk must not lose.
    let mut direct = Engine::new(Method::Telex, Mode::Surrounding);
    direct.set_capabilities(CAP_PREEDIT_TEXT);
    direct.set_uinput_available(true);
    direct.set_client(Some("gnome-terminal-server".into()));
    direct.apply_config(&Config {
        mode: crate::config::ModeConfig::Surrounding,
        ..Config::default()
    });
    assert_eq!(direct.effective_mode(), Mode::Surrounding);
}

#[test]
fn a_browser_that_never_reports_our_word_forwards_the_users_backspace() {
    // Docs in Chrome reports only its tab-search box, so an engine-side delete
    // never reaches the document: the owner pressed Backspace four times, the
    // word stayed, and the fifth press (the first the app saw) deleted one
    // character. The user's key must be forwarded instead.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    e.set_uinput_available(true);
    e.set_client(Some("gnome-shell".into()));
    e.set_app_name(Some("wayland:google-chrome".into()));
    e.apply_config(&Config {
        mode: crate::config::ModeConfig::Surrounding,
        app_rules: vec![crate::config::AppRule {
            pattern: "google-chrome".into(),
            mode: crate::config::ModeConfig::Surrounding,
        }],
        ..Config::default()
    });
    e.set_surrounding("_".into(), 1);

    let mut text = String::new();
    for c in "chaof".chars() {
        let actions = e.process_char(c);
        text = replay_from(&text, &actions);
        e.set_surrounding("_".into(), 1);
    }
    assert_eq!(text, "chào");
    assert!(e.key_delete_only(), "the report describes no word of ours");

    let actions = e.backspace().expect("a Backspace answer");
    assert!(
        actions.iter().any(|a| matches!(a, Action::Forward)),
        "the key goes to the application: {actions:?}"
    );
    assert!(
        !actions.iter().any(|a| matches!(
            a,
            Action::DeleteBefore(_)
                | Action::DeleteSurrounding { .. }
                | Action::RewriteByBackspace { .. }
        )),
        "no engine-side delete in this context: {actions:?}"
    );
}

#[test]
fn a_browser_reporting_our_word_keeps_the_protocol_delete() {
    // Chrome's omnibox reports the text we committed, which proves the delete
    // lands there: it must keep the protocol delete and must not gain the
    // key transport the relay ban was measured against.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    e.set_uinput_available(true);
    e.set_client(Some("gnome-shell".into()));
    e.set_app_name(Some("wayland:google-chrome".into()));
    e.apply_config(&Config {
        mode: crate::config::ModeConfig::Surrounding,
        app_rules: vec![crate::config::AppRule {
            pattern: "google-chrome".into(),
            mode: crate::config::ModeConfig::Surrounding,
        }],
        ..Config::default()
    });

    e.set_surrounding(String::new(), 0);
    let mut text = String::new();
    for c in "chao".chars() {
        let actions = e.process_char(c);
        text = replay_from(&text, &actions);
        let cursor = text.chars().count() as u32;
        e.set_surrounding(text.clone(), cursor);
    }
    assert!(e.protocol_delete_ok(), "the report holds our word");
    assert!(!e.may_inject(), "no key deletion where the delete lands");
    assert_eq!(
        e.echo_apply_grace_ms(),
        Config::default().echo_apply_grace_ms
    );
    let actions = e.process_char('f').into_iter().collect::<Vec<_>>();
    assert!(
        actions.iter().any(|a| matches!(
            a,
            Action::DeleteBefore(_) | Action::DeleteSurrounding { .. }
        )),
        "{actions:?}"
    );
    assert!(
        !actions
            .iter()
            .any(|a| matches!(a, Action::ForwardBackspaces(_))),
        "{actions:?}"
    );
}

#[test]
fn none_rule_targets_unnamed_clients_in_every_display_mode() {
    // The special `none` pattern targets clients that never reported a
    // name (X11/XIM apps): with no name there is nothing to substring-
    // match, so the rule used to be silently skipped for them.
    for mode in [Mode::Preedit, Mode::Surrounding] {
        let mut e = Engine::new(Method::Telex, Mode::Off);
        e.set_capabilities(CAP_PREEDIT_TEXT);
        e.set_client(None);
        e.apply_config(&Config {
            // The base mode must be explicit: apply_config resets the
            // mode to the config's, which defaults to preedit.
            mode: crate::config::ModeConfig::Off,
            app_rules: vec![crate::config::AppRule {
                pattern: "none".into(),
                mode: mode.into(),
            }],
            ..Config::default()
        });
        // The none rule matches the unnamed client and its mode then runs
        // the walk. No surrounding report and no backend: the commit-as-
        // you-type requests are served by the terminal forwarded
        // transport, while Preedit stands when the client can render it.
        let unnamed = if mode == Mode::Preedit {
            Mode::Preedit
        } else {
            Mode::ForwardBackspace
        };
        assert_eq!(e.effective_mode(), unnamed, "unnamed client: {mode:?}");
        // A named client must not match the none rule: the configured
        // base mode (Off) stands for it.
        e.set_client(Some("gtk4-im:firefox".into()));
        assert_ne!(e.effective_mode(), unnamed, "named client: {mode:?}");
    }
}

#[test]
fn a_shell_rule_fires_only_while_the_extension_names_no_window() {
    // A Wayland app reaches the engine as the mutter relay client, exactly
    // like the shell's own search field does. Without the extension the two
    // cannot be told apart, so a rule for the shell must not fire.
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    e.set_capabilities(CAP_PREEDIT_TEXT);
    e.set_client(Some("gnome-shell".into()));
    e.apply_config(&Config {
        app_rules: vec![crate::config::AppRule {
            pattern: "gnome-shell".into(),
            mode: crate::config::ModeConfig::Off,
        }],
        ..Config::default()
    });
    assert_eq!(e.effective_mode(), Mode::Preedit, "extension off");
    e.set_extension_answered(true);
    e.set_shell_ui_focused(true);
    assert_eq!(
        e.effective_mode(),
        Mode::Off,
        "the shell's own search field"
    );
    // A named app keeps riding its own rule.
    e.set_app_name(Some("wayland:Alacritty".into()));
    assert_eq!(e.effective_mode(), Mode::Preedit);
}

#[test]
fn app_name_feeds_rules_but_not_transport_decisions() {
    // A mutter-relayed client (gnome-shell) is named by the focus
    // extension: rules must now match the name, while every transport
    // decision keeps treating the context as relayed (the mutter-safe
    // delete handling must not be lost just because the app got named).
    let mut e = Engine::new(Method::Telex, Mode::Off);
    e.set_capabilities(CAP_PREEDIT_TEXT);
    e.set_client(Some("gnome-shell".into()));
    e.apply_config(&Config {
        mode: crate::config::ModeConfig::Off,
        app_rules: vec![crate::config::AppRule {
            pattern: "firefox".into(),
            mode: crate::config::ModeConfig::Preedit,
        }],
        ..Config::default()
    });
    // Unnamed relay: no match, the base mode stands.
    assert_eq!(e.effective_mode(), Mode::Off);
    e.set_app_name(Some("wayland:Firefox".into()));
    assert_eq!(
        e.effective_mode(),
        Mode::Preedit,
        "rule matches the app name"
    );
    // The transport side is untouched: still a relayed context.
    assert!(e.relay_context());
    assert!(e.repair_delete_forbidden());
    // Named via the extension, the none rule no longer matches it.
    let mut e2 = Engine::new(Method::Telex, Mode::Off);
    e2.set_capabilities(CAP_PREEDIT_TEXT);
    e2.set_client(None);
    e2.set_app_name(Some("x11:Sublime_text".into()));
    e2.apply_config(&Config {
        mode: crate::config::ModeConfig::Off,
        app_rules: vec![crate::config::AppRule {
            pattern: "none".into(),
            mode: crate::config::ModeConfig::Preedit,
        }],
        ..Config::default()
    });
    assert_eq!(e2.effective_mode(), Mode::Off, "named client skips none");
    e2.set_app_name(None);
    assert_eq!(
        e2.effective_mode(),
        Mode::Preedit,
        "unnamed again matches none"
    );
}

#[test]
fn firefox_keeps_surrounding() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_capabilities(CAP_PREEDIT_TEXT);
    e.set_client(Some("gtk4-im:firefox".into()));
    assert_eq!(replay(&type_str(&mut e, "tieengs")), "tiếng");
}

#[test]
fn unknown_client_keeps_surrounding() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_capabilities(CAP_PREEDIT_TEXT);
    e.set_client(Some("gtk3-im:gedit".into()));
    assert_eq!(replay(&type_str(&mut e, "tieengs")), "tiếng");
}

#[test]
fn daemon_fake_context_is_ignored() {
    // Focus bounces through ibus-daemon's `fake` hotkey context; treating
    // it as the focused app would reset the word being typed.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_client(Some("gtk4-im:firefox".into()));
    type_str(&mut e, "vieejt");
    e.set_client(Some("fake".into()));
    assert_eq!(e.wrapper.output(), "việt");
}

#[test]
fn english_mode_forwards_everything() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_enabled(false);
    assert_eq!(e.process_char('a'), vec![Action::Forward]);
}

#[test]
fn legacy_charset_rewrites_the_whole_word() {
    // VNI's `ế` is several chars, so the Unicode delta cannot be replayed.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_charset(Charset::Vni);
    let actions = type_str(&mut e, "vieejt");
    assert_eq!(replay(&actions), encode(Charset::Vni, "việt"));
}

#[test]
fn legacy_charset_backspace_replays_correctly() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config {
        mode: Mode::Surrounding.into(),
        backspace_tone: BackspaceToneConfig::ToneFirst,
        ..Config::default()
    });
    e.set_charset(Charset::Vni);
    let mut actions = type_str(&mut e, "vieejt");
    actions.extend(e.backspace().expect("backspace"));
    // The pinned tone-first skip: the tone goes, the letters stay.
    assert_eq!(replay(&actions), encode(Charset::Vni, "viêt"));
}

#[test]
fn legacy_charset_word_end_sends_nothing_extra() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_charset(Charset::Tcvn3);
    let mut actions = type_str(&mut e, "vieejt");
    let end = e.process_char(' ');
    assert!(end.contains(&Action::Forward));
    assert!(!end
        .iter()
        .any(|a| matches!(a, Action::DeleteBefore(_) | Action::Commit(_))));
    actions.extend(end);
    assert_eq!(replay(&actions), encode(Charset::Tcvn3, "việt"));
}

#[test]
fn preedit_commits_encoded_word() {
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    e.set_capabilities(CAP_PREEDIT_TEXT);
    e.set_charset(Charset::Tcvn3);
    type_str(&mut e, "vieejt");
    assert_eq!(
        e.reset(),
        vec![
            Action::HidePreedit,
            Action::Commit(encode(Charset::Tcvn3, "việt"))
        ]
    );
}

// --- surrounding-text verification ---

#[test]
fn selection_reports_never_trigger_a_repair() {
    // anchor != cursor means a selection: the text before the caret is
    // not the word the engine committed, and a repair would delete it.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    type_str(&mut e, "tie");
    let actions = e.set_surrounding_with_anchor("tiex".into(), 4, 0);
    assert!(actions.is_empty(), "{actions:?}");
    let actions = e.process_char('n');
    assert!(
        !actions.iter().any(|a| matches!(
            a,
            Action::DeleteSurrounding { .. } | Action::RewriteByBackspace { .. }
        )),
        "{actions:?}"
    );
}

#[test]
fn surrounding_repairs_from_the_report() {
    // Preedit never sends a repair delete: the composition is still on
    // screen, nothing to verify against. The commit-as-you-type contract
    // verifies and repairs from the report once the walk resolves it
    // through the protocol-delete row (a report proves the client's
    // buffer is known).
    for mode in [Mode::Preedit, Mode::Surrounding] {
        let mut e = Engine::new(Method::Telex, mode);
        type_str(&mut e, "tie");
        // The client reports text the engine did not write (another
        // writer, a stale report).
        e.set_surrounding("tiex".into(), 4);
        let actions = e.process_char('n');
        let repaired = actions.iter().any(|a| {
            matches!(
                a,
                Action::DeleteSurrounding { .. } | Action::RewriteByBackspace { .. }
            )
        });
        assert_eq!(repaired, mode != Mode::Preedit, "{mode:?}: {actions:?}");
    }
}

#[test]
fn the_marker_fix_presses_keys_instead_of_deleting_by_protocol() {
    // The reference (ArecaIME, `browser_autocomplete` + its Keys backend)
    // commits `·` first, so the browser drops its inline suggestion and its
    // selection, then presses real Backspace keys — the protocol delete made
    // Chrome drop the suggestion together with one of our letters. "Xoá thẳng"
    // keeps the protocol delete (no marker, so the selection still stands), and
    // with the switch off nothing here runs at all.
    // Both styles press keys while a completion stands: the selection owns the
    // caret, and the protocol delete removes the selection (the owner's `dđóc`
    // and this mode's `oỏ`). "Xoá thẳng" differs only where no completion is
    // armed, which the switch-off case below covers.
    for (fix, keys) in [
        (crate::config::AutocompleteFix::Marker, true),
        (crate::config::AutocompleteFix::Raw, true),
    ] {
        let mut e = engine(
            Mode::Flow,
            Config {
                experimental_features: true,
                dodge_inline_autocomplete: true,
                autocomplete_fix: fix,
                ..Config::default()
            },
        );
        e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
        e.set_client(Some("gnome-shell".into()));
        e.set_app_name(Some("wayland:google-chrome".into()));
        e.set_surrounding("o".into(), 1);
        e.process_char('o');
        // A caret-only report that describes our own text (the omnibox sends
        // one after every change), then the completion selection right after
        // the caret. Both are needed: the second arms the fix, the first is what
        // tells the engine a protocol delete would reach our characters.
        e.set_surrounding("opencode.ai".into(), 1);
        e.set_surrounding_with_anchor("opencode.ai".into(), 11, 1);
        let actions = e.process_char('r');

        let forward = actions.iter().any(|a| {
            matches!(
                a,
                Action::ForwardBackspaces(_) | Action::InjectBackspaces(_)
            )
        });
        let protocol = actions.iter().any(|a| matches!(a, Action::DeleteBefore(_)));
        assert_eq!(
            forward, keys,
            "{fix:?}: both styles press keys with the completion standing: {actions:?}"
        );
        assert!(
            !protocol,
            "{fix:?}: the protocol delete would take the selection: {actions:?}"
        );
        // One Backspace takes the completion selection, so the raw style needs
        // exactly one more than its own character; the marker style deletes the
        // `·` it just typed instead.
        let count = actions
            .iter()
            .find_map(|a| match a {
                Action::ForwardBackspaces(n) | Action::InjectBackspaces(n) => Some(*n),
                _ => None,
            })
            .unwrap_or(0);
        let expected = if fix == crate::config::AutocompleteFix::Raw {
            2
        } else {
            1
        };
        assert_eq!(count, expected, "{fix:?}: {actions:?}");
        assert!(
            replay(&actions).contains('ỏ'),
            "{fix:?}: the mark must still land: {actions:?}"
        );
    }

    // Switch off: the transport follows the mode, exactly as before the fix.
    let mut e = engine(
        Mode::ForwardBackspace,
        Config {
            experimental_features: true,
            autocomplete_fix: crate::config::AutocompleteFix::Marker,
            ..Config::default()
        },
    );
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    e.set_client(Some("gnome-shell".into()));
    e.set_app_name(Some("wayland:google-chrome".into()));
    e.set_surrounding("o".into(), 1);
    e.process_char('o');
    e.set_surrounding_with_anchor("opencode.ai".into(), 11, 1);
    let actions = e.process_char('r');
    assert!(
        !actions.iter().any(|a| matches!(a, Action::DeleteBefore(_))),
        "switch off: the address-bar branch is not reached: {actions:?}"
    );
}

/// With the address-bar fix switched off nothing about the old behaviour may
/// change: the completion report is not armed and the transport stays whatever
/// the mode gives.
/// The completion selection is deleted once. A second rewrite in the same word
/// has no completion left, so it must not spend a delete on it — the log showed
/// `đóc` arriving as `óc` when the extra survived the first rewrite.
#[test]
fn the_extra_delete_is_spent_once() {
    let mut e = engine(
        Mode::Flow,
        Config {
            experimental_features: true,
            dodge_inline_autocomplete: true,
            autocomplete_fix: crate::config::AutocompleteFix::Raw,
            ..Config::default()
        },
    );
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    e.set_client(Some("gnome-shell".into()));
    e.set_app_name(Some("wayland:google-chrome".into()));
    e.set_surrounding("o".into(), 1);
    e.process_char('o');
    e.set_surrounding("opencode.ai".into(), 1);
    e.set_surrounding_with_anchor("opencode.ai".into(), 11, 1);
    assert!(
        e.completion_selection_stands(),
        "the report shows Chrome's completion selection"
    );
    e.process_char('r');
    assert!(
        !e.completion_selection_stands(),
        "the selection is deleted once; a second word must not pay for it again"
    );
}

/// Flow paints the word through the per-key batch, so it never reached the
/// one-shot delete: Chrome's completion survived and `đóc` came out `dđóc` in
/// both styles. The batch now spends a delete on the selection too.
/// "Xóa từng ký tự" treats a raw word as plain text: the key deletes one
/// character and nothing rewrites it. Without this, popping a key out of
/// `push` recomposed `pus` as `pú` and the delete looked like a tone edit.
#[test]
fn flow_whole_char_backspace_deletes_the_raw_character() {
    let mut e = tone_engine(
        MethodConfig::Telex,
        Mode::Flow,
        BackspaceToneConfig::WholeChar,
    );
    e.set_uinput_available(true);
    type_str(&mut e, "push");
    flush_per_key(&mut e);
    assert_eq!(e.tail, "push");
    println!(
        "before bs: tail={:?} fix={:?} raw={:?}",
        e.tail,
        e.deferred_fix.as_ref().map(|(_, t)| t.clone()),
        e.wrapper.raw()
    );
    let actions = e.backspace().expect("backspace");
    println!(
        "after bs: tail={:?} fix={:?} actions={actions:?}",
        e.tail,
        e.deferred_fix.as_ref().map(|(_, t)| t.clone())
    );
    assert_eq!(e.tail, "pus", "{actions:?}");
    assert_eq!(actions, vec![Action::Forward], "{actions:?}");
    assert!(
        e.deferred_fix.is_none(),
        "no correction may follow the delete: {:?}",
        e.deferred_fix.as_ref().map(|(_, t)| t.clone())
    );
    flush_per_key(&mut e);
    assert!(
        e.deferred_fix.is_none(),
        "and nothing lands past the release"
    );
}

#[test]
fn flow_pays_for_the_completion_selection_once() {
    for fix in [
        crate::config::AutocompleteFix::Raw,
        crate::config::AutocompleteFix::Marker,
    ] {
        let mut e = engine(
            Mode::Flow,
            Config {
                experimental_features: true,
                dodge_inline_autocomplete: true,
                autocomplete_fix: fix,
                ..Config::default()
            },
        );
        e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
        e.set_client(Some("gnome-shell".into()));
        e.set_app_name(Some("wayland:google-chrome".into()));
        // The per-key display is what routes Flow through the batch (the
        // owner's log: `buf park` … `del mode=protocol n=1`).
        e.set_uinput_available(true);
        e.set_surrounding("o".into(), 1);
        e.process_char('o');
        flush_per_key(&mut e);
        e.set_surrounding("opencode.ai".into(), 1);
        e.set_surrounding_with_anchor("opencode.ai".into(), 11, 1);
        let actions = e.process_char('r');
        // Both styles press two keys: the selection takes one, our letter the
        // other. The `·` style types its dot on top of that, so its count stays
        // the same and the server adds the dot's own key.
        let paid = actions.iter().any(|a| match a {
            Action::InjectMarkerBackspaces(n) => {
                fix == crate::config::AutocompleteFix::Marker && *n == 2
            }
            Action::InjectBackspaces(n) => fix == crate::config::AutocompleteFix::Raw && *n == 2,
            _ => false,
        });
        assert!(
            paid,
            "{fix:?}: the selection costs one key and the dot its own: {actions:?}"
        );
        assert!(
            !actions.iter().any(|a| matches!(a, Action::DeleteBefore(_))),
            "{fix:?}: the protocol delete would eat our own letter: {actions:?}"
        );
    }
}

/// A caret-only report with text after it is ordinary mid-line editing, not a
/// completion. Reading it as one spent an extra delete on a normal word
/// (`ngoai` → `ngại` in ForwardBackspace, `push` → `pusú` in a search box).
#[test]
fn text_after_the_caret_is_not_a_completion() {
    let mut e = engine(
        Mode::ForwardBackspace,
        Config {
            experimental_features: true,
            dodge_inline_autocomplete: true,
            autocomplete_fix: crate::config::AutocompleteFix::Raw,
            ..Config::default()
        },
    );
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    e.set_client(Some("gnome-shell".into()));
    // A search box reports the whole line: our word, then someone else's text.
    e.set_surrounding("ngoai ket qua".into(), 5);
    assert!(
        !e.completion_selection_stands(),
        "the caret with text after it says nothing about a completion"
    );
}

/// The user's own Backspace is never a rewrite: a standing completion must not
/// spend a character of our text on it. Chrome's search box showed `push` +
/// Backspace arriving as `pusú`.
#[test]
fn the_users_backspace_never_pays_for_the_completion() {
    let mut e = engine(
        Mode::Flow,
        Config {
            experimental_features: true,
            dodge_inline_autocomplete: true,
            autocomplete_fix: crate::config::AutocompleteFix::Raw,
            ..Config::default()
        },
    );
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    e.set_client(Some("gnome-shell".into()));
    e.set_uinput_available(true);
    type_str(&mut e, "push");
    e.set_surrounding("push".into(), 4);
    e.set_surrounding_with_anchor("push and more".into(), 4, 13);
    assert!(
        e.completion_selection_stands(),
        "the report does show a completion"
    );
    let actions = e.backspace().expect("backspace");
    assert!(
        !actions.iter().any(|a| matches!(
            a,
            Action::InjectBackspaces(n) | Action::InjectMarkerBackspaces(n) if *n > 1
        )),
        "one key, one character: {actions:?}"
    );
    assert!(!e.completion_selection_stands(), "and the flag is spent");
}

#[test]
fn the_completion_report_does_nothing_with_the_fix_off() {
    for mode in [Mode::Flow, Mode::ForwardBackspace, Mode::Surrounding] {
        let mut e = engine(
            mode,
            Config {
                experimental_features: true,
                dodge_inline_autocomplete: false,
                ..Config::default()
            },
        );
        e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
        e.set_client(Some("gnome-shell".into()));
        e.set_app_name(Some("wayland:google-chrome".into()));
        e.set_surrounding("o".into(), 1);
        e.process_char('o');
        e.set_surrounding_with_anchor("opencode.ai".into(), 11, 1);
        assert!(!e.suggestions, "{mode:?}: the fix is off, nothing arms");
        assert!(
            !e.completion_selection_stands(),
            "{mode:?}: and no selection is claimed"
        );
        let actions = e.process_char('r');
        assert!(
            !actions
                .iter()
                .any(|a| matches!(a, Action::InjectBackspaces(_))),
            "{mode:?}: no extra injected delete: {actions:?}"
        );
    }
}

/// Chrome swapped which end of its omnibox selection the report calls the
/// cursor: it used to be `anchor=1 cursor=11` (caret first in `anchor`), today
/// the log shows `st anchor=selection anchor=15 cur=1` for a typed `d` behind
/// `docs.google.com`. Reading only the anchor left the address-bar fix dead,
/// and the omnibox stacked `dđ` again.
#[test]
fn a_selection_that_puts_the_caret_in_the_cursor_still_arms_the_fix() {
    // Both styles press keys while a completion stands: the selection owns the
    // caret, and the protocol delete removes the selection (the owner's `dđóc`
    // and this mode's `oỏ`). "Xoá thẳng" differs only where no completion is
    // armed, which the switch-off case below covers.
    for (fix, keys) in [
        (crate::config::AutocompleteFix::Marker, true),
        (crate::config::AutocompleteFix::Raw, true),
    ] {
        let mut e = engine(
            Mode::Flow,
            Config {
                experimental_features: true,
                dodge_inline_autocomplete: true,
                autocomplete_fix: fix,
                ..Config::default()
            },
        );
        e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
        e.set_client(Some("gnome-shell".into()));
        e.set_app_name(Some("wayland:google-chrome".into()));
        e.set_surrounding("d".into(), 1);
        e.process_char('d');
        e.set_surrounding("docs.google.com".into(), 1);
        // cursor = behind our own word, anchor = the end of the completion
        e.set_surrounding_with_anchor("docs.google.com".into(), 1, 15);
        let actions = e.process_char('d');

        let forward = actions.iter().any(|a| {
            matches!(
                a,
                Action::ForwardBackspaces(_) | Action::InjectBackspaces(_)
            )
        });
        assert_eq!(
            forward, keys,
            "{fix:?}: both styles press keys while a completion stands: {actions:?}"
        );
        assert!(
            replay(&actions).contains('đ'),
            "{fix:?}: the mark still lands: {actions:?}"
        );
    }
}

#[test]
fn a_report_that_lost_the_head_of_the_word_is_adopted() {
    // Chrome's omnibox drops its inline completion together with the
    // characters a protocol delete asked for, so the screen ends up holding a
    // suffix of the composition. Ignoring that report kept the lost head for
    // the rest of the word in every commit-as-you-type mode (the log shows it
    // in Flow, Surrounding and ForwardBackspace): each later rewrite counted a
    // character the screen no longer had. Nothing is deleted here — the
    // application's text is adopted. Preedit owns its composition and stays
    // untouched.
    for mode in [Mode::Flow, Mode::Surrounding, Mode::ForwardBackspace] {
        let mut e = Engine::new(Method::Telex, mode);
        e.set_capabilities(CAP_SURROUNDING_TEXT);
        type_str(&mut e, "tie");
        assert_eq!(e.tail(), "tie", "{mode:?}: the composition started whole");

        e.set_surrounding("ie".into(), 2);
        let actions = e.verify_surrounding(mode);
        assert!(
            actions.is_empty(),
            "{mode:?}: adopting the client's text deletes nothing: {actions:?}"
        );
        assert_eq!(
            e.tail(),
            "ie",
            "{mode:?}: the model keeps a head the client lost"
        );
    }

    let mut preedit = Engine::new(Method::Telex, Mode::Preedit);
    preedit.set_capabilities(CAP_SURROUNDING_TEXT);
    type_str(&mut preedit, "tie");
    preedit.set_surrounding("ie".into(), 2);
    let before = preedit.tail().to_string();
    preedit.verify_surrounding(Mode::Preedit);
    assert_eq!(
        preedit.tail(),
        before,
        "preedit owns its composition; a report is not evidence about it"
    );
}

#[test]
fn surrounding_repairs_swallowed_delete() {
    // The word "tie" is committed; typing the second `e` turns it into
    // `ê` by deleting 1 char and inserting `ê`. The client drops the
    // delete, so it shows `tieê` while the engine believes `tiê`.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);

    let actions = type_str(&mut e, "tie");
    assert_eq!(replay(&actions), "tie");

    // The client reports the real text (no delete has been dropped yet).
    e.set_surrounding("tie".into(), 3);

    // The tone key: engine deletes 1, commits `ê`; the client drops the
    // delete and ends up with `tieê`.
    let actions = e.process_char('e').into_iter().collect::<Vec<_>>();
    assert!(actions.contains(&Action::Commit("ê".into())), "{actions:?}");

    // The client's next SetSurroundingText reveals the drift — and the
    // swallowed rewrite delete itself (report proof): the client showed
    // `tieê`, exactly the delete-missing shape, twice in a row. The engine
    // therefore skips the doomed protocol repair and presses real Backspace
    // keys right away: delete the extra `e` plus the common suffix `ê`, then
    // re-type `ê`.
    e.set_surrounding("tieê".into(), 4);
    e.set_surrounding("tieê".into(), 4);
    let actions = e.process_char('n');
    assert_eq!(
        actions.first(),
        Some(&Action::RewriteByBackspace {
            backspaces: 2,
            commit: "ê".into()
        }),
        "{actions:?}"
    );
    // After the repair the rest of the key must still land: `tiên`.
    assert_eq!(replay_from("tieê", &actions), "tiên");
}

#[test]
fn swallowed_repairs_switch_to_backspace_injection() {
    // Regression: a client that swallows the protocol delete (Sublime
    // Text, kgx) got stuck — words duplicated and backspace appeared
    // dead. After the repair delete is swallowed too, the engine switches
    // to RewriteByBackspace: the server presses real Backspace keys and
    // re-commits the common suffix.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_capabilities(CAP_SURROUNDING_TEXT);
    type_str(&mut e, "tie");
    e.set_surrounding("tie".into(), 3);
    let _ = e.process_char('e'); // delete 1 + commit ê; client swallows the delete
    e.set_surrounding("tieê".into(), 4);
    e.set_surrounding("tieê".into(), 4);
    // The swallowed rewrite delete is already proven by the report
    // (`tieê` is exactly the delete-missing shape), so the first repair
    // goes straight to Backspace injection instead of trying a protocol
    // delete this client has just proven it drops.
    let first = e.process_char('n');
    assert!(matches!(
        first.first(),
        Some(Action::RewriteByBackspace { backspaces: 2, .. })
    ));
    assert!(e.delete_dropped(), "flag set by the report proof");

    // The client swallowed the delete but applied the commit, so it now
    // shows `tieên` where the engine believes `tiên`. A repair was
    // already attempted without effect: the engine marks the client
    // delete-dropped and switches to Backspace injection.
    e.set_surrounding("tieên".into(), 5);
    let second = e.process_char('n');
    assert!(e.delete_dropped(), "flag set after the second swallow");
    let injected = second.iter().find_map(|a| match a {
        Action::RewriteByBackspace { backspaces, commit } => Some((*backspaces, commit.clone())),
        _ => None,
    });
    // This key's own edit (delete 2 + insert "eenn", the raw restore)
    // folds into the repair: one press batch, one commit, same screen.
    assert_eq!(injected, Some((3, "eenn".into())), "{second:?}");
    assert_eq!(replay_from("tieên", &second), "tieenn", "{second:?}");
    assert!(
        !second
            .iter()
            .any(|a| matches!(a, Action::DeleteSurrounding { .. })),
        "no more protocol deletes: {second:?}"
    );
}

#[test]
fn one_late_report_does_not_condemn_the_client() {
    // The owner's log: the app reported the intermediate state after a
    // rewrite (the commit landed, the delete still pending — `púh` -> `push`
    // showed cursor 25 where the healthy length is 22), and one report was
    // enough to call the context delete-dropped. That verdict is cached per
    // app, so from then on every protocol delete was refused and every word
    // landed as raw keys until the process restarted. The shape now has to
    // repeat: a client that was one frame late is judged healthy.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_client(Some("gtk4-im:matrix".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    let _ = type_str(&mut e, "tie");
    e.set_surrounding("tie".into(), 3);
    let actions: Vec<Action> = e.process_char('e').into_iter().collect();
    assert!(actions.contains(&Action::Commit("ê".into())), "{actions:?}");
    // One frame late: the commit is there, the delete is not yet.
    e.set_surrounding("tieê".into(), 4);
    assert!(!e.delete_dropped(), "one report is not proof");
    // The next report carries the text the delete produced.
    e.set_surrounding("tiê".into(), 3);
    assert!(!e.delete_dropped(), "the delete landed after all");
    assert!(!e.drops_deletes(), "no verdict was cached");
    // The following word still rewrites through the protocol delete: `a` +
    // `a` needs delete 1 and commit `â`.
    let _ = type_str(&mut e, " a");
    e.set_surrounding("tiê a".into(), 5);
    let next: Vec<Action> = e.process_char('a').into_iter().collect();
    assert!(
        next.iter().any(|a| matches!(
            a,
            Action::DeleteSurrounding { .. } | Action::DeleteBefore(_)
        )),
        "{next:?}"
    );
    assert!(
        !next
            .iter()
            .any(|a| matches!(a, Action::RewriteByBackspace { .. })),
        "{next:?}"
    );
}

#[test]
fn delete_dropped_marks_protocol_deletes_for_the_server() {
    // The flag survives until the client changes, and every delete-like
    // repair afterwards goes through RewriteByBackspace.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_capabilities(CAP_SURROUNDING_TEXT);
    type_str(&mut e, "tie");
    e.set_surrounding("tie".into(), 3);
    let _ = e.process_char('e');
    e.set_surrounding("tieê".into(), 4);
    let _ = e.process_char('n'); // protocol repair attempted
    e.set_surrounding("tieên".into(), 5);
    let _ = e.process_char('n'); // switches to injection
    e.set_surrounding("tiên".into(), 4);
    let third = e.process_char('g');
    assert!(
        !third
            .iter()
            .any(|a| matches!(a, Action::DeleteSurrounding { .. })),
        "all later deletes are injected, not signalled: {third:?}"
    );
    assert!(e.delete_dropped());
}

#[test]
fn app_side_edit_around_the_word_is_adopted() {
    // Chrome suggestions rewrite the text AROUND the composed word; the
    // report still contains the believed word, so the engine rebuilds
    // from the real text and tone keys keep working.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    type_str(&mut e, "o");
    e.set_surrounding("x o y".into(), 3); // app inserted text around "o"
    let actions = e.process_char('n');
    assert!(!actions
        .iter()
        .any(|a| matches!(a, Action::DeleteSurrounding { .. })));
    assert!(
        !actions.iter().any(|a| matches!(a, Action::DeleteBefore(_))),
        "{actions:?}"
    );
    // Composition rebuilt from the word before the cursor.
    assert_eq!(e.wrapper.output(), "on");
}

#[test]
fn report_missing_the_word_is_ignored() {
    // A report that does not contain the believed word is stale (or the
    // user deleted it); the engine must NOT tear the composition down
    // over it — this is what used to eat characters when typing fast.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    type_str(&mut e, "tie");
    e.set_surrounding("tie".into(), 3);
    let _ = e.process_char('e'); // commit ê; client has not reported yet
    e.set_surrounding("tie".into(), 3); // stale
    let actions = e.process_char('n');
    assert!(!actions
        .iter()
        .any(|a| matches!(a, Action::DeleteSurrounding { .. })));
    assert_eq!(e.wrapper.output(), "tiên");
}

#[test]
fn surrounding_verify_ignores_preedit_mode() {
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    type_str(&mut e, "tie");
    e.set_surrounding("garbage".into(), 3);
    let actions = e.process_char('e');
    assert!(actions
        .iter()
        .any(|a| matches!(a, Action::UpdatePreedit { .. })));
    assert!(!actions
        .iter()
        .any(|a| matches!(a, Action::DeleteSurrounding { .. })));
}

// --- typed-text features ---

#[test]
fn em_dash_replaces_double_hyphen() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config {
        em_dash: true,
        mode: ModeConfig::Surrounding,
        ..Config::default()
    });
    assert_eq!(type_replay(&mut e, "a--b"), "a—b");
}

#[test]
fn em_dash_disabled_by_default() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    assert_eq!(type_replay(&mut e, "a--b"), "a--b");
}

#[test]
fn double_space_inserts_period_when_enabled() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config {
        double_space_period: true,
        mode: ModeConfig::Surrounding,
        ..Config::default()
    });
    assert_eq!(type_replay(&mut e, "a  b"), "a. b");
}

#[test]
fn double_space_disabled_by_default() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    assert_eq!(type_replay(&mut e, "a  b"), "a  b");
}

/// Regression: after a forwarded Backspace the engine kept the deleted
/// character in `last_char`, so the next one fired the pair-rewrite against
/// text that was no longer on screen and the paired delete ate the real
/// letter before it ("a-" BS "-" turned the whole "a-" into "—").
#[test]
fn em_dash_after_a_backspace_stays_literal() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config {
        em_dash: true,
        mode: ModeConfig::Surrounding,
        ..Config::default()
    });
    assert_eq!(type_replay_backspaces(&mut e, "a-\u{8}-").0, "a-");
    // The healthy pair still rewrites: "a" + "-" + "-" (no backspace).
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config {
        em_dash: true,
        mode: ModeConfig::Surrounding,
        ..Config::default()
    });
    assert_eq!(type_replay(&mut e, "a--"), "a—");
}

#[test]
fn double_space_after_a_backspace_stays_two_spaces() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config {
        double_space_period: true,
        mode: ModeConfig::Surrounding,
        ..Config::default()
    });
    assert_eq!(type_replay_backspaces(&mut e, "a \u{8} ").0, "a ");
    // The healthy pair still inserts the period.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config {
        double_space_period: true,
        mode: ModeConfig::Surrounding,
        ..Config::default()
    });
    assert_eq!(type_replay(&mut e, "a  b"), "a. b");
}

/// Regression: deleting a fired emoji and retyping the shortcode re-armed
/// the state from the stale `last_char` (':' was gone from the screen) and
/// the rewrite carried a phantom ':' in its delete count — "x:fire:" BS
/// "fire:" ate the "x".
#[test]
fn emoji_shortcode_after_a_backspace_needs_its_colon() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config {
        emoji_enabled: true,
        mode: ModeConfig::Surrounding,
        ..Config::default()
    });
    assert_eq!(
        type_replay_backspaces(&mut e, "x:fire:\u{8}fire:").0,
        "xfire:"
    );
    // A shortcode whose ':' is still on screen keeps rewriting.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config {
        emoji_enabled: true,
        mode: ModeConfig::Surrounding,
        ..Config::default()
    });
    assert_eq!(type_replay(&mut e, "x:fire:"), "x🔥");
}

#[test]
fn auto_capitalize_after_sentence_end() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config {
        auto_capitalize: true,
        ..Config::default()
    });
    assert_eq!(type_replay(&mut e, ". tieengs "), ". Tiếng ");
}

#[test]
fn auto_capitalize_also_uppercases_transformed_letters() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config {
        auto_capitalize: true,
        ..Config::default()
    });
    assert_eq!(type_replay(&mut e, "? dd "), "? Đ ");
}

#[test]
fn auto_capitalize_disabled_by_default() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    assert_eq!(type_replay(&mut e, ". tieengs "), ". tiếng ");
}

// --- macros ---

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
    // Opt in (`macro_expand_valid_words`): the same key expands.
    for mode in [Mode::Preedit, Mode::Surrounding] {
        let mut e = engine(
            mode,
            Config {
                experimental_features: true,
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
fn experimental_gate_forces_every_feature_off() {
    // Every switch on, master gate closed: the engine must behave exactly
    // like the defaults — the saved switches and values stay in the file
    // but apply nothing.
    let mut e = engine(
        Mode::Surrounding,
        Config {
            macro_expand_valid_words: true,
            echo_stale_enabled: true,
            echo_stale_ms: 400,
            ..Config::default()
        },
    );
    e.macros
        .set_entries([("cam".to_string(), "cảm ơn".to_string())].into_iter());
    assert_eq!(type_replay(&mut e, "cam "), "cam ", "macro must not expand");
    assert_eq!(
        type_replay(&mut e, "`vieejt` "),
        "`việt` ",
        "no extra bypass"
    );
    // The parked-echo wait is a plain setting since it left the gate: the
    // closed gate does not touch it.
    assert_eq!(e.echo_stale(), Duration::from_millis(400), "the saved wait");
    assert!(!e.macro_expand_valid_words);
    // Gate open: the same switches apply again.
    let mut e = engine(
        Mode::Surrounding,
        Config {
            experimental_features: true,
            macro_expand_valid_words: true,
            ..Config::default()
        },
    );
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
    e.idle_committed = Some(("viet".into(), "viet".into()));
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
    for c in "ttlt".chars() {
        e.process_char(c);
    }
    // The client only reports two characters before the caret.
    e.set_surrounding("tt".into(), 2);
    let actions = e.process_char(' ');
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

// --- auto-restore ---

#[test]
fn auto_restore_returns_english_word() {
    // One switch ("Khôi phục từ không phải tiếng Việt") drives both bamboo's
    // per-key revert and this word-end restore: with it on, an English word
    // ends as the raw keystrokes.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config::default());
    // Whatever bamboo produced mid-word, at the word end the raw keys
    // "windowf" must be what the application ends up with.
    assert_eq!(type_replay(&mut e, "windowf "), "windowf ");
}

#[test]
fn auto_restore_keeps_vietnamese_words() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config {
        ..Config::default()
    });
    assert_eq!(type_replay(&mut e, "vieejt "), "việt ");
}

#[test]
fn an_unfinished_syllable_goes_back_to_its_keys_at_the_word_end() {
    // `đuo` is a valid prefix but not a syllable, and a closed word that cannot
    // become one gives its raw keys back: the prefix verdict belongs to the
    // word still being typed, not to the one the user ended.
    for mode in [Mode::Preedit, Mode::Surrounding] {
        let mut config = Config {
            ..Config::default()
        };
        config.mode = mode.into();
        assert_eq!(
            type_replay(&mut engine(mode, config), "dduo "),
            "dduo ",
            "{mode:?}"
        );
    }
}

#[test]
fn preedit_shows_a_valid_prefix_without_flicker() {
    // The preedit must not flash the raw keys while a valid prefix grows
    // (`đuo`, `đuoc` stay composed). The client commits what it shows, so
    // a click there commits `đuoc`, not `dduoc`.
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    let actions = type_str(&mut e, "dduoc");
    let shown: Vec<&str> = actions
        .iter()
        .filter_map(|a| match a {
            Action::UpdatePreedit { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(
        shown.contains(&"đuo") && shown.contains(&"đuoc"),
        "{shown:?}"
    );
    assert!(
        !shown.iter().any(|t| t.starts_with("dd")),
        "no raw flicker: {shown:?}"
    );
}

#[test]
fn undone_mark_is_not_restored_at_word_end() {
    // "tê" + 'e' → "tee": the user undid the mark on purpose, so the raw
    // keys ("teee") no longer describe what they want. bamboo marks the
    // result invalid and auto-restore used to put the raw keys back the
    // moment space arrived — "teen" flashed to "teeen". Same for the
    // mark-undo chain "tô" + 'o' + 'l' (internally "toool", visibly
    // "tool"). Check every display mode: preedit used to commit bamboo's
    // poisoned internal string instead of the visible one.
    for mode in [Mode::Preedit, Mode::Surrounding] {
        let mut config = Config {
            ..Config::default()
        };
        config.mode = mode.into();
        assert_eq!(
            type_replay(&mut engine(mode, config), "teeen "),
            "teen ",
            "{mode:?}"
        );
        let mut config = Config {
            ..Config::default()
        };
        config.mode = mode.into();
        assert_eq!(
            type_replay(&mut engine(mode, config), "toool "),
            "tool ",
            "{mode:?}"
        );
    }
}

#[test]
fn an_english_word_that_dropped_a_mark_is_still_restored() {
    // The owner's `deepseek`: bamboo drops the circumflex mid-word (`dếp` +
    // `e` shows `dépe`), and the word-end restore must not read that as the
    // user undoing a mark — it only exempts words whose tone key was undone.
    for mode in [Mode::Preedit, Mode::Surrounding, Mode::ForwardBackspace] {
        let mut e = Engine::new(Method::Telex, mode);
        e.apply_config(&Config {
            mode: mode.into(),
            ..Config::default()
        });
        e.set_client(Some("gtk4-im:test".into()));
        e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
        assert_eq!(type_replay(&mut e, "deepseek "), "deepseek ", "{mode:?}");
    }
}

#[test]
fn english_word_without_undo_is_still_restored() {
    // The undo exemption must not disable the restore altogether: a plain
    // invalid word still gets its raw keys back.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config::default());
    assert_eq!(type_replay(&mut e, "windowf "), "windowf ");
}

#[test]
fn adjacent_digits_are_all_forwarded() {
    // Regression: digits used to delete the text before them (bamboo
    // clears its composition); each digit after another digit must land.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    assert_eq!(type_replay(&mut e, "1223344"), "1223344");
}

#[test]
fn digit_after_a_word_keeps_the_word() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    assert_eq!(type_replay(&mut e, "xin chào9"), "xin chào9");
}

#[test]
fn underscore_ends_the_word_and_is_kept() {
    // bamboo-core clears its composition on '_' just like on digits; the
    // word must be finished at '_' and the '_' itself forwarded (it used
    // to delete the word). The letters after it start a new word, as with
    // any terminator.
    for mode in [Mode::Preedit, Mode::Surrounding] {
        assert_eq!(typed(mode, "abc_bcd2"), "abc_bcd2", "{mode:?}");
        assert_eq!(typed(mode, "xin chào_"), "xin chào_", "{mode:?}");
    }
}

#[test]
fn repeated_letters_do_not_duplicate_in_any_mode() {
    // Bug 1: "teen"/"tool"/"need" — typing the repeated key that undoes
    // a mark (ee → ê → e) used to add an extra character on screen and
    // again at the word boundary. The visible word must stay exactly
    // what the user sees, in every display mode.
    for mode in [Mode::Preedit, Mode::Surrounding] {
        assert_eq!(typed(mode, "teeen "), "teen ", "{mode:?}");
        assert_eq!(typed(mode, "teee "), "tee ", "{mode:?}");
        assert_eq!(typed(mode, "toool "), "tool ", "{mode:?}");
        assert_eq!(typed(mode, "tool "), "tool ", "{mode:?}");
        assert_eq!(typed(mode, "need "), "need ", "{mode:?}");
        // Consecutive terminators must not re-commit the finished word
        // from a stale visible-output override.
        assert_eq!(typed(mode, "toool11"), "tool11", "{mode:?}");
        assert_eq!(typed(mode, "toool  "), "tool  ", "{mode:?}");
    }
}

/// Regression for the slice-based verify: a long report whose prefix ends
/// with a fragment containing the tail far from the caret (unanchored) is
/// ignored, never repaired.
#[test]
fn unanchored_tail_in_a_long_report_is_ignored() {
    // Chrome's find bar reports a page fragment containing the word with the
    // caret far past it; adopting that text used to delete the real input.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    type_str(&mut e, "tooi ");
    let mut page = "t".repeat(4000);
    page.push_str("tooi noisy fragment");
    let len = page.chars().count();
    e.set_surrounding(page, len as u32);
    // The next key verifies against a report whose prefix does not end with
    // the tail: the unanchored-tail case must ignore it, not repair.
    let actions = type_str(&mut e, "x");
    assert!(
        !actions
            .iter()
            .any(|a| matches!(a, Action::DeleteSurrounding { .. })),
        "{actions:?}"
    );
}

/// The verification compares string slices now; a long report with the caret
/// at its end (the normal healthy path) must still classify as healthy.
#[test]
fn long_report_with_the_tail_at_the_caret_is_healthy() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    type_str(&mut e, "tooi ");
    let mut doc = "x".repeat(20_000);
    doc.push_str("tôi ");
    let len = doc.chars().count();
    e.set_surrounding(doc, len as u32);
    let actions = type_str(&mut e, "x");
    assert!(
        !actions
            .iter()
            .any(|a| matches!(a, Action::DeleteSurrounding { .. })),
        "healthy tail must not trigger a repair: {actions:?}"
    );
    // The replay covers only this key: the plain commit of the typed char.
    assert_eq!(replay(&actions), "x");
}

#[test]
fn report_with_the_word_far_from_the_caret_is_ignored() {
    // Chrome's find bar reports a page fragment that merely contains the
    // typed word, with the caret far past it. Adopting that text synced
    // the wrapper to the page and the next key deleted the real input
    // ("em tun" → "g"). The word must be anchored at the caret.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_client(Some("gnome-shell".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    for c in "em tun".chars() {
        e.process_char(c);
    }
    e.set_surrounding("em tung tăng lăng xăng nhìn bầu trời".into(), 36);
    let actions = e.process_char('g');
    assert!(
        !actions.iter().any(|a| matches!(
            a,
            Action::DeleteBefore(_) | Action::DeleteSurrounding { .. }
        )),
        "must not delete the real input: {actions:?}"
    );
    assert_eq!(
        e.wrapper.output(),
        "tung",
        "composition stays on the typed word"
    );
}

#[test]
fn inline_suggestions_switch_later_words_to_preedit() {
    // Chrome appends inline autocomplete after the caret mid-word. Its
    // rewrite delete is dropped and a repair would crash mutter, so later
    // words are shown as preedit (no rewrite delete needed). The address-bar
    // fix is on by default now, so the fallback is exercised with it off.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config {
        dodge_inline_autocomplete: false,
        ..Config::default()
    });
    e.set_client(Some("gnome-shell".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    let mut text = String::new();
    for c in "em tun".chars() {
        e.process_char(c);
        text.push(c);
        let n = text.chars().count() as u32;
        e.set_surrounding(text.clone(), n);
    }
    // Suggestion appears after the caret: "em tun|g tăng lăng xăng…".
    e.set_surrounding("em tung tăng lăng xăng".into(), 6);
    let _ = e.process_char(' ');
    let next = e.process_char('t');
    assert!(
        next.iter()
            .any(|a| matches!(a, Action::UpdatePreedit { .. })),
        "the next word must use preedit: {next:?}"
    );
}

#[test]
fn unknown_client_without_surrounding_uses_injection() {
    // XIM/XWayland apps (Sublime Text, JetBrains XToolkit) never send
    // FocusInId: client=None and no surrounding report. Injection is the
    // only working delete transport there, and `None` is not a
    // mutter-relayed context.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_capabilities(CAP_PREEDIT_TEXT);
    e.set_uinput_available(true);
    assert_eq!(e.client(), None);
    for c in "tie".chars() {
        e.process_char(c);
    }
    let actions = e.process_char('e');
    assert!(
        actions.iter().any(|a| matches!(a, Action::DeleteBefore(1))),
        "delete allowed through injection: {actions:?}"
    );
}

#[test]
fn mutter_client_without_surrounding_never_deletes() {
    // Same shape as above, but a known mutter relay has no working
    // transport before its first report: raw-forward instead.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_client(Some("gnome-shell".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT);
    e.set_uinput_available(true);
    for c in "tie".chars() {
        e.process_char(c);
    }
    let actions = e.process_char('e');
    assert!(
        !actions.iter().any(|a| matches!(a, Action::DeleteBefore(_))),
        "relay must not delete before a report: {actions:?}"
    );
}

#[test]
fn toolbox_keeps_single_letter_after_an_undone_mark() {
    // Preedit used to show "tooolbox": the undone circumflex left bamboo's
    // internal output longer than the visible text, and the tracker
    // trusted it. Both spellings must come out as typed.
    for mode in [Mode::Preedit, Mode::Surrounding] {
        assert_eq!(typed(mode, "tooolbox "), "toolbox ", "{mode:?}");
        assert_eq!(typed(mode, "toolbox "), "toolbox ", "{mode:?}");
        assert_eq!(typed(mode, "tooolb "), "toolb ", "{mode:?}");
    }
}

#[test]
fn every_mode_keeps_text_when_digits_arrive() {
    // Bug 2: a digit used to clear bamboo's composition, which replayed
    // as "delete the whole word". Digits now end the word and are always
    // forwarded — including consecutive digits and digits after a word
    // with no space before them. Same for '_' (Shift+-).
    for mode in [Mode::Preedit, Mode::Surrounding] {
        assert_eq!(typed(mode, "1234"), "1234", "{mode:?}");
        assert_eq!(typed(mode, "1223344"), "1223344", "{mode:?}");
        assert_eq!(typed(mode, "xin chào9"), "xin chào9", "{mode:?}");
        assert_eq!(typed(mode, "xin chào1234"), "xin chào1234", "{mode:?}");
        assert_eq!(typed(mode, "tieengs1"), "tiếng1", "{mode:?}");
        assert_eq!(typed(mode, "abc_bcd2"), "abc_bcd2", "{mode:?}");
    }
}

#[test]
fn reset_commits_visible_preedit_after_a_capability_flip() {
    // Bug 3 support: a caret move commits the pending preedit before the
    // key is forwarded. The daemon can flip capabilities mid-word; the
    // word is already visible, so reset must still commit it instead of
    // hiding it (which lost the word) and preedit_commit_pending must
    // still report it.
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    e.set_client(Some("gnome-shell".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT);
    for c in "tung".chars() {
        e.process_char(c);
    }
    e.set_capabilities(0); // preedit capability gone mid-word
    assert!(e.preedit_commit_pending());
    assert!(e.reset().contains(&Action::Commit("tung".into())));
}

#[test]
fn apply_config_commits_visible_preedit_instead_of_dropping_it() {
    // A config hot-reload (mode cycle between test rounds, GUI menu
    // change) rebuilds the bamboo engine underneath a pending preedit.
    // The rebuild must commit the word that is on screen first, or the
    // last word of a preedit round disappears ("...và" lost "mùa").
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    e.set_client(Some("gnome-shell".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT);
    for c in "muaf".chars() {
        e.process_char(c);
    }
    // any config change forces the wrapper rebuild (mode switch does too)
    let mut config = Config::default();
    config.free_tone_marking = !config.free_tone_marking;
    let actions = e.apply_config(&config);
    assert!(
        actions.contains(&Action::Commit("mùa".into())),
        "{actions:?}"
    );
    // composition is gone afterwards, so a second apply must not re-commit
    assert!(e.apply_config(&Config::default()).is_empty());
}

#[test]
fn apply_config_mode_switch_commits_pending_preedit() {
    // Changing only the display mode mid-word (the cycle hotkey / the
    // test tool's config rewrite) must also commit, not drop, the word.
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    e.set_client(Some("gnome-shell".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT);
    for c in "muaf".chars() {
        e.process_char(c);
    }
    let config = Config {
        mode: Mode::Surrounding.into(),
        ..Config::default()
    };
    let actions = e.apply_config(&config);
    assert!(
        actions.contains(&Action::Commit("mùa".into())),
        "{actions:?}"
    );
}

#[test]
fn auto_restore_can_be_disabled() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config {
        auto_correct: false,
        ..Config::default()
    });
    let actions = type_str(&mut e, "windowf ");
    let end = replay(&actions);
    // Whatever bamboo produced, it must NOT be rewritten back to raw keys
    // at the word end.
    let restored = actions
        .iter()
        .any(|a| matches!(a, Action::DeleteBefore(n) if *n > 3))
        && actions.contains(&Action::Commit("windowf".into()));
    assert!(!restored, "restore must be off: {end:?}");
}

#[test]
fn w2u_and_bracket_flow_through_the_config() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config {
        w2u: crate::config::W2uConfig::Everywhere,
        ..Config::default()
    });
    assert_eq!(type_replay(&mut e, "nhw "), "như ");
}

#[test]
fn tail_tracks_forwarded_and_committed_chars() {
    // Regression guard: `tail` must count plain passthrough letters too,
    // or macro/restore deletions would miss them.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    type_str(&mut e, "ab");
    assert_eq!(e.tail, "ab");
}

// --- OFF / Default Typing / uinput-mode fallbacks (phase 6) ---

#[test]
fn off_mode_forwards_raw_keys_but_keeps_macros() {
    let mut e = Engine::new(Method::Telex, Mode::Off);
    // apply_config would reset the mode to the config's, so carry it here.
    e.apply_config(&Config {
        macro_in_off_mode: true,
        mode: ModeConfig::Off,
        ..Config::default()
    });
    e.macros
        .set_entries([("gs".to_string(), "giờ sáng".to_string())].into_iter());
    assert_eq!(type_replay(&mut e, "vieetj "), "vieetj ");
    assert_eq!(type_replay(&mut e, "gs "), "giờ sáng ");
}

#[test]
fn off_mode_backspace_belongs_to_the_app() {
    let mut e = Engine::new(Method::Telex, Mode::Off);
    assert_eq!(type_replay(&mut e, "vieetj"), "vieetj");
    assert!(e.backspace().is_none());
}

#[test]
fn flow_without_backend_types_through_forward_backspace() {
    // Flow without /dev/uinput: the walk downgrades to the forwarded
    // transport — commit-as-you-type with the tone rewrites erasing
    // through forwarded Backspaces; preedit never stands in. The guard
    // keeps this test's own fallback log line out of the counting test's
    // redirected log file (they share the process-wide log globals).
    let _guard = crate::debug_log::test_guard();
    let mut e = Engine::new(Method::Telex, Mode::Flow);
    e.set_uinput_available(false);
    e.set_capabilities(CAP_PREEDIT_TEXT);
    let actions = type_str(&mut e, "vieetj");
    assert!(
        actions.iter().any(|a| matches!(
            a,
            Action::ForwardBackspaces(_)
                | Action::DeleteBefore(_)
                | Action::DeleteSurrounding { .. }
        )),
        "the downgrade must serve the word: {actions:?}"
    );
    assert!(
        !actions
            .iter()
            .any(|a| matches!(a, Action::UpdatePreedit { .. })),
        "no backend never renders preedit: {actions:?}"
    );
    assert!(e.flow_needs_backend());
    assert_eq!(replay(&actions), "việt");
}

#[test]
fn flow_runs_on_the_relay() {
    // The 31/10 belief ("injection never reaches a relayed app") was
    // refuted by the 08/11 re-measurement: injection, echoes, deletes and
    // commits all land on a mutter relay — what raced was the ordering,
    // fixed by the parked batch. A relayed context now types through the
    // uinput mode like a direct one.
    let mut e = Engine::new(Method::Telex, Mode::Flow);
    e.set_uinput_available(true);
    // A mutter-owned IBus context (type_str would replace None).
    e.set_client(Some("gnome-shell:gnome-shell".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT);
    let actions = type_str(&mut e, "vieetj ");
    assert!(
        !actions
            .iter()
            .any(|a| matches!(a, Action::UpdatePreedit { .. })),
        "{actions:?}"
    );
    let batch = e
        .per_key_park
        .as_ref()
        .map(|(_, t)| t.clone())
        .expect("the relay must run the per-key rewrite");
    assert_eq!(
        batch, "việt ",
        "the word and its terminator coalesce into the parked batch"
    );
    assert!(
        !actions.iter().any(|a| matches!(a, Action::Forward)),
        "no forwarded key races the parked batch: {actions:?}"
    );
}

#[test]
fn parked_commit_flushes_only_past_its_deadline() {
    // Measured on a mutter relay (08/11): the app applies the forwarded
    // Backspaces a beat behind the commit channel, and a commit emitted
    // with the last echo overtook the final deletes ("titiến"). The
    // server parks it; the main-loop tick delivers it past the deadline.
    let mut e = Engine::new(Method::Telex, Mode::Flow);
    e.park_commit(
        "tiếng".into(),
        Duration::from_millis(Config::default().echo_apply_grace_ms),
    );
    assert!(e.has_deferred());
    assert!(
        e.tick().is_empty(),
        "before the deadline nothing is deliverable"
    );
    assert!(
        e.ms_until_tick().is_some(),
        "the loop must wake for the deadline"
    );
    // Backdate the park deadline instead of sleeping through it.
    let parked = std::mem::take(&mut e.timed_commits);
    e.timed_commits = parked
        .into_iter()
        .map(|(_, text)| (Instant::now() - Duration::from_millis(10), text))
        .collect();
    assert_eq!(
        e.tick(),
        vec![Action::Commit("tiếng".into())],
        "past the deadline the tick delivers the commit"
    );
    assert!(!e.has_deferred());
}

#[test]
fn parked_commit_flushes_when_forced() {
    // A focus change must not strand the parked commit: delivering late
    // beats never (the same rule as the echo deferral).
    let mut e = Engine::new(Method::Telex, Mode::Flow);
    e.park_commit("việt".into(), Duration::from_secs(60));
    assert_eq!(e.flush_deferred(), vec!["việt".to_string()]);
    assert!(!e.has_deferred());
}

// --- flow per-key display ---

fn per_key_engine(mode: Mode) -> Engine {
    let mut e = engine(
        mode,
        Config {
            experimental_features: true,
            ..Config::default()
        },
    );
    e.set_uinput_available(true);
    e
}

/// `per_key_engine` with the Backspace row's second dropdown on "Lấy lại phím
/// dấu": a tone key typed last comes back before the delete model runs.
fn per_key_engine_taking_the_key_back(mode: Mode) -> Engine {
    let mut e = engine(
        mode,
        Config {
            experimental_features: true,
            backspace_tone_follow_style: false,
            ..Config::default()
        },
    );
    e.set_uinput_available(true);
    e
}

/// Backdate the per-key batch's deadline and run the tick — the parked
/// commit becomes deliverable exactly as the main loop would deliver it.
fn flush_per_key(e: &mut Engine) -> Vec<Action> {
    if let Some((deadline, _)) = e.per_key_park.as_mut() {
        *deadline = Instant::now() - Duration::from_millis(1);
    }
    e.tick()
}

#[test]
fn flow_per_key_commits_across_flush_boundaries() {
    // With the switch on, the keys coalesce into one in-flight batch; the
    // main loop delivers it past the grace deadline. After a flush, the
    // next mark key erases the landed text and re-parks: the screen shows
    // `ê` the moment the second `e` lands (once the batch flushes).
    let mut e = per_key_engine(Mode::Flow);
    let actions = type_str(&mut e, "tie");
    assert!(
        !actions
            .iter()
            .any(|a| matches!(a, Action::Commit(_) | Action::Forward)),
        "a burst commits nothing inline: {actions:?}"
    );
    assert_eq!(e.tail, "tie");
    let actions = flush_per_key(&mut e);
    assert_eq!(
        actions,
        vec![Action::CommitNow("tie".into())],
        "{actions:?}"
    );
    assert!(e.per_key_park.is_none());
    // The mark key: erase the landed `e`, re-park `ê`.
    let actions = type_str(&mut e, "e");
    assert!(
        actions.contains(&Action::InjectBackspaces(1)),
        "{actions:?}"
    );
    let actions = flush_per_key(&mut e);
    assert_eq!(actions, vec![Action::CommitNow("ê".into())], "{actions:?}");
    assert_eq!(e.tail, "tiê");
}

#[test]
fn flow_per_key_burst_coalesces_into_one_commit() {
    // Fast typing (no flush between keys) coalesces: nothing lands
    // mid-burst, no deletes are needed (the app holds nothing of ours),
    // and the whole word arrives as ONE commit when the burst pauses.
    let mut e = per_key_engine(Mode::Flow);
    let actions = type_str(&mut e, "tieeng");
    assert!(
        !actions
            .iter()
            .any(|a| matches!(a, Action::Commit(_) | Action::Forward)),
        "a burst commits nothing inline: {actions:?}"
    );
    assert!(
        !actions
            .iter()
            .any(|a| matches!(a, Action::InjectBackspaces(_))),
        "nothing landed, nothing to erase: {actions:?}"
    );
    assert_eq!(e.tail, "tiêng");
    let batch = e
        .per_key_park
        .as_ref()
        .map(|(_, t)| t.clone())
        .expect("the batch is pending");
    assert_eq!(batch, "tiêng");
    let actions = flush_per_key(&mut e);
    assert_eq!(
        actions,
        vec![Action::CommitNow("tiêng".into())],
        "one commit for the whole burst"
    );
}

#[test]
fn per_key_delay_follows_the_configured_value() {
    let mut e = engine(
        Mode::Flow,
        Config {
            experimental_features: true,
            flow_per_key_delay_ms: 200,
            ..Config::default()
        },
    );
    e.set_uinput_available(true);
    let start = Instant::now();
    type_str(&mut e, "t");
    let (deadline, _) = e.per_key_park.as_ref().expect("per-key batch parked");
    let lag = deadline.duration_since(start);
    assert!(
        lag > Duration::from_millis(150) && lag < Duration::from_millis(250),
        "park deadline must follow the configured 200 ms, got {lag:?}"
    );
}

#[test]
fn per_key_delay_clamps_out_of_range_values() {
    // 0 is allowed by owner decision (the clamp protects against nonsense
    // values, the floor stays open).
    let e = engine(
        Mode::Flow,
        Config {
            flow_per_key_delay_ms: 0,
            ..Config::default()
        },
    );
    assert_eq!(e.per_key_delay(), Duration::from_millis(0));
    let e = engine(
        Mode::Flow,
        Config {
            flow_per_key_delay_ms: 700,
            ..Config::default()
        },
    );
    assert_eq!(e.per_key_delay(), Duration::from_millis(500));
    assert_eq!(
        Engine::new(Method::Telex, Mode::Flow).per_key_delay(),
        Duration::from_millis(20),
        "the engine default follows the config default"
    );
}

#[test]
fn per_key_commit_waits_past_its_own_injection() {
    // The server injects the batch's Backspaces on the engine's own thread,
    // a pacing gap after each, and reports them once that returned: four
    // take the whole park delay, so a deadline counted from the key press is
    // already past. A commit sent in that same loop pass reaches the client
    // before the compositor has forwarded the Backspaces, and they erase the
    // new text instead of the old.
    let mut e = per_key_engine(Mode::Flow);
    // The raw keys have landed: the rewrite starts from them.
    type_str(&mut e, "huong");
    flush_per_key(&mut e);
    let actions = type_str(&mut e, "w");
    assert!(
        actions.contains(&Action::InjectBackspaces(4)),
        "{actions:?}"
    );
    if let Some((deadline, _)) = e.per_key_park.as_mut() {
        *deadline = Instant::now() - Duration::from_millis(1);
    }
    // What the server reports once the paced injection returned.
    e.add_injected(4);
    let actions = e.tick();
    assert!(
        !actions.iter().any(|a| matches!(a, Action::CommitNow(_))),
        "the commit left before its Backspaces were forwarded: {actions:?}"
    );
    // The paced injection returned: the echoes come back and are forwarded.
    for _ in 0..4 {
        assert!(e.take_injected_echo(), "each injected Backspace echoes");
    }
    // One delay past the last Backspace, the commit goes.
    let actions = flush_per_key(&mut e);
    assert_eq!(
        actions,
        vec![Action::CommitNow("ương".into())],
        "{actions:?}"
    );
}

#[test]
fn flow_backspace_retrack_works_without_the_switch() {
    // Retrack is standard Flow code, not an experiment: `tungf` ␣ commits
    // `tùng `; Backspace deletes the last screen character — the shortened
    // screen is re-tracked when the pop search cannot (a tone outliving its
    // key), and the next tone key keeps editing the word: `tùn` + `s` lands
    // `tún ` at word end, not the literal `tùns`. No experimental switch
    // involved (default config, gate closed). UnikeyWalk is the setting
    // whose Backspace reaches that shortened screen: ToneFirst drops the
    // tone first (`tùng` -> `tung`, pinned by the probe suite).
    let mut e = engine(
        Mode::Flow,
        Config {
            backspace_tone: BackspaceToneConfig::UnikeyWalk,
            ..Config::default()
        },
    );
    e.set_uinput_available(true);
    type_str(&mut e, "tungf ");
    let actions = flush_per_key(&mut e);
    assert_eq!(
        actions,
        vec![Action::CommitNow("tùng ".into())],
        "{actions:?}"
    );
    // Backspace over the trailing space: the pop search has no raw keys
    // (the word ended), the re-encoder rebuilds the composition.
    e.backspace();
    assert_eq!(e.tail, "tùng");
    assert!(
        e.wrapper.has_composition(),
        "the word must come back live after the Backspace"
    );
    // Backspace over the `g`: the pop search matches now (unikey walk).
    e.backspace();
    assert_eq!(e.tail, "tùn");
    // The tone key replaces the mark; the word end delivers `tún ` as
    // screen math: the app holds `tùns`, so the rewrite erases the `ns`
    // inline and the parked batch inserts `ún ` right after the `tù`.
    let actions = type_str(&mut e, "s ");
    assert_eq!(actions, vec![Action::InjectBackspaces(2)], "{actions:?}");
    let actions = flush_per_key(&mut e);
    assert_eq!(
        actions,
        vec![Action::CommitNow("ún ".into())],
        "{actions:?}"
    );
}

#[test]
fn flow_backspace_restores_the_undone_mark_without_the_switch() {
    // The restore is standard code too: `chào` + `f` undoes the mark (the
    // screen shows the raw `chaof`); Backspace pops that key and the
    // deferred correction gives the mark back with the user's "Backspace
    // xóa dấu" setting — `chào` returns, like the inline modes. No
    // experimental switch involved (default config, gate closed).
    let mut e = engine(
        Mode::Flow,
        // Pinned: the case exercises the deferred correction, so the window
        // must outlast the key release it waits for.
        Config {
            flow_backspace_restore_delay_ms: 150,
            backspace_tone: BackspaceToneConfig::ToneFirst,
            ..Config::default()
        },
    );
    e.set_uinput_available(true);
    type_str(&mut e, "chaoff");
    flush_per_key(&mut e);
    assert_eq!(e.tail, "chaof");
    let actions = e.backspace().expect("backspace");
    assert_eq!(actions, vec![Action::Forward], "{actions:?}");
    assert!(
        e.deferred_fix.is_some(),
        "the mark restore must be scheduled"
    );
    // The correction waits for the key release, then lands on the main
    // loop: the rewrite erases the raw key and re-commits the marked word.
    e.note_backspace_released();
    if let Some((deadline, _)) = e.deferred_fix.as_mut() {
        *deadline = Instant::now() - Duration::from_millis(1);
    }
    let actions = e.tick();
    assert!(e.deferred_fix.is_none(), "the fix must have landed");
    assert_eq!(
        actions,
        vec![Action::InjectBackspaces(2)],
        "the fix erases the raw key's screen chars: {actions:?}"
    );
    assert_eq!(e.tail, "chào");
    assert!(
        e.wrapper.has_composition(),
        "the word is live again, ready for the next mark key"
    );
    let actions = flush_per_key(&mut e);
    assert_eq!(actions, vec![Action::CommitNow("ào".into())], "{actions:?}");
}

#[test]
fn flow_per_key_tonefirst_fold_keeps_every_screen_char() {
    // A key typed inside the restore window after a ToneFirst Flow
    // Backspace folds the pending tone fix into its batch. The pop keeps
    // in the wrapper the letter the user's Backspace deleted from the
    // screen (`tung` in the wrapper, `tùn` on screen), so the fold must
    // not apply the wrapper's delta to the screen directly: that erased
    // the leading `t` (`InjectBackspaces(3)`, screen `úng`).
    let mut e = engine(
        Mode::Flow,
        Config {
            // Same pinned window: the fold needs a fix still pending.
            flow_backspace_restore_delay_ms: 150,
            backspace_tone: BackspaceToneConfig::ToneFirst,
            ..Config::default()
        },
    );
    e.set_uinput_available(true);
    type_str(&mut e, "tungf ");
    flush_per_key(&mut e); // "tùng " lands
    assert_eq!(e.tail, "tùng ");
    e.backspace(); // the terminator goes; the word comes back live
    assert_eq!(e.tail, "tùng");
    let actions = e.backspace().expect("backspace");
    assert_eq!(actions, vec![Action::Forward], "{actions:?}");
    assert!(e.deferred_fix.is_some(), "the tone fix must be scheduled");
    assert_eq!(e.tail, "tùn");
    // Fast `s` lands inside the window: the fix folds into this key's
    // batch and the screen keeps every character.
    let actions = type_str(&mut e, "s");
    assert_eq!(actions, vec![Action::InjectBackspaces(2)], "{actions:?}");
    assert_eq!(e.tail, "túng");
    assert!(
        e.deferred_fix.is_none(),
        "the fix folded into the key's batch"
    );
    let actions = flush_per_key(&mut e);
    assert_eq!(
        actions,
        vec![Action::CommitNow("úng".into())],
        "{actions:?}"
    );
    assert_eq!(e.tail, "túng");
}

#[test]
fn flow_per_key_word_end_carries_the_terminator_in_the_batch() {
    // The word-end terminator joins the coalesced batch — a forwarded key
    // would race the pending commit on a relay.
    let mut e = per_key_engine(Mode::Flow);
    let actions = type_str(&mut e, "tieengs ");
    assert!(
        !actions.iter().any(|a| matches!(a, Action::Forward)),
        "the terminator must not forward past the batch: {actions:?}"
    );
    let batch = e
        .per_key_park
        .as_ref()
        .map(|(_, t)| t.clone())
        .expect("the batch is pending");
    assert_eq!(batch, "tiếng ");
    let actions = flush_per_key(&mut e);
    assert_eq!(actions, vec![Action::CommitNow("tiếng ".into())]);
    assert_eq!(e.tail, "tiếng ");
}

#[test]
fn flow_per_key_backspace_forwards_and_keeps_tracking() {
    // After a flush the word has landed; the user's real Backspace deletes
    // its last character through the pass-through path — zero injections,
    // the transport that loses echo presses on a relay is gone entirely.
    // The reverse-map pops the mark key so the word stays tracked.
    // WholeChar is the setting whose Backspace IS that screen-character
    // delete; under ToneFirst the Backspace undoes the raw key instead and
    // the screen correction lands deferred (the probe suite pins it).
    let mut e = tone_engine(
        MethodConfig::Telex,
        Mode::Flow,
        BackspaceToneConfig::WholeChar,
    );
    e.set_uinput_available(true);
    type_str(&mut e, "tie");
    flush_per_key(&mut e); // "tie" lands
    let actions = type_str(&mut e, "e"); // the mark: erase the landed `e`
    assert!(
        actions.contains(&Action::InjectBackspaces(1)),
        "{actions:?}"
    );
    flush_per_key(&mut e); // `ê` lands
    assert_eq!(e.tail, "tiê");
    let actions = e.backspace().expect("backspace");
    assert_eq!(actions, vec![Action::Forward], "{actions:?}");
    assert!(e.per_key_park.is_none());
    // The screen's last character (`ê`) is gone — the text-editing model:
    // the reverse-map popped both raw `e` keys behind it.
    assert_eq!(e.tail, "ti");
    // Tracking survived: the retyped key appends through the batch.
    type_str(&mut e, "e");
    assert_eq!(
        e.per_key_park.as_ref().map(|(_, t)| t.as_str()),
        Some("e"),
        "the word is still tracked after the backspace"
    );
    flush_per_key(&mut e);
    assert_eq!(e.tail, "tie");
}

#[test]
fn flow_per_key_macro_rewrites_the_landed_tail() {
    // The word-end macro erases what the app actually holds (the landed
    // tail after a flush) and parks the expansion with the terminator.
    let mut e = per_key_engine(Mode::Flow);
    e.macros
        .set_entries([("zz".to_string(), "CLIP".to_string())].into_iter());
    type_str(&mut e, "zz");
    flush_per_key(&mut e); // "zz" lands
    let actions = type_str(&mut e, " "); // word end: the macro expands
    assert!(
        actions.contains(&Action::InjectBackspaces(2)),
        "the landed tail is erased: {actions:?}"
    );
    let actions = flush_per_key(&mut e);
    assert_eq!(actions, vec![Action::CommitNow("CLIP ".into())]);
}

#[test]
fn flow_per_key_word_end_never_erases_previous_words() {
    // Regression (owner report): typing the second word's mark erased the
    // FIRST word — the word-end coalesce diffed the bare word against the
    // whole-screen tail and erased everything before it ("tôi cảm" ->
    // "cảm "). The tail is the word's region only: the diff and the erase
    // stay inside the word, and the previous words are never touched.
    let mut e = per_key_engine(Mode::Flow);
    let mut all = Vec::new();
    all.extend(type_str(&mut e, "tôi "));
    all.extend(flush_per_key(&mut e)); // "tôi " lands
    all.extend(type_str(&mut e, "camr ")); // word 2 coalesces
    all.extend(flush_per_key(&mut e)); // "cảm " lands
    let deletes: Vec<u32> = all
        .iter()
        .filter_map(|a| match a {
            Action::InjectBackspaces(n) => Some(*n),
            _ => None,
        })
        .collect();
    assert!(
        deletes.is_empty(),
        "no erase may reach past the current word: {deletes:?} in {all:?}"
    );
    // Two landed commits: the first word, then the second with its mark.
    let commits: Vec<&str> = all
        .iter()
        .filter_map(|a| match a {
            Action::CommitNow(t) => Some(t.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(commits, vec!["tôi ", "cảm "], "{all:?}");
    assert_eq!(e.tail, "cảm ");
}

#[test]
fn flow_per_key_legacy_charset_rewrites_the_tail() {
    // Legacy encodings change the character count: the per-key batch
    // carries the whole re-encoded tail, diffed against what landed.
    let mut e = per_key_engine(Mode::Flow);
    e.set_charset(Charset::Vni);
    type_str(&mut e, "vie");
    flush_per_key(&mut e); // the encoded "vie" lands
    type_str(&mut e, "e"); // the mark re-encodes the tail
    let actions = flush_per_key(&mut e);
    // The coalesce diffs the encoded tails: only the VNI circumflex
    // marker is new, so the commit carries just that suffix.
    assert_eq!(actions, vec![Action::CommitNow("â".into())], "{actions:?}");
    assert_eq!(e.tail, encode(Charset::Vni, "viê"));
}

#[test]
fn flow_per_key_backspace_lands_the_batch_before_deleting() {
    // Backspace within the grace window: the pending batch must land first
    // (the pass-through key deletes a character of the FINAL screen), then
    // the real Backspace deletes its last character.
    let mut e = per_key_engine(Mode::Flow);
    type_str(&mut e, "vie");
    assert!(e.per_key_park.is_some());
    let actions = e.backspace().expect("backspace");
    assert_eq!(
        actions,
        vec![Action::CommitNow("vie".into()), Action::Forward],
        "{actions:?}"
    );
    assert!(e.per_key_park.is_none());
    assert_eq!(e.tail, "vi");
}

#[test]
fn flow_per_key_backspace_keeps_tracking_across_mark_keys() {
    // `việt` = raw `vieejt`. The Backspace deletes the screen's `t`; the
    // reverse-map pops raw keys until the recomposition matches, so the
    // retype restores the word and a further delete stays tracked too.
    let mut e = per_key_engine_taking_the_key_back(Mode::Flow);
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    type_str(&mut e, "vieejt");
    flush_per_key(&mut e);
    assert_eq!(e.tail, "việt");
    let actions = e.backspace().expect("backspace");
    assert_eq!(actions, vec![Action::Forward], "{actions:?}");
    assert_eq!(e.tail, "việ");
    // The next press lands on the tone key, which Flow takes back like the
    // other modes (`viê`, not the old `vi`): the engine owns that key.
    let actions = e.backspace().expect("backspace");
    assert!(
        !actions.contains(&Action::Forward),
        "the engine owns the tone key's Backspace: {actions:?}"
    );
    // The correction the press parked is the tone-free word, and the word
    // stays live so a retype composes into it.
    assert_eq!(
        e.deferred_fix.as_ref().map(|(_, t)| t.as_str()),
        Some("viê")
    );
    assert!(e.wrapper.has_composition(), "the word is still live");
    // Retyping the tail stays raw in every mode once the tone key has been
    // taken back (bamboo's own undo trail) — Flow must not differ here.
    type_str(&mut e, "ejt");
    flush_per_key(&mut e);
    assert_eq!(e.tail, "vieejt");
}

#[test]
fn flow_per_key_backspace_releases_words_it_cannot_remap() {
    // A word with no raw keys (the surrounding-text repair rebuilds the
    // composition from text) has no prefix to reverse-map: the word is
    // released. The real Backspace still deletes the last character —
    // zero injections — and the next key starts a fresh word.
    let mut e = per_key_engine(Mode::Flow);
    type_str(&mut e, "tie");
    flush_per_key(&mut e);
    e.wrapper.rebuild("tiê");
    let actions = e.backspace().expect("backspace");
    assert_eq!(actions, vec![Action::Forward], "{actions:?}");
    assert_eq!(e.tail, "ti");
    type_str(&mut e, "n");
    assert_eq!(
        e.per_key_park.as_ref().map(|(_, t)| t.as_str()),
        Some("n"),
        "the next key is a fresh word"
    );
}

#[test]
fn flow_per_key_applies_without_the_experimental_gate() {
    // The display is not part of the experimental set: the master gate
    // closed must not force it off (it shapes the typing either way).
    let mut e = engine(Mode::Flow, Config::default());
    e.set_uinput_available(true);
    let _ = type_str(&mut e, "vie");
    let actions = flush_per_key(&mut e);
    assert_eq!(
        actions,
        vec![Action::CommitNow("vie".into())],
        "per-key display must follow the switch with the gate closed: {actions:?}"
    );
}

// --- Mode resolution walk (replaces the effective_mode heuristic chain) ---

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

// --- URL/email/path bypass (spell-check round, phase 2-3) ---

#[test]
fn url_bypass_can_be_disabled() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config {
        bypass_url: false,
        ..Config::default()
    });
    assert_eq!(type_replay(&mut e, "https://x.tieeng "), "https://x.tiêng ");
}

#[test]
fn url_bypass_releases_at_the_next_space() {
    // The word after the URL ends must type Vietnamese again
    // ("nhieeuf" → "nhiều" — huyền from the f).
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    assert_eq!(
        type_replay(&mut e, "https://x.tieeng nhieeuf "),
        "https://x.tieeng nhiều "
    );
}

#[test]
fn url_bypass_releases_when_backspace_erases_the_word() {
    // `www.abc` types raw inside the URL span; erasing the bypassed word
    // with Backspace must release it — space/enter used to be the only way
    // out (deleting a mis-typed address left every following letter raw).
    for mode in [Mode::Preedit, Mode::Surrounding] {
        let mut e = engine(mode, Config::default());
        let (out, oor) = type_replay_backspaces(&mut e, "www.abc\u{8}\u{8}\u{8}vieetj ");
        assert!(!oor, "{mode:?}");
        assert_eq!(out, "www.việt ", "{mode:?}");
    }
}

#[test]
fn url_bypass_releases_after_backspace_in_flow() {
    // The per-key tail spans whole words, so the release cannot key on an
    // empty tail — the bypass span is measured from its arm point. The next
    // key must compose, not forward raw. The guard keeps this test's own
    // fallback log line (Flow without a backend, resolved per keystroke
    // here) out of the counting test's redirected log file.
    let _guard = crate::debug_log::test_guard();
    let mut e = engine(Mode::Flow, Config::default());
    let _ = type_replay_backspaces(&mut e, "https://abc\u{8}\u{8}\u{8}\u{8}\u{8}");
    let actions = e.process_char('v');
    assert!(!actions.contains(&Action::Forward), "{actions:?}");
    assert_eq!(e.wrapper.raw(), "v");
}

#[test]
fn url_bypass_survives_a_backspace_inside_the_word() {
    // Deleting part of the address keeps the span: the rest is still on
    // screen and the next keys stay raw (`https://ab\b c ` → `https://ac `).
    for mode in [Mode::Preedit, Mode::Surrounding] {
        let mut e = engine(mode, Config::default());
        let (out, oor) = type_replay_backspaces(&mut e, "https://ab\u{8}c ");
        assert!(!oor, "{mode:?}");
        assert_eq!(out, "https://ac ", "{mode:?}");
    }
}

#[test]
fn url_bypass_spans_hyphenated_segments() {
    // The segment after the hyphen used to be composed as Vietnamese, so
    // a Telex mark key there stuck: "alo-tungf" → "alo-tùng",
    // "vi-mangrs" → "vi-máng". The address stays raw.
    for mode in [Mode::Preedit, Mode::Surrounding] {
        assert_eq!(
            typed(mode, "https://alo-tungf.com "),
            "https://alo-tungf.com ",
            "{mode:?}"
        );
        assert_eq!(
            typed(mode, "https://vi-mangrs.com "),
            "https://vi-mangrs.com ",
            "{mode:?}"
        );
    }
}

#[test]
fn url_bypass_keeps_the_em_dash_outside_urls() {
    // `-` does not start a bypass, so `--` in normal text still becomes
    // one em dash.
    let mut e = engine(
        Mode::Surrounding,
        Config {
            em_dash: true,
            ..Config::default()
        },
    );
    assert_eq!(type_replay(&mut e, "a--b "), "a—b ");
}

#[test]
fn prose_punctuation_no_longer_starts_the_bypass() {
    // No character starts a bypass any more: words glued straight onto
    // prose punctuation must compose again (the owner's exact cases).
    assert_eq!(
        typed(Mode::Surrounding, "mucj tieeu:phats trieenr "),
        "mục tiêu:phát triển "
    );
    assert_eq!(typed(Mode::Surrounding, "x=coongj "), "x=cộng ");
    assert_eq!(typed(Mode::Surrounding, "#Bangwf "), "#Bằng ");
    assert_eq!(typed(Mode::Surrounding, "?tungf "), "?tùng ");
    assert_eq!(typed(Mode::Surrounding, "_tungf "), "_tùng ");
    assert_eq!(typed(Mode::Surrounding, "@tungf "), "@tùng ");
    assert_eq!(typed(Mode::Surrounding, ".tungf "), ".tùng ");
    assert_eq!(typed(Mode::Surrounding, "/tungf "), "/tùng ");
}

#[test]
fn url_span_holds_query_and_fragment_raw() {
    // The scheme span keeps the whole address raw — query and fragment
    // included — and the next word after a space types Vietnamese again.
    assert_eq!(
        typed(
            Mode::Surrounding,
            "https://vi-mangrs.com/x?taikhoanf=1&y=2#top nhieeuf "
        ),
        "https://vi-mangrs.com/x?taikhoanf=1&y=2#top nhiều "
    );
}

#[test]
fn url_span_releases_at_sentence_punctuation() {
    // Sentence punctuation ends the span; the URL-internal separators
    // (`. / : @ _ ~ = # & % ? - +`) do not.
    assert_eq!(
        typed(Mode::Surrounding, "https://x.com, nhieeuf "),
        "https://x.com, nhiều "
    );
}

#[test]
fn www_opens_the_url_span() {
    // A scheme-less address still holds the query raw through the `www.`
    // evidence.
    assert_eq!(
        typed(
            Mode::Surrounding,
            "www.vi-mangrs.com/x?taikhoanf=1 nhieeuf "
        ),
        "www.vi-mangrs.com/x?taikhoanf=1 nhiều "
    );
}

#[test]
fn uppercase_scheme_opens_the_url_span() {
    assert_eq!(
        typed(Mode::Surrounding, "HTTPS://x.com?taikhoanf=1 nhieeuf "),
        "HTTPS://x.com?taikhoanf=1 nhiều "
    );
}

#[test]
fn digits_before_the_scheme_do_not_open_the_span() {
    // A scheme starts with a letter: `12:34/…` is a time, not a URL — the
    // word after `?` must compose (the old set blocked it via `?`).
    assert_eq!(
        typed(Mode::Surrounding, "12:34/x?tieengs "),
        "12:34/x?tiếng "
    );
}

#[test]
fn url_span_in_flow_holds_the_query_raw() {
    // The span forwards raw in the uinput mode too: no rewrite batch for
    // the address, and the word after the span composes through the
    // per-key batch.
    let mut e = Engine::new(Method::Telex, Mode::Flow);
    e.set_uinput_available(true);
    let url_actions = type_str(&mut e, "https://x.com?taikhoanf=1 ");
    // The word before the address lands first — a parked batch would be
    // committed after the address and reorder it — and nothing inside the
    // span is rewritten.
    let edits: Vec<&Action> = url_actions
        .iter()
        .filter(|a| {
            matches!(
                a,
                Action::Commit(_) | Action::CommitNow(_) | Action::InjectBackspaces(_)
            )
        })
        .collect();
    assert_eq!(
        edits,
        vec![&Action::CommitNow("https:".into())],
        "{url_actions:?}"
    );
    type_str(&mut e, "nhieeuf ");
    let flushed = flush_per_key(&mut e);
    assert!(
        flushed
            .iter()
            .any(|a| matches!(a, Action::CommitNow(t) if t == "nhiều ")),
        "the word after the span still composes: {flushed:?}"
    );
}

#[test]
fn macro_does_not_expand_valid_vietnamese_words() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.macros
        .set_entries([("cam".to_string(), "CLIP".to_string())].into_iter());
    assert_eq!(type_replay(&mut e, "cam "), "cam ");
    // Raw Telex for a Vietnamese word is normal typing as well.
    e.macros
        .set_entries([("vieetj".to_string(), "CLIP".to_string())].into_iter());
    assert_eq!(type_replay(&mut e, "vieetj "), "việt ");
}

#[test]
fn macro_still_expands_nonvietnamese_keys_in_off_mode() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config {
        macro_in_off_mode: true,
        ..Config::default()
    });
    e.set_enabled(false);
    e.macros
        .set_entries([("gs".to_string(), "giờ sáng".to_string())].into_iter());
    assert_eq!(type_replay(&mut e, "gs "), "giờ sáng ");
}

#[test]
fn flow_leaves_english_words_alone() {
    let mut e = Engine::new(Method::Telex, Mode::Flow);
    e.set_uinput_available(true);
    let actions = type_str(&mut e, "hello ");
    assert!(
        !actions
            .iter()
            .any(|a| matches!(a, Action::InjectBackspaces(_) | Action::Commit(_))),
        "word == raw: no rewrite, the keys already sit in the app: {actions:?}"
    );
}

#[test]
fn flow_auto_capitalizes_at_sentence_start() {
    let mut e = engine(
        Mode::Flow,
        Config {
            auto_capitalize: true,
            ..Config::default()
        },
    );
    e.set_uinput_available(true);
    type_str(&mut e, "xin chao. ");
    flush_per_key(&mut e); // the first sentence lands
    type_str(&mut e, "tieengs ");
    let flushed = flush_per_key(&mut e);
    assert!(
        flushed
            .iter()
            .any(|a| matches!(a, Action::CommitNow(t) if t == "Tiếng ")),
        "the sentence must start capitalized: {flushed:?}"
    );
    assert_eq!(
        e.tail, "Tiếng ",
        "the capital only exists in the landed batch, never the live tail"
    );
}

#[test]
fn flow_types_through_app_autofill() {
    // No app-autofill hold-back: the per-key rewrites are backward-only (a
    // suggestion sits after the caret), so with the app appending suggestion
    // text the word still composes and lands through the parked batch — and
    // every rewrite delete derives from the tail diff, never past it.
    let mut e = Engine::new(Method::Telex, Mode::Flow);
    e.set_uinput_available(true);
    e.set_client(Some("gtk4-im:test".into()));
    e.set_suggestions(true);
    let all = type_str(&mut e, "vieetj ");
    assert!(
        !all.iter().any(|a| matches!(a, Action::Forward)),
        "no forwarded key races the batch: {all:?}"
    );
    let batch = e
        .per_key_park
        .as_ref()
        .map(|(_, t)| t.clone())
        .expect("the batch is pending");
    assert_eq!(batch, "việt ", "the word and its terminator ride the batch");
    // The deletes derive only from the tail diff: the burst landed nothing
    // of ours, so the diff needed no delete at all.
    let deletes: Vec<u32> = all
        .iter()
        .filter_map(|a| match a {
            Action::InjectBackspaces(n) => Some(*n),
            _ => None,
        })
        .collect();
    assert!(
        deletes.is_empty(),
        "the app held nothing of ours while the burst typed: {deletes:?} in {all:?}"
    );
    let flushed = flush_per_key(&mut e);
    assert!(
        flushed
            .iter()
            .any(|a| matches!(a, Action::CommitNow(t) if t == "việt ")),
        "{flushed:?}"
    );
    // With the batch landed, the next rewrite deletes exactly the landed
    // diff — inside the tracked tail, never reaching past it (the
    // suggestion after the caret is out of reach by construction).
    type_str(&mut e, "cam");
    flush_per_key(&mut e); // "cam" lands
    let actions = type_str(&mut e, "r");
    assert_eq!(
        actions,
        vec![Action::InjectBackspaces(2)],
        "the mark delete erases the landed diff inside the tail: {actions:?}"
    );
}

// --- client Reset: the client committed the preedit (PREEDIT_COMMIT) ---

#[test]
fn client_reset_drops_the_pending_word_like_bamboo() {
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    type_str(&mut e, "chaof");
    assert!(e.preedit_visible);
    let actions = e.on_client_reset();
    assert!(actions.contains(&Action::HidePreedit), "{actions:?}");
    assert!(
        !actions
            .iter()
            .any(|a| matches!(a, Action::Commit(_) | Action::DeleteSurrounding { .. })),
        "a click must not commit, delete or relocate anything: {actions:?}"
    );
    assert!(!e.preedit_visible && !e.wrapper.has_composition());
}

#[test]
fn client_reset_without_a_pending_word_is_clean() {
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    type_str(&mut e, "xin ");
    let actions = e.on_client_reset();
    assert!(actions.is_empty(), "{actions:?}");
    assert!(!e.preedit_visible);
}

#[test]
fn reset_expands_a_pending_macro() {
    // A focus loss used to commit the raw keys.
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    e.macros
        .set_entries([("gs".to_string(), "giờ sáng".to_string())].into_iter());
    type_str(&mut e, "gs");
    let actions = e.reset();
    assert!(
        actions.contains(&Action::Commit("giờ sáng".into())),
        "{actions:?}"
    );
    assert!(!e.preedit_visible && !e.wrapper.has_composition());
}

#[test]
fn focus_out_drops_the_word_without_touching_the_preedit_signal() {
    // FocusOut/Disable: the client commits the preedit itself
    // (PREEDIT_COMMIT) and clears its own display; our HidePreedit could
    // arrive before that commit in clients that handle FocusOut first and
    // would wipe the word they are about to commit.
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    type_str(&mut e, "tung");
    assert!(e.preedit_visible);
    let actions = e.focus_out();
    assert!(actions.is_empty(), "{actions:?}");
    assert!(!e.preedit_visible && !e.wrapper.has_composition());
    // A client Reset still hides the preedit (the client cleared its own
    // display before sending Reset).
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    type_str(&mut e, "tung");
    assert!(e.on_client_reset().contains(&Action::HidePreedit));
}

#[test]
fn abbreviation_keeps_its_d_in_the_preedit_and_on_caret_move() {
    // `ddc` ("đc") is reverted by bamboo's auto_correct and the wrapper
    // re-applies dd→đ. The preedit must show `đc` — a click commits the
    // preedit — and a caret move (`Engine::reset`) must commit `đc`, not
    // the raw `ddc`: both live validity queries used to ignore
    // `abbrev_fixed` and auto-restored the abbreviation to its raw keys.
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    let actions = type_str(&mut e, "ddc");
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::UpdatePreedit { text, .. } if text == "đc")),
        "{actions:?}"
    );
    let actions = e.reset();
    assert!(
        actions.contains(&Action::Commit("đc".into())),
        "{actions:?}"
    );

    // The commit-as-you-type mode expands abbreviations at the word end
    // like preedit does.
    assert_eq!(
        type_replay(&mut engine(Mode::Surrounding, Config::default()), "ddc "),
        "đc "
    );
}

#[test]
fn config_reload_expands_a_pending_macro() {
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    e.macros
        .set_entries([("gs".to_string(), "giờ sáng".to_string())].into_iter());
    type_str(&mut e, "gs");
    let actions = e.apply_config(&Config {
        mode: ModeConfig::Preedit,
        ..Config::default()
    });
    assert!(
        actions.contains(&Action::Commit("giờ sáng".into())),
        "{actions:?}"
    );
}

#[test]
fn macro_key_shows_its_expansion_in_the_preedit() {
    // The preedit carries IBUS_ENGINE_PREEDIT_COMMIT, so the client commits
    // whatever it displays when it resets the context (a click, a focus
    // change). Showing the raw keys would commit them raw; the expansion
    // must be visible instead (ibus-bamboo shows it for the same reason).
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    e.macros
        .set_entries([("gs".to_string(), "giờ sáng".to_string())].into_iter());
    let actions = type_str(&mut e, "gs");
    let shown: Vec<&str> = actions
        .iter()
        .filter_map(|a| match a {
            Action::UpdatePreedit { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(
        shown.contains(&"giờ sáng"),
        "the expansion must be shown in the preedit: {shown:?}"
    );
    // The terminator still commits the expansion, not the raw keys.
    let actions = type_str(&mut e, " ");
    assert!(
        actions.contains(&Action::Commit("giờ sáng".into())),
        "{actions:?}"
    );
}

#[test]
fn preedit_shows_the_restored_raw_keys_for_a_non_vietnamese_word() {
    // The client commits what the preedit shows, so a word that will be
    // restored to its raw keys must already show them (a click would
    // otherwise commit the composed form).
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    e.apply_config(&Config::default());
    let actions = type_str(&mut e, "windowf");
    let last = actions
        .iter()
        .rev()
        .find_map(|a| match a {
            Action::UpdatePreedit { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .expect("a preedit update");
    assert_eq!(last, "windowf", "{actions:?}");
}

#[test]
fn app_rule_wins_over_the_global_mode() {
    // A rule pins the client to preedit; the global mode must not run even
    // though the client could not render preedit without the rule. Off is
    // the global mode (the config must carry it — apply_config resets the
    // mode to its own otherwise): an inert engine would leave every key raw.
    let mut e = Engine::new(Method::Telex, Mode::Off);
    e.set_client(Some("gtk4-im:ruleclient".into()));
    e.set_capabilities(0);
    e.apply_config(&Config {
        mode: ModeConfig::Off,
        app_rules: vec![crate::config::AppRule {
            pattern: "ruleclient".into(),
            mode: ModeConfig::Preedit,
        }],
        ..Config::default()
    });
    // The rule requests Preedit; without preedit caps the hard fallback
    // still applies (the rule does not bypass physics) and the word rides
    // the walk's terminal transport — the global mode, on the other hand,
    // is never consulted: raw keys, no commit.
    let actions: Vec<Action> = "vieetj ".chars().flat_map(|c| e.process_char(c)).collect();
    assert_eq!(
        replay(&actions),
        "việt",
        "a pinned rule must bypass the global mode: {actions:?}"
    );
}

/// The rule resolution is cached per client; a config reload with different
/// rules must invalidate it or the old mode sticks until the app refocuses.
#[test]
fn app_rule_cache_follows_a_config_reload() {
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.set_client(Some("gtk4-im:chrome".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    // The built-in safety net pins chrome to Preedit.
    assert_eq!(e.effective_mode(), Mode::Preedit);
    // Rewriting the rules must reach the next resolution, not the cache.
    e.apply_config(&Config {
        app_rules: vec![crate::config::AppRule {
            pattern: "chrome".into(),
            mode: ModeConfig::Off,
        }],
        ..Config::default()
    });
    assert_eq!(e.effective_mode(), Mode::Off);
    // Same client, no rule change: the cache serves the repeated call.
    assert_eq!(e.effective_mode(), Mode::Off);
}

// --- VNI digit marks on complete syllables (the kept-composition guard) ---

#[test]
fn vni_digit_after_a_complete_syllable_keeps_the_word() {
    // "hạo" + 6 used to collapse the word into its raw keys ("hao123456"):
    // bamboo's auto_correct revert resurrected the digits consumed as tone
    // marks. Every core display mode keeps the composed word and lands the
    // digit literally.
    for mode in [Mode::Preedit, Mode::Surrounding] {
        let config = Config {
            method: crate::config::MethodConfig::Vni,
            ..Config::default()
        };
        assert_eq!(
            type_replay(&mut engine(mode, config), "hao123456 "),
            "hạo6 ",
            "{mode:?}"
        );
    }
}

#[test]
fn vni_english_digit_runs_stay_raw() {
    // English typing has no consumed marks: the raw keys survive verbatim
    // in every core display mode.
    for mode in [Mode::Preedit, Mode::Surrounding] {
        let config = Config {
            method: crate::config::MethodConfig::Vni,
            ..Config::default()
        };
        assert_eq!(
            type_replay(&mut engine(mode, config), "abc123 "),
            "abc123 ",
            "{mode:?}"
        );
    }
}

#[test]
fn vni_backspace_over_a_kept_word_recomposes() {
    // Backspace pops the raw key and recomposes; the kept composition
    // re-derives. Keys after the kept point land literally (bamboo's raw
    // bypass), so tone cycling resumes only once the literal keys are
    // backspaced away — the upstream revert fix lifts that limit.
    let config = Config {
        method: crate::config::MethodConfig::Vni,
        ..Config::default()
    };
    let mut e = engine(Mode::Surrounding, config);
    assert_eq!(type_replay(&mut e, "hao123456x"), "hạo6x");
    let actions = e.backspace().expect("backspace");
    e.set_surrounding("hạo6".into(), 3);
    assert_eq!(replay_from("hạo6x", &actions), "hạo6", "{actions:?}");
    let actions = e.backspace().expect("backspace");
    e.set_surrounding("hạo".into(), 2);
    assert_eq!(replay_from("hạo6", &actions), "hạo", "{actions:?}");
    let actions = e.process_char('1');
    assert_eq!(replay_from("hạo", &actions), "háo", "{actions:?}");
}

#[test]
fn telex_english_word_with_marks_still_returns_raw() {
    // The guard covers only the VNI-family digit keys: Telex tone keys on
    // an incomplete syllable keep the raw revert that English typing leans
    // on ("strê" + t -> "street", never "strêt").
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    assert_eq!(type_replay(&mut e, "street "), "street ");
}

// --- emoji shortcodes ---

/// Emoji tests must not depend on the developer's own `emoji.toml`: clear
/// the user table the engine loaded at startup.
fn with_emoji(mode: Mode, config: Config) -> Engine {
    let mut e = engine(mode, config);
    e.emojis.set_entries(std::iter::empty());
    e
}

#[test]
fn emoji_shortcode_rewrites_in_every_core_mode() {
    for mode in [Mode::Preedit, Mode::Surrounding] {
        let mut e = with_emoji(
            mode,
            Config {
                emoji_enabled: true,
                ..Config::default()
            },
        );
        assert_eq!(
            type_replay(&mut e, ":smile:"),
            "😄",
            "{mode:?}: the closing ':' rewrites :name:"
        );
    }
}

#[test]
fn emoji_rewrite_in_flow_injects_backspaces_without_the_closing_colon() {
    let mut e = with_emoji(
        Mode::Flow,
        Config {
            emoji_enabled: true,
            ..Config::default()
        },
    );
    e.set_uinput_available(true);
    type_str(&mut e, ":smile");
    let actions = e.process_char(':');
    assert!(
        actions.contains(&Action::InjectBackspaces(6)),
        "the flow rewrite erases ':smile': {actions:?}"
    );
    assert!(
        actions.contains(&Action::Commit("😄".into())),
        "{actions:?}"
    );
    assert!(
        !actions.contains(&Action::Forward),
        "the closing ':' belongs to the shortcode, it must not reach the app: {actions:?}"
    );
}

#[test]
fn emoji_unknown_name_stays_literal() {
    let mut e = with_emoji(
        Mode::Surrounding,
        Config {
            emoji_enabled: true,
            ..Config::default()
        },
    );
    assert_eq!(type_replay(&mut e, ":nope:"), ":nope:");
}

#[test]
fn emoji_word_ends_at_a_space_without_a_rewrite() {
    let mut e = with_emoji(
        Mode::Surrounding,
        Config {
            emoji_enabled: true,
            ..Config::default()
        },
    );
    assert_eq!(type_replay(&mut e, ":smile x"), ":smile x");
}

#[test]
fn digits_after_a_colon_stay_raw() {
    let mut e = with_emoji(
        Mode::Surrounding,
        Config {
            emoji_enabled: true,
            ..Config::default()
        },
    );
    assert_eq!(type_replay(&mut e, "3:30"), "3:30");
}

#[test]
fn macro_wins_over_the_emoji_table() {
    let mut e = with_emoji(
        Mode::Surrounding,
        Config {
            emoji_enabled: true,
            ..Config::default()
        },
    );
    e.macros
        .set_entries([(":smile:".to_string(), "macro wins".to_string())].into_iter());
    assert_eq!(type_replay(&mut e, ":smile:"), "macro wins");
}

#[test]
fn user_emoji_table_overrides_the_embedded_one() {
    let mut e = with_emoji(
        Mode::Surrounding,
        Config {
            emoji_enabled: true,
            ..Config::default()
        },
    );
    e.emojis
        .set_entries([("smile".to_string(), "🙂".to_string())].into_iter());
    assert_eq!(type_replay(&mut e, ":smile:"), "🙂");
    // Embedded names the user did not list still resolve (one replay, so
    // the app buffer the helper tracks holds both results).
    assert_eq!(type_replay(&mut e, ":smile: :fire:"), "🙂 🔥");
}

#[test]
fn emoji_disabled_types_after_a_colon_normally() {
    // Config::default() has emoji_enabled = false and `:` no longer blocks
    // marks: a word after ':' composes; shortcodes only rewrite with the
    // feature on.
    let mut e = with_emoji(Mode::Surrounding, Config::default());
    assert_eq!(type_replay(&mut e, ":tieeng:"), ":tiêng:");
}

#[test]
fn emoji_candidate_composes_vietnamese_and_releases_on_backspace() {
    // emoji on (the owner's config): a word after ':' composes like any
    // word, and erasing it with Backspace releases the candidate — the old
    // raw-forward candidate kept `x:abc` + 3 Backspace + `vieetj` raw.
    for mode in [Mode::Preedit, Mode::Surrounding] {
        let mut e = with_emoji(
            mode,
            Config {
                emoji_enabled: true,
                ..Config::default()
            },
        );
        assert_eq!(
            type_replay(&mut e, "mucj tieeu:phats trieenr "),
            "mục tiêu:phát triển ",
            "{mode:?}"
        );
        let (out, oor) = type_replay_backspaces(&mut e, "x:abc\u{8}\u{8}\u{8}vieetj ");
        assert!(!oor, "{mode:?}");
        assert_eq!(out, "x:việt ", "{mode:?}");
    }
}

#[test]
fn emoji_miss_keeps_the_shortcode_as_typed() {
    // A name that matches nothing stays literal — the raw keys, not the
    // composed word (`tungf` composes to `tùng` while typing).
    let mut e = with_emoji(
        Mode::Surrounding,
        Config {
            emoji_enabled: true,
            ..Config::default()
        },
    );
    assert_eq!(type_replay(&mut e, ":tungf:"), ":tungf:");
}

#[test]
fn emoji_candidate_composes_live_in_per_key_modes() {
    // The candidate word joins the per-key display — the marks appear
    // while typing (`:tungf` shows `:tùng` before any space) and the word
    // end only appends the terminator.
    let mut e = with_emoji(
        Mode::Flow,
        Config {
            emoji_enabled: true,
            ..Config::default()
        },
    );
    e.set_uinput_available(true);
    type_str(&mut e, "x:tungf");
    assert_eq!(e.tail, "tùng", "the word must show live");
    let actions = type_str(&mut e, " ");
    assert_eq!(e.tail, "tùng ");
    assert!(
        !actions
            .iter()
            .any(|a| matches!(a, Action::InjectBackspaces(_))),
        "no erase is needed at the word end: {actions:?}"
    );
    let flushed = flush_per_key(&mut e);
    assert!(
        flushed.iter().any(|a| matches!(
            a,
            Action::Commit(t) | Action::CommitNow(t) if t == "tùng "
        )),
        "{flushed:?}"
    );
}

#[test]
fn emoji_close_rewrites_with_the_colon_in_per_key_modes() {
    // The committed ':' sits one char before the candidate's region — the
    // close lands the in-flight batch and erases both, or the emoji would
    // keep the leading colon (`:😀`).
    let mut e = with_emoji(
        Mode::Flow,
        Config {
            emoji_enabled: true,
            ..Config::default()
        },
    );
    e.set_uinput_available(true);
    e.emojis
        .set_entries([("cuoi".to_string(), "😀".to_string())].into_iter());
    let actions = type_str(&mut e, ":cuoi:");
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::Commit(t) if t == "😀")),
        "{actions:?}"
    );
    assert_eq!(e.tail, "😀");
}

#[test]
fn emoji_miss_restores_the_raw_keys_in_per_key_modes() {
    // A name that matches nothing types back out of the composed display
    // through the batch (`:tungf:` stays literal).
    let mut e = with_emoji(
        Mode::Flow,
        Config {
            emoji_enabled: true,
            ..Config::default()
        },
    );
    e.set_uinput_available(true);
    type_str(&mut e, ":tungf:");
    assert_eq!(e.tail, "tungf:");
    let flushed = flush_per_key(&mut e);
    assert!(
        flushed.iter().any(|a| matches!(
            a,
            Action::Commit(t) | Action::CommitNow(t) if t == "tungf:"
        )),
        "{flushed:?}"
    );
}

#[test]
fn backspaces_inside_the_shortcode_keep_the_rewrite_in_range() {
    let mut e = with_emoji(
        Mode::Surrounding,
        Config {
            emoji_enabled: true,
            ..Config::default()
        },
    );
    // ':smil' minus two keys, then 'ile:' — the tracked tail must shrink
    // with the backspaces or the rewrite deletes past the typed text.
    let (text, out_of_range) = type_replay_backspaces(&mut e, ":smil\u{8}\u{8}ile:");
    assert_eq!(text, "😄");
    assert!(!out_of_range, "the rewrite may not ask for more than shown");
}

#[test]
fn emoji_pick_after_a_colon_disarms_the_shortcode_branch() {
    // The pickers commit through note_committed; the engine's last-char
    // bookkeeping must follow, or a pick right after a literal ':' leaves
    // the shortcode branch armed and the next word types raw.
    let mut e = with_emoji(
        Mode::Surrounding,
        Config {
            emoji_enabled: true,
            ..Config::default()
        },
    );
    type_str(&mut e, ":");
    e.note_committed("😄");
    let actions = e.process_char('l');
    assert!(
        actions.contains(&Action::Commit("l".into())),
        "the next word must compose normally: {actions:?}"
    );
}

// --- backspace tone-skip (the "Xóa dấu bằng Backspace" dropdown) ---

fn tone_engine(method: MethodConfig, mode: Mode, tone: BackspaceToneConfig) -> Engine {
    let mut e = Engine::new(method.into(), mode);
    e.apply_config(&Config {
        mode: mode.into(),
        method,
        backspace_tone: tone,
        ..Config::default()
    });
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    e
}

/// `tone_engine` with the row's second dropdown on "Lấy lại phím dấu": a tone
/// key typed last comes back before the delete model runs.
fn tone_engine_taking_the_key_back(
    method: MethodConfig,
    mode: Mode,
    tone: BackspaceToneConfig,
) -> Engine {
    let mut e = tone_engine(method, mode, tone);
    e.apply_config(&Config {
        mode: mode.into(),
        method,
        backspace_tone: tone,
        backspace_tone_follow_style: false,
        ..Config::default()
    });
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    e
}

#[test]
fn backspace_tone_first_strips_the_tone_in_one_step() {
    // `hạ` = raw `hasfxjr` (the tone cycled through every key): one
    // Backspace lands on the tone-free word, the letters stay — the unikey
    // walk would pass through every intermediate tone instead.
    let mut e = tone_engine(
        MethodConfig::Telex,
        Mode::Surrounding,
        BackspaceToneConfig::ToneFirst,
    );
    assert_eq!(type_replay_backspaces(&mut e, "hasfxjr\u{8}").0, "ha");
    // The word stays editable: one more Backspace takes the letter.
    let mut e = tone_engine(
        MethodConfig::Telex,
        Mode::Surrounding,
        BackspaceToneConfig::ToneFirst,
    );
    assert_eq!(type_replay_backspaces(&mut e, "hasfxjr\u{8}\u{8}").0, "h");
}

#[test]
fn backspace_whole_char_deletes_the_marked_letter() {
    // `hạ`: the last key was a tone key, and the model decides — "Xoá cả chữ"
    // deletes the marked letter whole (`h`), while "Lấy lại phím dấu" hands
    // the key back first (`hạ`, the tone the `j` put on).
    let mut e = tone_engine(
        MethodConfig::Telex,
        Mode::Surrounding,
        BackspaceToneConfig::WholeChar,
    );
    assert_eq!(type_replay_backspaces(&mut e, "hasfxjr\u{8}").0, "h");
    let mut e = tone_engine_taking_the_key_back(
        MethodConfig::Telex,
        Mode::Surrounding,
        BackspaceToneConfig::WholeChar,
    );
    assert_eq!(type_replay_backspaces(&mut e, "hasfxjr\u{8}").0, "hạ");
}

#[test]
fn backspace_taking_the_tone_key_back_keeps_the_v1_3_2_screens() {
    // The second dropdown's other answer, on the scripts the old behaviour was
    // reported for: the tone key goes first and the letter stays. Flow keeps its
    // own coverage in `mode_audit` (that path needs the parked-batch walk).
    for (keys, want) in [
        ("ues\u{8}", "ue"),
        ("tieengs\u{8}", "tiêng"),
        ("hungf\u{8}", "hung"),
    ] {
        let mut e = tone_engine_taking_the_key_back(
            MethodConfig::Telex,
            Mode::Surrounding,
            BackspaceToneConfig::WholeChar,
        );
        assert_eq!(type_replay_backspaces(&mut e, keys).0, want, "{keys:?}");
    }
}

/// The wrapper's output after typing `keys` and four Backspaces, under
/// `tone` — the exact screen sequence the wrapper decides.
fn backspace_steps(tone: BackspaceToneConfig, keys: &str) -> Vec<String> {
    backspace_steps_with(tone, keys, false)
}

/// The same, with the Backspace row's second dropdown chosen: `take_back`
/// hands a tone key typed last back before the delete model runs.
fn backspace_steps_with(tone: BackspaceToneConfig, keys: &str, take_back: bool) -> Vec<String> {
    let mut w = crate::bamboo_wrapper::BambooWrapper::new(
        crate::bamboo_wrapper::Method::Telex,
        bamboo_core::Config::default(),
    );
    for c in keys.chars() {
        w.process_char(c);
    }
    w.set_backspace_tone(tone);
    w.set_take_tone_key_back(take_back);
    let mut out = vec![w.output()];
    for _ in 0..4 {
        let _ = w.backspace();
        out.push(w.output());
    }
    out
}

#[test]
fn backspace_whole_char_restore_brings_the_mark_back_first() {
    // The owner's chains, each measured on the wrapper: the key that took the
    // mark off comes back with it, then every Backspace deletes a visible
    // character. A tone key, a tone under a letter modifier, and the letter
    // key of a modifier are all undos.
    assert_eq!(
        backspace_steps(BackspaceToneConfig::WholeCharRestore, "chaoff"),
        ["chaof", "chào", "chà", "ch", "c"],
        "chào + f"
    );
    assert_eq!(
        backspace_steps(BackspaceToneConfig::WholeCharRestore, "caaujj"),
        ["câuj", "cậu", "cậ", "c", ""],
        "cậu + j"
    );
    assert_eq!(
        backspace_steps(BackspaceToneConfig::WholeCharRestore, "aasma"),
        ["áma", "ấm", "ấ", "", ""],
        "ấm + a"
    );
    // The other two choices on the same keys, for contrast: WholeChar loses
    // the mark with the key, UnikeyWalk pops the key but keeps walking.
    assert_eq!(
        backspace_steps(BackspaceToneConfig::WholeChar, "caaujj"),
        ["câuj", "câu", "câ", "c", ""]
    );
}

#[test]
fn backspace_restore_chains_with_the_tone_key_handed_back() {
    // The second dropdown on "Lấy lại phím dấu": the tone key typed last comes
    // back first, the restore still works, and from there the model walks the
    // raw keys instead of the screen characters.
    assert_eq!(
        backspace_steps_with(BackspaceToneConfig::WholeCharRestore, "chaoff", true),
        ["chaof", "chào", "chao", "cha", "ch"],
        "chào + f"
    );
    assert_eq!(
        backspace_steps_with(BackspaceToneConfig::WholeCharRestore, "caaujj", true),
        ["câuj", "cậu", "câu", "câ", "c"],
        "cậu + j"
    );
    assert_eq!(
        backspace_steps_with(BackspaceToneConfig::WholeCharRestore, "aasma", true),
        ["áma", "ấm", "ấ", "â", ""],
        "ấm + a"
    );
}

#[test]
fn backspace_on_a_fallback_word_deletes_one_character() {
    // `tooool` is raw-fallback text bamboo cannot recompose: `oo` made `ô`, the
    // next `o` undid it. Backspace used to recompose the remaining keys and
    // rewrite the word into a different text of the same length (`toool` ->
    // `toooo`), which poisoned the keys after it (`tóo`). Every model now
    // deletes one character and leaves the rest to the application.
    // At the wrapper the press is handed over: nothing is composed after it,
    // so the application's own Backspace deletes the character and no key can
    // rewrite the word into `toooo`.
    for tone in [
        BackspaceToneConfig::WholeChar,
        BackspaceToneConfig::WholeCharRestore,
        BackspaceToneConfig::ToneFirst,
        BackspaceToneConfig::UnikeyWalk,
    ] {
        let mut w = crate::bamboo_wrapper::BambooWrapper::new(
            crate::bamboo_wrapper::Method::Telex,
            bamboo_core::Config::default(),
        );
        for c in "tooool".chars() {
            w.process_char(c);
        }
        assert_eq!(w.output(), "toool", "{tone:?}");
        w.set_backspace_tone(tone);
        assert!(
            w.backspace().is_none(),
            "{tone:?}: the press goes to the application"
        );
        assert!(!w.has_composition(), "{tone:?}");
        assert_eq!(w.take_released().as_deref(), Some("toool"), "{tone:?}");
    }
}

#[test]
fn backspace_whole_char_restore_matches_whole_char_without_an_undo() {
    // A word that never lost its mark deletes exactly like WholeChar: one
    // visible character per Backspace.
    let restore = backspace_steps(BackspaceToneConfig::WholeCharRestore, "vieetj");
    assert_eq!(restore, ["việt", "việ", "vi", "v", ""]);
    assert_eq!(
        restore,
        backspace_steps(BackspaceToneConfig::WholeChar, "vieetj")
    );
}

#[test]
fn backspace_unikey_walk_undoes_the_last_raw_key() {
    // The UnikeyWalk option: the raw keys pop one by one and the cycled
    // tone walks back through every tone it passed.
    let mut e = tone_engine(
        MethodConfig::Telex,
        Mode::Surrounding,
        BackspaceToneConfig::UnikeyWalk,
    );
    // bamboo telex: x=ngã, j=nặng, r=hỏi — popping r lands on j's tone.
    assert_eq!(type_replay_backspaces(&mut e, "hasfxjr\u{8}").0, "hạ");
}

#[test]
fn backspace_tone_skip_leaves_tone_free_words_alone() {
    // `hôm` carries no tone (the horn is a vowel shape, not a tone): the
    // unikey undo pops `m` even with the skip on.
    let mut e = tone_engine(
        MethodConfig::Telex,
        Mode::Surrounding,
        BackspaceToneConfig::ToneFirst,
    );
    assert_eq!(type_replay_backspaces(&mut e, "hoom\u{8}").0, "hô");
}

#[test]
fn backspace_tone_first_keeps_the_final_consonant() {
    // `hần` = raw `ha6n2` (VNI): the tone key goes, the circumflex and the
    // final n stay.
    let mut e = tone_engine(
        MethodConfig::Vni,
        Mode::Surrounding,
        BackspaceToneConfig::ToneFirst,
    );
    assert_eq!(type_replay_backspaces(&mut e, "ha6n2\u{8}").0, "hân");
}

#[test]
fn backspace_whole_char_rebuilds_uncomposable_text() {
    // `hần` + `2`: the `2` put the huyền on, and the model still decides —
    // "Xoá cả chữ" takes the last screen character (`n`) and keeps the tone on
    // the vowel it moved to; "Lấy lại phím dấu" hands the `2` back first.
    let mut e = tone_engine(
        MethodConfig::Vni,
        Mode::Surrounding,
        BackspaceToneConfig::WholeChar,
    );
    assert_eq!(type_replay_backspaces(&mut e, "ha6n2\u{8}").0, "hầ");
    let mut e = tone_engine_taking_the_key_back(
        MethodConfig::Vni,
        Mode::Surrounding,
        BackspaceToneConfig::WholeChar,
    );
    assert_eq!(type_replay_backspaces(&mut e, "ha6n2\u{8}").0, "hân");
}

#[test]
fn backspace_whole_char_deletes_the_screen_character() {
    // `hùng` -> `hùn` -> `hù` -> `h`: every press deletes one visible
    // character, the tone moving with the letter it sits on.
    let mut e = tone_engine(
        MethodConfig::Telex,
        Mode::Surrounding,
        BackspaceToneConfig::WholeChar,
    );
    assert_eq!(type_replay_backspaces(&mut e, "hungf\u{8}").0, "hùn");
    let mut e = tone_engine(
        MethodConfig::Telex,
        Mode::Surrounding,
        BackspaceToneConfig::WholeChar,
    );
    assert_eq!(
        type_replay_backspaces(&mut e, "hungf\u{8}\u{8}\u{8}").0,
        "h"
    );
}

#[test]
fn backspace_whole_char_works_on_long_words() {
    // `việt` -> `viê` -> `vi` -> `v`: the last key is a letter, so it goes
    // first; no tone-cycle walk on long words.
    let mut e = tone_engine(
        MethodConfig::Telex,
        Mode::Surrounding,
        BackspaceToneConfig::WholeChar,
    );
    assert_eq!(type_replay_backspaces(&mut e, "vieejt\u{8}").0, "việ");
    let mut e = tone_engine(
        MethodConfig::Telex,
        Mode::Surrounding,
        BackspaceToneConfig::WholeChar,
    );
    assert_eq!(
        type_replay_backspaces(&mut e, "vieejt\u{8}\u{8}\u{8}").0,
        "v"
    );
}

#[test]
fn backspace_whole_char_on_kept_compositions() {
    // `hạo6`: popping the literal 6 lands exactly on the kept word.
    let mut e = tone_engine(
        MethodConfig::Vni,
        Mode::Surrounding,
        BackspaceToneConfig::WholeChar,
    );
    assert_eq!(type_replay_backspaces(&mut e, "hao123456\u{8}").0, "hạo");
}

#[test]
fn backspace_whole_char_updates_the_preedit() {
    // The rebuilt text replaces the preedit in one step.
    let mut e = tone_engine(
        MethodConfig::Telex,
        Mode::Preedit,
        BackspaceToneConfig::WholeChar,
    );
    for c in "hungf".chars() {
        let _ = e.process_char(c);
    }
    let actions = e.backspace().expect("backspace");
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::UpdatePreedit { text, .. } if text == "hùn")),
        "{actions:?}"
    );
}

#[test]
fn backspace_tone_skip_leaves_kept_compositions_alone() {
    // `hạo6`'s digits are literal text, not tone keys: the unikey undo
    // pops the 6, the skip must not eat them.
    let mut e = tone_engine(
        MethodConfig::Vni,
        Mode::Surrounding,
        BackspaceToneConfig::ToneFirst,
    );
    assert_eq!(type_replay_backspaces(&mut e, "hao123456\u{8}").0, "hạo");
}

#[test]
fn per_key_backspace_takes_a_tone_key_back() {
    // A tone key under the caret is answered by the engine in Flow too: the
    // same screen the other modes show (`hasfxjr` + Backspace is `hạ`, not
    // `h`). The dropdown's tone model does not reach this arm — Flow keeps
    // the unikey walk — and the key is consumed, not forwarded, so the
    // correction is measured against a screen that still holds the word.
    let mut e = tone_engine(
        MethodConfig::Telex,
        Mode::Flow,
        BackspaceToneConfig::WholeChar,
    );
    e.set_uinput_available(true);
    e.apply_config(&Config {
        mode: Mode::Flow.into(),
        experimental_features: true,
        backspace_tone: BackspaceToneConfig::WholeChar,
        backspace_tone_follow_style: false,
        ..Config::default()
    });
    type_str(&mut e, "hasfxjr");
    flush_per_key(&mut e);
    let actions = e.backspace().expect("backspace");
    assert!(
        !actions.contains(&Action::Forward),
        "the engine owns this press: {actions:?}"
    );
    flush_per_key(&mut e);
    // The other modes' answer for the same script is the contract.
    let mut preedit = tone_engine_taking_the_key_back(
        MethodConfig::Telex,
        Mode::Preedit,
        BackspaceToneConfig::WholeChar,
    );
    let (want, _) = type_replay_backspaces(&mut preedit, "hasfxjr\u{8} ");
    type_str(&mut e, " ");
    flush_per_key(&mut e);
    assert_eq!(e.tail, want);
}

#[test]
fn backspace_tone_first_updates_the_preedit() {
    let mut e = tone_engine(
        MethodConfig::Telex,
        Mode::Preedit,
        BackspaceToneConfig::ToneFirst,
    );
    for c in "hasfxjr".chars() {
        let _ = e.process_char(c);
    }
    let actions = e.backspace().expect("backspace");
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::UpdatePreedit { text, .. } if text == "ha")),
        "{actions:?}"
    );
}

// --- the đ undo (dd -> đ, another d undoes it) ---

#[test]
fn dd_undo_shows_the_composition_in_preedit() {
    // `dd` forms `đ`; the next `d` undoes the rule (bamboo's own
    // semantics): the preedit shows the composition `dd`, not the raw
    // `ddd` the auto-restore would put there.
    let mut e = engine(Mode::Preedit, Config::default());
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    let mut last = String::new();
    for c in "ddd".chars() {
        for a in e.process_char(c) {
            if let Action::UpdatePreedit { text, .. } = a {
                last = text;
            }
        }
    }
    assert_eq!(last, "dd");
}

#[test]
fn dd_undo_keeps_the_composition_at_word_end() {
    // The word end must commit the composition `dd` in every committed-text
    // display mode — the auto-restore must not resurrect `ddd` over an
    // undone đ.
    for mode in [Mode::Preedit, Mode::Surrounding] {
        let mut e = engine(mode, Config::default());
        assert_eq!(type_replay(&mut e, "ddd "), "dd ", "{mode:?}");
    }
}

#[test]
fn dd_undo_rewrites_flowat_word_end() {
    // The per-key display shows the composition live; the word end parks
    // it with the terminator — the undone đ must not keep `ddd` on screen.
    let mut e = engine(Mode::Flow, Config::default());
    e.set_uinput_available(true);
    type_str(&mut e, "ddd");
    let _ = e.process_char(' ');
    // The word-end terminator travels inside the parked batch.
    let flushed = flush_per_key(&mut e);
    assert!(
        flushed
            .iter()
            .any(|a| matches!(a, Action::CommitNow(t) if t == "dd ")),
        "{flushed:?}"
    );
    assert_eq!(e.tail, "dd ", "the composition replaced the raw keys");
}

// --- bamboo-core 0.6.0 #41: the 32-slot overflow commits the word ---

#[test]
fn overflow_boundary_commits_the_word_in_preedit() {
    // The preedit owns the word; at the 32-slot boundary the engine commits
    // it underneath. The client must receive it as committed text before
    // the fresh preedit replaces it, or the word vanishes from the screen.
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    e.set_client(Some("gnome-shell".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT);
    let mut buf = String::new();
    let mut preedit = String::new();
    for c in "b".repeat(35).chars() {
        for a in e.process_char(c) {
            match a {
                Action::Commit(t) | Action::CommitNow(t) => buf.push_str(&t),
                Action::UpdatePreedit { text, .. } => preedit = text,
                Action::HidePreedit => preedit.clear(),
                Action::Forward => buf.push(c),
                _ => {}
            }
        }
    }
    // Mid-word, one boundary in: everything typed is still on screen.
    assert_eq!(buf, "b".repeat(32));
    assert_eq!(preedit, "b".repeat(3));
    for c in " vieejt ".chars() {
        for a in e.process_char(c) {
            match a {
                Action::Commit(t) | Action::CommitNow(t) => buf.push_str(&t),
                Action::UpdatePreedit { text, .. } => preedit = text,
                Action::HidePreedit => preedit.clear(),
                Action::Forward => buf.push(c),
                _ => {}
            }
        }
    }
    assert_eq!(buf, format!("{} việt ", "b".repeat(35)));
    assert!(preedit.is_empty(), "the terminators land everything");
}

#[test]
fn overflow_boundary_keeps_every_char_in_surrounding() {
    // The commit-as-you-type display replays deltas literally: a boundary
    // delta that deletes the word erased the committed characters (the
    // "xóa trắng"). Every character must survive the boundary, and the
    // word after it must still compose.
    let mut e = engine(Mode::Surrounding, Config::default());
    // Mid-word, one boundary in: every committed character must still be
    // there — the destructive delta used to white the word out right here
    // (the word-end auto-restore only happened to put the raw keys back).
    let mid = type_replay(&mut e, &"b".repeat(35));
    assert_eq!(mid, "b".repeat(35));
    let rest = type_replay(&mut e, " vieejt ");
    assert_eq!(format!("{mid}{rest}"), format!("{} việt ", "b".repeat(35)));
}

#[test]
fn overflow_boundary_lands_the_word_in_flow() {
    // The per-key display: the boundary word must land as committed text
    // (the fresh word appends after it), and the word-end rewrite may only
    // cover the fresh word — never the committed one.
    let mut e = per_key_engine(Mode::Flow);
    let mut buf = String::new();
    let mut keys = String::new();
    for c in "b".repeat(35).chars() {
        keys.push(c);
        for a in e.process_char(c) {
            match a {
                Action::InjectBackspaces(n) => {
                    let keep = buf.chars().count().saturating_sub(n as usize);
                    buf = buf.chars().take(keep).collect();
                }
                Action::Commit(t) | Action::CommitNow(t) => buf.push_str(&t),
                Action::Forward => buf.push(c),
                _ => {}
            }
        }
        for a in flush_per_key(&mut e) {
            if let Action::Commit(t) | Action::CommitNow(t) = a {
                buf.push_str(&t);
            }
        }
    }
    // Mid-word, one boundary in: everything typed is still on screen.
    assert_eq!(buf, "b".repeat(35));
    for c in " chaof ".chars() {
        keys.push(c);
        for a in e.process_char(c) {
            match a {
                Action::InjectBackspaces(n) => {
                    let keep = buf.chars().count().saturating_sub(n as usize);
                    buf = buf.chars().take(keep).collect();
                }
                Action::Commit(t) | Action::CommitNow(t) => buf.push_str(&t),
                Action::Forward => buf.push(c),
                _ => {}
            }
        }
        for a in flush_per_key(&mut e) {
            if let Action::Commit(t) | Action::CommitNow(t) = a {
                buf.push_str(&t);
            }
        }
    }
    assert_eq!(buf, format!("{} chào ", "b".repeat(35)));
}

#[test]
fn backspace_after_the_boundary_never_touches_the_committed_word() {
    // After the boundary the wrapper's raw holds only the fresh word's
    // keys: Backspace recomposes that word alone — the committed word
    // keeps every character, and no delete reaches past the buffer.
    let mut e = engine(Mode::Surrounding, Config::default());
    let (text, oor) = type_replay_backspaces(&mut e, &format!("{}\u{8}\u{8}", "b".repeat(40)));
    assert!(!oor, "a delete reached past the buffer");
    assert_eq!(text, "b".repeat(38));
}

#[test]
fn extended_onsets_switch_reaches_the_engine() {
    // bamboo-core 0.6.0: f/j/w can act as onset consonants and take marks
    // (fos -> fó). Off by default: the keys stay as typed — no Vietnamese
    // syllable starts with them, so English words keep raw keys.
    for mode in [Mode::Preedit, Mode::Surrounding] {
        assert_eq!(typed(mode, "fos "), "fos ", "{mode:?}");
        assert_eq!(typed(mode, "jus "), "jus ", "{mode:?}");
        assert_eq!(typed(mode, "wos "), "wos ", "{mode:?}");
    }
    let mut e = per_key_engine(Mode::Flow);
    let mut buf = String::new();
    for c in "fos ".chars() {
        for a in e.process_char(c) {
            match a {
                Action::InjectBackspaces(n) => {
                    let keep = buf.chars().count().saturating_sub(n as usize);
                    buf = buf.chars().take(keep).collect();
                }
                Action::Commit(t) | Action::CommitNow(t) => buf.push_str(&t),
                Action::Forward => buf.push(c),
                _ => {}
            }
        }
        for a in flush_per_key(&mut e) {
            if let Action::Commit(t) | Action::CommitNow(t) = a {
                buf.push_str(&t);
            }
        }
    }
    assert_eq!(buf, "fos ");
    // On: the tone key marks the extended onset.
    let mut e = engine(
        Mode::Preedit,
        Config {
            extended_onsets: true,
            ..Config::default()
        },
    );
    assert_eq!(type_replay(&mut e, "fos "), "fó ");
}

#[test]
fn w2u_everywhere_composes_a_word_start_w() {
    // The auto-restore used to force raw keys over every f/j/w word: a
    // word-start `w` under w2u=Everywhere composed `ưo` and then got
    // restored right back to `wo`. The restore only handles invalid words
    // now, so the w2u composition survives.
    let mut e = Engine::new(Method::Telex, Mode::Surrounding);
    e.apply_config(&Config {
        w2u: crate::config::W2uConfig::Everywhere,
        ..Config::default()
    });
    assert_eq!(type_replay(&mut e, "wo "), "ưo ");
    assert_eq!(type_replay(&mut e, "wos "), "ứo ");
}

// --- experimental keep_repeats_raw ---

#[test]
fn keep_repeats_raw_off_a_hold_still_composes() {
    let mut e = engine(
        Mode::Preedit,
        Config {
            experimental_features: true,
            ..Config::default()
        },
    );
    let (buf, preedit) = type_timed(&mut e, &[(0, 'o'), (500, 'o')]);
    assert_eq!(preedit, "ô");
    assert_eq!(buf, "");
}

#[test]
fn keep_repeats_raw_streams_a_hold_raw() {
    // Preedit and Surrounding: the hold appends raw letters, no rewrite
    // fires, the space commits exactly the raw trail, and the next word's
    // fast pair composes — the latch died with the word.
    for mode in [Mode::Preedit, Mode::Surrounding] {
        let mut e = engine(
            mode,
            Config {
                experimental_features: true,
                keep_repeats_raw: true,
                ..Config::default()
            },
        );
        let (buf, preedit) = type_timed(&mut e, &[(0, 'o'), (500, 'o'), (40, 'o')]);
        if mode == Mode::Preedit {
            assert_eq!(preedit, "ooo", "{mode:?}");
            assert_eq!(buf, "", "{mode:?}");
        } else {
            assert_eq!(buf, "ooo", "{mode:?}");
        }
        let (tail, tail_preedit) = type_timed(&mut e, &[(0, ' '), (0, 'o'), (0, 'o')]);
        if mode == Mode::Preedit {
            // The space commits the trail word; the next word's fast pair
            // composes normally — the latch died with the word.
            assert_eq!(format!("{buf}{tail}"), "ooo ", "{mode:?}");
            assert_eq!(tail_preedit, "ô", "{mode:?}");
        } else {
            // The word already landed per key: the space only lands itself.
            assert_eq!(format!("{buf}{tail}"), "ooo ô", "{mode:?}");
        }
    }
}

#[test]
fn keep_repeats_raw_streams_a_hold_in_flow() {
    // The owner's real scenario: per-key flow commits and rewrites per key;
    // without the guard the first repeat fires the injected rewrite that
    // kills the compositor's repeat. With it the hold appends raw and the
    // injected count stays zero.
    let mut e = engine(
        Mode::Flow,
        Config {
            experimental_features: true,
            keep_repeats_raw: true,
            ..Config::default()
        },
    );
    e.set_uinput_available(true);
    let mut buf = String::new();
    let mut injected = 0;
    for (ms, c) in [(0u64, 'o'), (500, 'o'), (40, 'o')] {
        std::thread::sleep(std::time::Duration::from_millis(ms));
        for a in e.process_char(c) {
            match a {
                Action::InjectBackspaces(n) => injected += n,
                Action::Commit(t) | Action::CommitNow(t) => buf.push_str(&t),
                Action::Forward => buf.push(c),
                _ => {}
            }
        }
        for a in flush_per_key(&mut e) {
            if let Action::Commit(t) | Action::CommitNow(t) = a {
                buf.push_str(&t);
            }
        }
    }
    assert_eq!(buf, "ooo");
    assert_eq!(injected, 0);
}

#[test]
fn keep_repeats_raw_a_hold_survives_the_overflow_boundary() {
    // The owner's live report: past the 32-slot boundary bamboo commits the
    // trail word, and a detector reset made the next repeat compose the
    // pair (`oo` → `ô`) — firing the injected rewrite that killed the
    // compositor's repeat for the rest of the hold. The physical key is
    // still down: the watch must survive the boundary and the fresh word
    // streams raw too.
    let mut e = engine(
        Mode::Flow,
        Config {
            experimental_features: true,
            keep_repeats_raw: true,
            ..Config::default()
        },
    );
    e.set_uinput_available(true);
    let mut buf = String::new();
    let mut injected = 0;
    let mut script: Vec<(u64, char)> = vec![(0, 'o'), (500, 'o')];
    script.extend(std::iter::repeat_n((40u64, 'o'), 34));
    for (ms, c) in script {
        std::thread::sleep(std::time::Duration::from_millis(ms));
        for a in e.process_char(c) {
            match a {
                Action::InjectBackspaces(n) => injected += n,
                Action::Commit(t) | Action::CommitNow(t) => buf.push_str(&t),
                Action::Forward => buf.push(c),
                _ => {}
            }
        }
        for a in flush_per_key(&mut e) {
            if let Action::Commit(t) | Action::CommitNow(t) = a {
                buf.push_str(&t);
            }
        }
    }
    assert_eq!(buf.chars().filter(|c| *c == 'o').count(), 36);
    assert_eq!(injected, 0, "the hold must never fire a rewrite");
}

#[test]
fn keep_repeats_raw_fast_double_still_composes() {
    // 150 ms gaps: a deliberate double press under the threshold, with a
    // stall margin — a test-thread pause must eat ~250 ms more before the
    // gap crosses the detector's 400 ms.
    let mut e = engine(
        Mode::Preedit,
        Config {
            experimental_features: true,
            keep_repeats_raw: true,
            ..Config::default()
        },
    );
    let (buf, _) = type_timed(
        &mut e,
        &[(0, 't'), (0, 'o'), (150, 'o'), (150, 'i'), (0, ' ')],
    );
    assert_eq!(buf, "tôi ");
}

#[test]
fn keep_repeats_raw_slow_double_stays_raw() {
    // The documented trade: a deliberate pair slower than the threshold
    // comes out raw ("too" instead of "tô").
    let mut e = engine(
        Mode::Preedit,
        Config {
            experimental_features: true,
            keep_repeats_raw: true,
            ..Config::default()
        },
    );
    let (buf, _) = type_timed(&mut e, &[(0, 't'), (0, 'o'), (500, 'o'), (0, ' ')]);
    assert_eq!(buf, "too ");
}

/// The scripts that broke in the field, typed fast: a tone key, a doubled
/// tone key, an undone mark, English words, an English final consonant, a
/// word end that doubles a key. The slow second press keeps its own test,
/// which walks the same four modes.
/// Every inline mode must leave the same text for the same keys.
const RISKY_SCRIPTS: &[(&str, &[(u64, char)])] = &[
    (
        "chao+f",
        &[(2, 'c'), (2, 'h'), (2, 'a'), (2, 'o'), (2, 'f'), (2, ' ')],
    ),
    (
        "pussh",
        &[(2, 'p'), (2, 'u'), (2, 's'), (2, 's'), (2, 'h'), (2, ' ')],
    ),
    ("caua", &[(2, 'c'), (2, 'a'), (2, 'u'), (2, 'a'), (2, ' ')]),
    (
        "hieenen",
        &[
            (2, 'h'),
            (2, 'i'),
            (2, 'e'),
            (2, 'e'),
            (2, 'n'),
            (2, 'e'),
            (2, 'n'),
            (2, ' '),
        ],
    ),
    (
        "sort soft",
        &[
            (2, 's'),
            (2, 'o'),
            (2, 'r'),
            (2, 't'),
            (2, ' '),
            (2, 's'),
            (2, 'o'),
            (2, 'f'),
            (2, 't'),
            (2, ' '),
        ],
    ),
    ("undone mark", &[(2, 't'), (2, 'o'), (2, 'o'), (2, ' ')]),
    (
        "word end double key",
        &[(2, 'c'), (2, 'a'), (2, 'c'), (2, 's'), (2, 's'), (2, ' ')],
    ),
];

const INLINE_MODES: [Mode; 4] = [
    Mode::Preedit,
    Mode::Surrounding,
    Mode::Flow,
    Mode::ForwardBackspace,
];

/// One script per field failure, 1 ms apart: the four inline modes must
/// leave the same text for the same keys under every setting that changes
/// how a word is built. The timing-only dimensions live in
/// `every_inline_mode_leaves_the_same_text` and
/// `a_held_key_streams_the_same_text_in_every_mode`.
#[test]
fn every_mode_agrees_on_the_field_corpus() {
    fn fast(s: &str) -> Vec<(u64, char)> {
        s.chars().map(|c| (1u64, c)).collect()
    }
    fn agree(label: &str, method: Method, script: &[(u64, char)], cfg: Config) {
        let texts: Vec<String> = INLINE_MODES
            .iter()
            .map(|mode| {
                let mut e = engine(*mode, cfg.clone());
                e.set_method(method);
                let (buf, preedit) = type_timed(&mut e, script);
                format!("{buf}{preedit}")
            })
            .collect();
        assert!(
            texts.iter().all(|t| *t == texts[0]),
            "{label}: the modes disagree {texts:?}"
        );
    }
    const WORDS: &[&str] = &[
        "xin chao ",
        "tieengs vieetj ",
        "dduowngf ",
        "nguwowif ",
        "hieenen ",
        "sawsn ",
        "pussh ",
        "cacs ",
        "banj ",
        "too ",
        "chaof ",
        "cacss ",
        "sort soft cart ",
        "window ",
        "tungfg ",
        "isq ",
        "2024 VIP ",
        "cacs\u{8} ",
        "tieeng\u{8}s ",
        "abc\u{8}\u{8}\u{8}xin ",
    ];
    for keys in WORDS {
        for cfg in [
            Config::default(),
            Config {
                auto_correct: false,
                ..Config::default()
            },
        ] {
            agree(keys, Method::Telex, &fast(keys), cfg);
        }
    }
    // Every key table, so a method-only bug cannot hide.
    for (method, keys) in [
        (Method::Vni, "tie6ng1 vie6t5 "),
        (Method::Viqr, "hoi? tie^'ng "),
        (Method::TelexW, "tieengs "),
        (Method::Telex2, "tieengs "),
        (Method::MsLayout, "ti3ng8 "),
    ] {
        agree(
            &format!("{method:?}"),
            method,
            &fast(keys),
            Config::default(),
        );
    }
    // Backspace after a mark, under every transport rule.
    for bt in [
        crate::config::BackspaceToneConfig::ToneFirst,
        crate::config::BackspaceToneConfig::WholeChar,
        crate::config::BackspaceToneConfig::UnikeyWalk,
        crate::config::BackspaceToneConfig::WholeCharRestore,
    ] {
        agree(
            &format!("backspace_tone {bt:?}"),
            Method::Telex,
            &fast("tieengs\u{8}\u{8} "),
            Config {
                backspace_tone: bt,
                ..Config::default()
            },
        );
    }
    // The extended letter sets, which widen what may compose.
    agree(
        "extended onsets",
        Method::Telex,
        &fast("ploong "),
        Config {
            extended_onsets: true,
            ..Config::default()
        },
    );
    agree(
        "extended finals",
        Method::Telex,
        &fast("xtieeng "),
        Config {
            extended_finals: true,
            ..Config::default()
        },
    );
}

#[test]
fn every_inline_mode_leaves_the_same_text() {
    // The golden table's cross-mode invariant runs with no timing at all;
    // this one keeps the delays, which is where the repeat detector and the
    // word-end restore live. The slow second press of a tone key lives in
    // `keep_repeats_raw_a_tone_key_press_is_a_mark_not_a_hold`, which is
    // where the tone-key rule is pinned.
    for (name, script) in RISKY_SCRIPTS {
        let mut texts: Vec<(Mode, String)> = Vec::new();
        for mode in INLINE_MODES {
            let mut e = engine(mode, Config::default());
            let (buf, preedit) = type_timed(&mut e, script);
            texts.push((mode, format!("{buf}{preedit}")));
        }
        let (first_mode, first) = &texts[0];
        for (mode, text) in &texts[1..] {
            assert_eq!(
                text, first,
                "{name}: {mode:?} differs from {first_mode:?} ({text:?} vs {first:?})"
            );
        }
    }
}

#[test]
fn a_held_key_streams_the_same_text_in_every_mode() {
    // A real hold: one press, the compositor's repeat delay, then the repeat
    // cadence. The keep feature keeps it raw; without the guard the rewrite
    // fires and kills the repeat — either way every mode must agree.
    for held in ['o', 's'] {
        let mut script = vec![(0u64, 'b'), (0, held)];
        for i in 0..3 {
            script.push((if i == 0 { 410 } else { 33 }, held));
        }
        script.push((0, ' '));
        let mut texts: Vec<(Mode, String)> = Vec::new();
        for mode in INLINE_MODES {
            let mut e = engine(
                mode,
                Config {
                    experimental_features: true,
                    keep_repeats_raw: true,
                    ..Config::default()
                },
            );
            let (buf, preedit) = type_timed(&mut e, &script);
            texts.push((mode, format!("{buf}{preedit}")));
        }
        let (first_mode, first) = &texts[0];
        for (mode, text) in &texts[1..] {
            assert_eq!(
                text, first,
                "hold {held}: {mode:?} differs from {first_mode:?} ({text:?} vs {first:?})"
            );
        }
        assert_eq!(
            first.chars().filter(|c| *c == held).count(),
            4,
            "hold {held}: every repeated key must reach the screen ({first:?})"
        );
    }
}

#[test]
fn keep_repeats_raw_a_horn_key_press_is_a_mark_not_a_hold() {
    // The owner's `raw` + `w`: the second `w` has to take the breve off
    // (`raww` -> `raw`), and the repeat detector treated a slow double tap as
    // a hold and landed the literal instead (`raww`). A mark key that can
    // still act is not a hold — the same arming rule as the tone keys.
    let mut e = engine(
        Mode::Preedit,
        Config {
            experimental_features: true,
            keep_repeats_raw: true,
            ..Config::default()
        },
    );
    let mut shown = String::new();
    for c in "raww".chars() {
        // A gap past the repeat threshold is what a slow double tap looks
        // like to the detector.
        std::thread::sleep(std::time::Duration::from_millis(1));
        let _ = e.process_char(c);
        shown = e.wrapper.output();
    }
    assert_eq!(shown, "raw");
}

#[test]
fn keep_repeats_raw_a_tone_key_press_is_a_mark_not_a_hold() {
    // The owner's live table: `xín`, then `s` half a second later, came out
    // `xinss` in Preedit and `xíns` → `xinss` at the space in Surrounding
    // and ForwardBackspace (Flow happened to survive). A tone key that can
    // still act is a mark; the repeat guard must not latch on it, or the
    // word-end restore hands back the raw keys.
    for mode in [
        Mode::Preedit,
        Mode::Surrounding,
        Mode::Flow,
        Mode::ForwardBackspace,
    ] {
        let run = |raw: bool| {
            let mut e = engine(
                mode,
                Config {
                    experimental_features: true,
                    keep_repeats_raw: raw,
                    ..Config::default()
                },
            );
            let script = [(0, 'x'), (0, 'i'), (0, 'n'), (0, 's'), (500, 's'), (0, ' ')];
            let (buf, preedit) = type_timed(&mut e, &script);
            format!("{buf}{preedit}")
        };
        assert_eq!(run(true), run(false), "{mode:?}: the mark must still apply");
        // The held second `s` undoes the mark, and the word end gives the key
        // back: the point here is that the repeat still marked the word, not
        // that the escaped key disappears.
        assert_eq!(run(true), "xinss ", "{mode:?}");
    }
}

#[test]
fn keep_repeats_raw_is_baked_off_without_the_gate() {
    let mut e = engine(
        Mode::Preedit,
        Config {
            keep_repeats_raw: true,
            ..Config::default()
        },
    );
    let (_, preedit) = type_timed(&mut e, &[(0, 'o'), (500, 'o')]);
    assert_eq!(preedit, "ô");
}

/// Drive a real hold: the OS delay before the first repeat, then the
/// user's repeat interval. Returns (text on screen, injected deletes).
fn apply_to_field(
    buf: &mut String,
    injected: &mut u32,
    actions: impl IntoIterator<Item = Action>,
    typed: Option<char>,
) {
    for a in actions {
        match a {
            Action::InjectBackspaces(n)
            | Action::DeleteBefore(n)
            | Action::ForwardBackspaces(n) => {
                *injected += n;
                let keep = buf.chars().count().saturating_sub(n as usize);
                *buf = buf.chars().take(keep).collect();
            }
            Action::DeleteSurrounding { offset, n } => {
                let len = buf.chars().count() as i64;
                let start = (len + offset as i64).max(0) as usize;
                let chars: Vec<char> = buf.chars().collect();
                let end = (start + n as usize).min(chars.len());
                let mut out: String = chars[..start].iter().collect();
                out.extend(chars[end..].iter());
                *buf = out;
            }
            Action::Commit(t) | Action::CommitNow(t) => buf.push_str(&t),
            Action::Forward => match typed {
                Some(c) => buf.push(c),
                // A forwarded key with no character is the real Backspace
                // handed back: the application deletes one itself.
                None => {
                    let keep = buf.chars().count().saturating_sub(1);
                    *buf = buf.chars().take(keep).collect();
                }
            },
            _ => {}
        }
    }
}

fn hold_letter(
    e: &mut Engine,
    c: char,
    repeats: usize,
    interval_ms: u64,
    reset_at: Option<usize>,
) -> (String, u32) {
    let mut buf = String::new();
    let mut injected = 0;
    for i in 0..repeats {
        let gap = if i == 0 {
            0
        } else if i == 1 {
            500
        } else {
            interval_ms
        };
        std::thread::sleep(std::time::Duration::from_millis(gap));
        if reset_at == Some(i) {
            // A reset mid-hold: the echo/report path drops a composition it
            // can no longer trust. The physical key is still down.
            let _ = e.reset();
        }
        for a in e.process_char(c) {
            match a {
                Action::InjectBackspaces(n) => injected += n,
                Action::Commit(t) | Action::CommitNow(t) => buf.push_str(&t),
                Action::Forward => buf.push(c),
                _ => {}
            }
        }
        for a in flush_per_key(e) {
            if let Action::Commit(t) | Action::CommitNow(t) = a {
                buf.push_str(&t);
            }
        }
    }
    (buf, injected)
}

fn hold_config() -> Config {
    Config {
        experimental_features: true,
        keep_repeats_raw: true,
        modern_tone_style: true,
        auto_correct: true,
        flow_per_key_delay_ms: 15,
        echo_apply_grace_ms: 20,
        flow_atomic_rewrite: true,
        ..Config::default()
    }
}

#[test]
fn keep_repeats_raw_a_long_flow_hold_stays_raw_to_the_end() {
    // A hold of 120 repeats at the owner's 30 ms interval: every repeat must
    // stream raw and the engine must never fire an injected rewrite, at any
    // length and after a word typed before it.
    for prefix in ["", "abc ", "tieengs "] {
        for c in ['o', 'a'] {
            let mut e = engine(Mode::Flow, hold_config());
            e.set_uinput_available(true);
            let mut buf = String::new();
            for p in prefix.chars() {
                for a in e.process_char(p) {
                    match a {
                        Action::Commit(t) | Action::CommitNow(t) => buf.push_str(&t),
                        Action::Forward => buf.push(p),
                        _ => {}
                    }
                }
                for a in flush_per_key(&mut e) {
                    if let Action::Commit(t) | Action::CommitNow(t) = a {
                        buf.push_str(&t);
                    }
                }
            }
            let baseline = buf.chars().count();
            let (tail, injected) = hold_letter(&mut e, c, 120, 30, None);
            buf.push_str(&tail);
            assert_eq!(injected, 0, "prefix {prefix:?} '{c}' hold fired a rewrite");
            let held: String = buf.chars().skip(baseline).collect();
            assert_eq!(
                held,
                c.to_string().repeat(120),
                "prefix {prefix:?} '{c}' hold did not stream raw"
            );
        }
    }
}

#[test]
fn keep_repeats_raw_a_reset_mid_hold_keeps_streaming_raw() {
    // The owner's live report: in Flow the hold stops and the word commits by
    // itself. Anything that resets the composition during a hold — the echo
    // path dropping a report it cannot trust, a focus bounce, a config
    // reload — used to forget the detector, so the next repeat composed the
    // pair (`oo` -> `ô`) and fired an injected rewrite that killed the
    // compositor's repeat for the rest of the hold.
    let mut e = engine(Mode::Flow, hold_config());
    e.set_uinput_available(true);
    let (buf, injected) = hold_letter(&mut e, 'o', 12, 30, Some(4));
    assert_eq!(
        (buf.as_str(), injected),
        ("o".repeat(12).as_str(), 0),
        "a reset mid-hold must not fire a rewrite and must keep streaming raw"
    );
}

/// One Flow hold with a reset in the middle, at the given switches.
fn reset_hold_session(mode: Mode, gate: bool, switch: bool) -> (String, u32) {
    let mut e = engine(
        mode,
        Config {
            experimental_features: gate,
            keep_repeats_raw: switch,
            ..Config::default()
        },
    );
    e.set_uinput_available(true);
    let mut buf = String::new();
    let mut injected = 0;
    for i in 0..8 {
        let gap = if i == 0 {
            0
        } else if i == 1 {
            500
        } else {
            30
        };
        std::thread::sleep(std::time::Duration::from_millis(gap));
        if i == 4 {
            let _ = e.reset();
        }
        for a in e.process_char('o') {
            match a {
                Action::InjectBackspaces(n) => injected += n,
                Action::Commit(t) | Action::CommitNow(t) => buf.push_str(&t),
                Action::Forward => buf.push('o'),
                _ => {}
            }
        }
        for a in flush_per_key(&mut e) {
            if let Action::Commit(t) | Action::CommitNow(t) = a {
                buf.push_str(&t);
            }
        }
    }
    (buf, injected)
}

#[test]
fn keep_repeats_raw_off_changes_nothing_about_a_hold() {
    // The promise this feature ships with: switched off — or baked off by the
    // experimental gate — a hold behaves exactly as it always did, in every
    // display mode, reset in the middle or not. The detector is never even
    // armed, so the text and the injected rewrites must be identical for both
    // ways of being off. Flow is the mode the rule was measured on, so its
    // old answer is pinned by value; the other three must simply agree with
    // the two off paths and stay off the raw path altogether.
    for mode in [
        Mode::Preedit,
        Mode::Surrounding,
        Mode::Flow,
        Mode::ForwardBackspace,
    ] {
        let (off_text, off_injected) = reset_hold_session(mode, true, false);
        let (gated_text, gated_injected) = reset_hold_session(mode, false, true);
        assert_eq!(
            (off_text.as_str(), off_injected),
            (gated_text.as_str(), gated_injected),
            "{mode:?}: the gate and the switch must be the same off"
        );
        let (on_text, on_injected) = reset_hold_session(mode, true, true);
        assert_eq!(
            on_injected, 0,
            "{mode:?}: on streams the hold raw, never a rewrite"
        );
        assert_ne!(
            on_text, off_text,
            "{mode:?}: off must keep the old composition the switch removes"
        );
        if mode == Mode::Flow {
            assert_eq!(
                (off_text.as_str(), off_injected),
                ("oôooooôooo", 4),
                "off keeps Flow's old composition and the old rewrites"
            );
            assert_eq!(on_text, "oooooooo", "on streams the hold raw");
        }
    }
}

#[test]
fn keep_repeats_raw_a_released_double_still_composes() {
    // The owner's complaint: `oo` typed deliberately came out raw because the
    // detector only had a stopwatch. The keyboard tells us itself — a press
    // with a release before it is a new press — so a deliberate double
    // composes to `ô` again, and the gap between the two presses stops
    // mattering.
    for gap_ms in [30u64, 200, 450, 800] {
        let mut e = engine(Mode::Flow, hold_config());
        e.set_uinput_available(true);
        let mut buf = String::new();
        let mut injected = 0;
        for (i, c) in ['o', 'o'].into_iter().enumerate() {
            if i > 0 {
                std::thread::sleep(std::time::Duration::from_millis(gap_ms));
            }
            let actions = e.process_char(c);
            apply_to_field(&mut buf, &mut injected, actions, Some(c));
            let flushed = flush_per_key(&mut e);
            apply_to_field(&mut buf, &mut injected, flushed, None);
            // A finger needs tens of milliseconds to come up; anything
            // faster is the engine's own injected key echoing back.
            std::thread::sleep(std::time::Duration::from_millis(40));
            e.note_key_released();
        }
        assert_eq!(buf, "ô", "a released double composes at {gap_ms} ms");
    }
}

#[test]
fn keep_repeats_raw_a_press_with_no_release_is_a_hold() {
    // A hold is a run of presses with no release between them. Once any
    // release has been seen the detector knows that, so the hold is raw from
    // its second press however fast it repeats.
    let mut e = engine(Mode::Flow, hold_config());
    e.set_uinput_available(true);
    let mut buf = String::new();
    let mut injected = 0;
    // The user typed something before, so the engine has seen a release.
    e.note_key_released();
    for i in 0..6 {
        if i > 0 {
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
        let actions = e.process_char('o');
        apply_to_field(&mut buf, &mut injected, actions, Some('o'));
        let flushed = flush_per_key(&mut e);
        apply_to_field(&mut buf, &mut injected, flushed, None);
    }
    assert_eq!(injected, 0, "a hold never fires a rewrite");
    assert_eq!(buf, "oooooo", "a hold streams raw from its second press");
}

#[test]
fn keep_repeats_raw_a_hold_without_release_events_uses_the_stopwatch() {
    // Some clients never forward a release; only then does the timer decide,
    // and a real hold's 500 ms OS delay is what latches it.
    let mut e = engine(Mode::Flow, hold_config());
    e.set_uinput_available(true);
    let mut buf = String::new();
    let mut injected = 0;
    for i in 0..6 {
        let gap = if i == 0 {
            0
        } else if i == 1 {
            500
        } else {
            30
        };
        std::thread::sleep(std::time::Duration::from_millis(gap));
        let actions = e.process_char('o');
        apply_to_field(&mut buf, &mut injected, actions, Some('o'));
        let flushed = flush_per_key(&mut e);
        apply_to_field(&mut buf, &mut injected, flushed, None);
    }
    assert_eq!(injected, 0, "a hold never fires a rewrite");
    assert_eq!(buf, "oooooo", "a hold streams raw");
}

#[test]
fn keep_repeats_raw_the_engines_own_injected_key_is_not_a_release() {
    // Flow injects one key per letter, and that injected key comes back
    // through ProcessKeyEvent as a press plus an immediate release (the
    // owner's log shows those 0-2 ms apart, while a finger takes 30 ms or
    // more). Counting the echo as "the user let go" ended the hold on every
    // repeat the engine drew.
    let mut e = engine(Mode::Flow, hold_config());
    e.set_uinput_available(true);
    let mut buf = String::new();
    let mut injected = 0;
    e.note_key_released();
    for i in 0..8 {
        if i > 0 {
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
        let actions = e.process_char('o');
        apply_to_field(&mut buf, &mut injected, actions, Some('o'));
        let flushed = flush_per_key(&mut e);
        apply_to_field(&mut buf, &mut injected, flushed, None);
        // The echo of whatever the engine just drew, 1 ms later.
        std::thread::sleep(std::time::Duration::from_millis(1));
        e.note_key_released();
    }
    assert_eq!(injected, 0, "an echo must not fire a rewrite");
    assert_eq!(buf, "o".repeat(8), "the hold keeps streaming raw");
}

#[test]
fn keep_repeats_raw_a_slow_release_still_ends_the_hold() {
    // A finger takes tens of milliseconds to come up: that release is real,
    // so the next press composes.
    let mut e = engine(Mode::Flow, hold_config());
    e.set_uinput_available(true);
    let mut buf = String::new();
    let mut injected = 0;
    e.note_key_released();
    let actions = e.process_char('o');
    apply_to_field(&mut buf, &mut injected, actions, Some('o'));
    let flushed = flush_per_key(&mut e);
    apply_to_field(&mut buf, &mut injected, flushed, None);
    std::thread::sleep(std::time::Duration::from_millis(40));
    e.note_key_released();
    std::thread::sleep(std::time::Duration::from_millis(40));
    let actions = e.process_char('o');
    apply_to_field(&mut buf, &mut injected, actions, Some('o'));
    let flushed = flush_per_key(&mut e);
    apply_to_field(&mut buf, &mut injected, flushed, None);
    assert_eq!(buf, "ô", "a real release lets a double compose");
}

#[test]
fn keep_repeats_raw_a_hold_drops_the_mark_from_its_first_repeat() {
    // The owner's rule: `o`, `o` gives `ô`, and the third `o` — the first one
    // that arrives with the finger still down — must take the circumflex off
    // again, so the hold reads `ooo` and not `ôo`.
    for mode in [
        Mode::Preedit,
        Mode::Surrounding,
        Mode::Flow,
        Mode::ForwardBackspace,
    ] {
        let mut e = engine(mode, hold_config());
        e.set_uinput_available(true);
        let mut buf = String::new();
        let mut injected = 0;
        // A deliberate double press: `ô`.
        for i in 0..2 {
            if i > 0 {
                std::thread::sleep(std::time::Duration::from_millis(40));
            }
            e.note_key_released();
            let actions = e.process_char('o');
            apply_to_field(&mut buf, &mut injected, actions, Some('o'));
            let flushed = flush_per_key(&mut e);
            apply_to_field(&mut buf, &mut injected, flushed, None);
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
        assert_eq!(buf, "ô", "{mode:?}: a released double composes");
        // The third press has no release before it: the hold starts here.
        let actions = e.process_char('o');
        apply_to_field(&mut buf, &mut injected, actions, Some('o'));
        let flushed = flush_per_key(&mut e);
        apply_to_field(&mut buf, &mut injected, flushed, None);
        assert_eq!(buf, "ooo", "{mode:?}: the hold takes the mark off");
        for _ in 0..5 {
            std::thread::sleep(std::time::Duration::from_millis(30));
            let actions = e.process_char('o');
            apply_to_field(&mut buf, &mut injected, actions, Some('o'));
            let flushed = flush_per_key(&mut e);
            apply_to_field(&mut buf, &mut injected, flushed, None);
        }
        assert_eq!(buf, "oooooooo", "{mode:?}: the rest streams raw");
    }
}

#[test]
fn keep_repeats_raw_a_space_does_not_rewrite_the_held_letters() {
    // The owner's report: one `o`, then a hold, showed `ôooooooo`; pressing
    // space turned it into `ooooooooo` — the word-end restore rewrote letters
    // already on screen while the key was still down. The hold itself now
    // drops the mark at its first repeat, so what the screen shows is raw.
    for mode in [
        Mode::Preedit,
        Mode::Surrounding,
        Mode::Flow,
        Mode::ForwardBackspace,
    ] {
        let mut e = engine(mode, hold_config());
        e.set_uinput_available(true);
        let mut buf = String::new();
        let mut injected = 0;
        e.note_key_released();
        // One deliberate press, then its release.
        let actions = e.process_char('o');
        apply_to_field(&mut buf, &mut injected, actions, Some('o'));
        let flushed = flush_per_key(&mut e);
        apply_to_field(&mut buf, &mut injected, flushed, None);
        std::thread::sleep(std::time::Duration::from_millis(40));
        e.note_key_released();
        // The hold itself: no release between the repeats.
        for i in 0..8 {
            if i > 0 {
                std::thread::sleep(std::time::Duration::from_millis(30));
            }
            let actions = e.process_char('o');
            apply_to_field(&mut buf, &mut injected, actions, Some('o'));
            let flushed = flush_per_key(&mut e);
            apply_to_field(&mut buf, &mut injected, flushed, None);
        }
        // The hold's first repeat drops the `ô` the deliberate double built:
        // the held word is the raw keys, exactly what the screen shows.
        assert_eq!(buf, "ooooooooo", "{mode:?}: the hold is raw");
        let actions = e.process_char(' ');
        apply_to_field(&mut buf, &mut injected, actions, Some(' '));
        let flushed = flush_per_key(&mut e);
        apply_to_field(&mut buf, &mut injected, flushed, None);
        assert_eq!(
            buf, "ooooooooo ",
            "{mode:?}: the space must not rewrite the held letters"
        );
    }
}

#[test]
fn keep_repeats_raw_backspace_after_a_hold_deletes_one_letter() {
    // The owner's report: after five repeats the first Backspace deleted
    // nothing and the next one ate two. Every press must take exactly one
    // letter, in every mode.
    for mode in [
        Mode::Preedit,
        Mode::Surrounding,
        Mode::Flow,
        Mode::ForwardBackspace,
    ] {
        let mut e = engine(mode, hold_config());
        e.set_uinput_available(true);
        let mut buf = String::new();
        let mut injected = 0;
        e.note_key_released();
        for i in 0..6 {
            if i > 0 {
                std::thread::sleep(std::time::Duration::from_millis(30));
            }
            let actions = e.process_char('o');
            apply_to_field(&mut buf, &mut injected, actions, Some('o'));
            let flushed = flush_per_key(&mut e);
            apply_to_field(&mut buf, &mut injected, flushed, None);
        }
        assert_eq!(buf, "oooooo", "{mode:?}: the hold is raw");
        for left in ["ooooo", "oooo", "ooo"] {
            std::thread::sleep(std::time::Duration::from_millis(40));
            e.note_key_released();
            match e.backspace() {
                // The engine handed the key back: the application deletes one.
                None => {
                    let keep = buf.chars().count().saturating_sub(1);
                    buf = buf.chars().take(keep).collect();
                }
                Some(actions) => apply_to_field(&mut buf, &mut injected, actions, None),
            }
            let flushed = flush_per_key(&mut e);
            apply_to_field(&mut buf, &mut injected, flushed, None);
            assert_eq!(buf, left, "{mode:?}: one Backspace, one letter");
        }
    }
}

#[test]
fn keep_repeats_raw_a_lost_release_expires_after_a_second() {
    // A release the engine never sees — the key went up while another window
    // had focus. A press that long after the last one is a new press, not a
    // hold, so the double composes instead of streaming raw forever.
    let mut e = engine(Mode::Flow, hold_config());
    e.set_uinput_available(true);
    let mut buf = String::new();
    let mut injected = 0;
    e.note_key_released();
    let actions = e.process_char('o');
    apply_to_field(&mut buf, &mut injected, actions, Some('o'));
    let flushed = flush_per_key(&mut e);
    apply_to_field(&mut buf, &mut injected, flushed, None);
    std::thread::sleep(std::time::Duration::from_millis(1500));
    let actions = e.process_char('o');
    apply_to_field(&mut buf, &mut injected, actions, Some('o'));
    let flushed = flush_per_key(&mut e);
    apply_to_field(&mut buf, &mut injected, flushed, None);
    assert_eq!(buf, "ô", "a new press after the ceiling composes");
}

#[test]
fn keep_repeats_raw_a_hold_that_is_released_resumes_normal_typing() {
    // Hold, release, then a deliberate double: the double must compose again.
    let mut e = engine(Mode::Flow, hold_config());
    e.set_uinput_available(true);
    let mut buf = String::new();
    let mut injected = 0;
    e.note_key_released();
    for i in 0..4 {
        if i > 0 {
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
        let actions = e.process_char('o');
        apply_to_field(&mut buf, &mut injected, actions, Some('o'));
        let flushed = flush_per_key(&mut e);
        apply_to_field(&mut buf, &mut injected, flushed, None);
    }
    assert_eq!(buf, "oooo", "the hold itself is raw");
    std::thread::sleep(std::time::Duration::from_millis(40));
    e.note_key_released();
    for c in [' ', 'o', 'o'] {
        std::thread::sleep(std::time::Duration::from_millis(30));
        let actions = e.process_char(c);
        apply_to_field(&mut buf, &mut injected, actions, Some(c));
        let flushed = flush_per_key(&mut e);
        apply_to_field(&mut buf, &mut injected, flushed, None);
        std::thread::sleep(std::time::Duration::from_millis(40));
        e.note_key_released();
    }
    assert_eq!(buf, "oooo ô", "typing after the hold composes again");
}

#[test]
fn keep_repeats_raw_a_fresh_letter_after_the_hold_composes() {
    // The detector belongs to the held key: once the word ends, another
    // letter starts its own answer, so a fast `aa` still composes to `â`.
    let mut e = engine(Mode::Flow, hold_config());
    e.set_uinput_available(true);
    let (mut buf, injected) = hold_letter(&mut e, 'o', 6, 30, None);
    assert_eq!(injected, 0);
    assert_eq!(buf, "o".repeat(6), "the hold is raw");
    for c in [' ', 'a', 'a'] {
        std::thread::sleep(std::time::Duration::from_millis(30));
        for a in e.process_char(c) {
            match a {
                Action::Commit(t) | Action::CommitNow(t) => buf.push_str(&t),
                Action::Forward => buf.push(c),
                _ => {}
            }
        }
        for a in flush_per_key(&mut e) {
            if let Action::Commit(t) | Action::CommitNow(t) = a {
                buf.push_str(&t);
            }
        }
    }
    assert!(
        buf.starts_with("oooooo ") && buf.ends_with('â'),
        "a word after the hold composes as usual: {buf:?}"
    );
}

#[test]
fn keep_repeats_raw_backspace_after_a_hold_pops_one_raw_char() {
    // Recomposition would collapse the trailing pair ("oo" → "ô") and eat
    // a second visible char; the raw trail pops exactly one.
    let mut e = engine(
        Mode::Surrounding,
        Config {
            experimental_features: true,
            keep_repeats_raw: true,
            ..Config::default()
        },
    );
    let (buf, _) = type_timed(&mut e, &[(0, 'o'), (500, 'o'), (40, 'o'), (0, '\u{8}')]);
    assert_eq!(buf, "oo");
}

#[test]
fn keep_repeats_raw_a_mark_key_after_a_hold_keeps_screen_and_word_in_sync() {
    // Viqr punctuation never re-derives the alphabetic-only detector, and
    // bamboo self-commits on it: whatever the transport, the committed
    // word must equal what the screen showed — the raw trail, not some
    // stale internal state.
    let mut e = Engine::new(Method::Viqr, Mode::Preedit);
    e.apply_config(&Config {
        experimental_features: true,
        keep_repeats_raw: true,
        ..Config::default()
    });
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT);
    let mut buf = String::new();
    for (ms, c) in [(0u64, 'o'), (500, 'o'), (40, 'o'), (0, '\''), (0, ' ')] {
        std::thread::sleep(std::time::Duration::from_millis(ms));
        for a in e.process_char(c) {
            match a {
                Action::Commit(t) | Action::CommitNow(t) => buf.push_str(&t),
                Action::Forward => buf.push(c),
                _ => {}
            }
        }
    }
    // The screen showed "ooo" and "ooo'" — the committed trail word and
    // the literal quote land exactly that.
    assert_eq!(buf, "ooo' ");
}

// --- suggestion strip ---

/// Engine with the strip switch applied; unlike `engine` above this picks
/// the input method too — every preset serves the strip now that the pick
/// keys are `Alt`+digits and `` ` ``. The switch rides the experimental gate
/// (the engine bakes `experimental && suggest_words`), so a strip-on test
/// turns the gate on with it.
fn suggest_engine(method: Method, mode: Mode, suggest_words: bool) -> Engine {
    let mut e = Engine::new(method, mode);
    e.apply_config(&Config {
        mode: mode.into(),
        suggest_words,
        experimental_features: true,
        ..Config::default()
    });
    // apply_config resets the method to the config default, exactly like it
    // resets the mode (see `engine` above); the caller wins again.
    e.set_method(method);
    e
}

/// Feed keys one at a time, keeping each key's action batch apart: the
/// strip assertions are per-key (quiet on the first char, open on the
/// second, hidden on the terminator). Clients here need only the preedit
/// capability — inline modes get their own surrounding-text feeder below.
fn suggest_keys(e: &mut Engine, keys: &str) -> Vec<Vec<Action>> {
    if e.client().is_none() {
        e.set_client(Some("gtk4-im:test".into()));
    }
    e.set_capabilities(CAP_PREEDIT_TEXT);
    keys.chars().map(|c| e.process_char(c)).collect()
}

/// The strip actions in one key's batch, for the zero-leak assertions.
fn strip_actions(actions: &[Action]) -> Vec<&Action> {
    actions
        .iter()
        .filter(|a| matches!(a, Action::UpdateCandidates { .. } | Action::HideCandidates))
        .collect()
}

/// The candidate list a batch carries, if any.
fn candidates_of(actions: &[Action]) -> Option<&Vec<String>> {
    actions.iter().find_map(|a| match a {
        Action::UpdateCandidates { items, .. } => Some(items),
        _ => None,
    })
}

/// The committed sample model for the predict tests. Injected straight into
/// the engine's `model` field: an env override would be process-global and
/// leak into the concurrent legacy strip tests. The Arc matches the field's
/// shared-parse type; the sample bypasses the process-wide cache, so every
/// call parses its own (2 KB) fixture.
pub(crate) fn sample_model() -> std::sync::Arc<crate::predict::PredictModel> {
    // Test-only expect: the committed fixture's absence is the failure.
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/model-sample.bin");
    std::sync::Arc::new(
        crate::predict::open(&path).expect(
            "data/model-sample.bin missing — run tools/model/build-predict-model.py --sample",
        ),
    )
}

/// Engine with the strip switch on and the committed sample model injected:
/// the model's compounds, single words and next-word lists serve the strip.
fn predict_engine(method: Method, mode: Mode) -> Engine {
    let mut e = suggest_engine(method, mode, true);
    e.model = Some(sample_model());
    e
}

/// The candidate a pick at `index` commits, off the list the strip emitted.
/// The list is model-built and deterministic for the fixture, but the pick
/// must still be checked against what the strip actually carried — never a
/// literal.
fn picked_candidate(actions: &[Action], index: usize) -> String {
    let list =
        candidates_of(actions).unwrap_or_else(|| panic!("the strip offered a list: {actions:?}"));
    list.get(index)
        .unwrap_or_else(|| panic!("the list holds the picked index: {list:?}"))
        .clone()
}

/// The expected sentence-start accept-commit: the candidate with its first
/// character uppercased. Spelled out here instead of borrowed from
/// `capitalize_first`, so the check stays independent of the code it tests.
fn capitalized(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

#[test]
fn suggest_strip_opens_on_the_first_char() {
    // The strip starts at the first letter: the model's rows for the
    // 1-char prefix serve right away — its bounded range scan has no
    // degenerate case. No other candidate action rides the same key.
    let mut e = predict_engine(Method::Telex, Mode::Preedit);
    let keys = suggest_keys(&mut e, "si");
    let first =
        candidates_of(&keys[0]).unwrap_or_else(|| panic!("the strip opens on `s`: {:?}", keys[0]));
    assert!(
        first.first().is_some_and(|w| w.starts_with("s")),
        "{first:?}"
    );
    assert_eq!(strip_actions(&keys[0]).len(), 1, "{:?}", keys[0]);
    let list =
        candidates_of(&keys[1]).unwrap_or_else(|| panic!("the strip rides `si`: {:?}", keys[1]));
    assert!(
        list.first().is_some_and(|w| w.starts_with("si")),
        "{list:?}"
    );
    assert_eq!(strip_actions(&keys[1]).len(), 1, "{:?}", keys[1]);
}

#[test]
fn state_a_lists_only_what_follows_the_landed_word() {
    // A landed word narrows the band to what the model actually saw after it:
    // after `hello ` the list is the `w` words that follow `hello`, not every
    // `w` word of the vocabulary (`want` is more common on its own but never
    // follows `hello`, so it is not offered). The 1-char pick commits through
    // the state-A path (the held letter is the word the strip replaces).
    let mut e = predict_engine(Method::Telex, Mode::Preedit);
    suggest_keys(&mut e, "hello ");
    let keys = suggest_keys(&mut e, "w");
    let items = candidates_of(&keys[0]).expect("the 1-char word refreshes the list");
    assert_eq!(
        items.first().map(String::as_str),
        Some("world"),
        "{items:?}"
    );
    assert!(!items.iter().any(|w| w == "want"), "{items:?}");
    let actions = e.accept_candidate(0);
    assert!(
        actions.contains(&Action::Commit("world ".to_string())),
        "{actions:?}"
    );
    let mut e = predict_engine(Method::Telex, Mode::Preedit);
    suggest_keys(&mut e, "sinh ");
    let keys = suggest_keys(&mut e, "h");
    let items = candidates_of(&keys[0]).expect("the 1-char word refreshes the list");
    assert_eq!(items.first().map(String::as_str), Some("học"));
}

#[test]
fn a_mark_other_than_a_space_closes_the_strip() {
    // A word landing keeps the list only when a space ended it — the
    // landed-word surface is pinned by `state_b_predicts_next_syllable`.
    // A comma, a full stop or a second space is punctuation the user typed
    // after the word, and the next-word list would be a guess for text the
    // mark already moved on from.
    for (keys, mark) in [("sinh,", ','), ("sinh.", '.'), ("sinh  ", ' ')] {
        let mut e = predict_engine(Method::Telex, Mode::Preedit);
        let batches = suggest_keys(&mut e, keys);
        assert!(
            batches[..keys.len() - 1]
                .iter()
                .any(|batch| candidates_of(batch).is_some()),
            "the strip is open before the mark: {keys:?} {batches:?}"
        );
        assert!(
            candidates_of(batches.last().unwrap()).is_none(),
            "no next-word list after the closing {mark:?}: {keys:?} {batches:?}"
        );
        assert!(
            batches.last().unwrap().contains(&Action::HideCandidates),
            "the strip closes on {mark:?}: {keys:?} {batches:?}"
        );
    }
}

#[test]
fn a_mistyped_word_offers_its_nearest_corrections() {
    // `sinhh` extends `sinh` with a letter nothing composes: no model row
    // carries the prefix, so the embedded syllable table answers with its
    // distance-1 neighbours — the intended `sinh` among them.
    let mut e = predict_engine(Method::Telex, Mode::Preedit);
    let keys = suggest_keys(&mut e, "sinhh");
    let items = candidates_of(keys.last().unwrap()).expect("the corrections open the strip");
    assert_eq!(items.first().map(String::as_str), Some("sinh"), "{items:?}");
}

#[test]
fn suggest_strip_hides_when_nothing_matches_the_word() {
    // `sinhvx` outgrows both bands — no model row carries the prefix and no
    // table word sits one edit away — so the list empties and the strip
    // closes while the word is still in flight.
    let mut e = predict_engine(Method::Telex, Mode::Preedit);
    let keys = suggest_keys(&mut e, "sinhvx");
    assert!(
        keys[..4].iter().any(|batch| candidates_of(batch).is_some()),
        "the strip opened mid-word: {keys:?}"
    );
    assert!(
        keys.last().unwrap().contains(&Action::HideCandidates),
        "{:?}",
        keys.last()
    );
}

#[test]
fn suggest_accept_commits_the_candidate_and_closes() {
    // Selection rides the server (the picker's digit precedent); the
    // engine's accept path commits the candidate off the emitted list,
    // resets the composition like a word end, and records the context
    // word for the strip's next round. The committed text is the emitted
    // entry at the picked index, checked against that list — never a
    // literal (see `picked_candidate`).
    let mut e = predict_engine(Method::Telex, Mode::Preedit);
    let keys = suggest_keys(&mut e, "si");
    let picked = picked_candidate(&keys[1], 0);
    let actions = e.accept_candidate(0);
    assert_eq!(
        actions,
        vec![
            Action::HidePreedit,
            Action::HideCandidates,
            Action::Commit(format!("{} ", picked.clone())),
        ]
    );
    assert!(!e.suggest_open);
    assert_eq!(e.last_committed_word.as_deref(), Some(picked.as_str()));
    assert!(!e.preedit_commit_pending());
}

#[test]
fn suggest_accept_ignores_a_closed_strip_and_an_out_of_range_index() {
    // The server maps page + label to a global index; a race between its
    // strip state and the engine's (the word moved on between the last
    // update and the key) must commit nothing rather than a stale word.
    let mut e = predict_engine(Method::Telex, Mode::Preedit);
    assert!(e.accept_candidate(0).is_empty());
    suggest_keys(&mut e, "si");
    assert!(e.accept_candidate(25).is_empty());
    // State untouched: the strip is still up, the word still composing.
    assert!(e.suggest_open);
    assert!(e.preedit_commit_pending());
    assert!(e.last_committed_word.is_none());
}

#[test]
fn suggest_accept_capitalizes_a_sentence_start_candidate() {
    // The accepted candidate gets the same auto_capitalize treatment as the
    // word it replaces: the composition path uppercases the first key of a
    // sentence-start word (the capital rides the composition), so the
    // candidate committing in its place carries the capital too — first
    // character only. The commit is checked against the emitted list
    // entry, not a literal (see `picked_candidate`); the capitalization is
    // the invariant under test.
    let mut e = predict_engine(Method::Telex, Mode::Preedit);
    e.apply_config(&Config {
        mode: Mode::Preedit.into(),
        auto_capitalize: true,
        suggest_words: true,
        experimental_features: true,
        ..Config::default()
    });
    e.set_method(Method::Telex);
    e.model = Some(sample_model());
    // `.` arms the capitalize window; the strip answers with the model's
    // list for the word. A mid-list index keeps the index-to-entry mapping
    // under test the way the original position lookup did.
    let keys = suggest_keys(&mut e, ".si");
    let picked = picked_candidate(&keys[2], 1);
    let actions = e.accept_candidate(1);
    assert_eq!(
        actions,
        vec![
            Action::HidePreedit,
            Action::HideCandidates,
            Action::Commit(format!("{} ", capitalized(&picked))),
        ]
    );
    // The context word follows the commit as it landed: the capitalized form.
    assert_eq!(
        e.last_committed_word.as_deref(),
        Some(capitalized(&picked).as_str())
    );
    assert!(!e.suggest_open);
}

#[test]
fn suggest_accept_keeps_the_model_form_without_auto_capitalize() {
    // The switch off: even at a sentence start the candidate commits in
    // its model form verbatim — capitalization is opt-in. The commit is
    // checked against the emitted list entry, not a literal (see
    // `picked_candidate`).
    let mut e = predict_engine(Method::Telex, Mode::Preedit);
    e.apply_config(&Config {
        mode: Mode::Preedit.into(),
        auto_capitalize: false,
        suggest_words: true,
        experimental_features: true,
        ..Config::default()
    });
    e.set_method(Method::Telex);
    e.model = Some(sample_model());
    let keys = suggest_keys(&mut e, ".si");
    let picked = picked_candidate(&keys[2], 0);
    let actions = e.accept_candidate(0);
    assert_eq!(
        actions,
        vec![
            Action::HidePreedit,
            Action::HideCandidates,
            Action::Commit(format!("{} ", picked.clone())),
        ]
    );
    assert_eq!(e.last_committed_word.as_deref(), Some(picked.as_str()));
}

#[test]
fn suggest_accept_stays_lowercase_mid_sentence() {
    // The capitalize condition is sentence start, not global: with the
    // switch on, a word typed after a plain space still commits the model
    // form verbatim. The commit is checked against the emitted list entry,
    // not a literal (see `picked_candidate`).
    let mut e = predict_engine(Method::Telex, Mode::Preedit);
    e.apply_config(&Config {
        mode: Mode::Preedit.into(),
        auto_capitalize: true,
        suggest_words: true,
        experimental_features: true,
        ..Config::default()
    });
    e.set_method(Method::Telex);
    e.model = Some(sample_model());
    suggest_keys(&mut e, "sinh ");
    let keys = suggest_keys(&mut e, "si");
    let picked = picked_candidate(&keys[1], 0);
    let actions = e.accept_candidate(0);
    assert_eq!(
        actions,
        vec![
            Action::HidePreedit,
            Action::HideCandidates,
            Action::Commit(format!("{} ", picked.clone())),
        ]
    );
    assert_eq!(e.last_committed_word.as_deref(), Some(picked.as_str()));
}

#[test]
fn suggest_digit_still_ends_the_word_and_hides() {
    // The engine never intercepts digits (the server owns selection while
    // its strip is up): on a Telex preset a digit is a word terminator, so
    // `si1` commits the raw keys and closes the strip, and the next digit
    // types as content — no candidate action leaks on either.
    let mut e = predict_engine(Method::Telex, Mode::Preedit);
    let keys = suggest_keys(&mut e, "si1");
    assert!(candidates_of(&keys[1]).is_some(), "{:?}", keys[1]);
    assert!(keys[2].contains(&Action::HideCandidates), "{:?}", keys[2]);
    assert!(candidates_of(&keys[2]).is_none(), "{:?}", keys[2]);
    let after = suggest_keys(&mut e, "1");
    assert!(strip_actions(&after[0]).is_empty(), "{:?}", after[0]);
}

// --- prediction tier (state A) ---

#[test]
fn the_strip_offers_only_the_language_it_is_pinned_to() {
    // A window pinned to one language never sees the other band: the same
    // prefix `h` finds English words and the Vietnamese band side by side by
    // default, and one of them at a time once the choice is narrowed.
    use crate::config::SuggestLanguageConfig;
    let of = |language| {
        let mut e = predict_engine(Method::Telex, Mode::Preedit);
        e.suggest_language = language;
        let keys = suggest_keys(&mut e, "h");
        candidates_of(keys.last().unwrap())
            .expect("the strip opens on h")
            .clone()
    };
    let both = of(SuggestLanguageConfig::Both);
    assert!(both.iter().any(|word| word == "học"), "{both:?}");
    assert!(both.iter().any(|word| word == "hello"), "{both:?}");
    let english = of(SuggestLanguageConfig::English);
    assert!(english.iter().any(|word| word == "hello"), "{english:?}");
    assert!(
        !english.iter().any(|word| word == "học"),
        "Vietnamese words survive an English-only strip: {english:?}"
    );
    let vietnamese = of(SuggestLanguageConfig::Vietnamese);
    assert!(
        vietnamese.iter().any(|word| word == "học"),
        "{vietnamese:?}"
    );
    assert!(
        !vietnamese.iter().any(|word| word == "hello"),
        "English words survive a Vietnamese-only strip: {vietnamese:?}"
    );
}

#[test]
fn page_one_is_the_most_common_words() {
    // Page 1 fills by how common each candidate is, single words and
    // compounds ranked together: for `h` the compound `học sinh` beats the
    // rarer single `họ`, and `họ là` closes the page ahead of the English
    // `hello`, which follows the Vietnamese band. `h` matches no emoji, so
    // five words take the five slots; the rest keeps coming for the pages.
    let mut e = predict_engine(Method::Telex, Mode::Preedit);
    let keys = suggest_keys(&mut e, "h");
    let items = candidates_of(keys.last().unwrap()).expect("the strip opens on h");
    let page: Vec<&str> = items.iter().take(5).map(String::as_str).collect();
    assert_eq!(
        page,
        ["học", "học sinh", "học sinh giỏi", "họ", "họ là"],
        "{items:?}"
    );
    assert!(items.len() > 5, "the leftovers still page: {items:?}");
}

#[test]
fn page_one_gives_the_last_slot_to_a_keyword_emoji() {
    // A keyword-matching emoji holds slot 5, outside the commonness order
    // of the word slots: `sinh` leads with its strongest compound and the
    // glyph closes the page. A thin prefix pads nothing — the page is as
    // long as the material.
    let mut e = predict_engine(Method::Telex, Mode::Preedit);
    let keys = suggest_keys(&mut e, "sinh");
    let items = candidates_of(keys.last().unwrap()).expect("the strip opens on sinh");
    assert_eq!(items[0], "sinh viên", "{items:?}");
    assert_eq!(items[4], "🍼", "the emoji holds slot 5: {items:?}");
    let mut e = predict_engine(Method::Telex, Mode::Preedit);
    let keys = suggest_keys(&mut e, "si");
    let items = candidates_of(keys.last().unwrap()).expect("the strip opens on si");
    assert_eq!(items[0], "sinh", "{items:?}");
    assert_eq!(items[1], "sinh viên", "{items:?}");
    assert_eq!(items[4], "🇸🇮", "the emoji holds slot 5: {items:?}");
}

#[test]
fn strip_without_a_model_serves_the_table_words_and_emoji() {
    // With the model slot cleared the model bands are empty, but the
    // embedded syllable table still answers an unknown prefix (`meo` finds
    // `mèo`, its toneless twin) and the emoji keywords still open the strip;
    // `zz` is too short for the correction band and matches neither, so
    // nothing opens. (The slot is cleared directly: apply_config would
    // auto-load whatever file the machine carries, and an env override is
    // process-global across parallel tests.)
    let mut e = suggest_engine(Method::Telex, Mode::Preedit, true);
    e.model = None;
    let zz = suggest_keys(&mut e, "zz");
    assert!(zz.iter().all(|b| candidates_of(b).is_none()), "{zz:?}");
    let mut e = suggest_engine(Method::Telex, Mode::Preedit, true);
    e.model = None;
    let meo = suggest_keys(&mut e, "meo");
    let items = candidates_of(&meo[meo.len() - 1]).expect("the table and the emoji open the strip");
    assert!(items.contains(&"mèo".to_string()), "{items:?}");
    assert!(
        items
            .iter()
            .any(|w| !w.chars().any(|c| c.is_ascii_alphanumeric())),
        "the emoji still reach the list without a model: {items:?}"
    );
}

#[test]
fn predict_state_a_leads_model_completions() {
    // A partial prefix finishes the syllable first: the model's single
    // words lead the list, its compounds (what could continue the
    // endings) follow, the emoji tail trails.
    let mut e = predict_engine(Method::Telex, Mode::Preedit);
    let keys = suggest_keys(&mut e, "si");
    let items = candidates_of(keys.last().unwrap()).expect("the strip opens on si");
    assert!(
        !items.is_empty(),
        "the model's VN rows fill the list on a live prefix"
    );
    assert!(!items.first().unwrap().contains(' '), "{items:?}");
    assert!(
        items.iter().any(|item| item.contains(' ')),
        "the compounds follow the singles: {items:?}"
    );
}

// --- prediction tier (state B) ---

#[test]
fn state_b_predicts_next_syllable() {
    // `sinh ` lands the word and the strip re-opens with the model's
    // next-word list for the new context, strongest follower first.
    let mut e = predict_engine(Method::Telex, Mode::Preedit);
    let keys = suggest_keys(&mut e, "sinh ");
    let items = candidates_of(keys.last().unwrap()).expect("the strip opens after the space");
    assert_eq!(items.first().map(String::as_str), Some("viên"));
}

#[test]
fn state_b_english_context_predicts_english() {
    // The unified id space: an EN context finds its EN followers in the
    // same bigram table, and the unigram backoff tier fills the list
    // behind them (0.4 * count / total) with no VN syllable leaking into
    // the head — the fixture's own rows first, global frequent fillers after.
    let mut e = predict_engine(Method::Telex, Mode::Preedit);
    let keys = suggest_keys(&mut e, "hello ");
    let items = candidates_of(keys.last().unwrap()).expect("the strip opens after the space");
    assert_eq!(&items[..2], &["world".to_string(), "there".to_string()]);
    assert_eq!(
        &items[2..5],
        &["hello".to_string(), "want".to_string(), "help".to_string()],
        "the unigram tier fills by global frequency (hello is the top row)"
    );
    assert!(
        items[..5].iter().all(|w| w.is_ascii()),
        "no VN syllable leaks into the EN head"
    );
}

#[test]
fn state_b_pick_commits_the_word_and_closes_the_strip() {
    // The state-B pick commits the candidate wholesale (nothing is held —
    // no delete transport) and ends the strip: no next-word list under the
    // word the user just chose.
    let mut e = predict_engine(Method::Telex, Mode::Preedit);
    suggest_keys(&mut e, "sinh ");
    let actions = e.accept_candidate(0);
    assert_eq!(replay(&actions), "viên ");
    assert_eq!(strip_actions(&actions), vec![&Action::HideCandidates]);
    assert!(!e.suggest_open);
    // The next letter asks for a new list, and it still follows the pick.
    let next = suggest_keys(&mut e, "h");
    let items = candidates_of(&next[0]).expect("the next word opens its own list");
    assert!(items.iter().any(|w| w.starts_with('h')), "{items:?}");
}

#[test]
fn state_b_confined_to_strip_modes() {
    // The state-B hook lives on the common-path word landing only: Flow's
    // uinput word ends never reach it (its state-A strip still runs — the
    // space batch just hides without offering a next-word list) and OFF
    // turns the strip off outright.
    for mode in [Mode::Flow, Mode::Off] {
        let mut e = predict_engine(Method::Telex, mode);
        let keys = suggest_keys(&mut e, "sinh ");
        assert!(
            candidates_of(keys.last().unwrap()).is_none(),
            "no state-B list after the space in {mode:?}: {:?}",
            keys.last().unwrap()
        );
    }
}

#[test]
fn state_b_without_a_model_stays_silent() {
    // No model, no next-word list: the space batch hides the strip and
    // offers nothing. (The slot is cleared directly — see
    // `strip_without_a_model_serves_emoji_only`.)
    let mut e = suggest_engine(Method::Telex, Mode::Preedit, true);
    e.model = None;
    let keys = suggest_keys(&mut e, "sinh ");
    assert!(
        candidates_of(keys.last().unwrap()).is_none(),
        "the state-B surface stays silent without a model: {:?}",
        keys.last().unwrap()
    );
}

#[test]
fn state_b_without_context_stays_silent() {
    // A bare space with no word before it: no context, no strip.
    let mut e = predict_engine(Method::Telex, Mode::Preedit);
    let keys = suggest_keys(&mut e, " ");
    assert!(keys.iter().all(|b| candidates_of(b).is_none()));
}

// --- prediction tier (bands: EN + emoji) ---

#[test]
fn english_completions_on_ascii_prefix() {
    // `hel` is pure ASCII and the Vietnamese band matches nothing: the EN
    // rows on that prefix take the page, commonest first.
    let mut e = predict_engine(Method::Telex, Mode::Preedit);
    let keys = suggest_keys(&mut e, "hel");
    let items = candidates_of(keys.last().unwrap()).expect("the strip opens on hel");
    assert_eq!(
        items.iter().map(String::as_str).collect::<Vec<_>>(),
        ["hello", "help"],
        "{items:?}"
    );
}

#[test]
fn vietnamese_letters_exclude_english() {
    // A Vietnamese letter or tone mark anywhere excludes EN: `hè` never
    // offers `hello`.
    let mut e = predict_engine(Method::Telex, Mode::Preedit);
    let keys = suggest_keys(&mut e, "hè");
    if let Some(items) = candidates_of(keys.last().unwrap()) {
        assert!(!items.contains(&"hello".to_string()), "{items:?}");
    }
}

#[test]
fn emoji_reach_the_strip_tail() {
    // `meo` folds to the mèo keywords: the toneless syllable matches fill
    // the word slots, the glyphs trail them, capped at STRIP_EMOJI_CAP.
    let mut e = predict_engine(Method::Telex, Mode::Preedit);
    let keys = suggest_keys(&mut e, "meo");
    let items = candidates_of(keys.last().unwrap()).expect("the strip opens on meo");
    assert!(
        items.iter().any(|w| w == "mèo" || w == "mẹo"),
        "the syllable band leads: {items:?}"
    );
    let count = items
        .iter()
        .filter(|w| !w.chars().any(|c| c.is_ascii_alphanumeric()))
        .count();
    assert!(
        count > 0 && count <= crate::emoji::STRIP_EMOJI_CAP,
        "{items:?}"
    );
}

#[test]
fn digit_tone_presets_serve_the_strip_too() {
    // The pick keys are `Alt`+digits and `` ` ``, so a preset whose digits
    // are tone keys no longer has to stay silent: the digits stay in the
    // word and the strip follows it like any other preset.
    for method in [Method::Vni, Method::TelexVni, Method::VniFrench] {
        let mut e = suggest_engine(method, Mode::Preedit, true);
        let keys = suggest_keys(&mut e, "vie");
        assert!(
            keys.iter().any(|batch| candidates_of(batch).is_some()),
            "{method:?} opens the strip: {keys:?}"
        );
        // A digit is the preset's own mark or a terminator, never a pick:
        // the strip keeps following the word through it.
        let keys = suggest_keys(&mut e, "t6");
        assert!(
            keys.iter().any(|batch| candidates_of(batch).is_some()),
            "{method:?} the strip follows the word through a digit: {keys:?}"
        );
    }
}

#[test]
fn suggest_stays_silent_while_the_experimental_gate_is_closed() {
    // The row lives behind "Bật thử nghiệm" like the keeps: the engine bakes
    // the master gate into the mirror (`experimental && suggest_words`), so
    // the saved switch alone — gate closed — must keep every strip action
    // off the wire. Config::default() carries the closed gate on purpose.
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    e.apply_config(&Config {
        suggest_words: true,
        ..Config::default()
    });
    let keys = suggest_keys(&mut e, "th");
    for (i, batch) in keys.iter().enumerate() {
        assert!(
            strip_actions(batch).is_empty(),
            "key {i} emitted a strip action: {batch:?}"
        );
    }
}

#[test]
fn suggest_off_and_flow_stay_silent() {
    // OFF forwards raw keys — nothing composes, so no candidate action may
    // appear. (Flow composes through the injection backend and serves the
    // strip like the other modes now; its own pin follows.)
    let mut e = suggest_engine(Method::Telex, Mode::Off, true);
    let keys = suggest_keys(&mut e, "tieng ");
    let all: Vec<Action> = keys.into_iter().flatten().collect();
    assert!(strip_actions(&all).is_empty(), "{all:?}");
}

#[test]
fn suggest_strip_opens_in_flow_and_rides_the_word_end() {
    // Flow's per-key path now carries the strip like the common path: the
    // list follows the composed word while it grows, and the word-end
    // rewrite closes it with the commit.
    let mut e = suggest_engine(Method::Telex, Mode::Flow, true);
    e.set_uinput_available(true);
    let keys = suggest_keys(&mut e, "thooi ");
    assert!(
        keys[..5].iter().any(|batch| candidates_of(batch).is_some()),
        "the strip is open before the terminator: {keys:?}"
    );
    assert!(keys[5].contains(&Action::HideCandidates), "{:?}", keys[5]);
    assert!(candidates_of(&keys[5]).is_none(), "{:?}", keys[5]);
}

/// The word an `UpdateCandidates` action carries — the box's input line
/// source (the inline modes have no preedit signal to convert).
fn word_of(actions: &[Action]) -> Option<&str> {
    actions.iter().find_map(|a| match a {
        Action::UpdateCandidates { word, .. } => Some(word.as_str()),
        _ => None,
    })
}

/// Feed keys like `suggest_keys` but with surrounding-text reports after
/// every key — the inline modes' delete transports (the protocol delete,
/// clamped to the report) need a client that reports its buffer.
fn suggest_keys_st(e: &mut Engine, keys: &str) -> Vec<Vec<Action>> {
    if e.client().is_none() {
        e.set_client(Some("gtk4-im:test".into()));
    }
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    e.set_surrounding(String::new(), 0);
    let mut buf: Vec<char> = Vec::new();
    keys.chars()
        .map(|c| {
            let actions = e.process_char(c);
            for a in &actions {
                match a {
                    Action::DeleteBefore(n) => {
                        buf.truncate(buf.len().saturating_sub(*n as usize));
                    }
                    Action::DeleteSurrounding { offset, n } => {
                        let start = (buf.len() as i64 + *offset as i64).max(0) as usize;
                        let end = (start + *n as usize).min(buf.len());
                        buf.drain(start..end);
                    }
                    Action::Commit(t) => buf.extend(t.chars()),
                    _ => {}
                }
            }
            let text: String = buf.iter().collect();
            e.set_surrounding(text, buf.len() as u32);
            actions
        })
        .collect()
}

#[test]
fn suggest_strip_carries_the_word_for_the_box_line() {
    // The action is the word's only vehicle to the box's input line: the
    // inline modes have no preedit signal to convert, so the word rides
    // every `UpdateCandidates` — and never collides with its own list (the
    // completions exclude the word itself).
    let mut e = suggest_engine(Method::Telex, Mode::Preedit, true);
    let keys = suggest_keys(&mut e, "th");
    assert_eq!(word_of(&keys[1]), Some("th"), "{:?}", keys[1]);
    let items = candidates_of(&keys[1]).expect("the strip opens on `th`");
    assert!(
        !items.iter().any(|w| w == "th"),
        "completions exclude the word: {items:?}"
    );
}

#[test]
fn suggest_accept_rewrites_the_held_word_in_surrounding() {
    // Commit-as-you-type: `th` already sits in the application's field, so
    // the pick erases it through the protocol delete (clamped to the
    // report) before the candidate commits — the old shape appended the
    // candidate after the held word (`chon` + pick → `chonchọn`).
    let mut e = suggest_engine(Method::Telex, Mode::Surrounding, true);
    let keys = suggest_keys_st(&mut e, "th");
    let picked = picked_candidate(&keys[1], 0);
    let actions = e.accept_candidate(0);
    assert_eq!(
        actions,
        vec![
            Action::HideCandidates,
            Action::DeleteBefore(2),
            Action::Commit(format!("{} ", picked)),
        ],
        "{actions:?}"
    );
    assert!(!e.suggest_open);
}

#[test]
fn suggest_accept_uses_forwarded_backspaces_in_forward_mode() {
    // ForwardBackspace holds the composed text in the application too; its
    // transport is Backspace key events sent through IBus — they reach
    // every client, so the pick erases through them.
    let mut e = suggest_engine(Method::Telex, Mode::ForwardBackspace, true);
    let keys = suggest_keys(&mut e, "th");
    let picked = picked_candidate(&keys[1], 0);
    let actions = e.accept_candidate(0);
    assert_eq!(
        actions,
        vec![
            Action::HideCandidates,
            Action::ForwardBackspaces(2),
            Action::Commit(format!("{} ", picked)),
        ],
        "{actions:?}"
    );
}

#[test]
fn suggest_accept_rewrites_through_injection_in_flow() {
    // Flow holds the word on screen through the per-key batch: the pick
    // lands any parked commit first (a fast digit must not let the stale
    // park re-insert the old text), erases through the injected Backspaces
    // and commits — the emoji rewrite's exact sequence.
    let mut e = suggest_engine(Method::Telex, Mode::Flow, true);
    e.set_uinput_available(true);
    let keys = suggest_keys(&mut e, "th");
    let picked = picked_candidate(&keys[1], 0);
    let actions = e.accept_candidate(0);
    assert_eq!(
        actions,
        vec![
            Action::HideCandidates,
            Action::CommitNow("th".into()),
            Action::InjectBackspaces(2),
            Action::PostDelay(5),
            Action::Commit(format!("{} ", picked)),
        ],
        "{actions:?}"
    );
}

#[test]
fn suggest_backspace_follows_the_word_in_inline_modes() {
    // The Backspace arms' contract, inline flavor: the list follows the
    // shorter word all the way down to the single letter — from the first
    // letter on the model serves.
    let mut e = suggest_engine(Method::Telex, Mode::Surrounding, true);
    let keys = suggest_keys_st(&mut e, "tha");
    assert!(
        candidates_of(&keys[2]).is_some(),
        "the strip is up: {:?}",
        keys[2]
    );
    let actions = e.backspace().expect("the word is in flight");
    assert!(
        candidates_of(&actions).is_some(),
        "the list follows the shorter word: {actions:?}"
    );
    let actions = e.backspace().expect("the word is still in flight");
    assert!(
        candidates_of(&actions).is_some(),
        "the list follows the single letter too: {actions:?}"
    );

    let mut e = suggest_engine(Method::Telex, Mode::ForwardBackspace, true);
    let keys = suggest_keys(&mut e, "tha");
    assert!(candidates_of(&keys[2]).is_some(), "{:?}", keys[2]);
    let actions = e.backspace().expect("the word is in flight");
    assert!(
        candidates_of(&actions).is_some(),
        "the list follows the shorter word: {actions:?}"
    );
    let actions = e.backspace().expect("the word is still in flight");
    assert!(
        candidates_of(&actions).is_some(),
        "the list follows the single letter too: {actions:?}"
    );

    let mut e = suggest_engine(Method::Telex, Mode::Flow, true);
    e.set_uinput_available(true);
    suggest_keys(&mut e, "tha");
    let actions = e.backspace().expect("the word is in flight");
    assert_eq!(
        strip_actions(&actions).len(),
        1,
        "exactly one strip action rides the backspace: {actions:?}"
    );
    let actions = e.backspace().expect("the word is still in flight");
    assert!(
        candidates_of(&actions).is_some(),
        "the list follows the single letter too: {actions:?}"
    );
}

#[test]
fn suggest_last_committed_word_follows_the_word_end() {
    // The word a Finish commits becomes the strip's context word; focus
    // loss drops it with the rest of the word state.
    let mut e = suggest_engine(Method::Telex, Mode::Preedit, true);
    suggest_keys(&mut e, "tieengs");
    assert!(e.last_committed_word.is_none());
    suggest_keys(&mut e, " ");
    assert_eq!(e.last_committed_word.as_deref(), Some("tiếng"));
    e.focus_out();
    assert!(e.last_committed_word.is_none());
}

// --- pick learning (tier 3) ---

/// A strip engine with pick learning on, redirected away from the real
/// config dir: behavioral data from a test run must never touch the
/// owner's files.
fn learn_engine(method: Method, mode: Mode) -> (Engine, crate::test_support::TempDir) {
    let mut e = suggest_engine(method, mode, true);
    e.apply_config(&Config {
        mode: mode.into(),
        suggest_words: true,
        experimental_features: true,
        ..Config::default()
    });
    e.set_method(method);
    e.model = Some(sample_model());
    let dir = learn_tmp("engine");
    e.learn_dir = dir.to_path_buf();
    e.picks = Some(crate::learn::UserPicks::load(&e.learn_dir));
    (e, dir)
}

fn learn_tmp(tag: &str) -> crate::test_support::TempDir {
    // A fresh dir per call: the tests run on parallel threads and a shared
    // directory would let one test's wipe/delete race another's asserts.
    static SEQ: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    crate::test_support::TempDir::new(&format!("mangrs-learn-test-{tag}-{n}"))
}

#[test]
fn learning_off_writes_nothing() {
    // The pick path is shared with the legacy strip: with the switch off,
    // picking a candidate must not create the behavioral files — they
    // exist only when the owner opted in.
    let mut e = suggest_engine(Method::Telex, Mode::Preedit, true);
    let dir = learn_tmp("off");
    e.learn_dir = dir.to_path_buf();
    suggest_keys(&mut e, "sinh");
    e.accept_candidate(0);
    assert!(!dir.join(crate::learn::PICKS_FILE).exists());
    assert!(!dir.join(crate::learn::PAIRS_FILE).exists());
}

#[test]
fn pick_flushes_on_tick_not_on_key() {
    // The pick lands in memory at accept time and on disk at the engine's
    // tick — the key path never touches the filesystem. `sin` completes the
    // fixture's `sinh` row (single words only now — the model compound band
    // is gone).
    let (mut e, _dir) = learn_engine(Method::Telex, Mode::Preedit);
    let dir = e.learn_dir.clone();
    let keys = suggest_keys(&mut e, "sin");
    let items = candidates_of(keys.last().unwrap()).expect("the strip opens on sin");
    let word = items[0].clone();
    e.accept_candidate(0);
    assert!(
        !dir.join(crate::learn::PICKS_FILE).exists(),
        "no write on the key path"
    );
    e.tick();
    let text = std::fs::read_to_string(dir.join(crate::learn::PICKS_FILE))
        .expect("the tick flushed the pick");
    assert!(text.contains(&format!("{word}\t1\n")), "{text}");
}

#[test]
fn user_bonus_stays_inside_its_band() {
    // 25 picks of `help` after `world` (both frequency and pair bonus)
    // lift help over the more frequent hello INSIDE the EN band — and
    // never over the Vietnamese rows: the sample fixture has no VN row
    // under `he`, so the band check rides the `h` prefix, whose VN
    // completions must still lead the boosted EN band.
    let (mut e, _dir) = learn_engine(Method::Telex, Mode::Preedit);
    e.last_committed_word = Some("world".into());
    for _ in 0..25 {
        e.picks
            .as_mut()
            .expect("learning is on")
            .record_pick("help", Some("world"));
    }
    let list = e.state_a_candidates("he");
    let pos_help = list.iter().position(|w| w == "help").expect("help offered");
    let pos_hello = list
        .iter()
        .position(|w| w == "hello")
        .expect("hello offered");
    assert!(pos_help < pos_hello, "picks lift help over hello: {list:?}");
    let list_h = e.state_a_candidates("h");
    let first_vn = list_h
        .iter()
        .position(|w| !w.chars().all(|c| c.is_ascii_alphabetic()))
        .expect("the h prefix serves VN rows");
    let first_en = list_h
        .iter()
        .position(|w| w.chars().all(|c| c.is_ascii_alphabetic()))
        .expect("the h prefix serves EN rows too");
    assert!(
        first_vn < first_en,
        "the bonus never crosses the band: {list_h:?}"
    );
}

#[test]
fn password_purpose_gates_strip_and_learning() {
    // PASSWORD (8) and PIN (9) quiet the strip and the learning files;
    // typing itself is untouched, and a normal field (0) re-opens the
    // strip on the in-flight word.
    let (mut e, _dir) = learn_engine(Method::Telex, Mode::Preedit);
    let dir = e.learn_dir.clone();
    e.set_content_purpose(PURPOSE_PASSWORD);
    let keys = suggest_keys(&mut e, "sinh");
    assert!(
        candidates_of(keys.last().unwrap()).is_none(),
        "the strip stays quiet in a password field"
    );
    // Typing itself is untouched: the in-flight word composes exactly as
    // before (Preedit holds it — no commit exists mid-word).
    assert_eq!(e.wrapper.output(), "sinh");
    e.accept_candidate(0);
    e.tick();
    assert!(
        !dir.join(crate::learn::PICKS_FILE).exists(),
        "a password field learns nothing"
    );
    e.set_content_purpose(PURPOSE_PIN);
    assert!(
        candidates_of(&e.suggest_step()).is_none(),
        "PIN stays quiet too"
    );
    e.set_content_purpose(0);
    let reopen = e.suggest_step();
    assert!(
        candidates_of(&reopen).is_some(),
        "a normal field re-opens the strip on the in-flight word"
    );
}

// --- fused state-B scoring (trigram + stupid backoff, task 6) ---

#[test]
fn prev_committed_word_shifts() {
    // Two typed words land: the register holds the pair (before, last) the
    // trigram tier keys on.
    let mut e = predict_engine(Method::Telex, Mode::Preedit);
    suggest_keys(&mut e, "sinh viên ");
    assert_eq!(e.last_committed_word.as_deref(), Some("viên"));
    assert_eq!(e.prev_committed_word.as_deref(), Some("sinh"));
}

#[test]
fn pick_lifts_a_state_b_candidate() {
    // Ten picks of (hello, there) triple there's context score — it
    // overtakes the stronger world inside the same list.
    let (mut e, _dir) = learn_engine(Method::Telex, Mode::Preedit);
    suggest_keys(&mut e, "hello ");
    for _ in 0..10 {
        e.picks
            .as_mut()
            .expect("learning is on")
            .record_pick("there", Some("hello"));
    }
    let items = e.state_b_candidates(None, "hello");
    assert_eq!(items.first().map(String::as_str), Some("there"));
}

#[test]
fn erasing_the_word_closes_the_strip() {
    // Erasing back to an empty input box must close the strip: without this
    // the erase fell through to the landed-word surface and offered the
    // next-word list for a word that is no longer being typed (`xin ` then
    // `ch` then two Backspaces listed `lỗi`, `được`, `phép` under an empty
    // box).
    for mode in [Mode::Preedit, Mode::Surrounding, Mode::ForwardBackspace] {
        let mut e = predict_engine(Method::Telex, mode);
        suggest_keys(&mut e, "hello ");
        suggest_keys(&mut e, "wo");
        let actions = e.backspace().expect("the word is still in flight");
        assert!(
            candidates_of(&actions).is_some(),
            "the list follows the single letter: {mode:?} {actions:?}"
        );
        let actions = e.backspace().expect("the word is still in flight");
        assert!(
            candidates_of(&actions).is_none(),
            "nothing left to suggest: {mode:?} {actions:?}"
        );
        assert!(
            actions.contains(&Action::HideCandidates),
            "the strip closes with the word: {mode:?} {actions:?}"
        );
    }
}

#[test]
fn a_flow_word_keeps_its_transport_through_a_backspace() {
    // The owner's own setup, straight from their log: display mode Preedit
    // with an app rule serving the word per key (Flow). The space ended the
    // word and released the mode lock; the Backspace rebuilt the word on
    // screen, but the pick then fell back to the configured Preedit and
    // committed without erasing — `xin chao` plus a pick gave `xin chaochào`.
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    e.set_capabilities(CAP_PREEDIT_TEXT);
    e.set_client(Some("gtk4-im:editor".into()));
    e.apply_config(&Config {
        suggest_words: true,
        experimental_features: true,
        app_rules: vec![crate::config::AppRule {
            pattern: "editor".into(),
            mode: crate::config::ModeConfig::Flow,
        }],
        ..Config::default()
    });
    e.set_mode(Mode::Preedit);
    e.set_uinput_available(true);
    suggest_keys(&mut e, "xin chao ");
    assert_eq!(e.word_mode, None, "the word end releases the lock");
    e.backspace();
    assert_eq!(
        e.word_mode,
        Some(Mode::Flow),
        "the word is back on screen and still Flow's"
    );
    let actions = e.accept_candidate(0);
    assert_eq!(replay(&actions), "chào ", "{actions:?}");
    assert!(
        actions.contains(&Action::InjectBackspaces(4)),
        "the word is erased through Flow's transport: {actions:?}"
    );
}

#[test]
fn erasing_the_landing_space_turns_the_strip_back_into_the_word_list() {
    // `xin chao ` + Backspace leaves the caret right after the word: the
    // next-word list loses its space and the strip goes back to the word's
    // own candidates, so the pick replaces the word instead of appending
    // into it ("xin chaochào").
    let mut e = suggest_engine(Method::Telex, Mode::Flow, true);
    e.set_uinput_available(true);
    suggest_keys(&mut e, "xin chao ");
    let erased = e.backspace().unwrap_or_default();
    let items = candidates_of(&erased).expect("the word's own list re-opens");
    assert_eq!(items.first().map(String::as_str), Some("chào"));
    // Flow's per-key batch lands the word and empties the wrapper while the
    // word stays on screen: the list must stay the word's own, and the pick
    // must still replace it.
    e.wrapper.rebuild("");
    e.reanchor_tail("chao".into());
    let listed = e.suggest_step();
    let items = candidates_of(&listed).expect("the held word keeps its list");
    assert_eq!(items.first().map(String::as_str), Some("chào"));
    let actions = e.accept_candidate(0);
    assert_eq!(
        replay(&actions),
        "chào ",
        "the candidate replaces the word: {actions:?}"
    );
    assert!(
        actions.contains(&Action::InjectBackspaces(4)),
        "the four chars of `chao` go first: {actions:?}"
    );
}

#[test]
fn a_pick_refuses_an_erase_whose_width_does_not_fit_the_word() {
    // The erase width comes off the tail, which mirrors the screen. A tail
    // that has drifted away from the word in flight (an application that
    // edited its own text, a focus switch) must not turn a pick into a
    // delete into the sentence before the word.
    let mut e = suggest_engine(Method::Telex, Mode::Flow, true);
    e.set_uinput_available(true);
    suggest_keys(&mut e, "chao");
    e.wrapper.rebuild("chào");
    e.reanchor_tail("xinchao".into());
    assert!(
        e.accept_candidate(0).is_empty(),
        "seven held chars for a four-char word: refused"
    );
}

#[test]
fn suggestions_off_leaves_the_erase_path_untouched() {
    // The shared word decision sits behind the suggestion gate: with the
    // strip off, the same keys emit no candidate action at all.
    let mut e = suggest_engine(Method::Telex, Mode::Flow, false);
    e.set_uinput_available(true);
    let keys = suggest_keys(&mut e, "xin chao ");
    let erased = e.backspace().unwrap_or_default();
    let strip = |actions: &[Action]| {
        actions
            .iter()
            .any(|a| matches!(a, Action::UpdateCandidates { .. } | Action::HideCandidates))
    };
    assert!(!keys.iter().any(|a| strip(a)), "no list while off");
    assert!(!strip(&erased), "no list on the erase: {erased:?}");
    assert!(e.accept_candidate(0).is_empty(), "and no pick either");
}

#[test]
fn a_pick_uses_the_on_screen_word_when_the_wrapper_is_empty() {
    let mut e = suggest_engine(Method::Telex, Mode::Flow, true);
    e.set_uinput_available(true);
    let keys = suggest_keys(&mut e, "th");
    assert!(
        candidates_of(keys.last().unwrap()).is_some(),
        "the strip opens on the word"
    );
    // The per-key batch landed: the word sits on screen while the wrapper
    // holds nothing. A pick must erase that word, not append behind it
    // ("xin" plus a pick of "xinh đẹp" gave "xinxinh đẹp").
    e.wrapper.rebuild("");
    e.reanchor_tail("th".into());
    assert!(e.wrapper.output().is_empty() && e.suggest_open);
    let actions = e.accept_candidate(0);
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::InjectBackspaces(2))),
        "the on-screen word is erased before the candidate commits: {actions:?}"
    );
}

#[test]
fn a_picked_vietnamese_word_moves_up_inside_its_band() {
    // The lift is relative (5% a pick), so it reorders near-ties the way a
    // real model's rows sit — never outvoting a word the model sees far more
    // often. The fixture's only VN pair under `h` is học 24 / họ 2, a ratio
    // no realistic pick count crosses, so the loop below is long by design:
    // it proves the wiring reads the picks, and the first assertion pins
    // that one pick is not a wall-breaker.
    let (mut e, _dir) = learn_engine(Method::Telex, Mode::Preedit);
    let pos = |list: &[String], w: &str| {
        list.iter()
            .position(|x| x == w)
            .unwrap_or_else(|| panic!("{w} offered in {list:?}"))
    };
    let before = e.state_a_candidates("h");
    assert!(pos(&before, "học") < pos(&before, "họ"), "{before:?}");
    e.picks
        .as_mut()
        .expect("learning is on")
        .record_pick("họ", None);
    let one = e.state_a_candidates("h");
    assert!(
        pos(&one, "học") < pos(&one, "họ"),
        "one pick must not bury a more common word: {one:?}"
    );
    for _ in 1..300 {
        e.picks
            .as_mut()
            .expect("learning is on")
            .record_pick("họ", None);
    }
    let many = e.state_a_candidates("h");
    assert!(
        pos(&many, "họ") < pos(&many, "học"),
        "the picks finally lift họ over học: {many:?}"
    );
}

// --- experimental retone of a committed word (`retone_committed`) ---

/// An engine showing `word` in the application with the caret behind it, as
/// the client reports it after a click or after typing the word and moving
/// back to it. `armed` marks the caret move the feature waits for.
fn retone_setup(word: &str, mode: Mode, on: bool, armed: bool) -> Engine {
    let mut e = Engine::new(Method::Telex, mode);
    e.apply_config(&Config {
        mode: mode.into(),
        retone_committed: if on {
            RetoneMode::Mark
        } else {
            RetoneMode::Off
        },
        experimental_features: true,
        ..Config::default()
    });
    e.set_method(Method::Telex);
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    // The client reports the caret *after* the move, which is the order the
    // feature insists on.
    if armed {
        e.note_caret_move();
    }
    e.set_surrounding(word.into(), word.chars().count() as u32);
    e
}

/// The same, with a caret placed inside the word instead of at its end.
fn retone_setup_mid(word: &str, cursor: u32) -> Engine {
    let mut e = retone_setup(word, Mode::Preedit, true, true);
    e.set_surrounding(word.into(), cursor);
    e
}

/// The application typing the forwarded tone key at the caret, as its next
/// report shows it.
fn land_key(e: &mut Engine, word: &str, key: char) -> Vec<Action> {
    let text = format!("{word}{key}");
    e.set_surrounding(text, word.chars().count() as u32 + 1)
}

fn deleted_something(actions: &[Action]) -> bool {
    actions
        .iter()
        .any(|a| matches!(a, Action::DeleteBefore(_) | Action::ForwardBackspaces(_)))
}

#[test]
fn retone_rewrites_only_after_the_app_shows_the_key() {
    // The owner's wish: the caret is put behind a finished word (a click or an
    // arrow key), then the tone key repairs it instead of starting a new word.
    // The key goes out as plain text first; the delete waits for the report
    // that proves where it landed.
    let mut e = retone_setup("chào", Mode::Preedit, true, true);
    assert_eq!(e.process_char('s'), vec![Action::Forward]);
    assert_eq!(
        land_key(&mut e, "chào", 's'),
        vec![Action::DeleteBefore(5), Action::Commit("cháo".into())]
    );
}

#[test]
fn retone_drops_the_key_when_the_app_reports_something_else() {
    // A report that does not show the key at the caret is no proof: nothing is
    // deleted, and the typed letter stays where the application put it.
    let mut e = retone_setup("chào", Mode::Preedit, true, true);
    assert_eq!(e.process_char('s'), vec![Action::Forward]);
    let actions = e.set_surrounding("chào".into(), 4);
    assert!(!deleted_something(&actions), "{actions:?}");
    // The pending is gone; a matching report later must not fire either.
    let actions = e.set_surrounding("chàos".into(), 5);
    assert!(!deleted_something(&actions), "{actions:?}");
}

#[test]
fn retone_stays_quiet_without_a_caret_move() {
    // Typing straight on after a word must not touch it: `chào` + `s` right
    // after the commit is a new word, exactly as before the feature.
    let mut e = retone_setup("chào", Mode::Preedit, true, false);
    let actions = e.process_char('s');
    assert!(!actions.contains(&Action::Forward), "{actions:?}");
    let actions = land_key(&mut e, "chào", 's');
    assert!(!deleted_something(&actions), "{actions:?}");
}

#[test]
fn retone_off_leaves_every_key_untouched() {
    // The switch off is the shipped default: the same armed state must change
    // nothing, and the arm itself is never even recorded.
    let mut e = retone_setup("chào", Mode::Preedit, false, true);
    let actions = e.process_char('s');
    assert!(!actions.contains(&Action::Forward), "{actions:?}");
    let actions = land_key(&mut e, "chào", 's');
    assert!(!deleted_something(&actions), "{actions:?}");
}

#[test]
fn retone_needs_the_experimental_gate() {
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    e.apply_config(&Config {
        retone_committed: RetoneMode::Mark,
        experimental_features: false,
        ..Config::default()
    });
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    e.set_surrounding("chào".into(), 4);
    e.note_caret_move();
    assert!(!e.process_char('s').contains(&Action::Forward));
}

#[test]
fn retone_repairs_a_word_from_a_caret_inside_it() {
    // A caret inside the word (a click or an arrow key between two letters)
    // repairs the whole word, with the scope that allows it: the key lands in
    // the middle, and the letters after it belong to the word as much as the
    // ones before.
    let mut e = retone_setup_mid("chào", 2);
    e.apply_config(&Config {
        retone_committed: RetoneMode::Mark,
        retone_scope: crate::config::RetoneScope::Anywhere,
        experimental_features: true,
        ..Config::default()
    });
    assert_eq!(e.process_char('s'), vec![Action::Forward]);
    // The letters after the caret belong to the word, so the delete starts
    // before the caret (offset -3, five characters) and the word lands whole.
    let actions = e.set_surrounding("chsào".into(), 3);
    // The rewrite lands the word whole, so the commit leaves the caret right
    // after it — the word's end, wherever the key landed.
    assert_eq!(
        actions,
        vec![
            Action::DeleteSurrounding { offset: -3, n: 5 },
            Action::Commit("cháo".into())
        ]
    );
}

#[test]
fn retone_mark_choice_leaves_the_caret_after_the_word() {
    // The repair is one commit, so the caret sits right after the rewritten
    // word however deep inside it the key landed: `nghiêng` with the caret
    // before `iê` still ends up behind the whole word, ready to type on.
    let mut e = retone_setup_mid("nghiêng", 3);
    e.apply_config(&Config {
        retone_committed: RetoneMode::Mark,
        retone_scope: crate::config::RetoneScope::Anywhere,
        experimental_features: true,
        ..Config::default()
    });
    assert_eq!(e.process_char('s'), vec![Action::Forward]);
    let actions = e.set_surrounding("nghsiêng".into(), 4);
    assert_eq!(
        actions,
        vec![
            Action::DeleteSurrounding { offset: -4, n: 8 },
            Action::Commit("nghiếng".into())
        ],
        "{actions:?}"
    );
    assert!(
        !actions.iter().any(|a| matches!(a, Action::ForwardRight(_))),
        "the default choice never moves the caret: {actions:?}"
    );
}

#[test]
fn retone_word_end_scope_leaves_a_key_typed_inside_the_word_alone() {
    // The shipped scope: the caret must sit right after the word, so a key
    // typed inside it is an edit. The word keeps its mark and the letter
    // stays where the application put it (`chà|o` + `f` -> `chàfo`) instead of
    // the whole word being rewritten without its mark (`chafo`).
    let mut e = retone_setup_mid("chào", 2);
    assert_eq!(e.retone_scope, crate::config::RetoneScope::WordEnd);
    let actions = e.process_char('f');
    assert!(
        !actions.iter().any(|a| matches!(
            a,
            Action::DeleteBefore(_) | Action::DeleteSurrounding { .. }
        )),
        "the key types as a plain letter: {actions:?}"
    );
    assert!(
        e.pending_retone.is_none(),
        "nothing was armed for a rewrite"
    );
    assert!(
        e.set_surrounding("chfào".into(), 3).is_empty(),
        "the word must stay exactly as the application shows it"
    );
}

#[test]
fn retone_anywhere_scope_rewrites_from_inside_the_word() {
    // The opt-in scope keeps the old reach: the same key inside the word
    // repairs it (`chà|o` + `s` -> `cháo`).
    let mut e = retone_setup_mid("chào", 2);
    e.apply_config(&Config {
        retone_committed: RetoneMode::Mark,
        retone_scope: crate::config::RetoneScope::Anywhere,
        experimental_features: true,
        ..Config::default()
    });
    assert_eq!(e.process_char('s'), vec![Action::Forward]);
    assert_eq!(
        e.set_surrounding("chsào".into(), 3),
        vec![
            Action::DeleteSurrounding { offset: -3, n: 5 },
            Action::Commit("cháo".into())
        ]
    );
}

#[test]
fn backspace_back_to_a_word_lets_the_mark_land_again() {
    // The owner's wish: `Xin chao các bạn nhé` with `chao` still unmarked,
    // then Backspace deletes the text after it until the caret sits right
    // behind `chao`. Pressing a tone key there must fix that word, exactly as
    // an arrow key does after a real caret move — today it typed a bare `f`.
    let mut e = retone_setup("Xin chao các bạn nhé", Mode::Preedit, true, false);
    let mut text: Vec<char> = "Xin chao các bạn nhé".chars().collect();
    for _ in 0.." các bạn nhé".chars().count() {
        let _ = e.backspace();
        text.pop();
        let seen: String = text.iter().collect();
        let len = seen.chars().count() as u32;
        e.set_surrounding(seen, len);
    }
    // The caret is behind `chao` and the word is committed text.
    assert_eq!(e.process_char('f'), vec![Action::Forward]);
    assert_eq!(
        land_key(&mut e, "Xin chao", 'f'),
        vec![Action::DeleteBefore(5), Action::Commit("chào".into())]
    );
}

#[test]
fn backspace_inside_a_live_word_is_not_a_retone() {
    // A Backspace that the composition itself consumed (`việt` loses its `t`)
    // belongs to the word being typed: the next tone key edits that word, it
    // does not go looking for the word before it.
    let mut e = retone_setup("việt", Mode::Preedit, true, false);
    let actions = e.backspace();
    assert!(
        actions.is_none() || actions.as_deref() == Some(&[Action::Forward][..]),
        "the composition handled the key: {actions:?}"
    );
    e.set_surrounding("viê".into(), 3);
    let next = e.process_char('s');
    assert!(!next.is_empty(), "the live word still transforms: {next:?}");
}

#[test]
fn retone_off_after_backspace_types_raw() {
    // With the switch off the Backspace arms nothing: the tone key does exactly
    // what it does after any other caret move, measured against a twin engine
    // that never pressed Backspace.
    let mut twin = retone_setup("Xin chao", Mode::Preedit, false, false);
    let want = twin.process_char('f');
    let mut e = retone_setup("Xin chao", Mode::Preedit, false, false);
    e.set_surrounding("Xin cha".into(), 7);
    let _ = e.backspace();
    e.set_surrounding("Xin chao".into(), 8);
    assert_eq!(e.process_char('f'), want, "the key is the user's own");
}

#[test]
fn retone_leaves_a_non_vietnamese_word_alone() {
    let mut e = retone_setup("hello", Mode::Preedit, true, true);
    assert!(!e.process_char('s').contains(&Action::Forward));
}

#[test]
fn retone_needs_a_surrounding_report() {
    // No report means no word: the feature never guesses from its own tail.
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    e.apply_config(&Config {
        retone_committed: RetoneMode::Mark,
        experimental_features: true,
        ..Config::default()
    });
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    e.note_caret_move();
    assert!(!e.process_char('s').contains(&Action::Forward));
}

#[test]
fn retone_chains_tone_keys_on_the_same_word() {
    // Each tone key repairs the mark again (`chào` -> `cháo` -> `chảo`), and a
    // key over the mark the word already has keeps the mark — `z` is the way a
    // mark comes off.
    let mut e = retone_setup("chào", Mode::Preedit, true, true);
    assert_eq!(e.process_char('s'), vec![Action::Forward]);
    assert_eq!(
        land_key(&mut e, "chào", 's'),
        vec![Action::DeleteBefore(5), Action::Commit("cháo".into())]
    );
    // The application reports the rewritten word; that report is the evidence
    // the next tone key waits for.
    e.set_surrounding("cháo".into(), 4);
    assert_eq!(e.process_char('r'), vec![Action::Forward]);
    assert_eq!(
        land_key(&mut e, "cháo", 'r'),
        vec![Action::DeleteBefore(5), Action::Commit("chảo".into())]
    );
    e.set_surrounding("chảo".into(), 4);
    assert_eq!(e.process_char('r'), vec![Action::Forward]);
    // A key over the mark the word already has drops the mark and keeps the
    // letter, exactly as it does inside a live word.
    assert_eq!(
        land_key(&mut e, "chảo", 'r'),
        vec![Action::DeleteBefore(5), Action::Commit("chaor".into())]
    );
}

#[test]
fn retone_arms_one_key_only() {
    // Any other key ends the chance: the feature never lingers.
    let mut e = retone_setup("chào", Mode::Preedit, true, true);
    e.process_char('w');
    assert!(!e.process_char('s').contains(&Action::Forward));
}

#[test]
fn retone_line_end_walks_the_caret_to_the_end_of_the_line() {
    let mut e = retone_setup("xin chao bạn nhé", Mode::Preedit, true, false);
    e.apply_config(&Config {
        mode: Mode::Preedit.into(),
        retone_committed: RetoneMode::MarkLineEnd,
        experimental_features: true,
        ..Config::default()
    });
    e.note_caret_click();
    e.set_surrounding("xin chao bạn nhé".into(), 12);
    assert_eq!(e.process_char('f'), vec![Action::Forward]);
    let actions = e.set_surrounding("xin chaof bạn nhé".into(), 9);
    // "chào" ends at index 8, so eight characters remain before the line end.
    assert_eq!(
        actions,
        vec![
            Action::DeleteBefore(5),
            Action::Commit("chào".into()),
            Action::ForwardRight(8)
        ]
    );
}

#[test]
fn retone_line_end_choice_does_not_walk_past_a_newline() {
    // The line ends where the report says it does: the caret stops there
    // instead of walking into the next line's text.
    let mut e = retone_setup("chào\nbạn", Mode::Preedit, true, false);
    e.apply_config(&Config {
        mode: Mode::Preedit.into(),
        retone_committed: RetoneMode::MarkLineEnd,
        experimental_features: true,
        ..Config::default()
    });
    e.note_caret_click();
    e.set_surrounding("chào\nbạn".into(), 4);
    assert_eq!(e.process_char('f'), vec![Action::Forward]);
    let actions = e.set_surrounding("chaof\nbạn".into(), 5);
    assert!(
        !actions.iter().any(|a| matches!(a, Action::ForwardRight(_))),
        "the caret is already at the line end: {actions:?}"
    );
}

#[test]
fn retone_same_key_keeps_its_letter_like_typing_in_the_word() {
    // The in-word rule, applied to a committed word: a tone key over the mark
    // the word already has drops the mark and keeps the letter the
    // application typed (`chào` + `f` -> `chaof`, the same shape
    // `buf mark=undone` reports inside a live word).
    let mut e = retone_setup("chào", Mode::Preedit, true, false);
    e.note_caret_click();
    assert_eq!(e.process_char('f'), vec![Action::Forward]);
    assert_eq!(
        land_key(&mut e, "chào", 'f'),
        vec![Action::DeleteBefore(5), Action::Commit("chaof".into())],
        "the mark goes, the letter stays, the caret is behind it"
    );
}

#[test]
fn retone_same_key_inside_the_word_keeps_its_letter() {
    // A caret inside the word, with the scope that allows it: the letter
    // lands where it was typed and the mark goes; the commit leaves the caret
    // behind the whole word, where a repair starts and where typing continues.
    let mut e = retone_setup_mid("chào", 2);
    e.apply_config(&Config {
        retone_committed: RetoneMode::Mark,
        retone_scope: crate::config::RetoneScope::Anywhere,
        experimental_features: true,
        ..Config::default()
    });
    assert_eq!(e.process_char('f'), vec![Action::Forward]);
    assert_eq!(
        e.set_surrounding("chfào".into(), 3),
        vec![
            Action::DeleteSurrounding { offset: -3, n: 5 },
            Action::Commit("chfao".into())
        ]
    );
}

#[test]
fn retone_line_end_keeps_its_letter_too() {
    // "Sửa, về cuối" shares the in-word rule; only the caret walk differs.
    let mut e = retone_setup("chào", Mode::Preedit, true, false);
    e.apply_config(&Config {
        mode: Mode::Preedit.into(),
        retone_committed: RetoneMode::MarkLineEnd,
        experimental_features: true,
        ..Config::default()
    });
    e.note_caret_click();
    e.set_surrounding("chào".into(), 4);
    assert_eq!(e.process_char('f'), vec![Action::Forward]);
    assert_eq!(
        e.set_surrounding("chàof".into(), 5),
        vec![Action::DeleteBefore(5), Action::Commit("chaof".into())]
    );
}

#[test]
fn retone_z_takes_the_mark_off() {
    // `z` is the way a mark comes off a finished word now: the key is eaten
    // and the word keeps its letters (`chào` + `z` -> `chao`).
    let mut e = retone_setup("chào", Mode::Preedit, true, false);
    e.note_caret_click();
    assert_eq!(e.process_char('z'), vec![Action::Forward]);
    let actions = land_key(&mut e, "chào", 'z');
    assert_eq!(
        actions,
        vec![Action::DeleteBefore(5), Action::Commit("chao".into())],
        "{actions:?}"
    );
}

#[test]
fn retone_z_takes_the_mark_off_an_uppercase_word() {
    // A word typed with Caps Lock carries uppercase marked vowels (À, Ế,
    // Ợ...). The mark-stripping table only knows the lowercase shapes, so
    // without_tone left the mark in place and the remove-mark key did
    // nothing: the word was deleted and re-committed exactly as it was.
    let mut e = retone_setup("CHÀO", Mode::Preedit, true, false);
    e.note_caret_click();
    assert_eq!(e.process_char('z'), vec![Action::Forward]);
    let actions = land_key(&mut e, "CHÀO", 'z');
    assert_eq!(
        actions,
        vec![Action::DeleteBefore(5), Action::Commit("CHAO".into())],
        "{actions:?}"
    );
}

#[test]
fn retone_mark_choice_leaves_the_caret_at_the_word() {
    let mut e = retone_setup("xin chao bạn nhé", Mode::Preedit, true, false);
    e.note_caret_click();
    e.set_surrounding("xin chao bạn nhé".into(), 12);
    assert_eq!(e.process_char('f'), vec![Action::Forward]);
    let actions = e.set_surrounding("xin chaof bạn nhé".into(), 9);
    assert_eq!(
        actions,
        vec![Action::DeleteBefore(5), Action::Commit("chào".into())],
        "the default choice must not move the caret"
    );
}

#[test]
fn retone_leaves_the_word_alone_when_the_app_never_took_the_key() {
    // The report after the key must hold that key right before the caret; when
    // it does not (the application dropped it, or the caret moved on), the word
    // is left exactly as the user sees it.
    let mut e = retone_setup("chào", Mode::Preedit, true, false);
    e.note_caret_click();
    assert_eq!(e.process_char('s'), vec![Action::Forward]);
    let actions = e.set_surrounding("chào".into(), 4);
    assert!(!deleted_something(&actions), "{actions:?}");
}

#[test]
fn retone_repairs_a_second_click_that_reports_nothing() {
    // Measured live: the second click came with no report after its `Reset`, so
    // a rule that waited for one refused it while the first click worked. Only
    // the report after the key matters.
    let mut e = retone_setup("xin chao bạn ", Mode::Preedit, true, false);
    e.note_caret_click();
    // No report until the key: the application says nothing about the click.
    assert_eq!(e.process_char('f'), vec![Action::Forward]);
    let actions = e.set_surrounding("bạn\nxin chaof bạn ".into(), 13);
    assert_eq!(
        actions,
        vec![Action::DeleteBefore(5), Action::Commit("chào".into())]
    );
}

#[test]
fn retone_needs_the_caret_to_actually_move() {
    // A click where the caret already stands is the user about to type a new
    // word, not to fix the one behind it (`bạn` + `s` became `bán` live).
    let mut e = retone_setup("chào", Mode::Preedit, true, false);
    e.set_surrounding("chào".into(), 4);
    e.note_caret_move();
    e.set_surrounding("chào".into(), 4);
    assert!(!e.process_char('s').contains(&Action::Forward));
}

#[test]
fn retone_arm_ends_at_an_editing_key() {
    // Measured live: an arm that outlived the caret move let the first letter of
    // the next word through to the application as plain text (`x` after Enter),
    // which the feature then refused. Any reset ends it.
    let mut e = retone_setup("chào", Mode::Preedit, true, true);
    e.reset();
    assert!(!e.process_char('s').contains(&Action::Forward));
}

#[test]
fn retone_uses_where_the_key_really_landed() {
    // Measured live: the report that follows a click still carries the caret
    // from before the click (`cursor=12`, word `bạn`), while the key landed
    // after `chao`. The word and the delete count come from the report that
    // shows the key, so the repair lands where the caret really is.
    let mut e = retone_setup("xin chao bạn", Mode::Preedit, true, true);
    assert_eq!(e.process_char('f'), vec![Action::Forward]);
    let actions = e.set_surrounding("xin chaof bạn".into(), 9);
    assert_eq!(
        actions,
        vec![Action::DeleteBefore(5), Action::Commit("chào".into())]
    );
}

#[test]
fn retone_repairs_a_click_whose_report_is_stale() {
    // Measured live: after a space and a click, the report still shows the caret
    // at the end of the line (`bạn |`) while the click put it behind `chao`.
    // Nothing about the caret may be read from that report — the report after
    // the key proves where the key landed.
    let mut e = retone_setup("xin chao bạn ", Mode::Preedit, true, false);
    e.note_caret_click();
    e.set_surrounding("xin chao bạn ".into(), 13);
    assert_eq!(e.process_char('f'), vec![Action::Forward]);
    assert_eq!(
        e.set_surrounding("xin chaof bạn ".into(), 9),
        vec![Action::DeleteBefore(5), Action::Commit("chào".into())]
    );
}

#[test]
fn retone_works_in_the_surrounding_mode() {
    let mut e = retone_setup("chào", Mode::Surrounding, true, true);
    assert_eq!(e.process_char('s'), vec![Action::Forward]);
    assert_eq!(
        land_key(&mut e, "chào", 's'),
        vec![Action::DeleteBefore(5), Action::Commit("cháo".into())]
    );
}

#[test]
fn retone_works_in_the_flow_mode() {
    let mut e = retone_setup("chào", Mode::Flow, true, true);
    assert_eq!(e.process_char('s'), vec![Action::Forward]);
    assert_eq!(
        land_key(&mut e, "chào", 's'),
        vec![Action::DeleteBefore(5), Action::Commit("cháo".into())]
    );
}

#[test]
fn retone_works_in_the_forward_backspace_mode() {
    // A reporting client keeps the protocol delete in this mode; the key
    // transports stay for the clients that need them.
    let mut e = retone_setup("chào", Mode::ForwardBackspace, true, true);
    assert_eq!(e.process_char('s'), vec![Action::Forward]);
    assert_eq!(
        land_key(&mut e, "chào", 's'),
        vec![Action::DeleteBefore(5), Action::Commit("cháo".into())]
    );
}
#[test]
fn a_flow_backspace_deletes_one_character_of_raw_text() {
    // "Xóa từng ký tự" (the default model) deletes the character the key
    // removes and nothing else: `push` is on screen as its raw keys, so the
    // `h` goes and no correction follows. The other models still recompose
    // (`pus` reads as `pú`); this one leaves plain text alone.
    let mut e = per_key_engine(Mode::Flow);
    let _ = type_str(&mut e, "push");
    let _ = flush_per_key(&mut e);
    let actions = e.backspace().unwrap_or_default();
    assert!(actions.contains(&Action::Forward), "{actions:?}");
    assert_eq!(e.tail, "pus");
    assert_eq!(
        e.deferred_fix.as_ref().map(|(_, t)| t.as_str()),
        None,
        "raw text is deleted, not recomposed"
    );
    // The tone key under the caret is taken back, so this one does rewrite.
    let mut e = per_key_engine_taking_the_key_back(Mode::Flow);
    let _ = type_str(&mut e, "vieetj");
    let _ = flush_per_key(&mut e);
    let _ = e.backspace();
    assert_eq!(
        e.deferred_fix.as_ref().map(|(_, t)| t.as_str()),
        Some("viêt"),
        "the tone key comes back, like the other modes"
    );
    // A word whose recomposition IS one character shorter needs no rewrite.
    for keys in ["tooi", "chao"] {
        let mut e = per_key_engine(Mode::Flow);
        let _ = type_str(&mut e, keys);
        let _ = flush_per_key(&mut e);
        let _ = e.backspace();
        assert!(e.deferred_fix.is_none(), "{keys}");
    }
}

#[test]
fn flow_restores_the_mark_where_preedit_does() {
    // Owner: in Flow ("Trả lại dấu") the mark sometimes did not come
    // back, while "Xoá dấu trước" worked. Flow's per-key rewrite clears
    // `undo_in_word`/`undo_key_at`, so the undone-mark branch never ran and the
    // plain delete ate both the tone key and the mark. Every Backspace model
    // must land what Preedit lands.
    let cases = [
        "chaoff", "caaujj", "ddoongff", "tungff", "teee", "vieetjj", "hoccj", "chao", "vietj",
    ];
    for model in [
        BackspaceToneConfig::UnikeyWalk,
        BackspaceToneConfig::ToneFirst,
        BackspaceToneConfig::WholeChar,
        BackspaceToneConfig::WholeCharRestore,
    ] {
        for keys in cases {
            let mut p = engine(
                Mode::Preedit,
                Config {
                    backspace_tone: model,
                    ..Config::default()
                },
            );
            p.set_client(Some("gtk4-im:test".into()));
            p.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
            let _ = type_str(&mut p, keys);
            let _ = p.backspace();
            let want = p.preedit_text();
            if want.is_empty() {
                // The press could not be written as a shorter composition (the
                // tone placement this machine types does not reach the
                // shortened word): the word goes to the application and its own
                // Backspace deletes one character. Flow keeps its unikey undo
                // there, covered by `whole_char_backspace_deletes_one_character`.
                continue;
            }

            let mut e = per_key_engine(Mode::Flow);
            e.apply_config(&Config {
                mode: Mode::Flow.into(),
                backspace_tone: model,
                ..Config::default()
            });
            let _ = type_str(&mut e, keys);
            let _ = flush_per_key(&mut e);
            let _ = e.backspace();
            e.backspace_down = false;
            if let Some((d, _)) = e.deferred_fix.as_mut() {
                *d = Instant::now() - Duration::from_millis(1);
            }
            let _ = e.tick();
            assert_eq!(e.tail, want, "{keys} {model:?}");
        }
    }
}

#[test]
fn the_atomic_switch_writes_a_flow_mark_in_one_dispatch() {
    // Surrounding's smoothness comes from the protocol delete plus the commit
    // in one action list; Flow must reach the same list with the switch on.
    let mut e = engine(
        Mode::Flow,
        Config {
            mode: Mode::Flow.into(),
            experimental_features: true,
            flow_atomic_rewrite: true,
            ..Config::default()
        },
    );
    let _ = type_str(&mut e, "tie");
    let _ = e.set_surrounding("tie".to_string(), 3);
    let actions = e.process_char('e');
    assert!(
        actions.iter().any(|a| matches!(a, Action::DeleteBefore(_))),
        "protocol delete expected: {actions:?}"
    );
    assert!(
        !actions
            .iter()
            .any(|a| matches!(a, Action::InjectBackspaces(_))),
        "no key deletes on the atomic route: {actions:?}"
    );
    assert!(e.per_key_park.is_none(), "nothing parks");
    // `tie` + `e` gives `tiê`: one character out, one in, in that order.
    assert_eq!(
        actions,
        vec![Action::DeleteBefore(1), Action::Commit("ê".into())],
        "{actions:?}"
    );
}

#[test]
fn flow_atomic_lands_what_surrounding_lands() {
    for keys in [
        "tieengs ", "chaof ", "ddoongf ", "uow ", "quyeenr ", "giaais ", "tieengs", "chaof",
    ] {
        let mut want_engine = engine(Mode::Surrounding, Config::default());
        let want = type_replay(&mut want_engine, keys);
        let mut e = engine(
            Mode::Flow,
            Config {
                mode: Mode::Flow.into(),
                experimental_features: true,
                flow_atomic_rewrite: true,
                ..Config::default()
            },
        );
        assert_eq!(type_replay(&mut e, keys), want, "{keys}");
    }
}

#[test]
fn the_atomic_switch_off_keeps_the_per_key_route() {
    let mut e = engine(
        Mode::Flow,
        Config {
            mode: Mode::Flow.into(),
            experimental_features: true,
            ..Config::default()
        },
    );
    e.set_uinput_available(true);
    let _ = type_str(&mut e, "tie");
    let _ = e.set_surrounding("tie".to_string(), 3);
    let actions = e.process_char('e');
    assert!(
        !actions.iter().any(|a| matches!(a, Action::DeleteBefore(_))),
        "the switch off must not take the protocol route: {actions:?}"
    );
}

#[test]
fn a_client_without_a_report_keeps_the_flow_per_key_route() {
    let mut e = engine(
        Mode::Flow,
        Config {
            mode: Mode::Flow.into(),
            experimental_features: true,
            flow_atomic_rewrite: true,
            ..Config::default()
        },
    );
    e.set_uinput_available(true);
    e.set_capabilities(0);
    let actions = type_str(&mut e, "tieengs");
    assert!(
        !actions.iter().any(|a| matches!(a, Action::DeleteBefore(_))),
        "no report, no protocol delete: {actions:?}"
    );
}

#[test]
fn the_atomic_switch_restores_a_mark_without_waiting_for_the_key() {
    let mut e = engine(
        Mode::Flow,
        Config {
            mode: Mode::Flow.into(),
            experimental_features: true,
            flow_atomic_rewrite: true,
            backspace_tone: BackspaceToneConfig::WholeCharRestore,
            ..Config::default()
        },
    );
    e.set_uinput_available(true);
    // A real client reports after every change: mirror the engine's own tail,
    // so the word starts on the atomic route.
    let feed = |e: &mut Engine, c: char| {
        let _ = e.process_char(c);
        let seen = e.tail.clone();
        let _ = e.set_surrounding(seen.clone(), seen.chars().count() as u32);
    };
    for c in "chaoff".chars() {
        feed(&mut e, c);
    }
    let actions = e.backspace().expect("the key belongs to us");
    assert!(!actions.contains(&Action::Forward), "{actions:?}");
    assert!(e.deferred_fix.is_none(), "no deferred correction");
    assert!(
        actions.iter().any(|a| matches!(a, Action::DeleteBefore(_))),
        "{actions:?}"
    );
    assert_eq!(e.tail, "chào");
}

#[test]
fn the_atomic_switch_keeps_the_recompose_word_and_its_fallbacks() {
    // A plain delete of raw text stays on the per-key route this round: it
    // must leave `pus` and ask for no more characters than the screen holds.
    let mut e = engine(
        Mode::Flow,
        Config {
            mode: Mode::Flow.into(),
            experimental_features: true,
            flow_atomic_rewrite: true,
            ..Config::default()
        },
    );
    e.set_uinput_available(true);
    let _ = type_str(&mut e, "push");
    let _ = flush_per_key(&mut e);
    let _ = e.set_surrounding("push".to_string(), 4);
    let _ = e.backspace();
    e.backspace_down = false;
    if let Some((d, _)) = e.deferred_fix.as_mut() {
        *d = Instant::now() - Duration::from_millis(1);
    }
    let actions = e.tick();
    assert!(
        actions
            .iter()
            .all(|a| !matches!(a, Action::DeleteBefore(n) if *n > 4)),
        "no out-of-range delete: {actions:?}"
    );
    assert_eq!(e.tail, "pus");
    // Switch off: the key is forwarded and the correction is deferred.
    let mut e = engine(
        Mode::Flow,
        Config {
            mode: Mode::Flow.into(),
            experimental_features: true,
            backspace_tone: BackspaceToneConfig::WholeCharRestore,
            ..Config::default()
        },
    );
    e.set_uinput_available(true);
    let _ = type_str(&mut e, "chaoff");
    let _ = e.set_surrounding("chaof".to_string(), 5);
    let actions = e.backspace().unwrap_or_default();
    assert!(actions.contains(&Action::Forward), "{actions:?}");
    assert!(e.deferred_fix.is_some(), "the per-key route still defers");
}

#[test]
fn the_atomic_switch_off_keeps_todays_flow_action_lists() {
    // Byte-for-byte guard for an experimental feature: with the switch off
    // (the shipped default) Flow must still park each word and commit it from
    // the batch, exactly as it did before the switch existed. The expected
    // values are the ones captured from the build before this round.
    for (keys, want) in [
        ("tie", vec!["t", "ti", "tie"]),
        ("tiee", vec!["t", "ti", "tie", "tiê"]),
        (
            "tieengs",
            vec!["t", "ti", "tie", "tiê", "tiên", "tiêng", "tiếng"],
        ),
        ("chaof", vec!["c", "ch", "cha", "chao", "chào"]),
    ] {
        let mut e = engine(Mode::Flow, Config::default());
        e.set_uinput_available(true);
        e.set_client(Some("gtk4-im:test".into()));
        e.set_capabilities(0);
        for (i, c) in keys.chars().enumerate() {
            let actions = e.process_char(c);
            assert!(actions.is_empty(), "{keys} {c}: {actions:?}");
            let park = e
                .per_key_park
                .as_ref()
                .map(|(_, t)| t.clone())
                .expect("the batch parks");
            assert_eq!(park, want[i], "{keys} after {c}");
            assert_eq!(e.tail, want[i], "{keys} tail after {c}");
        }
    }
    let mut e = engine(Mode::Flow, Config::default());
    e.set_uinput_available(true);
    let _ = type_str(&mut e, "push");
    let _ = flush_per_key(&mut e);
    let actions = e.backspace().unwrap_or_default();
    assert_eq!(actions, vec![Action::Forward], "the key is forwarded");
    assert_eq!(e.tail, "pus");
}

#[test]
fn the_atomic_route_needs_a_real_report() {
    // The X11 opt-in lets a protocol delete out without a report; the server
    // would turn that delete into injected key presses, which is the route the
    // switch exists to avoid. No report means the per-key route.
    let mut e = engine(
        Mode::Flow,
        Config {
            mode: Mode::Flow.into(),
            experimental_features: true,
            flow_atomic_rewrite: true,
            x11_delete_without_report: true,
            ..Config::default()
        },
    );
    e.set_uinput_available(true);
    e.set_client(Some("x11:some-app".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    let _ = type_str(&mut e, "tie");
    let actions = e.process_char('e');
    assert!(
        !actions.iter().any(|a| matches!(a, Action::DeleteBefore(_))),
        "no report, so no protocol route: {actions:?}"
    );
}

#[test]
fn the_atomic_route_refuses_a_client_that_swallowed_a_protocol_delete() {
    // `các cậu` came out `cauậu` in Chrome: the protocol delete was dropped,
    // the commit landed over the un-erased word. A client with that verdict
    // keeps the per-key route.
    let mut e = engine(
        Mode::Flow,
        Config {
            mode: Mode::Flow.into(),
            experimental_features: true,
            flow_atomic_rewrite: true,
            ..Config::default()
        },
    );
    e.set_uinput_available(true);
    let _ = type_str(&mut e, "tie");
    let seen = e.tail.clone();
    let _ = e.set_surrounding(seen.clone(), seen.chars().count() as u32);
    e.note_delete_verdict(true);
    let actions = e.process_char('e');
    assert!(
        !actions.iter().any(|a| matches!(a, Action::DeleteBefore(_))),
        "a dropped-delete client must not take the protocol route: {actions:?}"
    );
}

#[test]
fn the_atomic_route_never_touches_a_chrome_page() {
    // The owner's log: `các cậu` came out `cauậu` in a Chrome page, where the
    // report describes the browser's own widget instead of the page. The
    // protocol delete never reaches that widget, so the atomic route must
    // refuse and the word stays on the per-key route.
    let mut e = engine(
        Mode::Flow,
        Config {
            mode: Mode::Flow.into(),
            experimental_features: true,
            flow_atomic_rewrite: true,
            ..Config::default()
        },
    );
    e.set_uinput_available(true);
    e.set_client(Some("gnome-shell:gnome-shell".into()));
    e.set_app_name(Some("wayland:google-chrome".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    let mut actions = Vec::new();
    for c in "caauj".chars() {
        actions.extend(e.process_char(c));
        // The browser reports its search box: nothing of our word in it.
        let _ = e.set_surrounding("search".to_string(), 6);
    }
    assert!(
        !actions.iter().any(|a| matches!(a, Action::DeleteBefore(_))),
        "no protocol delete in a Chrome page: {actions:?}"
    );
}

/// Gõ một chuỗi trong Flow hai cách (không flush / flush sau mỗi phím) và trả
/// về chữ app nhận được — cùng phím phải ra cùng chữ.
fn flow_two_ways(keys: &str) -> (String, String) {
    let mut out = Vec::new();
    for flush in [false, true] {
        let mut e = per_key_engine(Mode::Flow);
        let mut buf: Vec<char> = Vec::new();
        fn apply(buf: &mut Vec<char>, actions: &[Action]) {
            for a in actions {
                match a {
                    Action::DeleteBefore(n) | Action::InjectBackspaces(n) => {
                        buf.truncate(buf.len().saturating_sub(*n as usize))
                    }
                    Action::Commit(t) | Action::CommitNow(t) => buf.extend(t.chars()),
                    _ => {}
                }
            }
        }
        for c in keys.chars() {
            let actions = e.process_char(c);
            apply(&mut buf, &actions);
            e.set_surrounding(buf.iter().collect(), buf.len() as u32);
            if flush {
                let actions = flush_per_key(&mut e);
                apply(&mut buf, &actions);
                e.set_surrounding(buf.iter().collect(), buf.len() as u32);
            }
        }
        let actions = e.process_char(' ');
        apply(&mut buf, &actions);
        let actions = flush_per_key(&mut e);
        apply(&mut buf, &actions);
        out.push(buf.iter().collect::<String>());
    }
    (out[0].clone(), out[1].clone())
}

#[test]
fn a_doubled_key_word_ends_the_same_whatever_the_batch_did() {
    // Owner's runs: the same keys gave `cạu`/`cậu` and `tiệng`/`tiếng`
    // depending on whether the per-key batch had flushed. A doubled key must
    // also not be rewritten at the word end — that rewrite's injected deletes
    // vanish while the terminator is held (`câujaaujj`).
    for (keys, want) in [
        ("cauj", "cạu "),
        ("caaujj", "câuj "),
        ("pussh", "push "),
        ("nexxt", "next "),
        ("tieengsj", "tiệng "),
    ] {
        let (no_flush, flushed) = flow_two_ways(keys);
        assert_eq!(no_flush, want, "{keys}: no flush");
        assert_eq!(flushed, want, "{keys}: flushed batch");
    }
}
#[test]
fn the_delete_count_follows_the_client_not_our_flushed_commit() {
    // Owner's log: typing "hiện" in Flow left "hện" on screen. The engine
    // flushed the parked character and took the rewrite in the same dispatch,
    // so it counted two deletes from a screen that already held that
    // character, while the client still showed the shorter text: the deletes
    // ate `ie` instead of `e`.
    let mut e = engine(
        Mode::Flow,
        Config {
            mode: Mode::Flow.into(),
            experimental_features: true,
            flow_atomic_rewrite: true,
            ..Config::default()
        },
    );
    e.set_uinput_available(true);
    let _ = type_str(&mut e, "hi");
    e.set_surrounding("hi".to_string(), 2);
    let _ = e.process_char('e');
    let flushed = flush_per_key(&mut e);
    assert!(
        flushed.iter().any(|a| matches!(a, Action::CommitNow(_))),
        "the parked character goes out on its own: {flushed:?}"
    );
    // The client has not applied it: `hie` is what it shows.
    let actions = e.process_char('e');
    let mut buf: Vec<char> = "hi".chars().collect();
    for action in &actions {
        match action {
            Action::DeleteBefore(n) | Action::InjectBackspaces(n) => {
                buf.truncate(buf.len().saturating_sub(*n as usize))
            }
            Action::Commit(t) | Action::CommitNow(t) => buf.extend(t.chars()),
            _ => {}
        }
    }
    assert!(
        "hiê".starts_with(&buf.iter().collect::<String>()),
        "the client keeps what it had: {actions:?}"
    );
}

/// Gõ `keys`, flush cụm phím đúng một lần ngay sau ký tự thứ `at`. Chữ mà
/// lần flush đó gửi đi chỉ tới app SAU phím kế tiếp — đúng nhịp thật, và đúng
/// chỗ engine tưởng app đã có ký tự vừa gửi.
fn flow_flush_at(keys: &str, at: usize) -> String {
    let mut e = per_key_engine(Mode::Flow);
    let mut buf: Vec<char> = Vec::new();
    let mut late: Vec<Action> = Vec::new();
    fn apply(buf: &mut Vec<char>, actions: &[Action]) {
        for a in actions {
            match a {
                Action::DeleteBefore(n) | Action::InjectBackspaces(n) => {
                    buf.truncate(buf.len().saturating_sub(*n as usize))
                }
                Action::Commit(t) | Action::CommitNow(t) => buf.extend(t.chars()),
                _ => {}
            }
        }
    }
    for (i, c) in keys.chars().enumerate() {
        if i > 0 && !late.is_empty() {
            apply(&mut buf, &late);
            late.clear();
            e.set_surrounding(buf.iter().collect(), buf.len() as u32);
        }
        let actions = e.process_char(c);
        apply(&mut buf, &actions);
        e.set_surrounding(buf.iter().collect(), buf.len() as u32);
        if i == at {
            late = flush_per_key(&mut e);
        }
    }
    let actions = e.process_char(' ');
    apply(&mut buf, &actions);
    apply(&mut buf, &late);
    let actions = flush_per_key(&mut e);
    apply(&mut buf, &actions);
    buf.iter().collect()
}

#[test]
fn every_flushed_word_lands_the_same_text_as_an_unflushed_one() {
    // The owner's point: "hiện" was one case, other words may break the same
    // way. Each word is typed clean, then again with the batch flushed after
    // every possible key — all runs must give the same string.
    let words = [
        "hieenj",
        "tieengs",
        "vieetj",
        "tooi",
        "yeue",
        "cowm",
        "cacs",
        "cauj",
        "khoong",
        "dduwowngf",
        "phoos",
        "ngoif",
        "chaof",
        "ngoaif",
        "nguoif",
        "hieeur",
        "khuyur",
        "quas",
        "quyeenr",
        "giaais",
        "gif",
        "ddaay",
        "ddoongf",
        "yeeru",
        "anh",
        "emf",
        "hoaf",
        "hoafng",
        "huowng",
        "tuowir",
        "mawtj",
        "phis",
        "sachs",
        "thuyeenf",
        "nghieemj",
        "chuyeenj",
        "hieenj",
        "hieentj",
        "hieensj",
        "ddepj",
        "xinhs",
    ];
    let mut bad = Vec::new();
    for keys in words {
        let (clean, _) = flow_two_ways(keys);
        for at in 0..keys.chars().count().saturating_sub(1) {
            let flushed = flow_flush_at(keys, at);
            if clean != flushed {
                bad.push((keys, at, clean.clone(), flushed));
            }
        }
    }
    assert!(bad.is_empty(), "{} chỗ lệch: {bad:#?}", bad.len());
}

/// Gõ `keys` trong Flow khi app áp dụng chữ của engine chậm `lag` phím — đúng
/// nhịp thật (`tail="hiê"` trong khi app mới có `hi`). Trả về chữ app nhận.
fn flow_typed_lagging_by(keys: &str, lag: usize) -> String {
    let mut e = per_key_engine(Mode::Flow);
    e.set_transport_types_text(true);
    let mut buf: Vec<char> = Vec::new();
    fn apply(buf: &mut Vec<char>, actions: &[Action]) {
        for a in actions {
            match a {
                Action::DeleteBefore(n) | Action::InjectBackspaces(n) => {
                    buf.truncate(buf.len().saturating_sub(*n as usize))
                }
                Action::Commit(t) | Action::CommitNow(t) => buf.extend(t.chars()),
                _ => {}
            }
        }
    }
    let mut queued: Vec<Vec<Action>> = Vec::new();
    for c in keys.chars() {
        queued.push(Vec::new());
        while queued.len() > lag {
            let oldest = queued.remove(0);
            apply(&mut buf, &oldest);
        }
        e.set_surrounding(buf.iter().collect(), buf.len() as u32);
        let mut actions = e.process_char(c);
        actions.extend(flush_per_key(&mut e));
        if let Some(q) = queued.last_mut() {
            q.extend(actions);
        }
    }
    for q in queued {
        apply(&mut buf, &q);
    }
    let actions = e.process_char(' ');
    apply(&mut buf, &actions);
    let actions = flush_per_key(&mut e);
    apply(&mut buf, &actions);
    buf.iter().collect()
}

#[test]
fn a_lagging_app_never_gets_duplicated_text() {
    // Owner's report: Flow duplicated letters long before the atomic switch
    // existed (`hiêên`). The engine's own model is fine; an app that applies
    // our writes one or two keys late makes the per-key batch re-send text it
    // already sent. The keys are the same, so the text must be too.
    for lag in 1..=2 {
        for keys in [
            "hieenj",
            "tieengs",
            "dduwowngf",
            "nguoif",
            "chaof",
            "quas",
            "giaais",
            "hieeur",
            "tuowir",
            "nghieemj",
        ] {
            let want = flow_two_ways(keys).0;
            let got = flow_typed_lagging_by(keys, lag);
            assert_eq!(got, want, "{keys} with the app {lag} keys behind");
        }
    }
}

#[test]
fn an_atomic_rewrite_never_counts_deletes_from_an_unlanded_flush() {
    // Owner's log 12:30:31, `flow_atomic_rewrite` on, typing `các`: the tick
    // flushed the parked `c` and the rewrite that followed in the same
    // dispatch counted its 2 deletes from `cac`, while both reports the
    // application sent afterwards said it still held `ca`. The flushed `c`
    // never landed, the screen kept `ác`, and the terminator re-typed it —
    // `xin chào ácác`. A commit and a protocol delete are two channels: with
    // one of our own commits still on its way, the delete must wait.
    let mut e = engine(
        Mode::Flow,
        Config {
            mode: Mode::Flow.into(),
            experimental_features: true,
            flow_atomic_rewrite: true,
            ..Config::default()
        },
    );
    e.set_uinput_available(true);
    let _ = type_str(&mut e, "ca");
    // Keys arrive with gaps in real typing, so `ca` flushes and lands before
    // the next one: the report below describes the word the app then shows.
    let _ = flush_per_key(&mut e);
    let _ = e.set_surrounding("xin chào ca".to_string(), 11);
    let _ = e.process_char('c');
    // The tick flushes the parked `c`: one of our commits is now in flight and
    // no report has landed since.
    let flushed = flush_per_key(&mut e);
    assert!(
        flushed.iter().any(|a| matches!(a, Action::CommitNow(_))),
        "the tick must flush the batch: {flushed:?}"
    );
    let actions = e.process_char('s');
    assert!(
        !actions.iter().any(|a| matches!(a, Action::DeleteBefore(_))),
        "no protocol delete while our own commit is on its way: {actions:?}"
    );
    // The deletes go through the ordered transport instead.
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::InjectBackspaces(2))),
        "the per-key route takes the rewrite: {actions:?}"
    );
}

/// The owner's Facebook session (`Xinn chào cácác bạn nhé`): the tone
/// rewrite's injected deletes were dropped while its commit landed, the
/// client's report still showed the unmarked word `cac`, and the space's
/// coalesce matched only the word's last letter — the base became `c`, the
/// insert `ác `, and the tail the screen already had was typed a second time.
#[test]
fn a_lagging_report_never_replays_the_word() {
    let mut e = Engine::new(Method::Telex, Mode::Flow);
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    e.set_surrounding(String::new(), 0);
    let mut app = String::new();
    for c in "cac".chars() {
        let actions = e.process_char(c);
        for a in &actions {
            match a {
                Action::Commit(t) | Action::CommitNow(t) => app.push_str(t),
                Action::Forward => app.push(c),
                _ => {}
            }
        }
        e.set_surrounding(app.clone(), app.chars().count() as u32);
    }
    assert_eq!(app, "cac");
    // The tone key rewrites the word; the client drops the injected deletes
    // but applies the commit, and its report has not caught up.
    let actions = e.process_char('s');
    for a in &actions {
        if let Action::Commit(t) | Action::CommitNow(t) = a {
            app.push_str(t);
        }
    }
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::DeleteBefore(_) | Action::InjectBackspaces(_))),
        "the rewrite asks for deletes: {actions:?}"
    );
    assert_eq!(app, "cacác", "the deletes were dropped, the commit landed");
    e.set_surrounding("cac".into(), 3); // lagging report
    std::thread::sleep(Duration::from_millis(600)); // past the in-flight window
    let actions = e.process_char(' ');
    assert!(
        !actions.iter().any(|a| matches!(
            a,
            Action::Commit(t) | Action::CommitNow(t) if t.chars().count() > 1
        )),
        "the space must not re-type the word's tail: {actions:?}"
    );
}

/// A report that shows less of our word than we believe, while one of our own
/// flushes is recent, is the client describing the screen from before that
/// flush — never the base for a rewrite.
#[test]
fn a_report_behind_our_flush_is_no_base() {
    let mut e = Engine::new(Method::Telex, Mode::Flow);
    assert!(
        !e.report_trails_our_flush(1, 4),
        "no flush, nothing to trail"
    );
    e.in_flight_batch = Some((Instant::now(), "ác".into()));
    assert!(
        e.report_trails_our_flush(1, 4),
        "the report shows one letter where we believe four"
    );
    assert!(
        !e.report_trails_our_flush(4, 4),
        "a report that caught up is the truth"
    );
    e.in_flight_batch = Some((Instant::now() - Duration::from_millis(4_000), "ác".into()));
    assert!(
        !e.report_trails_our_flush(1, 4),
        "too old to prove anything: the client's own edit must win"
    );
}

/// A by-hand tool, not a test: type an English corpus in every mode with the
/// experimental switches on and off, and print what came out.
///
/// Ten of the 51 words come out as Vietnamese words: `lesson` -> `leson`,
/// `test` -> `tét`, `rest` -> `rét`, `best` -> `bét`, `cast` -> `cát`,
/// `cost` -> `cót`, `dust` -> `dút`, `gist` -> `gít`, `host` -> `hót`,
/// `session` -> `sesion`. That is the owner's ruling (03/12): the composed
/// form is a legal Vietnamese word (`té`, `cát`, `hót`), so the mark stands
/// and the word stays composed — do not "fix" these and do not quote them as
/// defects. `should_auto_restore` exempts a word with an undone mark for the
/// same reason.
#[test]
#[ignore = "a corpus printer, not a test"]
fn print_the_english_corpus() {
    let words = [
        "version",
        "section",
        "person",
        "reason",
        "season",
        "lesson",
        "sensor",
        "cursor",
        "custom",
        "sister",
        "master",
        "monster",
        "session",
        "service",
        "server",
        "search",
        "select",
        "source",
        "system",
        "signal",
        "screen",
        "script",
        "scroll",
        "status",
        "string",
        "struct",
        "syntax",
        "simple",
        "test",
        "rest",
        "best",
        "next",
        "text",
        "sort",
        "soft",
        "cart",
        "cast",
        "cost",
        "dust",
        "fast",
        "gist",
        "host",
        "just",
        "sport",
        "start",
        "store",
        "strong",
        "first",
        "user",
        "users",
        "christmas",
    ];
    for mode in [
        Mode::Preedit,
        Mode::Surrounding,
        Mode::Flow,
        Mode::ForwardBackspace,
    ] {
        for keep in [false, true] {
            let mut bad = Vec::new();
            for w in words {
                let keys = format!("{w} ");
                let mut e = engine(
                    mode,
                    Config {
                        mode: mode.into(),
                        experimental_features: keep,
                        ..Config::default()
                    },
                );
                let got = type_replay(&mut e, &keys);
                if got != keys {
                    bad.push(format!("{w} -> {got:?}"));
                }
            }
            eprintln!(
                "{mode:?} keep={keep}: {} / {} wrong",
                bad.len(),
                words.len()
            );
            for b in bad {
                eprintln!("   {b}");
            }
        }
    }
}

#[test]
fn a_tone_on_the_u_before_an_open_vowel_restores_the_english_word() {
    // `cursor`: c u r s o r left `củo` — the mark sits on the `u` before an `o`,
    // and bamboo's prefix verdict called that extendable, so the raw restore
    // never ran. Vietnamese writes `uô`/`uơ`/`uê` with the tone on the second
    // vowel, so this shape is not a word and cannot become one. Flow keeps the
    // raw keys in the application, so only the rewrite modes were wrong.
    let words = ["cursor", "user", "users"];
    for mode in [Mode::Preedit, Mode::Surrounding, Mode::ForwardBackspace] {
        for w in words {
            let keys = format!("{w} ");
            let mut e = engine(mode, Config::default());
            assert_eq!(type_replay(&mut e, &keys), keys, "{w} {mode:?}");
        }
        // A legal word of the same letters still composes: `mùa`, `của`, `túi`.
        for (keys, want) in [("muaf ", "mùa "), ("cuar ", "của "), ("tuis ", "túi ")] {
            let mut e = engine(mode, Config::default());
            assert_eq!(type_replay(&mut e, keys), want, "{keys} {mode:?}");
        }
    }
}

/// Feed `keys` into a fresh engine of the same mode/config and return the
/// display, so a state can be compared with the composition its raw keys
/// describe.
fn compose_only(mode: Mode, config: &Config, keys: &str) -> String {
    let mut e = engine(mode, config.clone());
    for c in keys.chars() {
        let _ = e.process_char(c);
    }
    e.wrapper.output()
}

/// A by-hand tool: after every key, what the screen shows must equal the
/// composition the raw keys describe. A state that drifts from its own raw
/// keys is where a later Backspace or tone key turns into garbage. Measured
/// 03/12: no drift on 30 scripts in any mode, with the keep switch on or off
/// — so the composition state is sound and a Backspace surprise is a
/// screen-model decision, not a lost state.
///
///   cargo test --lib print_composition_state_drift -- --ignored --nocapture
#[test]
#[ignore = "a self-consistency printer, not a gate"]
fn print_composition_state_drift() {
    let scripts = [
        "ues", "uesr", "uers", "raww", "raw", "as", "ass", "of", "off", "us", "use", "uer", "uers",
        "tieengs", "vieejt", "dduowngf", "nguowif", "aas", "aaw", "uow", "uoww", "uo", "qu", "gi",
        "gia", "nghieem", "khuyu", "uyeer", "dead", "deaf", "fea", "sear", "sure", "suers",
    ];
    for mode in [
        Mode::Preedit,
        Mode::Surrounding,
        Mode::Flow,
        Mode::ForwardBackspace,
    ] {
        {
            let config = Config {
                experimental_features: true,
                ..Config::default()
            };
            for script in scripts {
                let mut e = engine(mode, config.clone());
                let mut raw = String::new();
                for c in script.chars() {
                    let _ = e.process_char(c);
                    raw.push(c);
                    let shown = e.wrapper.output();
                    let composed = compose_only(mode, &config, &raw);
                    if shown != composed {
                        eprintln!(
                            "{mode:?} {script:?} after {raw:?}: shown {shown:?} vs recompose {composed:?}"
                        );
                    }
                }
            }
        }
    }
}

/// What each Backspace model does to the same key sequence. `ues` is the
/// owner's case: the word shows `úe`, and the four models answer differently
/// — two undo the tone key that just ran, two delete the last visible letter.
#[test]
#[ignore = "a backspace model printer, not a gate"]
fn print_backspace_models() {
    use crate::config::BackspaceToneConfig as Bs;
    let models = [
        ("unikey_walk", Bs::UnikeyWalk),
        ("tone_first", Bs::ToneFirst),
        ("wholechar", Bs::WholeChar),
        ("wholechar_restore", Bs::WholeCharRestore),
    ];
    for (name, bs) in models {
        for mode in [Mode::Surrounding, Mode::Flow, Mode::ForwardBackspace] {
            for keys in [
                "ues\u{8}",
                "tieengs\u{8}",
                "vieejt\u{8}",
                "dduowngf\u{8}",
                "ass\u{8}",
                "cuar\u{8}",
            ] {
                let config = Config {
                    backspace_tone: bs,
                    ..Config::default()
                };
                let (text, oor) = type_replay_backspaces(&mut engine(mode, config), keys);
                eprintln!("{name:18} {mode:?} {keys:22} -> {text:?} oor={oor}");
            }
        }
    }
}

/// One sweep over the display modes and the experimental switches, asserting
/// the invariants below (about a second, so it is a gate).
///
/// 1. agreement — the four modes land the same text for the same keys,
/// 2. drift — what the screen shows equals the composition of its own raw
///    keys after every key,
/// 3. no invented characters — the word never holds more characters than the
///    keys typed into it,
/// 4. switch quiet — `keep_repeats_raw` and `experimental_features` change
///    nothing for typing that is not a held key,
/// 5. no out-of-range delete — a Backspace never asks for more characters
///    than the field holds.
#[test]
fn every_switch_state_keeps_the_modes_in_agreement_and_the_state_sound() {
    let scripts = [
        "xin chaof",
        "tieengs vieejt",
        "dduowngf phoos",
        "cacs banj",
        "nguowif dungf",
        "raww",
        "raw",
        "aw",
        "aww",
        "uww",
        "tieeng",
        "vieejt",
        "muwowif",
        "thuowng",
        "quar",
        "quas",
        "gia",
        "gias",
        "nghieem",
        "khuyu",
        "uyeer",
        "hoaf",
        "hoa",
        "version",
        "push",
        "isnt",
        "doesnt",
        "hasnt",
        "cursor",
        "users",
        "lesson",
        "tungfg",
        "isq",
        "saalt",
        "cauj",
        "caaujj",
        "pussh",
        "nexxt",
        "aaaa",
        "ooo",
        "khong ong",
        "moojt hai ba",
        "11234",
        "hahi",
        "ddc",
        "ddc nhe",
    ];
    let modes = [
        Mode::Preedit,
        Mode::Surrounding,
        Mode::Flow,
        Mode::ForwardBackspace,
    ];
    let states: [(&str, Config); 4] = [
        ("default", Config::default()),
        (
            "experiments",
            Config {
                experimental_features: true,
                keep_repeats_raw: true,
                ..Config::default()
            },
        ),
        (
            "keep off, gate on",
            Config {
                experimental_features: true,
                keep_repeats_raw: false,
                ..Config::default()
            },
        ),
        (
            "wholechar restore",
            Config {
                backspace_tone: crate::config::BackspaceToneConfig::WholeCharRestore,
                ..Config::default()
            },
        ),
    ];
    let mut fails: Vec<String> = Vec::new();
    // Typing that is not a held key and never presses Backspace must land the
    // same text whatever the switches say: the switches are opt-in and change
    // behaviour, not the words.
    let mut by_state: std::collections::BTreeMap<(usize, &str), String> =
        std::collections::BTreeMap::new();
    for (name, config) in &states {
        for script in scripts {
            let keys = format!("{script} ");
            // 1. the modes must agree
            let mut texts = Vec::new();
            for (i, mode) in modes.iter().enumerate() {
                let mut e = engine(*mode, config.clone());
                let text = type_replay(&mut e, &keys);
                if let Some(before) = by_state.get(&(i, script)) {
                    if before != &text {
                        fails.push(format!(
                            "SWITCH {script:?} in {mode:?}: {before:?} with one state, {text:?} with {name}"
                        ));
                    }
                } else {
                    by_state.insert((i, script), text.clone());
                }
                texts.push(text);
            }
            if texts.windows(2).any(|w| w[0] != w[1]) {
                fails.push(format!("AGREE {name} {script:?}: {texts:?}"));
            }
            // 2/3. state and length, key by key
            let mut e = engine(Mode::Preedit, config.clone());
            let mut raw = String::new();
            for c in script.chars() {
                let _ = e.process_char(c);
                raw.push(c);
                let shown = e.wrapper.output();
                let composed = compose_only(Mode::Preedit, config, &raw);
                if shown != composed {
                    fails.push(format!(
                        "DRIFT {name} {script:?} after {raw:?}: {shown:?} vs {composed:?}"
                    ));
                }
                if shown.chars().count() > raw.chars().count() + 1 {
                    fails.push(format!("LENGTH {name} {script:?} after {raw:?}: {shown:?}"));
                }
            }
            // 5. no delete reaches past the field
            let (_, oor) = type_replay_backspaces(
                &mut engine(Mode::Surrounding, config.clone()),
                &format!("{script}\u{8}\u{8}"),
            );
            if oor {
                fails.push(format!("OOR {name} {script:?}"));
            }
        }
    }
    assert!(
        fails.is_empty(),
        "{} of {} scripts x 4 states broke an invariant:\n{}",
        fails.len(),
        scripts.len(),
        fails.join("\n")
    );
}

/// Type `keys` the way a GTK client shows it: a `Commit` lands in the field,
/// an `UpdatePreedit` replaces the inline preedit at the caret, `HidePreedit`
/// drops it, and a forwarded key appends its own character. The final answer
/// is what the field holds, committed text plus whatever preedit is left —
/// which is what the user reads on screen and what `type_replay` got wrong for
/// the preedit mode (it ignored `UpdatePreedit` and counted the raw keys).
fn type_field(mode: Mode, config: Config, keys: &str) -> String {
    let mut e = engine(mode, config);
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    let mut committed: Vec<char> = Vec::new();
    let mut preedit = String::new();
    for c in keys.chars() {
        let actions = e.process_char(c);
        let forwarded = actions.contains(&Action::Forward);
        for a in &actions {
            match a {
                Action::DeleteBefore(n) | Action::ForwardBackspaces(n) => {
                    committed.truncate(committed.len().saturating_sub(*n as usize))
                }
                Action::DeleteSurrounding { offset, n } => {
                    let start = (committed.len() as i64 + *offset as i64).max(0) as usize;
                    let end = (start + *n as usize).min(committed.len());
                    committed.drain(start..end);
                }
                Action::Commit(t) | Action::CommitNow(t) => {
                    committed.extend(t.chars());
                    preedit.clear();
                }
                Action::UpdatePreedit { text, .. } => preedit = text.clone(),
                Action::HidePreedit => preedit.clear(),
                _ => {}
            }
        }
        if forwarded {
            committed.push(c);
            preedit.clear();
        }
        let mut report: String = committed.iter().collect();
        report.push_str(&preedit);
        let len = report.chars().count() as u32;
        e.set_surrounding(report, len);
    }
    let mut out: String = committed.iter().collect();
    out.push_str(&preedit);
    out
}

/// Every mode must land the word the user reads, measured the way a client
/// shows it: committed text plus the inline preedit, with the preedit updated
/// by `UpdatePreedit` and cleared by `HidePreedit`/`Commit`. `type_replay`
/// ignored `UpdatePreedit` and counted the raw keys instead, so a preedit test
/// could pass while the screen showed something else.
#[test]
fn every_mode_lands_the_word_the_user_reads() {
    let owner = Config {
        experimental_features: true,
        keep_repeats_raw: true,
        auto_correct: true,
        modern_tone_style: true,
        backspace_tone: crate::config::BackspaceToneConfig::WholeCharRestore,
        echo_apply_grace_ms: 20,
        flow_per_key_delay_ms: 15,
        flow_atomic_rewrite: true,
        ..Config::default()
    };
    let rows = [
        ("tieengs ", "tiếng "),
        ("xin chaof ", "xin chào "),
        ("vieejt ", "việt "),
        ("dduowngf ", "đường "),
        ("cacs ", "các "),
        ("banj ", "bạn "),
        ("nguowif ", "người "),
        ("version ", "version "),
        ("push ", "push "),
        ("raww ", "raw "),
        ("muaf ", "mùa "),
        ("cuar ", "của "),
        ("tuis ", "túi "),
    ];
    for mode in [
        Mode::Preedit,
        Mode::Surrounding,
        Mode::Flow,
        Mode::ForwardBackspace,
    ] {
        for (keys, want) in rows {
            assert_eq!(
                type_field(mode, Config::default(), keys),
                want,
                "{keys} {mode:?}"
            );
            assert_eq!(
                type_field(mode, owner.clone(), keys),
                want,
                "{keys} {mode:?} with the owner's switches"
            );
        }
    }
}

#[test]
fn zz_scratch_toggle() {
    let on = Config {
        experimental_features: true,
        keep_repeats_raw: true,
        ..Config::default()
    };
    let off = Config {
        experimental_features: false,
        keep_repeats_raw: true,
        ..Config::default()
    };
    for mode in [Mode::Preedit, Mode::Surrounding, Mode::Flow] {
        // Toggle between words: on -> off -> on.
        let mut e = engine(mode, on.clone());
        let a = type_replay(&mut e, "chaof ");
        e.apply_config(&Config {
            mode: mode.into(),
            ..off.clone()
        });
        let b = type_replay(&mut e, "chaof ");
        e.apply_config(&Config {
            mode: mode.into(),
            ..on.clone()
        });
        let c = type_replay(&mut e, "chaof ");
        // Toggle mid-word.
        let mut e2 = engine(mode, on.clone());
        for ch in "chao".chars() {
            let _ = e2.process_char(ch);
        }
        e2.apply_config(&Config {
            mode: mode.into(),
            ..off.clone()
        });
        let d = type_replay(&mut e2, "f ");
        eprintln!("{mode:?} on={a:?} off={b:?} on_again={c:?} midword={d:?}");
    }
}

/// The tone-key session after a hold: the letters on screen and the wrapper's
/// own view must be the same text. A tone key used to rewrite the held word
/// (`tooo` + `s` showed `tóo`) while the wrapper kept reporting the raw trail,
/// so the next key composed from something the user could not see.
fn hold_then_tone(mode: Mode, switch: bool) -> (String, String) {
    let mut cfg = hold_config();
    cfg.keep_repeats_raw = switch;
    let mut e = engine(mode, cfg);
    e.set_uinput_available(true);
    let mut buf = String::new();
    let mut injected = 0;
    e.note_key_released();
    std::thread::sleep(std::time::Duration::from_millis(60));
    for c in ['t', 'o'] {
        let actions = e.process_char(c);
        apply_to_field(&mut buf, &mut injected, actions, Some(c));
        let flushed = flush_per_key(&mut e);
        apply_to_field(&mut buf, &mut injected, flushed, None);
    }
    for _ in 0..2 {
        std::thread::sleep(std::time::Duration::from_millis(30));
        let actions = e.process_char('o');
        apply_to_field(&mut buf, &mut injected, actions, Some('o'));
        let flushed = flush_per_key(&mut e);
        apply_to_field(&mut buf, &mut injected, flushed, None);
    }
    e.note_key_released();
    let actions = e.process_char('s');
    apply_to_field(&mut buf, &mut injected, actions, Some('s'));
    let flushed = flush_per_key(&mut e);
    apply_to_field(&mut buf, &mut injected, flushed, None);
    (buf, e.wrapper.output())
}

#[test]
fn keep_repeats_raw_a_tone_key_after_a_hold_leaves_no_gap_with_the_screen() {
    for mode in [
        Mode::Preedit,
        Mode::Surrounding,
        Mode::Flow,
        Mode::ForwardBackspace,
    ] {
        let (screen, engine_sees) = hold_then_tone(mode, true);
        assert_eq!(
            (screen.as_str(), engine_sees.as_str()),
            ("tóo", "tóo"),
            "{mode:?}: the tone on a held word must land for both sides"
        );
    }
}

#[test]
fn keep_repeats_raw_off_still_applies_the_tone_after_a_hold() {
    // The switch must never change the off path: the same session with it off
    // keeps the pair it always gave.
    for mode in [
        Mode::Preedit,
        Mode::Surrounding,
        Mode::Flow,
        Mode::ForwardBackspace,
    ] {
        let (screen, engine_sees) = hold_then_tone(mode, false);
        assert_eq!(
            (screen.as_str(), engine_sees.as_str()),
            ("tóo", "tóo"),
            "{mode:?}: off keeps the tone and the raw pairing"
        );
    }
}

#[test]
fn an_emptied_word_does_not_poison_the_next_one() {
    // The owner's report: typing `left` sometimes left `lèt` on screen, and a
    // space "fixed" it. The log showed `buf end ... word="lèt" raw="left"
    // undo=1 restore=0`: an earlier word had undone a mark (`<undo>`), the
    // user deleted the whole word with Backspaces, and the undo flag stayed
    // set with the composition still live — so the next word's restore was
    // exempted and its keys never came back.
    for mode in [
        Mode::Preedit,
        Mode::Surrounding,
        Mode::Flow,
        Mode::ForwardBackspace,
    ] {
        for tone in [
            crate::config::BackspaceToneConfig::WholeCharRestore,
            crate::config::BackspaceToneConfig::WholeChar,
            crate::config::BackspaceToneConfig::ToneFirst,
            crate::config::BackspaceToneConfig::UnikeyWalk,
        ] {
            let mut e = engine(
                mode,
                Config {
                    mode: mode.into(),
                    backspace_tone: tone,
                    ..Config::default()
                },
            );
            let (screen, _) = type_replay_backspaces(&mut e, "leff\u{8}\u{8}\u{8}\u{8}left ");
            assert_eq!(screen, "left ", "{mode:?} {tone:?}");
            assert!(
                !e.wrapper.undo_in_word(),
                "{mode:?} {tone:?}: the flag of a word that no longer exists"
            );
        }
    }
}

#[test]
fn the_six_backspace_choices_differ_where_they_should() {
    use crate::config::BackspaceToneConfig as B;
    // One row per visible choice (`BACKSPACE_TONE_CHOICES`): the model and the
    // tone-key flag behind it, then what each script leaves on screen. Every
    // pair of rows differs in at least one column, so no two entries are the
    // same feature twice.
    let scripts = [
        "haj\u{8}",         // hạ + Backspace
        "hasf\u{8}",        // hạ then s (mark cycled) + Backspace
        "tieengs\u{8}",     // tiếng + Backspace
        "chaoff\u{8}",      // chào, f undoes the mark, Backspace
        "vieejt\u{8}\u{8}", // việt + two Backspaces
        "too\u{8}",         // too + Backspace
        "haj\u{8}\u{8}",    // hạ + two Backspaces
    ];
    let choices = [
        (
            "Gỡ dấu trước",
            B::ToneFirst,
            true,
            ["ha", "ha", "tiêng", "chào", "viê", "to", "h"],
        ),
        (
            "Lùi từng phím",
            B::UnikeyWalk,
            true,
            ["ha", "há", "tiêng", "chào", "viê", "to", "h"],
        ),
        (
            "Xóa từng ký tự",
            B::WholeChar,
            true,
            ["h", "h", "tiến", "chao", "vi", "t", ""],
        ),
        (
            "Xóa & nhả phím",
            B::WholeChar,
            false,
            ["ha", "há", "tiêng", "chao", "viê", "t", "h"],
        ),
        (
            "Xóa & hoàn dấu",
            B::WholeCharRestore,
            true,
            ["h", "h", "tiến", "chào", "vi", "t", ""],
        ),
        (
            "Xóa đầy đủ",
            B::WholeCharRestore,
            false,
            ["ha", "há", "tiêng", "chào", "viê", "t", "h"],
        ),
    ];
    for mode in [
        Mode::Preedit,
        Mode::Surrounding,
        Mode::Flow,
        Mode::ForwardBackspace,
    ] {
        for (name, model, follow, expected) in choices {
            for (script, expected) in scripts.iter().zip(expected) {
                let mut e = engine(
                    mode,
                    Config {
                        mode: mode.into(),
                        backspace_tone: model,
                        backspace_tone_follow_style: follow,
                        ..Config::default()
                    },
                );
                let (screen, _) = type_replay_backspaces(&mut e, &format!("{script} "));
                assert_eq!(screen, format!("{expected} "), "{name} {mode:?} {script:?}");
            }
        }
    }
    // And the rows really are all different: a duplicated pair would mean the
    // row offers the same behaviour twice.
    for i in 0..choices.len() {
        for j in (i + 1)..choices.len() {
            assert_ne!(
                choices[i].3, choices[j].3,
                "{} and {} read the same",
                choices[i].0, choices[j].0
            );
        }
    }
}

#[test]
fn retone_retones_an_uppercase_word() {
    // A Caps Lock word carries uppercase marked vowels; the retoned word
    // must keep the case (`CHÀO` + `s` -> `CHÁO`), and the key over its own
    // mark takes the mark off while keeping the letter (`CHÀO` + `f` ->
    // `CHAOf`), the same shapes the lowercase word shows.
    for (key, want) in [('s', "CHÁO"), ('r', "CHẢO"), ('x', "CHÃO"), ('j', "CHẠO")] {
        let mut e = retone_setup("CHÀO", Mode::Preedit, true, false);
        e.note_caret_click();
        assert_eq!(e.process_char(key), vec![Action::Forward], "{key}");
        let actions = land_key(&mut e, "CHÀO", key);
        assert_eq!(
            actions,
            vec![Action::DeleteBefore(5), Action::Commit(want.into())],
            "{key}: {actions:?}"
        );
    }
    let mut e = retone_setup("CHÀO", Mode::Preedit, true, false);
    e.note_caret_click();
    assert_eq!(e.process_char('f'), vec![Action::Forward]);
    let actions = land_key(&mut e, "CHÀO", 'f');
    assert_eq!(
        actions,
        vec![Action::DeleteBefore(5), Action::Commit("CHAOf".into())],
        "{actions:?}"
    );
}

#[test]
fn retone_reads_a_key_the_app_typed_uppercase() {
    // Caps Lock is how a whole-caps word gets typed, and it uppercases the
    // retone key too: the application reports `CHÀOS`, while the engine
    // parked the lowercase key. The landing proof must read the key either
    // way, or every retone on a caps word silently does nothing.
    let mut e = retone_setup("CHÀO", Mode::Preedit, true, false);
    e.note_caret_click();
    assert_eq!(e.process_char('S'), vec![Action::Forward]);
    let text = "CHÀOS";
    let actions = e.set_surrounding(text.into(), 5);
    assert_eq!(
        actions,
        vec![Action::DeleteBefore(5), Action::Commit("CHÁO".into())],
        "{actions:?}"
    );
    let mut e = retone_setup("CHÀO", Mode::Preedit, true, false);
    e.note_caret_click();
    assert_eq!(e.process_char('Z'), vec![Action::Forward]);
    let actions = e.set_surrounding("CHÀOZ".into(), 5);
    assert_eq!(
        actions,
        vec![Action::DeleteBefore(5), Action::Commit("CHAO".into())],
        "{actions:?}"
    );
}

#[test]
fn a_strip_pick_survives_a_legacy_charset() {
    // VIQR spells every mark with ASCII (`chào` -> "cha`o"), so the screen
    // holds more characters than the Unicode word in flight. The pick's
    // equality guard compared the Unicode length against the screen and
    // refused every marked word: the digit the user pressed to pick fell
    // through and typed itself into the document. The guard must compare
    // the encoded word — the screen model the tail already mirrors.
    let mut e = suggest_engine(Method::Telex, Mode::ForwardBackspace, true);
    e.set_charset(
        crate::config::CharsetConfig::from_key("viqr")
            .unwrap()
            .into(),
    );
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    for c in "vies".chars() {
        e.process_char(c);
    }
    // The strip is open on the in-flight word; its screen text is longer
    // than the Unicode word ("vi'e" vs "víe").
    assert_eq!(e.tail(), "vi'e");
    assert_eq!(e.wrapper.output(), "víe");
    let actions = e.accept_candidate(0);
    assert!(
        !actions.is_empty(),
        "the pick must rewrite, not fall through to the digit: {actions:?}"
    );
}

#[test]
fn retone_consumes_a_key_that_is_not_a_letter() {
    // VNI spells its tone keys with digits and VIQR with punctuation, and
    // none of those is alphabetic, so the landing run stopped short of the
    // key: the delete left the digit on screen and the commit landed after
    // it (`hỏi` + `1` came out `1hói`). The rewrite replaces the word plus
    // the key, whatever character the key is.
    let mut e = retone_setup("hỏi", Mode::Preedit, true, false);
    e.set_method(Method::Vni);
    e.note_caret_click();
    assert_eq!(e.process_char('1'), vec![Action::Forward]);
    let actions = e.set_surrounding("hỏi1".into(), 4);
    assert_eq!(
        actions,
        vec![Action::DeleteBefore(4), Action::Commit("hói".into())],
        "{actions:?}"
    );
    // The remove key is a digit here too (`0`), same shape.
    let mut e = retone_setup("hỏi", Mode::Preedit, true, false);
    e.set_method(Method::Vni);
    e.note_caret_click();
    assert_eq!(e.process_char('0'), vec![Action::Forward]);
    let actions = e.set_surrounding("hỏi0".into(), 4);
    assert_eq!(
        actions,
        vec![Action::DeleteBefore(4), Action::Commit("hoi".into())],
        "{actions:?}"
    );
}

#[test]
fn a_parked_insert_waits_for_its_deletes() {
    // The GNOME Shell overview search never applied the batch's injected
    // Backspaces, and the deadline flushed the insert anyway: `chao` + `f`
    // came out `chaoào` (owner, 12/12). The insert may only leave once its
    // own deletes are accounted for: echoes back, or the stale pass has
    // ruled and the evidence says lost.
    let mut e = engine(
        Mode::Flow,
        Config {
            flow_per_key_delay_ms: 0,
            ..Config::default()
        },
    );
    e.set_client(Some("gtk4-im:test".into()));
    e.set_uinput_available(true);
    for c in "chao".chars() {
        e.process_char(c);
        e.tick();
    }
    let actions = e.process_char('f');
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::InjectBackspaces(2))),
        "the rewrite put two Backspaces on the wire: {actions:?}"
    );
    assert!(e.per_key_park.is_some(), "the insert is parked");
    e.add_injected(2);
    // The deadline is due (0 ms) and the deletes are still on the wire.
    assert_eq!(
        e.take_due_per_key_commit(),
        None,
        "the insert must not overtake its deletes"
    );
    // The echoes come back: the insert goes out, the healthy path unchanged.
    assert!(e.take_injected_echo() && e.take_injected_echo());
    assert_eq!(
        e.take_due_per_key_commit(),
        Some(Action::CommitNow("ào".into()))
    );
}

#[test]
fn a_lost_batch_drops_its_insert_and_keeps_the_typed_word() {
    // Same shape, but the echoes never come back (the overview swallows the
    // keys). The stale pass rules them lost, and the report still holding
    // the typed word proves the deletes never applied: the park is dropped,
    // the tail rolls back to what the user typed, and the word simply stays
    // unmarked instead of turning into `chaoào`.
    let mut e = engine(
        Mode::Flow,
        Config {
            flow_per_key_delay_ms: 0,
            ..Config::default()
        },
    );
    e.set_client(Some("gtk4-im:test".into()));
    e.set_uinput_available(true);
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    // A report before the batch makes the client one that reports, without
    // giving the batch a report of its own.
    e.set_surrounding("xin ".into(), 4);
    for c in "chao".chars() {
        e.process_char(c);
        e.tick();
    }
    let actions = e.process_char('f');
    assert!(e.per_key_park.is_some(), "{actions:?}");
    e.add_injected(2);
    e.per_key_park.as_mut().unwrap().0 = Instant::now() - Duration::from_millis(1);
    // The echoes never come back; the stale pass fires inside the tick.
    e.last_inject = Some(Instant::now() - Duration::from_millis(500));
    let actions = e.tick();
    assert!(
        actions.iter().all(|a| !matches!(a, Action::CommitNow(_))),
        "a lost batch must not deliver its insert: {actions:?}"
    );
    // No report ever came, and this client does report: the deletes went
    // nowhere. The gate drops the park and rolls the tail back.
    let actions = e.tick();
    assert!(actions.is_empty(), "{actions:?}");
    assert!(e.per_key_park.is_none(), "the lost batch is gone");
    assert_eq!(e.tail, "chao", "the word stays as the user typed it");
}

#[test]
fn a_client_without_reports_keeps_its_deadline_flush() {
    // A terminal that routes injected keys but never reports: the stale pass
    // rules the echoes lost, yet the keys did land. With no report channel
    // there is no evidence of loss, so the insert still goes out — the
    // pre-fix behaviour, kept for the clients the gate cannot read.
    let mut e = engine(
        Mode::Flow,
        Config {
            flow_per_key_delay_ms: 0,
            ..Config::default()
        },
    );
    e.set_client(Some("gtk4-im:test".into()));
    e.set_uinput_available(true);
    for c in "chao".chars() {
        e.process_char(c);
        e.tick();
    }
    e.process_char('f');
    e.add_injected(2);
    e.per_key_park.as_mut().unwrap().0 = Instant::now() - Duration::from_millis(1);
    e.last_inject = Some(Instant::now() - Duration::from_millis(500));
    e.tick();
    let actions = e.tick();
    assert_eq!(
        actions,
        vec![Action::CommitNow("ào".into())],
        "no report channel: the deadline flush stands"
    );
}

#[test]
fn a_pick_keeps_the_typed_word_s_case() {
    // Caps Lock and Titlecase are how names and sentence starts get typed,
    // and the strip offered every candidate lowercase: picking one committed
    // `chào ` over the user's `CHAO` or `Chao` — the case they typed was
    // gone (owner, 12/12). The commit re-cases the candidate by the pattern
    // the word in flight shows: all caps, or the first letter only.
    for (typed, want) in [("CHAO", "CHÀO "), ("Chao", "Chào ")] {
        let mut e = suggest_engine(Method::Telex, Mode::Preedit, true);
        let keys = suggest_keys(&mut e, typed);
        assert!(
            keys.iter()
                .flatten()
                .any(|a| matches!(a, Action::UpdateCandidates { .. })),
            "{typed}: the strip opens"
        );
        let actions = e.accept_candidate(0);
        assert!(
            actions.contains(&Action::Commit(want.to_string())),
            "{typed}: the pick must keep the case, got {actions:?}"
        );
    }
}

#[test]
fn probe_state_b_cap() {
    let mut e = suggest_engine(Method::Telex, Mode::Preedit, true);
    suggest_keys(&mut e, "nghe. ");
    eprintln!("cap_word={} suggest_open={}", e.cap_word, e.suggest_open);
    let acts = e.process_char('c');
    eprintln!("after c: items={:?}", candidates_of(&acts));
    // force state B: pick without typing a letter
    let items = e.state_b_candidates(None, "nghe");
    eprintln!("state_b items={:?}", &items[..items.len().min(3)]);
    if !items.is_empty() {
        let actions = e.accept_state_b(0);
        eprintln!("accept_state_b(0) -> {actions:?}");
    }
}

#[test]
fn a_macro_expansion_is_encoded_like_every_word_end() {
    // The macro table stores Unicode and every word end commits through the
    // charset encoder — but the macro path pushed the expansion raw, so on
    // a legacy-charset screen the expansion landed as unreadable
    // codepoints while the words around it rendered fine.
    for key in ["tcvn3", "viqr"] {
        let charset = crate::config::CharsetConfig::from_key(key).unwrap();
        let mut e = engine(
            Mode::Preedit,
            Config {
                charset,
                ..Config::default()
            },
        );
        e.macros
            .set_entries([("dcx".to_string(), "được".to_string())].into_iter());
        for c in "dcx".chars() {
            let _ = e.process_char(c);
        }
        let actions = e.process_char(' ');
        let want = crate::bamboo_wrapper::encode(charset.into(), "được");
        assert!(
            actions.contains(&Action::Commit(want)),
            "{key}: the expansion must be encoded like every word end: {actions:?}"
        );
        assert!(
            !actions.contains(&Action::Commit("được".into())),
            "{key}: the raw Unicode form must not reach a legacy screen: {actions:?}"
        );
    }
    // The whole Flow word end, macro or not: the per-key stream shows the
    // encoded tail, so the landing batch must carry the encoded word too —
    // the owner's TCVN3 screen showed `®­îc` while typing and `được` after
    // the space, the flip this pins shut.
    let cs = crate::config::CharsetConfig::from_key("tcvn3").unwrap();
    let mut e = engine(
        Mode::Flow,
        Config {
            charset: cs,
            flow_per_key_delay_ms: 0,
            ..Config::default()
        },
    );
    e.set_client(Some("gtk4-im:test".into()));
    e.set_uinput_available(true);
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    for c in "dd".chars() {
        e.process_char(c);
        e.tick();
    }
    e.process_char(' ');
    let want = format!("{} ", crate::bamboo_wrapper::encode(cs.into(), "đ"));
    // The word itself is already on screen from the per-key stream; the
    // landing batch only owes the terminator. The screen must read the
    // encoded word throughout — the flip to raw Unicode is what this pins.
    assert_eq!(e.tail, want, "the Flow screen keeps the encoded word");
}

#[test]
fn the_picker_lands_the_parked_batch_first() {
    // Flow: the word's tail sits in the park when a picker opens. The
    // glyph commits at the caret, so the park must land first or the tail
    // text flushes after the glyph and the word reads `ch` glyph `ào`.
    let mut e = engine(
        Mode::Flow,
        Config {
            experimental_features: true,
            flow_per_key_delay_ms: 0,
            ..Config::default()
        },
    );
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    e.set_uinput_available(true);
    type_str(&mut e, "cha");
    assert!(
        e.per_key_park.is_some(),
        "the walk leaves a batch parked: {:?}",
        e.tail
    );
    let actions = e.end_word_for_picker();
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::CommitNow(t) if t == "cha")),
        "the parked text lands with the picker open: {actions:?}"
    );
}

#[test]
fn flow_backspace_on_a_restored_word_forwards_the_press() {
    // Flow's application holds the on-screen keys, so the press goes to it.
    // The restored-word path used to rewrite the erase through the uinput
    // channel instead, and a relayed client never applied that injected
    // Backspace: the owner's Text Editor log shows five presses, five
    // `op=inject`, five `echo_stale`, one letter gone.
    let _guard = crate::debug_log::test_guard();
    let mut e = Engine::new(Method::Telex, Mode::Flow);
    e.set_uinput_available(true);
    e.set_client(Some("gnome-shell:gnome-shell".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT);
    type_str(&mut e, "user");
    let actions = e.backspace().expect("the press belongs to the word");
    assert!(
        !actions.iter().any(|a| matches!(
            a,
            Action::InjectBackspaces(_) | Action::InjectMarkerBackspaces(_)
        )),
        "Flow must not inject the erase: {actions:?}"
    );
    assert!(
        actions.iter().any(|a| matches!(a, Action::Forward)),
        "the forwarded press is the erase: {actions:?}"
    );
}

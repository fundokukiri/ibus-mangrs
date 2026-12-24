// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Per-app rules, the browser delete proof, app-name rules and the legacy charsets.

use super::*;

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
    assert_eq!(
        repeat,
        vec![Action::ForwardBackspaces(1)],
        "a forwarded key event, never Action::Forward (which emits nothing)"
    );

    // A window that reports its text loses the same pass-through, so it is
    // covered too — its report is not proof that the press arrived.
    let mut reporting = build("gnome-shell", true);
    assert!(reporting.backspace().is_none(), "first press");
    assert_eq!(
        reporting.backspace(),
        Some(vec![Action::ForwardBackspaces(1)]),
        "a reported window gets the repeat from the engine as well"
    );

    // Google Docs in Chrome keeps the forwarded key event too: its report is
    // the hidden textarea's `_` (key_delete_only), and injecting a Backspace
    // there echoed only after ~60 ms, holding every other repeat in the
    // burst buffer (owner's log: 16 deletes a second instead of 33).
    let mut docs = build("gnome-shell", false);
    docs.set_app_name(Some("wayland:google-chrome".into()));
    docs.apply_config(&Config {
        mode: crate::config::ModeConfig::Preedit,
        app_rules: vec![crate::config::AppRule {
            pattern: "google-chrome".into(),
            mode: crate::config::ModeConfig::Preedit,
        }],
        ..Config::default()
    });
    docs.set_surrounding("_".into(), 1);
    assert!(docs.backspace().is_none(), "first press keeps pass-through");
    let repeat = docs.backspace().expect("the repeat is sent");
    assert_eq!(
        repeat,
        vec![Action::ForwardBackspaces(1)],
        "Docs gets the forwarded key event, not an injected press"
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

// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Surrounding-text verification and repair.

use super::*;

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

/// Chrome shows an inline completion after a word already on the line
/// (`deepseek ` before the current word): the selection starts at the end of
/// our word, not at offset zero of the reported line. Comparing the offset
/// with the tail's length missed it and left the injected delete to eat the
/// completion instead of our letter (`harness` -> `haarness`).
#[test]
fn a_completion_after_existing_text_still_arms_the_fix() {
    for mode in [Mode::Flow, Mode::ForwardBackspace] {
        let mut e = engine(
            mode,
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
        e.set_uinput_available(true);
        e.set_surrounding("deepseek ".into(), 9);
        e.process_char('h');
        flush_per_key(&mut e);
        e.set_surrounding("deepseek h".into(), 10);
        e.process_char('a');
        flush_per_key(&mut e);
        e.set_surrounding("deepseek ha".into(), 11);
        e.set_surrounding_with_anchor("deepseek harness".into(), 16, 11);
        assert!(
            e.completion_selection_stands(),
            "{mode:?}: the selection starts at the end of our word after a prefix"
        );
        let actions = e.process_char('r');
        assert!(
            actions.iter().any(|a| matches!(
                a,
                Action::ForwardBackspaces(2) | Action::InjectBackspaces(2)
            )),
            "{mode:?}: one delete takes the completion selection, one our letter: {actions:?}"
        );
        assert!(
            !actions.iter().any(|a| matches!(a, Action::DeleteBefore(_))),
            "{mode:?}: no protocol delete while the completion stands: {actions:?}"
        );
        assert_eq!(
            e.tail, "hả",
            "{mode:?}: the mark lands on the existing a: {actions:?}"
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

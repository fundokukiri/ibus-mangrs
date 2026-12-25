// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Flow's atomic rewrite switch and per-key flush ordering.

use super::*;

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
            backspace_tone: BackspaceToneConfig::WholeChar,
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
            backspace_tone: BackspaceToneConfig::WholeChar,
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
            backspace_tone: BackspaceToneConfig::WholeChar,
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
            flow_atomic_rewrite: false,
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
fn the_atomic_route_serves_an_x11_client_without_reports() {
    // Sublime Text X11 (caps surrounding, no report) with the X11 opt-in:
    // the server keeps DeleteBefore on the protocol channel when
    // x11_delete_without_report_ok() is true, so Flow can send the delete and
    // the commit in one dispatch instead of injecting Backspaces and waiting
    // for their echoes.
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
    e.set_client(Some("x11:Sublime_text".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    let mut screen = String::new();
    for c in "cac".chars() {
        let mut actions = e.process_char(c);
        actions.extend(flush_per_key(&mut e));
        for a in &actions {
            match a {
                Action::DeleteBefore(n) => {
                    let len = screen.chars().count().saturating_sub(*n as usize);
                    screen = screen.chars().take(len).collect();
                }
                Action::Commit(t) | Action::CommitNow(t) => screen.push_str(t),
                _ => {}
            }
        }
    }
    assert_eq!(screen, "cac");
    let actions = e.process_char('s');
    assert_eq!(
        actions,
        vec![Action::DeleteBefore(2), Action::Commit("ác".into())],
        "one dispatch, no injected Backspaces: {actions:?}"
    );
    assert!(
        e.per_key_park.is_none(),
        "nothing parks on the atomic route"
    );
    assert_eq!(e.tail, "các");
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

#[test]
fn a_doubled_key_word_ends_the_same_whatever_the_batch_did() {
    // Owner's runs: the same keys gave `cạu`/`cậu` and `tiệng`/`tiếng`
    // depending on whether the per-key batch had flushed. Both routes must
    // agree; a doubled tone key with a mark left shows the raw keys.
    for (keys, want) in [
        ("cauj", "cạu "),
        ("caaujj", "caaujj "),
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

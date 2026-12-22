// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Remaining engine tests: parked insert deadlines, picks, charset word ends and flow Backspace cases.

use super::*;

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
fn keep_repeats_raw_off_keeps_the_cancelled_pair_literal() {
    // With the switch off the third `o` cancels the circumflex and the pair
    // stays literal: the tone key after it is a letter, not a tone on the
    // cancelled `oo` cluster (`tooo` + `s` used to give `tóo`).
    for mode in [
        Mode::Preedit,
        Mode::Surrounding,
        Mode::Flow,
        Mode::ForwardBackspace,
    ] {
        let (screen, engine_sees) = hold_then_tone(mode, false);
        assert_eq!(
            (screen.as_str(), engine_sees.as_str()),
            ("toos", "toos"),
            "{mode:?}: off keeps the cancelled pair literal"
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
    for c in "chaof".chars() {
        e.process_char(c);
    }
    // The strip is open on the in-flight word; its screen text is longer
    // than the Unicode word ("cha`o" vs "chào").
    assert_eq!(e.tail(), "cha`o");
    assert_eq!(e.wrapper.output(), "chào");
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
            experimental_features: true,
            flow_report_wait: true,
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
    // The echoes come back: without a report the insert waits the
    // echo-apply grace before it goes out.
    assert!(e.take_injected_echo() && e.take_injected_echo());
    assert_eq!(e.take_due_per_key_commit(), None);
    if let Some(until) = e.park_grace_until.as_mut() {
        *until = Instant::now() - Duration::from_millis(1);
    }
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
        // The shorthand lands on its last key now, not at the space.
        let mut actions = Vec::new();
        for c in "dcx".chars() {
            actions.extend(e.process_char(c));
        }
        actions.extend(e.process_char(' '));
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

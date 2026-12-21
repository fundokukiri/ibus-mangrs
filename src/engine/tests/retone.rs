// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Retone of a committed word at the caret.

use super::*;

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
fn retone_no_longer_rides_the_experimental_gate() {
    let mut e = Engine::new(Method::Telex, Mode::Preedit);
    e.apply_config(&Config {
        retone_committed: RetoneMode::Mark,
        experimental_features: false,
        ..Config::default()
    });
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    e.note_caret_move();
    e.set_surrounding("chào".into(), 4);
    assert!(e.process_char('s').contains(&Action::Forward));
    assert_eq!(
        land_key(&mut e, "chào", 's'),
        vec![Action::DeleteBefore(5), Action::Commit("cháo".into())]
    );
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
fn retone_arms_on_an_arrow_at_the_word_end_without_moving() {
    // Pressing Right at the end of a word still puts the caret behind it for
    // the feature: the tone key repairs the word even though the cursor index
    // did not change.
    let mut e = retone_setup("chào", Mode::Preedit, true, false);
    e.set_surrounding("chào".into(), 4);
    e.note_caret_move();
    e.set_surrounding("chào".into(), 4);
    assert_eq!(e.process_char('s'), vec![Action::Forward]);
    assert_eq!(
        land_key(&mut e, "chào", 's'),
        vec![Action::DeleteBefore(5), Action::Commit("cháo".into())]
    );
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
fn retone_refuses_a_caret_at_the_start_of_a_word() {
    // `|chao`: the caret is before the word, not inside it or at its end.
    let mut arrow = retone_setup("chao", Mode::Preedit, true, false);
    arrow.apply_config(&Config {
        mode: Mode::Preedit.into(),
        retone_committed: RetoneMode::Mark,
        retone_scope: crate::config::RetoneScope::Anywhere,
        experimental_features: true,
        ..Config::default()
    });
    arrow.set_surrounding("chao".into(), 0);
    arrow.note_caret_move();
    arrow.process_char('s');
    assert!(
        arrow.pending_retone.is_none(),
        "an arrow at the word start must not arm retone"
    );

    // A click's report is stale, so the landing report refuses it instead.
    let mut click = retone_setup("chao", Mode::Preedit, true, false);
    click.apply_config(&Config {
        mode: Mode::Preedit.into(),
        retone_committed: RetoneMode::Mark,
        retone_scope: crate::config::RetoneScope::Anywhere,
        experimental_features: true,
        ..Config::default()
    });
    click.set_surrounding("chao".into(), 0);
    click.note_caret_click();
    assert_eq!(click.process_char('s'), vec![Action::Forward]);
    assert!(
        click.set_surrounding("schao".into(), 1).is_empty(),
        "the key typed before the word must stay where the app put it"
    );
}

// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! The auto non-Vietnamese restore and its English word edge cases.

use super::*;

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

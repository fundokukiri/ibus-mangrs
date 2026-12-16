// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! The suggestion strip.

use super::*;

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

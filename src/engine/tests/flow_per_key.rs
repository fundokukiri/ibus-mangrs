// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Flow's per-key display batch.

use super::*;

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
        Duration::from_millis(5),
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
    // Echoes reached IBus, but the application may apply the last one a
    // beat behind the commit channel: without a report the commit waits the
    // echo-apply grace, then goes.
    let actions = flush_per_key(&mut e);
    assert!(
        !actions.iter().any(|a| matches!(a, Action::CommitNow(_))),
        "the commit left before the echo grace: {actions:?}"
    );
    if let Some(until) = e.park_grace_until.as_mut() {
        *until = Instant::now() - Duration::from_millis(1);
    }
    let actions = e.tick();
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
    // The key is released before the next character arrives: injected
    // deletes sent while Backspace is down never reach the application.
    e.note_backspace_released();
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
    // Fast `s` lands inside the window after the key is up: the fix folds
    // into this key's batch and the screen keeps every character.
    e.note_backspace_released();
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
    // The shorthand fires on its last key: what the app already holds (the
    // first key, landed by the flush) is erased and the expansion parked.
    let mut e = engine(Mode::Flow, Config::default());
    e.set_uinput_available(true);
    e.macros
        .set_entries([("zz".to_string(), "CLIP".to_string())].into_iter());
    type_str(&mut e, "z");
    assert_eq!(flush_per_key(&mut e), vec![Action::CommitNow("z".into())]);
    let actions = type_str(&mut e, "z"); // last key: the macro expands
    assert!(
        actions.contains(&Action::InjectBackspaces(1)),
        "the landed key is erased: {actions:?}"
    );
    let actions = flush_per_key(&mut e);
    assert_eq!(actions, vec![Action::CommitNow("CLIP".into())]);
    // The terminator is just a space: the word already ended.
    let actions = type_str(&mut e, " ");
    assert!(actions.is_empty(), "{actions:?}");
    assert_eq!(flush_per_key(&mut e), vec![Action::CommitNow(" ".into())]);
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

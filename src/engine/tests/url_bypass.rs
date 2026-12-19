// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! URL, email and path bypass.

use super::*;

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
    let mut e = engine(
        Mode::Flow,
        Config {
            flow_atomic_rewrite: false,
            ..Config::default()
        },
    );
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

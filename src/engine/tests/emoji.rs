// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Emoji shortcodes.

use super::*;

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

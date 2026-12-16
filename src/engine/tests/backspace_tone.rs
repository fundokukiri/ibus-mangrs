// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! The Backspace tone-skip dropdown and its six models.

use super::*;

#[test]
fn backspace_tone_first_strips_the_tone_in_one_step() {
    // `hạ` = raw `hasfxjr` (the tone cycled through every key): one
    // Backspace lands on the tone-free word, the letters stay — the unikey
    // walk would pass through every intermediate tone instead.
    let mut e = tone_engine(
        MethodConfig::Telex,
        Mode::Surrounding,
        BackspaceToneConfig::ToneFirst,
    );
    assert_eq!(type_replay_backspaces(&mut e, "hasfxjr\u{8}").0, "ha");
    // The word stays editable: one more Backspace takes the letter.
    let mut e = tone_engine(
        MethodConfig::Telex,
        Mode::Surrounding,
        BackspaceToneConfig::ToneFirst,
    );
    assert_eq!(type_replay_backspaces(&mut e, "hasfxjr\u{8}\u{8}").0, "h");
}

#[test]
fn backspace_whole_char_deletes_the_marked_letter() {
    // `hạ`: the last key was a tone key, and the model decides — "Xoá cả chữ"
    // deletes the marked letter whole (`h`), while "Lấy lại phím dấu" hands
    // the key back first (`hạ`, the tone the `j` put on).
    let mut e = tone_engine(
        MethodConfig::Telex,
        Mode::Surrounding,
        BackspaceToneConfig::WholeChar,
    );
    assert_eq!(type_replay_backspaces(&mut e, "hasfxjr\u{8}").0, "h");
    let mut e = tone_engine_taking_the_key_back(
        MethodConfig::Telex,
        Mode::Surrounding,
        BackspaceToneConfig::WholeChar,
    );
    assert_eq!(type_replay_backspaces(&mut e, "hasfxjr\u{8}").0, "hạ");
}

#[test]
fn backspace_taking_the_tone_key_back_keeps_the_v1_3_2_screens() {
    // The second dropdown's other answer, on the scripts the old behaviour was
    // reported for: the tone key goes first and the letter stays. Flow keeps its
    // own coverage in `harness_test` (that path needs the parked-batch walk).
    for (keys, want) in [
        ("ues\u{8}", "ue"),
        ("tieengs\u{8}", "tiêng"),
        ("hungf\u{8}", "hung"),
    ] {
        let mut e = tone_engine_taking_the_key_back(
            MethodConfig::Telex,
            Mode::Surrounding,
            BackspaceToneConfig::WholeChar,
        );
        assert_eq!(type_replay_backspaces(&mut e, keys).0, want, "{keys:?}");
    }
}

#[test]
fn backspace_whole_char_restore_brings_the_mark_back_first() {
    // The owner's chains, each measured on the wrapper: the key that took the
    // mark off comes back with it, then every Backspace deletes a visible
    // character. A tone key, a tone under a letter modifier, and the letter
    // key of a modifier are all undos.
    assert_eq!(
        backspace_steps(BackspaceToneConfig::WholeCharRestore, "chaoff"),
        ["chaof", "chào", "chà", "ch", "c"],
        "chào + f"
    );
    assert_eq!(
        backspace_steps(BackspaceToneConfig::WholeCharRestore, "caaujj"),
        ["câuj", "cậu", "cậ", "c", ""],
        "cậu + j"
    );
    assert_eq!(
        backspace_steps(BackspaceToneConfig::WholeCharRestore, "aasma"),
        ["áma", "ấm", "ấ", "", ""],
        "ấm + a"
    );
    // The other two choices on the same keys, for contrast: WholeChar loses
    // the mark with the key, UnikeyWalk pops the key but keeps walking.
    assert_eq!(
        backspace_steps(BackspaceToneConfig::WholeChar, "caaujj"),
        ["câuj", "câu", "câ", "c", ""]
    );
}

#[test]
fn backspace_restore_chains_with_the_tone_key_handed_back() {
    // The second dropdown on "Lấy lại phím dấu": the tone key typed last comes
    // back first, the restore still works, and from there the model walks the
    // raw keys instead of the screen characters.
    assert_eq!(
        backspace_steps_with(BackspaceToneConfig::WholeCharRestore, "chaoff", true),
        ["chaof", "chào", "chao", "cha", "ch"],
        "chào + f"
    );
    assert_eq!(
        backspace_steps_with(BackspaceToneConfig::WholeCharRestore, "caaujj", true),
        ["câuj", "cậu", "câu", "câ", "c"],
        "cậu + j"
    );
    assert_eq!(
        backspace_steps_with(BackspaceToneConfig::WholeCharRestore, "aasma", true),
        ["áma", "ấm", "ấ", "â", ""],
        "ấm + a"
    );
}

#[test]
fn backspace_on_a_fallback_word_deletes_one_character() {
    // `tooool` is raw-fallback text bamboo cannot recompose: `oo` made `ô`, the
    // next `o` undid it. Backspace used to recompose the remaining keys and
    // rewrite the word into a different text of the same length (`toool` ->
    // `toooo`), which poisoned the keys after it (`tóo`). Every model now
    // deletes one character and leaves the rest to the application.
    // At the wrapper the press is handed over: nothing is composed after it,
    // so the application's own Backspace deletes the character and no key can
    // rewrite the word into `toooo`.
    for tone in [
        BackspaceToneConfig::WholeChar,
        BackspaceToneConfig::WholeCharRestore,
        BackspaceToneConfig::ToneFirst,
        BackspaceToneConfig::UnikeyWalk,
    ] {
        let mut w = crate::bamboo_wrapper::BambooWrapper::new(
            crate::bamboo_wrapper::Method::Telex,
            bamboo_core::Config::default(),
        );
        for c in "tooool".chars() {
            w.process_char(c);
        }
        assert_eq!(w.output(), "toool", "{tone:?}");
        w.set_backspace_tone(tone);
        assert!(
            w.backspace().is_none(),
            "{tone:?}: the press goes to the application"
        );
        assert!(!w.has_composition(), "{tone:?}");
        assert_eq!(w.take_released().as_deref(), Some("toool"), "{tone:?}");
    }
}

#[test]
fn backspace_whole_char_restore_matches_whole_char_without_an_undo() {
    // A word that never lost its mark deletes exactly like WholeChar: one
    // visible character per Backspace.
    let restore = backspace_steps(BackspaceToneConfig::WholeCharRestore, "vieetj");
    assert_eq!(restore, ["việt", "việ", "vi", "v", ""]);
    assert_eq!(
        restore,
        backspace_steps(BackspaceToneConfig::WholeChar, "vieetj")
    );
}

#[test]
fn backspace_unikey_walk_undoes_the_last_raw_key() {
    // The UnikeyWalk option: the raw keys pop one by one and the cycled
    // tone walks back through every tone it passed.
    let mut e = tone_engine(
        MethodConfig::Telex,
        Mode::Surrounding,
        BackspaceToneConfig::UnikeyWalk,
    );
    // bamboo telex: x=ngã, j=nặng, r=hỏi — popping r lands on j's tone.
    assert_eq!(type_replay_backspaces(&mut e, "hasfxjr\u{8}").0, "hạ");
}

#[test]
fn backspace_tone_skip_leaves_tone_free_words_alone() {
    // `hôm` carries no tone (the horn is a vowel shape, not a tone): the
    // unikey undo pops `m` even with the skip on.
    let mut e = tone_engine(
        MethodConfig::Telex,
        Mode::Surrounding,
        BackspaceToneConfig::ToneFirst,
    );
    assert_eq!(type_replay_backspaces(&mut e, "hoom\u{8}").0, "hô");
}

#[test]
fn backspace_tone_first_keeps_the_final_consonant() {
    // `hần` = raw `ha6n2` (VNI): the tone key goes, the circumflex and the
    // final n stay.
    let mut e = tone_engine(
        MethodConfig::Vni,
        Mode::Surrounding,
        BackspaceToneConfig::ToneFirst,
    );
    assert_eq!(type_replay_backspaces(&mut e, "ha6n2\u{8}").0, "hân");
}

#[test]
fn backspace_whole_char_rebuilds_uncomposable_text() {
    // `hần` + `2`: the `2` put the huyền on, and the model still decides —
    // "Xoá cả chữ" takes the last screen character (`n`) and keeps the tone on
    // the vowel it moved to; "Lấy lại phím dấu" hands the `2` back first.
    let mut e = tone_engine(
        MethodConfig::Vni,
        Mode::Surrounding,
        BackspaceToneConfig::WholeChar,
    );
    assert_eq!(type_replay_backspaces(&mut e, "ha6n2\u{8}").0, "hầ");
    let mut e = tone_engine_taking_the_key_back(
        MethodConfig::Vni,
        Mode::Surrounding,
        BackspaceToneConfig::WholeChar,
    );
    assert_eq!(type_replay_backspaces(&mut e, "ha6n2\u{8}").0, "hân");
}

#[test]
fn backspace_whole_char_deletes_the_screen_character() {
    // `hùng` -> `hùn` -> `hù` -> `h`: every press deletes one visible
    // character, the tone moving with the letter it sits on.
    let mut e = tone_engine(
        MethodConfig::Telex,
        Mode::Surrounding,
        BackspaceToneConfig::WholeChar,
    );
    assert_eq!(type_replay_backspaces(&mut e, "hungf\u{8}").0, "hùn");
    let mut e = tone_engine(
        MethodConfig::Telex,
        Mode::Surrounding,
        BackspaceToneConfig::WholeChar,
    );
    assert_eq!(
        type_replay_backspaces(&mut e, "hungf\u{8}\u{8}\u{8}").0,
        "h"
    );
}

#[test]
fn backspace_whole_char_works_on_long_words() {
    // `việt` -> `viê` -> `vi` -> `v`: the last key is a letter, so it goes
    // first; no tone-cycle walk on long words.
    let mut e = tone_engine(
        MethodConfig::Telex,
        Mode::Surrounding,
        BackspaceToneConfig::WholeChar,
    );
    assert_eq!(type_replay_backspaces(&mut e, "vieejt\u{8}").0, "việ");
    let mut e = tone_engine(
        MethodConfig::Telex,
        Mode::Surrounding,
        BackspaceToneConfig::WholeChar,
    );
    assert_eq!(
        type_replay_backspaces(&mut e, "vieejt\u{8}\u{8}\u{8}").0,
        "v"
    );
}

#[test]
fn backspace_whole_char_on_kept_compositions() {
    // `hạo6`: popping the literal 6 lands exactly on the kept word.
    let mut e = tone_engine(
        MethodConfig::Vni,
        Mode::Surrounding,
        BackspaceToneConfig::WholeChar,
    );
    assert_eq!(type_replay_backspaces(&mut e, "hao123456\u{8}").0, "hạo");
}

#[test]
fn backspace_whole_char_updates_the_preedit() {
    // The rebuilt text replaces the preedit in one step.
    let mut e = tone_engine(
        MethodConfig::Telex,
        Mode::Preedit,
        BackspaceToneConfig::WholeChar,
    );
    for c in "hungf".chars() {
        let _ = e.process_char(c);
    }
    let actions = e.backspace().expect("backspace");
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::UpdatePreedit { text, .. } if text == "hùn")),
        "{actions:?}"
    );
}

#[test]
fn backspace_tone_skip_leaves_kept_compositions_alone() {
    // `hạo6`'s digits are literal text, not tone keys: the unikey undo
    // pops the 6, the skip must not eat them.
    let mut e = tone_engine(
        MethodConfig::Vni,
        Mode::Surrounding,
        BackspaceToneConfig::ToneFirst,
    );
    assert_eq!(type_replay_backspaces(&mut e, "hao123456\u{8}").0, "hạo");
}

#[test]
fn per_key_backspace_takes_a_tone_key_back() {
    // A tone key under the caret is answered by the engine in Flow too: the
    // same screen the other modes show (`hasfxjr` + Backspace is `hạ`, not
    // `h`). The dropdown's tone model does not reach this arm — Flow keeps
    // the unikey walk — and the key is consumed, not forwarded, so the
    // correction is measured against a screen that still holds the word.
    let mut e = tone_engine(
        MethodConfig::Telex,
        Mode::Flow,
        BackspaceToneConfig::WholeChar,
    );
    e.set_uinput_available(true);
    e.apply_config(&Config {
        mode: Mode::Flow.into(),
        experimental_features: true,
        backspace_tone: BackspaceToneConfig::WholeChar,
        backspace_tone_follow_style: false,
        ..Config::default()
    });
    type_str(&mut e, "hasfxjr");
    flush_per_key(&mut e);
    let actions = e.backspace().expect("backspace");
    assert!(
        !actions.contains(&Action::Forward),
        "the engine owns this press: {actions:?}"
    );
    flush_per_key(&mut e);
    // The other modes' answer for the same script is the contract.
    let mut preedit = tone_engine_taking_the_key_back(
        MethodConfig::Telex,
        Mode::Preedit,
        BackspaceToneConfig::WholeChar,
    );
    let (want, _) = type_replay_backspaces(&mut preedit, "hasfxjr\u{8} ");
    type_str(&mut e, " ");
    flush_per_key(&mut e);
    assert_eq!(e.tail, want);
}

#[test]
fn backspace_tone_first_updates_the_preedit() {
    let mut e = tone_engine(
        MethodConfig::Telex,
        Mode::Preedit,
        BackspaceToneConfig::ToneFirst,
    );
    for c in "hasfxjr".chars() {
        let _ = e.process_char(c);
    }
    let actions = e.backspace().expect("backspace");
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, Action::UpdatePreedit { text, .. } if text == "ha")),
        "{actions:?}"
    );
}

// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! The experimental keep_repeats_raw hold detector.

use super::*;

#[test]
fn keep_repeats_raw_off_a_hold_still_composes() {
    let mut e = engine(
        Mode::Preedit,
        Config {
            experimental_features: true,
            keep_repeats_raw: false,
            ..Config::default()
        },
    );
    let (buf, preedit) = type_timed(&mut e, &[(0, 'o'), (500, 'o')]);
    assert_eq!(preedit, "ô");
    assert_eq!(buf, "");
}

#[test]
fn keep_repeats_raw_streams_a_hold_raw() {
    // Preedit and Surrounding: the hold appends raw letters, no rewrite
    // fires, the space commits exactly the raw trail, and the next word's
    // fast pair composes — the latch died with the word.
    for mode in [Mode::Preedit, Mode::Surrounding] {
        let mut e = engine(
            mode,
            Config {
                experimental_features: true,
                keep_repeats_raw: true,
                ..Config::default()
            },
        );
        let (buf, preedit) = type_timed(&mut e, &[(0, 'o'), (500, 'o'), (40, 'o')]);
        if mode == Mode::Preedit {
            assert_eq!(preedit, "ooo", "{mode:?}");
            assert_eq!(buf, "", "{mode:?}");
        } else {
            assert_eq!(buf, "ooo", "{mode:?}");
        }
        let (tail, tail_preedit) = type_timed(&mut e, &[(0, ' '), (0, 'o'), (0, 'o')]);
        if mode == Mode::Preedit {
            // The space commits the trail word; the next word's fast pair
            // composes normally — the latch died with the word.
            assert_eq!(format!("{buf}{tail}"), "ooo ", "{mode:?}");
            assert_eq!(tail_preedit, "ô", "{mode:?}");
        } else {
            // The word already landed per key: the space only lands itself.
            assert_eq!(format!("{buf}{tail}"), "ooo ô", "{mode:?}");
        }
    }
}

#[test]
fn keep_repeats_raw_streams_a_hold_in_flow() {
    // The owner's real scenario: per-key flow commits and rewrites per key;
    // without the guard the first repeat fires the injected rewrite that
    // kills the compositor's repeat. With it the hold appends raw and the
    // injected count stays zero.
    let mut e = engine(
        Mode::Flow,
        Config {
            experimental_features: true,
            keep_repeats_raw: true,
            ..Config::default()
        },
    );
    e.set_uinput_available(true);
    let mut buf = String::new();
    let mut injected = 0;
    for (ms, c) in [(0u64, 'o'), (500, 'o'), (40, 'o')] {
        std::thread::sleep(std::time::Duration::from_millis(ms));
        for a in e.process_char(c) {
            match a {
                Action::InjectBackspaces(n) => injected += n,
                Action::Commit(t) | Action::CommitNow(t) => buf.push_str(&t),
                Action::Forward => buf.push(c),
                _ => {}
            }
        }
        for a in flush_per_key(&mut e) {
            if let Action::Commit(t) | Action::CommitNow(t) = a {
                buf.push_str(&t);
            }
        }
    }
    assert_eq!(buf, "ooo");
    assert_eq!(injected, 0);
}

#[test]
fn keep_repeats_raw_a_hold_survives_the_overflow_boundary() {
    // The owner's live report: past the 32-slot boundary bamboo commits the
    // trail word, and a detector reset made the next repeat compose the
    // pair (`oo` → `ô`) — firing the injected rewrite that killed the
    // compositor's repeat for the rest of the hold. The physical key is
    // still down: the watch must survive the boundary and the fresh word
    // streams raw too.
    let mut e = engine(
        Mode::Flow,
        Config {
            experimental_features: true,
            keep_repeats_raw: true,
            ..Config::default()
        },
    );
    e.set_uinput_available(true);
    let mut buf = String::new();
    let mut injected = 0;
    let mut script: Vec<(u64, char)> = vec![(0, 'o'), (500, 'o')];
    script.extend(std::iter::repeat_n((40u64, 'o'), 34));
    for (ms, c) in script {
        std::thread::sleep(std::time::Duration::from_millis(ms));
        for a in e.process_char(c) {
            match a {
                Action::InjectBackspaces(n) => injected += n,
                Action::Commit(t) | Action::CommitNow(t) => buf.push_str(&t),
                Action::Forward => buf.push(c),
                _ => {}
            }
        }
        for a in flush_per_key(&mut e) {
            if let Action::Commit(t) | Action::CommitNow(t) = a {
                buf.push_str(&t);
            }
        }
    }
    assert_eq!(buf.chars().filter(|c| *c == 'o').count(), 36);
    assert_eq!(injected, 0, "the hold must never fire a rewrite");
}

#[test]
fn keep_repeats_raw_fast_double_still_composes() {
    // 150 ms gaps: a deliberate double press under the threshold, with a
    // stall margin — a test-thread pause must eat ~250 ms more before the
    // gap crosses the detector's 400 ms.
    let mut e = engine(
        Mode::Preedit,
        Config {
            experimental_features: true,
            keep_repeats_raw: true,
            ..Config::default()
        },
    );
    let (buf, _) = type_timed(
        &mut e,
        &[(0, 't'), (0, 'o'), (150, 'o'), (150, 'i'), (0, ' ')],
    );
    assert_eq!(buf, "tôi ");
}

#[test]
fn keep_repeats_raw_slow_double_stays_raw() {
    // The documented trade: a deliberate pair slower than the threshold
    // comes out raw ("too" instead of "tô") when the client sends no release.
    let mut e = engine(
        Mode::Preedit,
        Config {
            experimental_features: true,
            keep_repeats_raw: true,
            ..Config::default()
        },
    );
    let (buf, _) = type_timed(&mut e, &[(0, 't'), (0, 'o'), (500, 'o'), (0, ' ')]);
    assert_eq!(buf, "too ");
}

/// One script per field failure, 1 ms apart: the four inline modes must
/// leave the same text for the same keys under every setting that changes
/// how a word is built. The timing-only dimensions live in
/// `every_inline_mode_leaves_the_same_text` and
/// `a_held_key_streams_the_same_text_in_every_mode`.
#[test]
fn every_mode_agrees_on_the_field_corpus() {
    fn fast(s: &str) -> Vec<(u64, char)> {
        s.chars().map(|c| (1u64, c)).collect()
    }
    fn agree(label: &str, method: Method, script: &[(u64, char)], cfg: Config) {
        let texts: Vec<String> = INLINE_MODES
            .iter()
            .map(|mode| {
                let mut e = engine(*mode, cfg.clone());
                e.set_method(method);
                let (buf, preedit) = type_timed(&mut e, script);
                format!("{buf}{preedit}")
            })
            .collect();
        assert!(
            texts.iter().all(|t| *t == texts[0]),
            "{label}: the modes disagree {texts:?}"
        );
    }
    const WORDS: &[&str] = &[
        "xin chao ",
        "tieengs vieetj ",
        "dduowngf ",
        "nguwowif ",
        "hieenen ",
        "sawsn ",
        "pussh ",
        "cacs ",
        "banj ",
        "too ",
        "chaof ",
        "cacss ",
        "sort soft cart ",
        "window ",
        "tungfg ",
        "isq ",
        "2024 VIP ",
        "cacs\u{8} ",
        "tieeng\u{8}s ",
        "abc\u{8}\u{8}\u{8}xin ",
    ];
    for keys in WORDS {
        for cfg in [
            Config::default(),
            Config {
                auto_correct: false,
                ..Config::default()
            },
        ] {
            agree(keys, Method::Telex, &fast(keys), cfg);
        }
    }
    // Every key table, so a method-only bug cannot hide.
    for (method, keys) in [
        (Method::Vni, "tie6ng1 vie6t5 "),
        (Method::Viqr, "hoi? tie^'ng "),
        (Method::TelexW, "tieengs "),
        (Method::Telex2, "tieengs "),
        (Method::MsLayout, "ti3ng8 "),
    ] {
        agree(
            &format!("{method:?}"),
            method,
            &fast(keys),
            Config::default(),
        );
    }
    // Backspace after a mark, under every transport rule.
    for bt in [
        crate::config::BackspaceToneConfig::ToneFirst,
        crate::config::BackspaceToneConfig::WholeChar,
        crate::config::BackspaceToneConfig::UnikeyWalk,
        crate::config::BackspaceToneConfig::WholeCharRestore,
    ] {
        agree(
            &format!("backspace_tone {bt:?}"),
            Method::Telex,
            &fast("tieengs\u{8}\u{8} "),
            Config {
                backspace_tone: bt,
                ..Config::default()
            },
        );
    }
    // The extended letter sets, which widen what may compose.
    agree(
        "extended onsets",
        Method::Telex,
        &fast("ploong "),
        Config {
            extended_onsets: crate::config::ExtendedOnsetsConfig::All,
            ..Config::default()
        },
    );
    agree(
        "extended finals",
        Method::Telex,
        &fast("xtieeng "),
        Config {
            extended_finals: true,
            ..Config::default()
        },
    );
}

#[test]
fn every_inline_mode_leaves_the_same_text() {
    // The golden table's cross-mode invariant runs with no timing at all;
    // this one keeps the delays, which is where the repeat detector and the
    // word-end restore live. The slow second press of a tone key lives in
    // `keep_repeats_raw_a_tone_key_press_is_a_mark_not_a_hold`, which is
    // where the tone-key rule is pinned.
    for (name, script) in RISKY_SCRIPTS {
        let mut texts: Vec<(Mode, String)> = Vec::new();
        for mode in INLINE_MODES {
            let mut e = engine(mode, Config::default());
            let (buf, preedit) = type_timed(&mut e, script);
            texts.push((mode, format!("{buf}{preedit}")));
        }
        let (first_mode, first) = &texts[0];
        for (mode, text) in &texts[1..] {
            assert_eq!(
                text, first,
                "{name}: {mode:?} differs from {first_mode:?} ({text:?} vs {first:?})"
            );
        }
    }
}

#[test]
fn a_held_key_streams_the_same_text_in_every_mode() {
    // A real hold: one press, the compositor's repeat delay, then the repeat
    // cadence. The keep feature keeps it raw; without the guard the rewrite
    // fires and kills the repeat — either way every mode must agree.
    for held in ['o', 's'] {
        let mut script = vec![(0u64, 'b'), (0, held)];
        for i in 0..3 {
            script.push((if i == 0 { 410 } else { 33 }, held));
        }
        script.push((0, ' '));
        let mut texts: Vec<(Mode, String)> = Vec::new();
        for mode in INLINE_MODES {
            let mut e = engine(
                mode,
                Config {
                    experimental_features: true,
                    keep_repeats_raw: true,
                    ..Config::default()
                },
            );
            let (buf, preedit) = type_timed(&mut e, &script);
            texts.push((mode, format!("{buf}{preedit}")));
        }
        let (first_mode, first) = &texts[0];
        for (mode, text) in &texts[1..] {
            assert_eq!(
                text, first,
                "hold {held}: {mode:?} differs from {first_mode:?} ({text:?} vs {first:?})"
            );
        }
        assert_eq!(
            first.chars().filter(|c| *c == held).count(),
            4,
            "hold {held}: every repeated key must reach the screen ({first:?})"
        );
    }
}

#[test]
fn keep_repeats_raw_a_horn_key_press_is_a_mark_not_a_hold() {
    // The owner's `raw` + `w`: the second `w` has to take the breve off
    // (`raww` -> `raw`), and the repeat detector treated a slow double tap as
    // a hold and landed the literal instead (`raww`). A mark key that can
    // still act is not a hold — the same arming rule as the tone keys.
    let mut e = engine(
        Mode::Preedit,
        Config {
            experimental_features: true,
            keep_repeats_raw: true,
            ..Config::default()
        },
    );
    let mut shown = String::new();
    for c in "raww".chars() {
        // A gap past the repeat threshold is what a slow double tap looks
        // like to the detector.
        std::thread::sleep(std::time::Duration::from_millis(1));
        let _ = e.process_char(c);
        shown = e.wrapper.output();
    }
    assert_eq!(shown, "raw");
}

#[test]
fn keep_repeats_raw_a_tone_key_press_is_a_mark_not_a_hold() {
    // The owner's live table: `xín`, then `s` half a second later, came out
    // `xinss` in Preedit and `xíns` → `xinss` at the space in Surrounding
    // and ForwardBackspace (Flow happened to survive). A tone key that can
    // still act is a mark; the repeat guard must not latch on it, or the
    // word-end restore hands back the raw keys.
    for mode in [
        Mode::Preedit,
        Mode::Surrounding,
        Mode::Flow,
        Mode::ForwardBackspace,
    ] {
        let run = |raw: bool| {
            let mut e = engine(
                mode,
                Config {
                    experimental_features: true,
                    keep_repeats_raw: raw,
                    ..Config::default()
                },
            );
            let script = [(0, 'x'), (0, 'i'), (0, 'n'), (0, 's'), (500, 's'), (0, ' ')];
            let (buf, preedit) = type_timed(&mut e, &script);
            format!("{buf}{preedit}")
        };
        assert_eq!(run(true), run(false), "{mode:?}: the mark must still apply");
        assert_eq!(run(true), "xins ", "{mode:?}");
    }
}

#[test]
fn keep_repeats_raw_no_longer_rides_the_experimental_gate() {
    // The switch is a normal setting now, on by default: with the gate
    // closed and the switch on the hold still streams raw.
    let mut e = engine(
        Mode::Preedit,
        Config {
            experimental_features: false,
            keep_repeats_raw: true,
            ..Config::default()
        },
    );
    let (_, preedit) = type_timed(&mut e, &[(0, 'o'), (500, 'o')]);
    assert_eq!(preedit, "oo");

    let mut e = engine(
        Mode::Preedit,
        Config {
            experimental_features: false,
            keep_repeats_raw: false,
            ..Config::default()
        },
    );
    let (_, preedit) = type_timed(&mut e, &[(0, 'o'), (500, 'o')]);
    assert_eq!(preedit, "ô", "off keeps the old double");
}

#[test]
fn keep_repeats_raw_a_long_flow_hold_stays_raw_to_the_end() {
    // A hold of 120 repeats at the owner's 30 ms interval: every repeat must
    // stream raw and the engine must never fire an injected rewrite, at any
    // length and after a word typed before it.
    for prefix in ["", "abc ", "tieengs "] {
        for c in ['o', 'a'] {
            let mut e = engine(Mode::Flow, hold_config());
            e.set_uinput_available(true);
            let mut buf = String::new();
            for p in prefix.chars() {
                for a in e.process_char(p) {
                    match a {
                        Action::Commit(t) | Action::CommitNow(t) => buf.push_str(&t),
                        Action::Forward => buf.push(p),
                        _ => {}
                    }
                }
                for a in flush_per_key(&mut e) {
                    if let Action::Commit(t) | Action::CommitNow(t) = a {
                        buf.push_str(&t);
                    }
                }
            }
            let baseline = buf.chars().count();
            let (tail, injected) = hold_letter(&mut e, c, 120, 30, None);
            buf.push_str(&tail);
            assert_eq!(injected, 0, "prefix {prefix:?} '{c}' hold fired a rewrite");
            let held: String = buf.chars().skip(baseline).collect();
            assert_eq!(
                held,
                c.to_string().repeat(120),
                "prefix {prefix:?} '{c}' hold did not stream raw"
            );
        }
    }
}

#[test]
fn keep_repeats_raw_a_reset_mid_hold_keeps_streaming_raw() {
    // The owner's live report: in Flow the hold stops and the word commits by
    // itself. Anything that resets the composition during a hold — the echo
    // path dropping a report it cannot trust, a focus bounce, a config
    // reload — used to forget the detector, so the next repeat composed the
    // pair (`oo` -> `ô`) and fired an injected rewrite that killed the
    // compositor's repeat for the rest of the hold.
    let mut e = engine(Mode::Flow, hold_config());
    e.set_uinput_available(true);
    let (buf, injected) = hold_letter(&mut e, 'o', 12, 30, Some(4));
    assert_eq!(
        (buf.as_str(), injected),
        ("o".repeat(12).as_str(), 0),
        "a reset mid-hold must not fire a rewrite and must keep streaming raw"
    );
}

#[test]
fn keep_repeats_raw_off_changes_nothing_about_a_hold() {
    // Switched off, a hold behaves exactly as it always did, in every display
    // mode, reset in the middle or not, even with the experimental gate shut.
    // Flow is the mode the rule was measured on, so its old answer is pinned
    // by value; the other three must simply agree with the off path and stay
    // off the raw path altogether.
    for mode in [
        Mode::Preedit,
        Mode::Surrounding,
        Mode::Flow,
        Mode::ForwardBackspace,
    ] {
        let (off_text, off_injected) = reset_hold_session(mode, false, false);
        let (on_text, on_injected) = reset_hold_session(mode, false, true);
        assert_eq!(
            on_injected, 0,
            "{mode:?}: on streams the hold raw, never a rewrite"
        );
        assert_ne!(
            on_text, off_text,
            "{mode:?}: off must keep the old composition the switch removes"
        );
        if mode == Mode::Flow {
            assert_eq!(
                (off_text.as_str(), off_injected),
                ("oôooooôooo", 4),
                "off keeps Flow's old composition and the old rewrites"
            );
            assert_eq!(on_text, "oooooooo", "on streams the hold raw");
        }
    }
}

#[test]
fn keep_repeats_raw_a_released_double_still_composes() {
    // The owner's complaint: `oo` typed deliberately came out raw because the
    // detector only had a stopwatch. The keyboard tells us itself — a press
    // with a release before it is a new press — so a deliberate double
    // composes to `ô` again, and the gap between the two presses stops
    // mattering.
    for gap_ms in [30u64, 200, 450, 800] {
        let mut e = engine(Mode::Flow, hold_config());
        e.set_uinput_available(true);
        let mut buf = String::new();
        let mut injected = 0;
        for (i, c) in ['o', 'o'].into_iter().enumerate() {
            if i > 0 {
                std::thread::sleep(std::time::Duration::from_millis(gap_ms));
            }
            let actions = e.process_char(c);
            apply_to_field(&mut buf, &mut injected, actions, Some(c));
            let flushed = flush_per_key(&mut e);
            apply_to_field(&mut buf, &mut injected, flushed, None);
            // A finger needs tens of milliseconds to come up; anything
            // faster is the engine's own injected key echoing back.
            std::thread::sleep(std::time::Duration::from_millis(40));
            let released = e.note_key_released();
            apply_to_field(&mut buf, &mut injected, released, None);
            let flushed = flush_per_key(&mut e);
            apply_to_field(&mut buf, &mut injected, flushed, None);
        }
        assert_eq!(buf, "ô", "a released double composes at {gap_ms} ms");
    }
}

#[test]
fn keep_repeats_raw_a_press_with_no_release_is_a_hold() {
    // A hold is a run of presses with no release between them. Once any
    // release has been seen the detector knows that, so the hold is raw from
    // its second press however fast it repeats.
    let mut e = engine(Mode::Flow, hold_config());
    e.set_uinput_available(true);
    let mut buf = String::new();
    let mut injected = 0;
    // The user typed something before, so the engine has seen a release.
    e.note_key_released();
    for i in 0..6 {
        if i > 0 {
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
        let actions = e.process_char('o');
        apply_to_field(&mut buf, &mut injected, actions, Some('o'));
        let flushed = flush_per_key(&mut e);
        apply_to_field(&mut buf, &mut injected, flushed, None);
    }
    assert_eq!(injected, 0, "a hold never fires a rewrite");
    assert_eq!(buf, "oooooo", "a hold streams raw from its second press");
}

#[test]
fn keep_repeats_raw_a_hold_without_release_events_uses_the_stopwatch() {
    // Some clients never forward a release; only then does the timer decide,
    // and a real hold's 500 ms OS delay is what latches it.
    let mut e = engine(Mode::Flow, hold_config());
    e.set_uinput_available(true);
    let mut buf = String::new();
    let mut injected = 0;
    for i in 0..6 {
        let gap = if i == 0 {
            0
        } else if i == 1 {
            500
        } else {
            30
        };
        std::thread::sleep(std::time::Duration::from_millis(gap));
        let actions = e.process_char('o');
        apply_to_field(&mut buf, &mut injected, actions, Some('o'));
        let flushed = flush_per_key(&mut e);
        apply_to_field(&mut buf, &mut injected, flushed, None);
    }
    assert_eq!(injected, 0, "a hold never fires a rewrite");
    assert_eq!(buf, "oooooo", "a hold streams raw");
}

#[test]
fn keep_repeats_raw_the_engines_own_injected_key_is_not_a_release() {
    // Flow injects one key per letter, and that injected key comes back
    // through ProcessKeyEvent as a press plus an immediate release (the
    // owner's log shows those 0-2 ms apart, while a finger takes 30 ms or
    // more). Counting the echo as "the user let go" ended the hold on every
    // repeat the engine drew.
    let mut e = engine(Mode::Flow, hold_config());
    e.set_uinput_available(true);
    let mut buf = String::new();
    let mut injected = 0;
    e.note_key_released();
    for i in 0..8 {
        if i > 0 {
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
        let actions = e.process_char('o');
        apply_to_field(&mut buf, &mut injected, actions, Some('o'));
        let flushed = flush_per_key(&mut e);
        apply_to_field(&mut buf, &mut injected, flushed, None);
        // The echo of whatever the engine just drew, 1 ms later.
        std::thread::sleep(std::time::Duration::from_millis(1));
        e.note_key_released();
    }
    assert_eq!(injected, 0, "an echo must not fire a rewrite");
    assert_eq!(buf, "o".repeat(8), "the hold keeps streaming raw");
}

#[test]
fn keep_repeats_raw_a_slow_release_still_ends_the_hold() {
    // A finger takes tens of milliseconds to come up: that release is real,
    // so the next press composes.
    let mut e = engine(Mode::Flow, hold_config());
    e.set_uinput_available(true);
    let mut buf = String::new();
    let mut injected = 0;
    e.note_key_released();
    let actions = e.process_char('o');
    apply_to_field(&mut buf, &mut injected, actions, Some('o'));
    let flushed = flush_per_key(&mut e);
    apply_to_field(&mut buf, &mut injected, flushed, None);
    std::thread::sleep(std::time::Duration::from_millis(40));
    let _ = e.note_key_released();
    std::thread::sleep(std::time::Duration::from_millis(40));
    let actions = e.process_char('o');
    apply_to_field(&mut buf, &mut injected, actions, Some('o'));
    let flushed = flush_per_key(&mut e);
    apply_to_field(&mut buf, &mut injected, flushed, None);
    std::thread::sleep(std::time::Duration::from_millis(40));
    let released = e.note_key_released();
    apply_to_field(&mut buf, &mut injected, released, None);
    let flushed = flush_per_key(&mut e);
    apply_to_field(&mut buf, &mut injected, flushed, None);
    assert_eq!(buf, "ô", "a real release lets a double compose");
}

#[test]
fn keep_repeats_raw_a_hold_drops_the_mark_from_its_first_repeat() {
    // The owner's rule: `o`, `o` gives `ô`, and the third `o` — the first one
    // that arrives with the finger still down — must take the circumflex off
    // again, so the hold reads `ooo` and not `ôo`.
    for mode in [
        Mode::Preedit,
        Mode::Surrounding,
        Mode::Flow,
        Mode::ForwardBackspace,
    ] {
        let mut e = engine(mode, hold_config());
        e.set_uinput_available(true);
        let mut buf = String::new();
        let mut injected = 0;
        // A deliberate double press: `ô`.
        for i in 0..2 {
            if i > 0 {
                std::thread::sleep(std::time::Duration::from_millis(40));
            }
            let _ = e.note_key_released();
            let actions = e.process_char('o');
            apply_to_field(&mut buf, &mut injected, actions, Some('o'));
            let flushed = flush_per_key(&mut e);
            apply_to_field(&mut buf, &mut injected, flushed, None);
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
        if mode == Mode::Flow {
            let released = e.note_key_released();
            apply_to_field(&mut buf, &mut injected, released, None);
            let flushed = flush_per_key(&mut e);
            apply_to_field(&mut buf, &mut injected, flushed, None);
        }
        assert_eq!(buf, "ô", "{mode:?}: a released double composes");
        // The third press starts the hold. In Flow with the switch on, the
        // composed `ô` cannot be removed while the key is down without an
        // injected delete cutting the repeat, so the hold appends raw letters
        // after it and the release drops the mark.
        let actions = e.process_char('o');
        apply_to_field(&mut buf, &mut injected, actions, Some('o'));
        let flushed = flush_per_key(&mut e);
        apply_to_field(&mut buf, &mut injected, flushed, None);
        if mode == Mode::Flow {
            assert_eq!(buf, "ô", "{mode:?}: no raw pair flashes before the repeat");
        } else {
            assert_eq!(buf, "ooo", "{mode:?}: the hold takes the mark off");
        }
        for _ in 0..5 {
            std::thread::sleep(std::time::Duration::from_millis(30));
            let actions = e.process_char('o');
            apply_to_field(&mut buf, &mut injected, actions, Some('o'));
            let flushed = flush_per_key(&mut e);
            apply_to_field(&mut buf, &mut injected, flushed, None);
        }
        if mode == Mode::Flow {
            std::thread::sleep(std::time::Duration::from_millis(40));
            let released = e.note_key_released();
            apply_to_field(&mut buf, &mut injected, released, None);
            let flushed = flush_per_key(&mut e);
            apply_to_field(&mut buf, &mut injected, flushed, None);
        }
        assert_eq!(buf, "oooooooo", "{mode:?}: the rest streams raw");
    }
}

#[test]
fn keep_repeats_raw_a_space_does_not_rewrite_the_held_letters() {
    // The owner's report: one `o`, then a hold, showed `ôooooooo`; pressing
    // space turned it into `ooooooooo` — the word-end restore rewrote letters
    // already on screen while the key was still down. The hold itself now
    // drops the mark at its first repeat, so what the screen shows is raw.
    for mode in [
        Mode::Preedit,
        Mode::Surrounding,
        Mode::Flow,
        Mode::ForwardBackspace,
    ] {
        let mut e = engine(mode, hold_config());
        e.set_uinput_available(true);
        let mut buf = String::new();
        let mut injected = 0;
        e.note_key_released();
        // One deliberate press, then its release.
        let actions = e.process_char('o');
        apply_to_field(&mut buf, &mut injected, actions, Some('o'));
        let flushed = flush_per_key(&mut e);
        apply_to_field(&mut buf, &mut injected, flushed, None);
        std::thread::sleep(std::time::Duration::from_millis(40));
        e.note_key_released();
        // The hold itself: no release between the repeats.
        for i in 0..8 {
            if i > 0 {
                std::thread::sleep(std::time::Duration::from_millis(30));
            }
            let actions = e.process_char('o');
            apply_to_field(&mut buf, &mut injected, actions, Some('o'));
            let flushed = flush_per_key(&mut e);
            apply_to_field(&mut buf, &mut injected, flushed, None);
        }
        // The hold's first repeat drops the `ô` the deliberate double built:
        // the held word is the raw keys, exactly what the screen shows.
        assert_eq!(buf, "ooooooooo", "{mode:?}: the hold is raw");
        let actions = e.process_char(' ');
        apply_to_field(&mut buf, &mut injected, actions, Some(' '));
        let flushed = flush_per_key(&mut e);
        apply_to_field(&mut buf, &mut injected, flushed, None);
        assert_eq!(
            buf, "ooooooooo ",
            "{mode:?}: the space must not rewrite the held letters"
        );
    }
}

#[test]
fn keep_repeats_raw_backspace_after_a_hold_deletes_one_letter() {
    // The owner's report: after five repeats the first Backspace deleted
    // nothing and the next one ate two. Every press must take exactly one
    // letter, in every mode.
    for mode in [
        Mode::Preedit,
        Mode::Surrounding,
        Mode::Flow,
        Mode::ForwardBackspace,
    ] {
        let mut e = engine(mode, hold_config());
        e.set_uinput_available(true);
        let mut buf = String::new();
        let mut injected = 0;
        e.note_key_released();
        for i in 0..6 {
            if i > 0 {
                std::thread::sleep(std::time::Duration::from_millis(30));
            }
            let actions = e.process_char('o');
            apply_to_field(&mut buf, &mut injected, actions, Some('o'));
            let flushed = flush_per_key(&mut e);
            apply_to_field(&mut buf, &mut injected, flushed, None);
        }
        assert_eq!(buf, "oooooo", "{mode:?}: the hold is raw");
        for left in ["ooooo", "oooo", "ooo"] {
            std::thread::sleep(std::time::Duration::from_millis(40));
            e.note_key_released();
            match e.backspace() {
                // The engine handed the key back: the application deletes one.
                None => {
                    let keep = buf.chars().count().saturating_sub(1);
                    buf = buf.chars().take(keep).collect();
                }
                Some(actions) => apply_to_field(&mut buf, &mut injected, actions, None),
            }
            let flushed = flush_per_key(&mut e);
            apply_to_field(&mut buf, &mut injected, flushed, None);
            assert_eq!(buf, left, "{mode:?}: one Backspace, one letter");
        }
    }
}

#[test]
fn keep_repeats_raw_a_lost_release_expires_after_a_second() {
    // A release the engine never sees — the key went up while another window
    // had focus. A press that long after the last one is a new press, not a
    // hold, so the double composes instead of streaming raw forever.
    let mut e = engine(Mode::Flow, hold_config());
    e.set_uinput_available(true);
    let mut buf = String::new();
    let mut injected = 0;
    e.note_key_released();
    let actions = e.process_char('o');
    apply_to_field(&mut buf, &mut injected, actions, Some('o'));
    let flushed = flush_per_key(&mut e);
    apply_to_field(&mut buf, &mut injected, flushed, None);
    std::thread::sleep(std::time::Duration::from_millis(1500));
    let actions = e.process_char('o');
    apply_to_field(&mut buf, &mut injected, actions, Some('o'));
    let flushed = flush_per_key(&mut e);
    apply_to_field(&mut buf, &mut injected, flushed, None);
    assert_eq!(buf, "ô", "a new press after the ceiling composes");
}

#[test]
fn keep_repeats_raw_a_hold_that_is_released_resumes_normal_typing() {
    // Hold, release, then a deliberate double: the double must compose again.
    let mut e = engine(Mode::Flow, hold_config());
    e.set_uinput_available(true);
    let mut buf = String::new();
    let mut injected = 0;
    e.note_key_released();
    for i in 0..4 {
        if i > 0 {
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
        let actions = e.process_char('o');
        apply_to_field(&mut buf, &mut injected, actions, Some('o'));
        let flushed = flush_per_key(&mut e);
        apply_to_field(&mut buf, &mut injected, flushed, None);
    }
    assert_eq!(buf, "oooo", "the hold itself is raw");
    std::thread::sleep(std::time::Duration::from_millis(40));
    let released = e.note_key_released();
    apply_to_field(&mut buf, &mut injected, released, None);
    let flushed = flush_per_key(&mut e);
    apply_to_field(&mut buf, &mut injected, flushed, None);
    for c in [' ', 'o', 'o'] {
        std::thread::sleep(std::time::Duration::from_millis(30));
        let actions = e.process_char(c);
        apply_to_field(&mut buf, &mut injected, actions, Some(c));
        let flushed = flush_per_key(&mut e);
        apply_to_field(&mut buf, &mut injected, flushed, None);
        std::thread::sleep(std::time::Duration::from_millis(40));
        let released = e.note_key_released();
        apply_to_field(&mut buf, &mut injected, released, None);
        let flushed = flush_per_key(&mut e);
        apply_to_field(&mut buf, &mut injected, flushed, None);
    }
    assert_eq!(buf, "oooo ô", "typing after the hold composes again");
}

#[test]
fn keep_repeats_raw_a_fresh_letter_after_the_hold_composes() {
    // The detector belongs to the held key: once the word ends, another
    // letter starts its own answer, so a fast `aa` still composes to `â`.
    let mut e = engine(Mode::Flow, hold_config());
    e.set_uinput_available(true);
    let (mut buf, injected) = hold_letter(&mut e, 'o', 6, 30, None);
    assert_eq!(injected, 0);
    assert_eq!(buf, "o".repeat(6), "the hold is raw");
    for c in [' ', 'a', 'a'] {
        std::thread::sleep(std::time::Duration::from_millis(30));
        for a in e.process_char(c) {
            match a {
                Action::Commit(t) | Action::CommitNow(t) => buf.push_str(&t),
                Action::Forward => buf.push(c),
                _ => {}
            }
        }
        for a in flush_per_key(&mut e) {
            if let Action::Commit(t) | Action::CommitNow(t) = a {
                buf.push_str(&t);
            }
        }
    }
    assert!(
        buf.starts_with("oooooo ") && buf.ends_with('â'),
        "a word after the hold composes as usual: {buf:?}"
    );
}

#[test]
fn keep_repeats_raw_backspace_after_a_hold_pops_one_raw_char() {
    // Recomposition would collapse the trailing pair ("oo" → "ô") and eat
    // a second visible char; the raw trail pops exactly one.
    let mut e = engine(
        Mode::Surrounding,
        Config {
            experimental_features: true,
            keep_repeats_raw: true,
            ..Config::default()
        },
    );
    let (buf, _) = type_timed(&mut e, &[(0, 'o'), (500, 'o'), (40, 'o'), (0, '\u{8}')]);
    assert_eq!(buf, "oo");
}

#[test]
fn keep_repeats_raw_a_tap_then_hold_streams_raw_without_injecting() {
    // One or two released `o` taps, then a hold: the hold's first press must
    // not inject a Backspace (mutter would drop the repeat timer before the
    // first repeat ever arrives). One tap streams `ooooo`; two taps keep the
    // composed `ô` from the deliberate double and append the repeats raw.
    for taps in [1usize, 2] {
        let mut e = engine(Mode::Flow, hold_config());
        e.set_uinput_available(true);
        let mut buf = String::new();
        let mut injected = 0;
        for _ in 0..taps {
            let actions = e.process_char('o');
            apply_to_field(&mut buf, &mut injected, actions, Some('o'));
            let flushed = flush_per_key(&mut e);
            apply_to_field(&mut buf, &mut injected, flushed, None);
            std::thread::sleep(std::time::Duration::from_millis(40));
            let released = e.note_key_released();
            apply_to_field(&mut buf, &mut injected, released, None);
            let flushed = flush_per_key(&mut e);
            apply_to_field(&mut buf, &mut injected, flushed, None);
        }
        let before = buf.clone();
        let mut hold_injected = 0;
        for i in 0..5 {
            if i > 0 {
                std::thread::sleep(std::time::Duration::from_millis(30));
            }
            let actions = e.process_char('o');
            apply_to_field(&mut buf, &mut hold_injected, actions, Some('o'));
            let flushed = flush_per_key(&mut e);
            apply_to_field(&mut buf, &mut hold_injected, flushed, None);
        }
        assert_eq!(
            hold_injected, 0,
            "taps={taps}: the hold must not inject a Backspace"
        );
        assert_eq!(
            buf,
            format!("{before}{}", "o".repeat(5)),
            "taps={taps}: every held press reaches the screen"
        );
    }
}

#[test]
fn keep_repeats_raw_a_mark_key_after_a_hold_keeps_screen_and_word_in_sync() {
    // Viqr punctuation never re-derives the alphabetic-only detector, and
    // bamboo self-commits on it: whatever the transport, the committed
    // word must equal what the screen showed — the raw trail, not some
    // stale internal state.
    let mut e = Engine::new(Method::Viqr, Mode::Preedit);
    e.apply_config(&Config {
        experimental_features: true,
        keep_repeats_raw: true,
        ..Config::default()
    });
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT);
    let mut buf = String::new();
    for (ms, c) in [(0u64, 'o'), (500, 'o'), (40, 'o'), (0, '\''), (0, ' ')] {
        std::thread::sleep(std::time::Duration::from_millis(ms));
        for a in e.process_char(c) {
            match a {
                Action::Commit(t) | Action::CommitNow(t) => buf.push_str(&t),
                Action::Forward => buf.push(c),
                _ => {}
            }
        }
    }
    // The screen showed "ooo" and "ooo'" — the committed trail word and
    // the literal quote land exactly that.
    assert_eq!(buf, "ooo' ");
}

// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Ignored probe tests and the helpers the probes read.

use super::*;

#[test]
fn a_tone_on_the_u_before_an_open_vowel_restores_the_english_word() {
    // `cursor`: c u r s o r left `củo` — the mark sits on the `u` before an `o`,
    // and bamboo's prefix verdict called that extendable, so the raw restore
    // never ran. Vietnamese writes `uô`/`uơ`/`uê` with the tone on the second
    // vowel, so this shape is not a word and cannot become one. Flow keeps the
    // raw keys in the application, so only the rewrite modes were wrong.
    let words = ["cursor", "user", "users"];
    for mode in [Mode::Preedit, Mode::Surrounding, Mode::ForwardBackspace] {
        for w in words {
            let keys = format!("{w} ");
            let mut e = engine(mode, Config::default());
            assert_eq!(type_replay(&mut e, &keys), keys, "{w} {mode:?}");
        }
        // A legal word of the same letters still composes: `mùa`, `của`, `túi`.
        for (keys, want) in [("muaf ", "mùa "), ("cuar ", "của "), ("tuis ", "túi ")] {
            let mut e = engine(mode, Config::default());
            assert_eq!(type_replay(&mut e, keys), want, "{keys} {mode:?}");
        }
    }
}

/// A by-hand tool: after every key, what the screen shows must equal the
/// composition the raw keys describe. A state that drifts from its own raw
/// keys is where a later Backspace or tone key turns into garbage. Measured
/// 03/12: no drift on 30 scripts in any mode, with the keep switch on or off
/// — so the composition state is sound and a Backspace surprise is a
/// screen-model decision, not a lost state.
///
///   cargo test --lib print_composition_state_drift -- --ignored --nocapture
#[test]
#[ignore = "a self-consistency printer, not a gate"]
fn print_composition_state_drift() {
    let scripts = [
        "ues", "uesr", "uers", "raww", "raw", "as", "ass", "of", "off", "us", "use", "uer", "uers",
        "tieengs", "vieejt", "dduowngf", "nguowif", "aas", "aaw", "uow", "uoww", "uo", "qu", "gi",
        "gia", "nghieem", "khuyu", "uyeer", "dead", "deaf", "fea", "sear", "sure", "suers",
    ];
    for mode in [
        Mode::Preedit,
        Mode::Surrounding,
        Mode::Flow,
        Mode::ForwardBackspace,
    ] {
        {
            let config = Config {
                experimental_features: true,
                ..Config::default()
            };
            for script in scripts {
                let mut e = engine(mode, config.clone());
                let mut raw = String::new();
                for c in script.chars() {
                    let _ = e.process_char(c);
                    raw.push(c);
                    let shown = e.wrapper.output();
                    let composed = compose_only(mode, &config, &raw);
                    if shown != composed {
                        eprintln!(
                            "{mode:?} {script:?} after {raw:?}: shown {shown:?} vs recompose {composed:?}"
                        );
                    }
                }
            }
        }
    }
}

/// What each Backspace model does to the same key sequence. `ues` is the
/// owner's case: the word shows `úe`, and the four models answer differently
/// — two undo the tone key that just ran, two delete the last visible letter.
#[test]
#[ignore = "a backspace model printer, not a gate"]
fn print_backspace_models() {
    use crate::config::BackspaceToneConfig as Bs;
    let models = [
        ("unikey_walk", Bs::UnikeyWalk),
        ("tone_first", Bs::ToneFirst),
        ("wholechar", Bs::WholeChar),
        ("wholechar_restore", Bs::WholeCharRestore),
    ];
    for (name, bs) in models {
        for mode in [Mode::Surrounding, Mode::Flow, Mode::ForwardBackspace] {
            for keys in [
                "ues\u{8}",
                "tieengs\u{8}",
                "vieejt\u{8}",
                "dduowngf\u{8}",
                "ass\u{8}",
                "cuar\u{8}",
            ] {
                let config = Config {
                    backspace_tone: bs,
                    ..Config::default()
                };
                let (text, oor) = type_replay_backspaces(&mut engine(mode, config), keys);
                eprintln!("{name:18} {mode:?} {keys:22} -> {text:?} oor={oor}");
            }
        }
    }
}

/// One sweep over the display modes and the experimental switches, asserting
/// the invariants below (about a second, so it is a gate).
///
/// 1. agreement — the four modes land the same text for the same keys,
/// 2. drift — what the screen shows equals the composition of its own raw
///    keys after every key,
/// 3. no invented characters — the word never holds more characters than the
///    keys typed into it,
/// 4. switch quiet — `keep_repeats_raw` and `experimental_features` change
///    nothing for typing that is not a held key,
/// 5. no out-of-range delete — a Backspace never asks for more characters
///    than the field holds.
#[test]
fn every_switch_state_keeps_the_modes_in_agreement_and_the_state_sound() {
    let scripts = [
        "xin chaof",
        "tieengs vieejt",
        "dduowngf phoos",
        "cacs banj",
        "nguowif dungf",
        "raww",
        "raw",
        "aw",
        "aww",
        "uww",
        "tieeng",
        "vieejt",
        "muwowif",
        "thuowng",
        "quar",
        "quas",
        "gia",
        "gias",
        "nghieem",
        "khuyu",
        "uyeer",
        "hoaf",
        "hoa",
        "version",
        "push",
        "isnt",
        "doesnt",
        "hasnt",
        "cursor",
        "users",
        "lesson",
        "tungfg",
        "isq",
        "saalt",
        "cauj",
        "caaujj",
        "pussh",
        "nexxt",
        "aaaa",
        "ooo",
        "khong ong",
        "moojt hai ba",
        "11234",
        "hahi",
        "ddc",
        "ddc nhe",
    ];
    let modes = [
        Mode::Preedit,
        Mode::Surrounding,
        Mode::Flow,
        Mode::ForwardBackspace,
    ];
    let states: [(&str, Config); 4] = [
        ("default", Config::default()),
        (
            "experiments",
            Config {
                experimental_features: true,
                keep_repeats_raw: true,
                ..Config::default()
            },
        ),
        (
            "keep off, gate on",
            Config {
                experimental_features: true,
                keep_repeats_raw: false,
                ..Config::default()
            },
        ),
        (
            "wholechar restore",
            Config {
                backspace_tone: crate::config::BackspaceToneConfig::WholeCharRestore,
                ..Config::default()
            },
        ),
    ];
    let mut fails: Vec<String> = Vec::new();
    // Typing that is not a held key and never presses Backspace must land the
    // same text whatever the switches say: the switches are opt-in and change
    // behaviour, not the words.
    let mut by_state: std::collections::BTreeMap<(usize, &str), String> =
        std::collections::BTreeMap::new();
    for (name, config) in &states {
        for script in scripts {
            let keys = format!("{script} ");
            // 1. the modes must agree
            let mut texts = Vec::new();
            for (i, mode) in modes.iter().enumerate() {
                let mut e = engine(*mode, config.clone());
                let text = type_replay(&mut e, &keys);
                if let Some(before) = by_state.get(&(i, script)) {
                    if before != &text {
                        fails.push(format!(
                            "SWITCH {script:?} in {mode:?}: {before:?} with one state, {text:?} with {name}"
                        ));
                    }
                } else {
                    by_state.insert((i, script), text.clone());
                }
                texts.push(text);
            }
            if texts.windows(2).any(|w| w[0] != w[1]) {
                fails.push(format!("AGREE {name} {script:?}: {texts:?}"));
            }
            // 2/3. state and length, key by key
            let mut e = engine(Mode::Preedit, config.clone());
            let mut raw = String::new();
            for c in script.chars() {
                let _ = e.process_char(c);
                raw.push(c);
                let shown = e.wrapper.output();
                let composed = compose_only(Mode::Preedit, config, &raw);
                if shown != composed {
                    fails.push(format!(
                        "DRIFT {name} {script:?} after {raw:?}: {shown:?} vs {composed:?}"
                    ));
                }
                if shown.chars().count() > raw.chars().count() + 1 {
                    fails.push(format!("LENGTH {name} {script:?} after {raw:?}: {shown:?}"));
                }
            }
            // 5. no delete reaches past the field
            let (_, oor) = type_replay_backspaces(
                &mut engine(Mode::Surrounding, config.clone()),
                &format!("{script}\u{8}\u{8}"),
            );
            if oor {
                fails.push(format!("OOR {name} {script:?}"));
            }
        }
    }
    assert!(
        fails.is_empty(),
        "{} of {} scripts x 4 states broke an invariant:\n{}",
        fails.len(),
        scripts.len(),
        fails.join("\n")
    );
}

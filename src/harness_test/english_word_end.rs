// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! English words a lenient prefix verdict used to keep composed.
//!
//! bamboo's prefix answer is what keeps a word still being typed composed
//! (`đuo` on its way to `được`), so the engine cannot simply require a whole
//! syllable. A vowel group or a final no Vietnamese syllable writes is not
//! something the next key turns into one, though, and once the word is closed
//! the raw keys are what the user meant.

use super::*;

/// Every lowercase word of the machine's list that closed on a group no
/// syllable writes: the `-ye`/`-ie` tails (`yes`, `diets`, `died`), the `ue`
/// tail (`guest`), `k` as a final (`ask`), the `uo`/`eu`/`uu` open tails, and
/// `girfriend`, whose `f` and `r` a tone key made redundant while a vowel
/// followed them.
const WORDS: [&str; 38] = [
    "ask",
    "bask",
    "buxom",
    "buyer",
    "buyers",
    "byers",
    "cask",
    "deus",
    "died",
    "diets",
    "dyed",
    "dyer",
    "dyers",
    "dyes",
    "girfriend",
    "guest",
    "guru",
    "guyer",
    "guyers",
    "huron",
    "liens",
    "lyre",
    "mask",
    "myers",
    "peru",
    "purest",
    "pyre",
    "pyrex",
    "quiets",
    "risen",
    "rufous",
    "rufus",
    "siren",
    "sirens",
    "task",
    "truest",
    "vixen",
    "yes",
];

/// The word end gives the raw keys back in every display mode.
#[test]
fn an_english_word_comes_back_as_typed() {
    for mode in MODES {
        for w in WORDS {
            let typed = format!("{w} ");
            assert_eq!(
                screen_in(Method::Telex, mode, &typed),
                typed,
                "{w} in {mode:?}"
            );
        }
    }
}

/// The method's own escape is a lost key the user asked for: the doubled mark
/// key right after itself, kept composed even though `j` closes nothing.
#[test]
fn the_doubled_key_escape_still_loses_its_one_key() {
    for mode in MODES {
        for (typed, want) in [
            ("pass ", "pas "),
            ("coffee ", "cofee "),
            ("nexxt ", "next "),
            ("pussh ", "push "),
            ("too ", "tô "),
        ] {
            assert_eq!(
                screen_in(Method::Telex, mode, typed),
                want,
                "{typed} in {mode:?}"
            );
        }
    }
}

/// Vietnamese words bamboo only calls a prefix stay composed: `gièm` is `gi` +
/// `èm`, and `Đắk Lắk` is the one `k` a syllable may end on.
#[test]
fn a_vietnamese_word_that_is_only_a_prefix_stays_composed() {
    for mode in MODES {
        for (keys, want) in [
            ("gieesng ", "giếng "),
            ("gieengf ", "giềng "),
            ("gieeng ", "giêng "),
            ("giemf ", "gièm "),
            ("giuwowngf ", "giường "),
            ("thuowr ", "thuở "),
            ("tuaanf ", "tuần "),
            ("khuya ", "khuya "),
            ("khuyru ", "khuỷu "),
            ("quyeets ", "quyết "),
            ("nguowif ", "người "),
            ("ddawsk lawsk ", "đắk lắk "),
        ] {
            assert_eq!(
                screen_in(Method::Telex, mode, keys),
                want,
                "{keys} in {mode:?}"
            );
        }
    }
}

/// A final consonant no syllable writes needs no space: the key that types it
/// gives the raw word back.
#[test]
fn a_final_no_syllable_has_comes_back_at_once() {
    for mode in MODES {
        for w in [
            "ask", "bask", "cask", "dusk", "husk", "mask", "musk", "rusk", "task", "tusk",
        ] {
            assert_eq!(screen_in(Method::Telex, mode, w), w, "{w} in {mode:?}");
        }
    }
}

/// A vowel group a later key can still repair keeps the word composed until the
/// word end: `uo` becomes `uô` by typing `o` again.
#[test]
fn a_group_a_later_key_repairs_waits_for_the_word_end() {
    for mode in MODES {
        assert_eq!(screen_in(Method::Telex, mode, "dduo"), "đuo", "{mode:?}");
        assert_eq!(screen_in(Method::Telex, mode, "dduo "), "dduo ", "{mode:?}");
    }
}

/// Enter, Tab and a caret key close the word for the committing modes too: the
/// shape gives its keys back there exactly as it does on a space, because the
/// reset now asks the word end the same question. `ýe` then Enter used to stay.
#[test]
fn the_keys_come_back_on_enter_and_tab_too() {
    for mode in MODES {
        for (script, want) in [
            ("yes\n", "yes\n"),
            ("yes\t", "yes\t"),
            ("yes>", "yes"),
            ("tiengs\n", "tiengs\n"),
        ] {
            assert_eq!(
                screen_in(Method::Telex, mode, script),
                want,
                "{script:?} in {mode:?}"
            );
        }
    }
}

/// A word that composes normally is untouched: the reset only rewrites the
/// shapes a space would give back as keys.
#[test]
fn a_valid_word_is_untouched_on_enter_and_tab() {
    for mode in MODES {
        assert_eq!(
            screen_in(Method::Telex, mode, "vieejt\n"),
            "việt\n",
            "mode={mode:?}"
        );
        assert_eq!(
            screen_in(Method::Telex, mode, "chaof\t"),
            "chào\t",
            "mode={mode:?}"
        );
    }
}

/// A mark that lands on the `y` of a `ye` cluster is misplaced the same way
/// `lìe` is, so the word shows its keys while typing instead of holding `ýe`
/// until a terminator: `yes`, `myself`, `yesterday`.
#[test]
fn a_mark_on_the_y_of_ye_shows_the_keys_while_typing() {
    for mode in MODES {
        for word in ["yes", "myself", "yesterday", "lyre", "pyre", "dyer"] {
            assert_eq!(
                screen_in(Method::Telex, mode, word),
                word,
                "{word} in {mode:?}"
            );
            assert_eq!(
                screen_in(Method::Telex, mode, &format!("{word} ")),
                format!("{word} "),
                "{word} + space in {mode:?}"
            );
        }
    }
}

/// A shape that only a terminator can settle still waits for it: `died` holds
/// `đie` while typing, because `đie` is also the way to `điê` and only the next
/// key tells them apart.
#[test]
fn an_untoned_group_still_waits_for_the_terminator() {
    for mode in MODES {
        assert_eq!(
            screen_in(Method::Telex, mode, "died"),
            "đie",
            "mode={mode:?}"
        );
        assert_eq!(
            screen_in(Method::Telex, mode, "died "),
            "died ",
            "mode={mode:?}"
        );
    }
}

/// English words whose shape no Vietnamese word begins with give their keys
/// back on the key that creates it, not at the terminator: `guét`, `pẻu`,
/// `puét`, `đye` and the plain letters under them belong to no word.
#[test]
fn a_shape_no_word_begins_with_gives_its_keys_back_at_once() {
    for mode in MODES {
        for word in [
            "guest", "guru", "peru", "purest", "truest", "rufus", "quiets", "buyer", "buyers",
            "dyed", "guyer", "guyers",
        ] {
            assert_eq!(
                screen_in(Method::Telex, mode, word),
                word,
                "{word} in {mode:?}"
            );
        }
    }
}

/// The shapes the rule must leave alone: the abbreviation `đc` is too short,
/// `ddroo` and `dduow` still hold a modifier key on its way to `đrô` and `đươ`,
/// and `quet`, `ddiem`, `ruou` are on the way to real words.
#[test]
fn a_vietnamese_shape_keeps_its_composition() {
    for mode in MODES {
        for (script, want) in [
            ("ddc", "đc"),
            ("ddroo", "đroo"),
            ("dduow", "đươ"),
            ("quet", "quet"),
            ("ddiem", "điem"),
            ("ruou", "ruou"),
            ("quyet", "quyet"),
        ] {
            assert_eq!(
                screen_in(Method::Telex, mode, script),
                want,
                "{script:?} in {mode:?}"
            );
        }
    }
}

/// A word the engine already gave its keys back to keeps them at the
/// terminator, even when bamboo calls its composed shape a syllable: `perest`
/// composes to a `pết` the shape check accepts, and the space landed `pết`
/// under a screen holding `perest`.
#[test]
fn the_keys_on_screen_outlast_a_shape_the_check_would_accept() {
    for mode in MODES {
        for word in ["perest", "peest"] {
            assert_eq!(
                screen_in(Method::Telex, mode, &format!("{word} ")),
                format!("{word} "),
                "{word} in {mode:?}"
            );
        }
    }
}

/// The "âm đầu mở rộng" row decides which rare onsets compose: off returns
/// z and p to their keys like before the row existed, z & p lets the two
/// loanword onsets keep their syllable, and all four adds f, j and w.
#[test]
fn the_onset_row_picks_which_rare_onsets_compose() {
    use crate::config::ExtendedOnsetsConfig as O;
    let screen = |mode: Mode, onsets: O, keys: &str| {
        let mut app = new_app_onsets(
            Method::Telex,
            mode,
            Client::Direct,
            BackspaceToneConfig::WholeChar,
            false,
            onsets,
        );
        for c in keys.chars() {
            app.key(script_key(c));
            after_key(&mut app, Pace::Slow, c);
        }
        app.settle();
        app.screen()
    };
    for mode in [Mode::Preedit, Mode::Flow] {
        // Off: as before the row existed, z and p go back to their keys.
        assert_eq!(screen(mode, O::Off, "zoong "), "zoong ", "{mode:?}");
        assert_eq!(screen(mode, O::Off, "puns "), "puns ", "{mode:?}");
        assert_eq!(screen(mode, O::Off, "peets "), "peets ", "{mode:?}");
        assert_eq!(screen(mode, O::Off, "fuwng "), "fuwng ", "{mode:?}");
        // z & p: the loanword onsets compose, f, j and w do not. A p word
        // with a shape key and a tone key is still two keys over its letters
        // (`peets`, `pawsk`), so the bound counts mark keys, not letters.
        assert_eq!(screen(mode, O::Zp, "zoong "), "zông ", "{mode:?}");
        assert_eq!(screen(mode, O::Zp, "puns "), "pún ", "{mode:?}");
        assert_eq!(screen(mode, O::Zp, "peets "), "pết ", "{mode:?}");
        assert_eq!(screen(mode, O::Zp, "pawsk "), "pắk ", "{mode:?}");
        assert_eq!(screen(mode, O::Zp, "puyeenr "), "puyển ", "{mode:?}");
        assert_eq!(screen(mode, O::Zp, "fuwng "), "fuwng ", "{mode:?}");
        // f, j and w only: they compose, z and p go back to their keys.
        assert_eq!(screen(mode, O::Fjw, "fuwng "), "fưng ", "{mode:?}");
        assert_eq!(screen(mode, O::Fjw, "juans "), "juán ", "{mode:?}");
        assert_eq!(screen(mode, O::Fjw, "zoong "), "zoong ", "{mode:?}");
        assert_eq!(screen(mode, O::Fjw, "peets "), "peets ", "{mode:?}");
        // All four: f, j and w compose too.
        assert_eq!(screen(mode, O::All, "zoong "), "zông ", "{mode:?}");
        assert_eq!(screen(mode, O::All, "fuwng "), "fưng ", "{mode:?}");
        assert_eq!(screen(mode, O::All, "juans "), "juán ", "{mode:?}");
        // And the English words stay as typed in every row.
        for onsets in [O::Off, O::Zp, O::Fjw, O::All] {
            assert_eq!(screen(mode, onsets, "perest "), "perest ", "{mode:?}");
            assert_eq!(screen(mode, onsets, "guest "), "guest ", "{mode:?}");
        }
    }
}

/// With the onset row off, a z or p word the dead-end rule would hand back
/// still composes when its letters begin no English word Telex marks:
/// `zậy`, `zụng`, `ziết` are Vietnamese typing, `pest`, `pens`, `zest`,
/// `zoom` are English and stay as typed.
#[test]
fn the_rare_onsets_keep_the_words_no_english_word_collides_with() {
    use crate::config::ExtendedOnsetsConfig as O;
    let screen = |mode: Mode, onsets: O, keys: &str| {
        let mut app = new_app_onsets(
            Method::Telex,
            mode,
            Client::Direct,
            BackspaceToneConfig::WholeChar,
            false,
            onsets,
        );
        for c in keys.chars() {
            app.key(script_key(c));
            after_key(&mut app, Pace::Slow, c);
        }
        app.settle();
        app.screen()
    };
    for mode in [Mode::Preedit, Mode::Flow] {
        for (keys, want) in [
            ("zaayj ", "zậy "),
            ("zungj ", "zụng "),
            ("zieets ", "ziết "),
            ("zuwng ", "zưng "),
            // The p side of the same list: b written with p.
            ("puowir ", "pưởi "),
            ("puowcs ", "pước "),
        ] {
            assert_eq!(screen(mode, O::Off, keys), want, "{keys:?} off in {mode:?}");
        }
        for (keys, want) in [
            ("pest ", "pest "),
            ("pens ", "pens "),
            ("zest ", "zest "),
            ("zoom ", "zoom "),
            // p words that collide with an English word: English wins.
            ("peets ", "peets "),
            ("pawsk ", "pawsk "),
            ("pinhf ", "pinhf "),
        ] {
            assert_eq!(screen(mode, O::Off, keys), want, "{keys:?} off in {mode:?}");
        }
        // And the row still wins where it says more: zông is out of the
        // off list (an English word marks zorn), so the row turns it on.
        assert_eq!(screen(mode, O::Zp, "zoong "), "zông ", "{mode:?}");
    }
}

/// The shape checks read letters, not case: `LIFE` leaves `LÌE`, the same
/// misplaced mark as `lìe`, so the keys come back while typing in either case,
/// and a Vietnamese word in capitals stays composed.
#[test]
fn an_uppercase_word_gets_the_same_verdict_as_a_lowercase_one() {
    for mode in MODES {
        for (keys, want) in [
            ("LIFE", "LIFE"),
            ("Life", "Life"),
            ("lIfe", "lIfe"),
            ("YES", "YES"),
            ("TIEENGS", "TIẾNG"),
            ("Tieengs", "Tiếng"),
            ("GUEST", "GUEST"),
            ("PEREST", "PEREST"),
        ] {
            assert_eq!(
                screen_in(Method::Telex, mode, keys),
                want,
                "{keys} in {mode:?}"
            );
        }
    }
    // A rare onset word in capitals composes like the lowercase one.
    use crate::config::ExtendedOnsetsConfig as O;
    let screen = |mode: Mode, onsets: O, keys: &str| {
        let mut e = Engine::new(Method::Telex, mode);
        e.apply_config(&Config {
            method: method_config(Method::Telex),
            mode: mode.into(),
            backspace_tone: BackspaceToneConfig::WholeChar,
            extended_onsets: onsets,
            ..Config::default()
        });
        e.set_client(Some("gtk4-im:test".into()));
        e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
        e.set_uinput_available(true);
        let mut app = App {
            e,
            buf: Vec::new(),
            cursor: 0,
            preedit: String::new(),
            dropped: 0,
            stuck: false,
            swallow: false,
            log: Vec::new(),
            rewrites: Vec::new(),
            swallowed: 0,
        };
        for c in keys.chars() {
            app.key(script_key(c));
            after_key(&mut app, Pace::Slow, c);
        }
        app.settle();
        app.screen()
    };
    for mode in MODES {
        for (keys, want) in [("PEETS", "PẾT"), ("PAWSK", "PẮK"), ("ZOONG", "ZÔNG")] {
            assert_eq!(screen(mode, O::Zp, keys), want, "{keys} in {mode:?}");
        }
        assert_eq!(screen(mode, O::Off, "PEETS"), "PEETS", "{mode:?}");
    }
}

/// The "âm đầu mở rộng" row widens the onset only: a word that no Vietnamese
/// syllable could be stays English and returns its keys in every mode.
/// `fỉe` (from `fire`) used to stay composed in Preedit because the onset
/// guard kept any f/j/w word, while the inline modes gave `fire` back; the
/// Microsoft layout `fi#ar@g` split the same way. A real syllable on the row
/// (`zông`, `fưng`, `juán`, `pết`) composes in every mode that has the engine
/// on, and OFF keeps the keys.
#[test]
fn the_extended_onset_composition_agrees_in_every_mode() {
    use crate::config::ExtendedOnsetsConfig as O;
    const ALL_MODES: [Mode; 5] = [
        Mode::Preedit,
        Mode::Surrounding,
        Mode::Flow,
        Mode::ForwardBackspace,
        Mode::Off,
    ];
    let screen = |method: Method, mode: Mode, onsets: O, keys: &str| {
        let mut app = new_app_onsets(
            method,
            mode,
            Client::Direct,
            BackspaceToneConfig::WholeChar,
            false,
            onsets,
        );
        for c in keys.chars() {
            app.key(script_key(c));
            after_key(&mut app, Pace::Slow, c);
        }
        app.settle();
        app.screen()
    };
    for mode in ALL_MODES {
        for (method, onsets, keys, ime) in [
            // English words stay raw on the row, as everywhere else.
            (Method::Telex, O::All, "fire", "fire"),
            (Method::Telex, O::All, "fire ", "fire "),
            (Method::TelexW, O::All, "fwjw ", "fwjw "),
            (Method::MsLayout, O::All, "fi#ar@g ", "fi#ar@g "),
            (Method::MsLayout, O::All, "fa)0s0i ", "fa)0s0i "),
            (Method::MsLayout, O::All, "fi#a ", "fi#a "),
            // An extended onset is one letter: a consonant cluster after it
            // and a second vowel group (`fdfa@h!`, `pd$iiespa`) stay raw.
            (Method::MsLayout, O::All, "fdfa@h!", "fdfa@h!"),
            (Method::MsLayout, O::All, "fdfa@h! ", "fdfa@h! "),
            (Method::MsLayout, O::All, "pd$iiespa", "pd$iiespa"),
            (Method::MsLayout, O::All, "pd$iiespa ", "pd$iiespa "),
            // A digit in the composed word is never an extended onset syllable.
            (Method::MsLayout, O::All, "ja)8", "ja)8"),
            (Method::MsLayout, O::All, "fa)8", "fa)8"),
            (Method::MsLayout, O::All, "jeex)8", "jeex)8"),
            // A syllable the row's onset can carry stays composed.
            (Method::Telex, O::All, "zoong ", "zông "),
            (Method::Telex, O::All, "fuwng ", "fưng "),
            (Method::Telex, O::All, "juans ", "juán "),
            (Method::Telex, O::Zp, "peets ", "pết "),
            (Method::Telex, O::Off, "zậy ", "zậy "),
        ] {
            let want = if mode == Mode::Off { keys } else { ime };
            assert_eq!(
                screen(method, mode, onsets, keys),
                want,
                "{keys:?} with {method:?} {onsets:?} in {mode:?}"
            );
        }
    }
}

/// A tone that landed on a word with an extended onset and a foreign letter
/// still in it restores the raw keys in every mode. `f}of` on Telex/Telex W
/// with the onset row on and the bracket option on left Preedit showing
/// `fỪo` while the inline modes restored `f}of`; the onset guard now lets an
/// invalid tone-carrying word fall through to the same restore everywhere,
/// while a real extended-onset syllable (`fuwaf` -> `fừa`) still composes.
#[test]
fn an_extended_onset_tone_with_a_foreign_letter_restores_in_every_mode() {
    use crate::config::{BracketConfig, ExtendedOnsetsConfig as O, W2uConfig};
    const ALL_MODES: [Mode; 5] = [
        Mode::Preedit,
        Mode::Surrounding,
        Mode::Flow,
        Mode::ForwardBackspace,
        Mode::Off,
    ];
    let screen = |method: Method, mode: Mode, keys: &str| {
        let c = Config {
            method: method_config(method),
            mode: mode.into(),
            bracket: BracketConfig::NonStart,
            w2u: W2uConfig::NonStart,
            extended_onsets: O::Fjw,
            ..Config::default()
        };
        let mut app = new_app_method(
            method,
            mode,
            Client::Direct,
            BackspaceToneConfig::WholeChar,
            false,
        );
        app.e.apply_config(&c);
        for ch in keys.chars() {
            app.key(script_key(ch));
            after_key(&mut app, Pace::Slow, ch);
        }
        app.settle();
        app.screen()
    };
    for method in [Method::Telex, Method::TelexW] {
        for mode in ALL_MODES {
            for (keys, ime) in [("f}of", "f}of"), ("f}of ", "f}of "), ("fuwaf ", "fừa ")] {
                let want = if mode == Mode::Off { keys } else { ime };
                assert_eq!(
                    screen(method, mode, keys),
                    want,
                    "{keys:?} with {method:?} in {mode:?}"
                );
            }
        }
    }
}

/// A Backspace that shortens a word to a shape no Vietnamese syllable writes
/// gives the keys back on the same key, the way typing that shape does.
/// Flow's recomposition skipped the shape check, so `đnaa` plus one
/// Backspace showed `đna` against `ddna` in the other three modes, and the
/// keys typed after stayed composed (`đnas`).
#[test]
fn a_backspace_into_an_impossible_shape_returns_the_keys() {
    for mode in MODES {
        for (keys, want) in [
            ("ddnaa\u{8}", "ddna"),
            ("ddnaa\u{8}\u{8}", "ddn"),
            ("ddnaa\u{8}s", "ddnas"),
            ("ddnaa\u{8} ", "ddna "),
            ("ddnesaa\u{8}", "ddnesa"),
            ("ddnosaa\u{8}", "ddnosa"),
        ] {
            assert_eq!(
                screen_in(Method::Telex, mode, keys),
                want,
                "{keys:?} in {mode:?}"
            );
        }
    }
}

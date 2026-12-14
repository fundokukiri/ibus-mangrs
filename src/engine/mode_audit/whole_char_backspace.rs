// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! "Xóa từng ký tự" deletes one character of the screen, whatever the word.
//!
//! The whole-char model pops raw keys until the recomposition matches the
//! shortened text, and rebuilds the composition from re-encoded keys when no
//! prefix does. Some words reach neither: the tone sits where this machine
//! would not place it if typed again, so the shortened text is not typeable at
//! all (`choác` minus `c` is `choá`, which it types `chóa`). The press used to
//! fall back to popping the tone key, which took the mark off and left the
//! letter: choác became choac instead of choá.

use super::*;

/// The syllables of the dictionary whose shortened form no key order reaches.
const TONE_PLACED_OUT_OF_REACH: [&str; 128] = [
    "buýt", "choài", "choác", "choán", "choãi", "choạc", "choại", "choẹt", "doãn", "hoài", "hoàn",
    "hoác", "hoán", "hoáy", "hoãn", "hoét", "hoại", "hoạn", "hoạt", "hoải", "hoẹt", "huýt",
    "khoác", "khoái", "khoán", "khoát", "khoáy", "khoèo", "khoét", "khoải", "khoản", "khuỵu",
    "khuỷu", "loài", "loàn", "loát", "loét", "loại", "loạn", "loạt", "loẹt", "nghoèo", "ngoài",
    "ngoàm", "ngoác", "ngoái", "ngoáy", "ngoãn", "ngoèo", "ngoéo", "ngoét", "ngoạc", "ngoại",
    "ngoạm", "ngoạn", "ngoạy", "ngoải", "ngoảy", "ngoẹo", "ngoẻn", "ngoẻo", "nguýt", "nhoài",
    "nhoàm", "nhoáy", "nhoét", "nhoẹt", "nhoẻn", "noãn", "oài", "oàm", "oái", "oán", "oát", "oại",
    "oạp", "oải", "oản", "soài", "soàn", "soái", "soán", "soát", "soạn", "soạt", "soải", "suýt",
    "suỵt", "thoàn", "thoái", "thoán", "thoát", "thoại", "thoạt", "thoải", "toài", "toàn", "toác",
    "toái", "toán", "toát", "toét", "toạc", "toại", "toản", "toẹt", "tuýp", "tuýt", "xoài", "xoàm",
    "xoàn", "xoát", "xoáy", "xoèn", "xoét", "xoạc", "xoạt", "xoải", "xoẹt", "xuýt", "đoài", "đoàn",
    "đoác", "đoái", "đoán", "đoạn", "đoạt", "đoản",
];

/// One press, one character gone: the marked letter keeps its mark while the
/// character after it is the one that leaves.
#[test]
fn whole_char_backspace_deletes_one_character() {
    for mode in [Mode::Preedit, Mode::Surrounding, Mode::ForwardBackspace] {
        for syl in TONE_PLACED_OUT_OF_REACH {
            let Some(keys) = telex(syl, false) else {
                panic!("{syl} has a letter Telex cannot type");
            };
            let mut app = new_app_with(mode, Client::Direct, BackspaceToneConfig::WholeChar, false);
            for c in keys.chars() {
                app.key(script_key(c));
                app.settle();
            }
            assert_eq!(app.screen().trim_end(), syl, "{keys} in {mode:?}");
            app.key(Key::Backspace);
            app.settle();
            let want: String = syl.chars().take(syl.chars().count() - 1).collect();
            assert_eq!(app.screen().trim_end(), want, "{keys} in {mode:?}");
        }
    }
}

/// Flow is left out above: its Backspace forces the unikey undo, so the tone
/// key comes off first there and `choác` gives `choac`. Documented, not fixed.
#[test]
fn flow_still_pops_the_tone_key_on_these_words() {
    let mut app = new_app_with(
        Mode::Flow,
        Client::Direct,
        BackspaceToneConfig::WholeChar,
        false,
    );
    for c in "choacs".chars() {
        app.key(script_key(c));
        app.settle();
    }
    app.key(Key::Backspace);
    app.settle();
    assert_eq!(app.screen().trim_end(), "choac");
}

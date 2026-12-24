// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! "Giữ phím lặp như bàn phím thường" during a real Flow hold: off keeps
//! the old composed/rewrite behavior, on streams raw letters with no rewrite.

use super::*;

fn app(keep_repeats_raw: bool) -> App {
    let method = Method::Telex;
    let mode = Mode::Flow;
    let mut e = Engine::new(method, mode);
    e.apply_config(&Config {
        method: method_config(method),
        mode: mode.into(),
        backspace_tone: BackspaceToneConfig::WholeCharRestore,
        keep_repeats_raw,
        ..Config::default()
    });
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    e.set_uinput_available(true);
    App {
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
    }
}

/// One press, then repeats with no release in between: a held `o`.
fn hold(keep_repeats_raw: bool, repeats: usize) -> App {
    let mut app = app(keep_repeats_raw);
    // A release from the key before the hold proves the client reports them.
    app.e.note_key_released();
    app.key_held(Key::Char('o'));
    app.settle();
    for _ in 1..repeats {
        std::thread::sleep(Duration::from_millis(30));
        app.key_held(Key::Char('o'));
        app.settle();
    }
    std::thread::sleep(Duration::from_millis(40));
    let _ = app.e.note_key_released();
    app.report();
    app
}

/// A deliberate press: key down, then the finger comes up after ~40 ms.
fn press_released(app: &mut App, c: char) {
    app.key_held(Key::Char(c));
    app.settle();
    std::thread::sleep(Duration::from_millis(40));
    let actions = app.e.note_key_released();
    app.emit(&actions);
    app.settle();
    app.report();
}

#[test]
fn a_flow_hold_uses_the_switch_off_and_on() {
    let on = hold(true, 4);
    let off = hold(false, 4);
    assert_eq!(on.screen(), "oooo", "on streams every held letter raw");
    assert_eq!(
        off.screen(),
        "ooo",
        "off keeps Flow's old composition and rewrite"
    );
    assert_ne!(off.screen(), on.screen(), "off and on must differ");
    assert!(
        on.rewrites.is_empty(),
        "on fires no rewrite: {:?}",
        on.rewrites
    );
}

#[test]
fn a_flow_hold_released_resumes_normal_typing() {
    let mut app = hold(true, 4);
    press_released(&mut app, ' ');
    press_released(&mut app, 'a');
    press_released(&mut app, 'a');
    assert_eq!(
        app.screen(),
        "oooo â",
        "after the hold a deliberate double composes"
    );
}

#[test]
fn a_deferred_double_does_not_flash_the_raw_pair_before_the_release() {
    let mut app = new_app_method(
        Method::Telex,
        Mode::Flow,
        Client::Direct,
        BackspaceToneConfig::WholeCharRestore,
        false,
    );
    app.e.apply_config(&Config {
        method: method_config(Method::Telex),
        mode: Mode::Flow.into(),
        backspace_tone: BackspaceToneConfig::WholeCharRestore,
        keep_repeats_raw: true,
        flow_atomic_rewrite: false,
        ..Config::default()
    });
    let actions = app.e.note_human_key_released();
    app.emit(&actions);
    app.key_held(Key::Char('e'));
    app.settle();
    let actions = app.e.note_human_key_released();
    app.emit(&actions);
    app.settle();
    app.key_held(Key::Char('e'));
    app.settle();
    assert_eq!(
        app.screen(),
        "e",
        "no raw ee frame while the second key is down"
    );
    let actions = app.e.note_human_key_released();
    app.emit(&actions);
    app.settle();
    assert_eq!(app.screen(), "ê");
}

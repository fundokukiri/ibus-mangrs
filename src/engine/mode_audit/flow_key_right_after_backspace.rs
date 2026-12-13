// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! A Backspace that arrives while a Flow batch is parked.
//!
//! The server holds a key while one of the engine's batches is parked and
//! replays the held keys back to back inside one pass of its main loop, so the
//! Backspace reaches the engine with a letter still parked
//! (BurstBuffer::holds_keystroke, src/server/mod.rs). That model is what this
//! module adds to the audit harness: the harness alone hands every key to the
//! engine at once.

use super::*;

/// The keys that wait while one of the engine's batches is parked, as the
/// server's own buffer holds them (BurstBuffer, src/server/mod.rs).
type Held = Vec<Key>;

/// One key event under the server's hold (holds_keystroke): while one of the
/// engine's batches is parked, or keys already wait, the key waits too.
fn press(app: &mut App, held: &mut Held, key: Key) {
    if app.e.has_deferred() || !held.is_empty() {
        held.push(key);
    } else {
        app.key(key);
    }
}

/// App::key without the client report at the end: the server replays the keys
/// it held back to back inside one pass of its main loop, and no report can
/// arrive between two of them.
fn replay_key(app: &mut App, key: Key) {
    app.log.clear();
    match key {
        Key::Char(c) => {
            let actions = app.e.process_char(c);
            let forwarded = actions.contains(&Action::Forward);
            app.emit(&actions);
            if forwarded {
                app.insert(&c.to_string());
            }
        }
        Key::Backspace => {
            match app.e.backspace() {
                Some(actions) => {
                    let forwarded = actions.contains(&Action::Forward);
                    app.emit(&actions);
                    if forwarded {
                        app.backspaces(1);
                    }
                }
                None => app.backspaces(1),
            }
            app.e.note_backspace_released();
        }
        key => {
            if !app.e.pending_echoes() {
                for text in app.e.flush_deferred() {
                    app.insert(&text);
                }
            }
            let actions = app.e.reset();
            app.emit(&actions);
            match key {
                Key::Enter => app.insert("\n"),
                Key::Tab => app.insert("\t"),
                Key::Left => app.cursor = app.cursor.saturating_sub(1),
                Key::Right => app.cursor = (app.cursor + 1).min(app.buf.len()),
                Key::Home => app.cursor = 0,
                Key::Delete if app.cursor < app.buf.len() => {
                    app.buf.remove(app.cursor);
                }
                _ => {}
            }
        }
    }
    app.e.note_key_released();
}

/// One pass of the main loop: what is parked lands, then the keys that waited
/// replay back to back (replay_buffered_keys).
fn pass(app: &mut App, held: &mut Held) {
    app.settle();
    for key in held.drain(..) {
        replay_key(app, key);
    }
    // The client reports once the whole burst has landed.
    if app.e.per_key_park.is_none() && !app.e.has_deferred() {
        app.report();
    }
}

/// One script in Flow on Telex and a direct client. `|` is a pass of the main
/// loop: two keys with none between them arrive inside the same window.
fn flow_screen(script: &str) -> String {
    let mut app = new_app_method(
        Method::Telex,
        Mode::Flow,
        Client::Direct,
        BackspaceToneConfig::WholeChar,
        false,
    );
    let mut held = Held::new();
    for c in script.chars() {
        if c == '|' {
            pass(&mut app, &mut held);
            continue;
        }
        press(&mut app, &mut held, script_key(c));
        if c == ' ' {
            pass(&mut app, &mut held);
        }
    }
    for _ in 0..8 {
        pass(&mut app, &mut held);
    }
    app.settle();
    app.screen()
}

/// Right today: a pass of the main loop before the Backspace, and a
/// Vietnamese word in every placement.
#[test]
fn a_backspace_after_a_pass_deletes_the_last_letter() {
    assert_eq!(flow_screen("t|u|e|s|\u{8}|\n"), "tue\n");
    assert_eq!(flow_screen("c|h|a|o|\u{8} "), "cha ");
    assert_eq!(flow_screen("chao\u{8} "), "cha ");
}

/// The letter parked when the press arrives lands first, so the press deletes
/// the letter on screen and not one before it.
#[test]
fn a_backspace_replayed_after_its_letter_deletes_that_letter() {
    for (script, want) in [
        ("t|ue|s\u{8}|\n", "tue\n"),
        ("tues\u{8}\n", "tue\n"),
        ("t|ues\u{8}\n", "tue\n"),
        ("t|u|es\u{8}\n", "tue\n"),
        ("t|ue|s\u{8}\u{8}|\n", "tu\n"),
    ] {
        assert_eq!(flow_screen(script), want, "{script:?}");
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! The server's key hold, for the audit tests that need it.
//!
//! The harness hands every key to the engine at once. The server does not:
//! while one of the engine's batches is parked it holds every key event
//! (`holds_keystroke`, src/server/mod.rs) and replays the held keys back to
//! back inside one pass of its main loop (`replay_buffered_keys`), with no
//! client report able to arrive between two of them. A finding that depends on
//! that order is only reproduced with this model in place.

use super::*;

/// The keys that wait while one of the engine's batches is parked, as the
/// server's own buffer holds them (BurstBuffer, src/server/mod.rs).
pub(super) type Held = Vec<Key>;

/// One key event under the server's hold: while one of the engine's batches is
/// parked, or keys already wait, the key waits too.
pub(super) fn press(app: &mut App, held: &mut Held, key: Key) {
    if app.e.has_deferred() || !held.is_empty() {
        held.push(key);
    } else {
        app.key(key);
    }
}

/// App::key without the client report at the end: the server replays the keys
/// it held back to back inside one pass of its main loop.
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
/// replay back to back.
pub(super) fn pass(app: &mut App, held: &mut Held) {
    app.settle();
    for key in held.drain(..) {
        replay_key(app, key);
    }
    // The client reports once the whole burst has landed.
    if app.e.per_key_park.is_none() && !app.e.has_deferred() {
        app.report();
    }
}

/// One script on Flow, Telex and a direct client. `|` is a pass of the main
/// loop: two keys with none between them arrive inside the same window.
pub(super) fn flow_screen(script: &str) -> String {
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

// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! A character typed while Backspace is still down lands after the release.
//!
//! In Flow, `ca` + `a` becomes `câ` through an injected Backspace that erases
//! the old `a` before the `â` commit. Injected Backspaces sent while the
//! physical Backspace key is still down never reach the application, and the
//! parked commit lands after the stale timeout anyway: the field showed
//! `caâ` instead of `câ` (owner log, bug C).
//! Run: cargo test --lib harness_test::backspace_held_char

use super::*;

fn press_backspace_held(app: &mut App) {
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
    app.report();
}

fn press_char_while_backspace_held(app: &mut App, c: char) {
    let actions = app.e.process_char(c);
    // The input stack drops injected Backspaces while the physical key is down.
    let kept: Vec<Action> = actions
        .into_iter()
        .filter(|a| {
            !matches!(
                a,
                Action::DeleteBefore(_)
                    | Action::InjectBackspaces(_)
                    | Action::InjectMarkerBackspaces(_)
            )
        })
        .collect();
    let forwarded = kept.contains(&Action::Forward);
    app.emit(&kept);
    if forwarded {
        app.insert(&c.to_string());
    }
    app.report();
}

fn release_backspace(app: &mut App) {
    app.e.note_backspace_released();
    // The server's main loop wakes on the release through ms_until_tick and
    // runs the tick that replays the held character.
    for _ in 0..8 {
        let actions = app.e.tick();
        app.emit(&actions);
        app.settle();
    }
    app.report();
}

#[test]
fn a_char_typed_while_backspace_is_down_lands_after_the_release() {
    let mut app = new_app_method(
        Method::Telex,
        Mode::Flow,
        Client::Direct,
        BackspaceToneConfig::WholeChar,
        false,
    );
    for c in "cac".chars() {
        app.key(script_key(c));
        after_key(&mut app, Pace::Slow, c);
    }
    app.settle();
    assert_eq!(app.screen(), "cac");
    press_backspace_held(&mut app);
    assert_eq!(app.screen(), "ca");
    press_char_while_backspace_held(&mut app, 'a');
    release_backspace(&mut app);
    assert_eq!(
        app.screen(),
        "câ",
        "the injected delete must wait for the key release"
    );
    app.key(script_key(' '));
    after_key(&mut app, Pace::Slow, ' ');
    app.settle();
    assert_eq!(app.screen(), "câ ");
}

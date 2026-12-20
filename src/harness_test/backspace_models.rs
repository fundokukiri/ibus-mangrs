//! The six Backspace choices, through the key path the application uses.
//!
//! `the_six_backspace_choices_differ_where_they_should` drives `Engine::backspace`
//! directly, which is the replay path of the inline modes. Flow's Backspace
//! arrives through `backspace_per_key`, and "Lùi từng phím" had no arm there:
//! it fell through to the plain delete and behaved as "Xóa & hoàn dấu"
//! (`haj` + Backspace gave `h`, `tieengs` gave `tiến`).

use super::*;
use crate::config::BackspaceToneConfig as B;

const SCRIPTS: [&str; 7] = [
    "haj\u{8}",
    "hasf\u{8}",
    "tieengs\u{8}",
    "chaoff\u{8}",
    "vieejt\u{8}\u{8}",
    "too\u{8}",
    "haj\u{8}\u{8}",
];

const CHOICES: [(&str, B, bool); 6] = [
    ("Gỡ dấu trước", B::ToneFirst, true),
    ("Lùi từng phím", B::UnikeyWalk, true),
    ("Xóa từng ký tự", B::WholeChar, true),
    ("Xóa & nhả phím", B::WholeChar, false),
    ("Xóa & hoàn dấu", B::WholeCharRestore, true),
    ("Xóa đầy đủ", B::WholeCharRestore, false),
];

/// Every choice reads the same in Flow as in Preedit.
#[test]
fn every_backspace_choice_agrees_with_preedit() {
    for (name, model, follow) in CHOICES {
        for script in SCRIPTS {
            let screen = |mode: Mode| {
                let mut app = new_app_method(Method::Telex, mode, Client::Direct, model, !follow);
                for c in script.chars() {
                    app.key(script_key(c));
                    after_key(&mut app, Pace::Slow, c);
                }
                app.settle();
                app.screen()
            };
            let preedit = screen(Mode::Preedit);
            for mode in [Mode::Surrounding, Mode::Flow, Mode::ForwardBackspace] {
                assert_eq!(screen(mode), preedit, "{name} {script:?} in {mode:?}");
            }
        }
    }
}

/// The walk pops the last key and the mark comes back: `hasf` + Backspace is
/// `há`, not the `ha` of "Gỡ dấu trước" and not the `h` of "Xóa từng ký tự".
#[test]
fn the_unikey_walk_gives_the_key_back_in_flow() {
    let mut app = new_app_method(
        Method::Telex,
        Mode::Flow,
        Client::Direct,
        B::UnikeyWalk,
        false,
    );
    for c in "hasf\u{8}".chars() {
        app.key(script_key(c));
        after_key(&mut app, Pace::Slow, c);
    }
    app.settle();
    assert_eq!(app.screen(), "há");
}

/// A word the last key reverted to its raw keys (`tùng` + `g` -> `tungfg`)
/// is not on screen as a composition: Backspace drops the stray key and the
/// word comes back, in the three restore models too, which otherwise delete
/// one character of the raw text. "Xóa từng ký tự" keeps deleting it.
#[test]
fn a_reverted_word_comes_back_on_backspace() {
    for (name, model, follow) in CHOICES {
        if !matches!(model, B::WholeCharRestore) {
            continue;
        }
        for mode in MODES {
            let mut app = new_app_method(Method::Telex, mode, Client::Direct, model, !follow);
            for c in "tungfg\u{8}".chars() {
                app.key(script_key(c));
                after_key(&mut app, Pace::Slow, c);
            }
            app.settle();
            assert_eq!(app.screen(), "tùng", "{name} in {mode:?}");
        }
    }
    for mode in MODES {
        let mut app = new_app_method(Method::Telex, mode, Client::Direct, B::WholeChar, true);
        for c in "tungfg\u{8}".chars() {
            app.key(script_key(c));
            after_key(&mut app, Pace::Slow, c);
        }
        app.settle();
        assert_eq!(app.screen(), "tungf", "Xóa từng ký tự in {mode:?}");
    }
    // A half-built shape reverted by its last key is plain text: the
    // whole-character models delete its character and leave it alone.
    for (name, model, follow) in CHOICES {
        if !matches!(model, B::WholeChar | B::WholeCharRestore) {
            continue;
        }
        for mode in MODES {
            let mut app = new_app_method(Method::Telex, mode, Client::Direct, model, !follow);
            for c in "push\u{8}".chars() {
                app.key(script_key(c));
                after_key(&mut app, Pace::Slow, c);
            }
            app.settle();
            assert_eq!(app.screen(), "pus", "{name} in {mode:?}");
        }
    }
}

/// Flow's undo-mark restore consumes the Backspace press instead of
/// forwarding it: with no surrounding report (a terminal), the screen holds
/// the raw word until the key is released, then one rewrite lands the
/// restored mark. Forwarding the press showed the raw word minus a key and
/// then the restored state, two visible changes.
fn flow_terminal_app(model: B, keys: &str) -> App {
    let mut app = new_app_method(Method::Telex, Mode::Flow, Client::Direct, model, false);
    for c in keys.chars() {
        app.key(script_key(c));
        after_key(&mut app, Pace::Slow, c);
    }
    app.settle();
    // A terminal sends no surrounding report: the per-key route, not atomic.
    app.e.set_capabilities(CAP_PREEDIT_TEXT);
    app.e.clear_buffer_state();
    app
}

/// Land the per-key batch and its parked commit without a client report.
fn land_parked(app: &mut App) {
    for _ in 0..4 {
        let mut pending = false;
        if let Some((at, _)) = app.e.per_key_park.as_mut() {
            *at = Instant::now() - Duration::from_millis(1);
            pending = true;
        }
        if let Some(at) = app.e.park_grace_until.as_mut() {
            *at = Instant::now() - Duration::from_millis(1);
            pending = true;
        }
        for (at, _) in app.e.timed_commits.iter_mut() {
            *at = Instant::now() - Duration::from_millis(1);
            pending = true;
        }
        if !pending {
            break;
        }
        let actions = app.e.tick();
        app.emit(&actions);
    }
}

#[test]
fn flow_holds_the_undo_mark_restore_for_the_release_in_one_rewrite() {
    for (name, model) in [
        ("Gỡ dấu trước", B::ToneFirst),
        ("Lùi từng phím", B::UnikeyWalk),
        ("Xóa & hoàn dấu", B::WholeCharRestore),
    ] {
        let mut app = flow_terminal_app(model, "chaoff");
        assert_eq!(app.screen(), "chaof", "{name}");
        let actions = app.e.backspace().expect("backspace");
        assert!(
            actions.is_empty(),
            "{name}: the press is consumed, nothing forwarded: {actions:?}"
        );
        assert_eq!(
            app.screen(),
            "chaof",
            "{name}: nothing changes while the key is down"
        );
        app.e.note_backspace_released();
        if let Some((at, _)) = app.e.deferred_fix.as_mut() {
            *at = Instant::now() - Duration::from_millis(1);
        }
        let actions = app.e.tick();
        app.emit(&actions);
        land_parked(&mut app);
        assert_eq!(
            app.screen(),
            "chào",
            "{name}: one rewrite lands the restored mark"
        );
    }
}

/// A tone key typed before the release folds into the pending restore: the
/// screen still changes once, to the word the key makes.
#[test]
fn flow_folds_a_key_typed_before_the_release_into_the_restore() {
    for (name, model) in [
        ("Gỡ dấu trước", B::ToneFirst),
        ("Lùi từng phím", B::UnikeyWalk),
    ] {
        let mut app = flow_terminal_app(model, "chaoff");
        assert_eq!(app.e.backspace().expect("backspace"), Vec::new(), "{name}");
        let actions = app.e.process_char('s');
        app.emit(&actions);
        app.e.note_backspace_released();
        land_parked(&mut app);
        assert_eq!(app.screen(), "cháo", "{name}");
    }
}

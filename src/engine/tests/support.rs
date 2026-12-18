// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Shared builders and helpers for the engine unit tests.

use super::*;

/// Feed keystrokes like a real client: it reports capabilities and a
/// SetSurroundingText update after every visible change. The first report
/// lands at focus-in (the server sends RequireSurroundingText there), so
/// the walk's protocol-delete row serves the very first word too.
pub(super) fn type_str(e: &mut Engine, s: &str) -> Vec<Action> {
    if e.client().is_none() {
        // Engine tests exercise the in-process-IM (non-relayed) path; the
        // relayed path has its own tests.
        e.set_client(Some("gtk4-im:test".into()));
    }
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    e.set_surrounding(String::new(), 0);
    let mut buf: Vec<char> = Vec::new();
    let mut all = Vec::new();
    for c in s.chars() {
        let actions = e.process_char(c);
        for a in &actions {
            match a {
                Action::DeleteBefore(n) => {
                    buf.truncate(buf.len().saturating_sub(*n as usize));
                }
                Action::DeleteSurrounding { offset, n } => {
                    let start = (buf.len() as i64 + *offset as i64).max(0) as usize;
                    let end = (start + *n as usize).min(buf.len());
                    buf.drain(start..end);
                }
                Action::ForwardBackspaces(n) => {
                    buf.truncate(buf.len().saturating_sub(*n as usize));
                }
                Action::Commit(t) => buf.extend(t.chars()),
                Action::CommitNow(t) => buf.extend(t.chars()),
                _ => {}
            }
        }
        let text: String = buf.iter().collect();
        let released = e.set_surrounding(text, buf.len() as u32);
        for a in &released {
            match a {
                Action::DeleteBefore(n) => buf.truncate(buf.len().saturating_sub(*n as usize)),
                Action::DeleteSurrounding { offset, n } => {
                    let start = (buf.len() as i64 + *offset as i64).max(0) as usize;
                    let end = (start + *n as usize).min(buf.len());
                    buf.drain(start..end);
                }
                Action::ForwardBackspaces(n) => {
                    buf.truncate(buf.len().saturating_sub(*n as usize));
                }
                Action::Commit(t) => buf.extend(t.chars()),
                Action::CommitNow(t) => buf.extend(t.chars()),
                _ => {}
            }
        }
        all.extend(actions);
        all.extend(released);
    }
    all
}

/// Apply actions to a stand-in for the application's text field.
pub(super) fn replay(actions: &[Action]) -> String {
    let mut buf: Vec<char> = Vec::new();
    for a in actions {
        match a {
            Action::DeleteBefore(n) => buf.truncate(buf.len().saturating_sub(*n as usize)),
            // ForwardBackspace mode: real Backspace key events, same net effect on
            // the buffer as a protocol delete.
            Action::ForwardBackspaces(n) => buf.truncate(buf.len().saturating_sub(*n as usize)),
            // IBus semantics: delete n chars starting at cursor+offset.
            Action::DeleteSurrounding { offset, n } => {
                let start = (buf.len() as i64 + *offset as i64).max(0) as usize;
                let end = (start + *n as usize).min(buf.len());
                buf.drain(start..end);
            }
            Action::Commit(s) => buf.extend(s.chars()),
            _ => {}
        }
    }
    buf.into_iter().collect()
}

/// Engine with a config whose mode matches the constructor argument.
/// `apply_config` would otherwise silently reset the mode to the config's
/// default (preedit), making a Surrounding test exercise preedit.
pub(super) fn engine(mode: Mode, config: Config) -> Engine {
    let mut e = Engine::new(Method::Telex, mode);
    e.apply_config(&Config {
        mode: mode.into(),
        ..config
    });
    e
}

pub(super) fn typed(mode: Mode, keys: &str) -> String {
    let mut e = engine(mode, Config::default());
    type_replay(&mut e, keys)
}

/// Feed a whole string, simulating the application buffer: a key whose
/// actions contain `Forward` inserts the raw character, everything else
/// applies the emitted commit/delete actions.
pub(super) fn type_replay(e: &mut Engine, s: &str) -> String {
    type_replay_with_reports(e, s, true)
}

/// Like `type_replay`, with `\u{8}` meaning Backspace, and reporting
/// whether any delete asked for more characters than the buffer held —
/// the out-of-range delete that aborts mutter and hangs the desktop.
pub(super) fn type_replay_backspaces(e: &mut Engine, script: &str) -> (String, bool) {
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    let mut buf: Vec<char> = Vec::new();
    let mut out_of_range = false;
    for step in script.chars() {
        let actions = if step == '\u{8}' {
            match e.backspace() {
                Some(actions) => actions,
                None => {
                    buf.pop();
                    e.set_surrounding(buf.iter().collect(), buf.len() as u32);
                    continue;
                }
            }
        } else {
            e.process_char(step)
        };
        let forwarded = actions.contains(&Action::Forward);
        for action in &actions {
            match action {
                Action::DeleteBefore(n) | Action::DeleteSurrounding { n, .. } => {
                    out_of_range |= *n as usize > buf.len();
                    buf.truncate(buf.len().saturating_sub(*n as usize));
                }
                Action::ForwardBackspaces(n) => {
                    out_of_range |= *n as usize > buf.len();
                    buf.truncate(buf.len().saturating_sub(*n as usize));
                }
                Action::Commit(text) => buf.extend(text.chars()),
                _ => {}
            }
        }
        if forwarded {
            // A forwarded Backspace deletes the application's last char —
            // a ForwardBackspaces action carried its own count above.
            if step == '\u{8}' {
                buf.pop();
            } else {
                buf.push(step);
            }
        }
        e.set_surrounding(buf.iter().collect(), buf.len() as u32);
    }
    (buf.into_iter().collect(), out_of_range)
}

/// Same, with `reports = false` for the no-transport environment
/// (Sublime/JetBrains-style clients that never send
/// SetSurroundingText; uinput is unavailable in tests, so the engine
/// has no way to delete and must keep the raw text).
pub(super) fn type_replay_with_reports(e: &mut Engine, s: &str, reports: bool) -> String {
    if e.client().is_none() {
        e.set_client(Some("gtk4-im:test".into()));
    }
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    let mut buf: Vec<char> = Vec::new();
    for c in s.chars() {
        let actions = e.process_char(c);
        let forwarded = actions.contains(&Action::Forward);
        for a in &actions {
            match a {
                Action::DeleteBefore(n) => buf.truncate(buf.len().saturating_sub(*n as usize)),
                // ForwardBackspace mode: real Backspace key events, same net effect on
                // the buffer as a protocol delete.
                Action::ForwardBackspaces(n) => buf.truncate(buf.len().saturating_sub(*n as usize)),
                // IBus semantics: delete n chars starting at cursor+offset.
                Action::DeleteSurrounding { offset, n } => {
                    let start = (buf.len() as i64 + *offset as i64).max(0) as usize;
                    let end = (start + *n as usize).min(buf.len());
                    buf.drain(start..end);
                }
                Action::Commit(t) => buf.extend(t.chars()),
                _ => {}
            }
        }
        if forwarded {
            buf.push(c);
        }
        // Real clients report surrounding text after every change.
        if reports {
            let text: String = buf.iter().collect();
            let released = e.set_surrounding(text, buf.len() as u32);
            for a in &released {
                match a {
                    Action::DeleteBefore(n) => buf.truncate(buf.len().saturating_sub(*n as usize)),
                    Action::ForwardBackspaces(n) => {
                        buf.truncate(buf.len().saturating_sub(*n as usize))
                    }
                    Action::DeleteSurrounding { offset, n } => {
                        let start = (buf.len() as i64 + *offset as i64).max(0) as usize;
                        let end = (start + *n as usize).min(buf.len());
                        buf.drain(start..end);
                    }
                    Action::Commit(t) | Action::CommitNow(t) => buf.extend(t.chars()),
                    _ => {}
                }
            }
        }
    }
    buf.into_iter().collect()
}

/// Feed timed keystrokes like a real hold: sleep `ms` before each char,
/// replay the actions like `type_replay_with_reports` does. `\u{8}` means
/// Backspace. Returns the committed buffer and the last preedit text.
pub(super) fn type_timed(e: &mut Engine, script: &[(u64, char)]) -> (String, String) {
    if e.client().is_none() {
        e.set_client(Some("gtk4-im:test".into()));
    }
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    let mut buf: Vec<char> = Vec::new();
    let mut preedit = String::new();
    for (ms, c) in script {
        std::thread::sleep(std::time::Duration::from_millis(*ms));
        let actions = if *c == '\u{8}' {
            match e.backspace() {
                Some(actions) => actions,
                None => {
                    buf.pop();
                    e.set_surrounding(buf.iter().collect(), buf.len() as u32);
                    continue;
                }
            }
        } else {
            e.process_char(*c)
        };
        let forwarded = actions.contains(&Action::Forward);
        for a in &actions {
            match a {
                Action::DeleteBefore(n) => buf.truncate(buf.len().saturating_sub(*n as usize)),
                Action::ForwardBackspaces(n) => buf.truncate(buf.len().saturating_sub(*n as usize)),
                Action::DeleteSurrounding { offset, n } => {
                    let start = (buf.len() as i64 + *offset as i64).max(0) as usize;
                    let end = (start + *n as usize).min(buf.len());
                    buf.drain(start..end);
                }
                Action::Commit(t) | Action::CommitNow(t) => buf.extend(t.chars()),
                Action::UpdatePreedit { text, .. } => preedit = text.clone(),
                Action::HidePreedit => preedit.clear(),
                _ => {}
            }
        }
        if forwarded {
            if *c == '\u{8}' {
                buf.pop();
            } else {
                buf.push(*c);
            }
        }
        let text: String = buf.iter().collect();
        e.set_surrounding(text, buf.len() as u32);
    }
    (buf.into_iter().collect(), preedit)
}

/// Apply actions to a buffer that already holds `prefix` (the client's
/// text before the key).
pub(super) fn replay_from(prefix: &str, actions: &[Action]) -> String {
    let mut buf: Vec<char> = prefix.chars().collect();
    for a in actions {
        match a {
            Action::DeleteBefore(n) => buf.truncate(buf.len().saturating_sub(*n as usize)),
            // ForwardBackspace mode: real Backspace key events, same net effect on
            // the buffer as a protocol delete.
            Action::ForwardBackspaces(n) => buf.truncate(buf.len().saturating_sub(*n as usize)),
            // IBus semantics: delete n chars starting at cursor+offset.
            Action::DeleteSurrounding { offset, n } => {
                let start = (buf.len() as i64 + *offset as i64).max(0) as usize;
                let end = (start + *n as usize).min(buf.len());
                buf.drain(start..end);
            }
            // Real Backspace keys delete from the cursor, then the
            // commit re-types the common suffix.
            Action::RewriteByBackspace { backspaces, commit } => {
                buf.truncate(buf.len().saturating_sub(*backspaces as usize));
                buf.extend(commit.chars());
            }
            Action::Commit(t) => buf.extend(t.chars()),
            _ => {}
        }
    }
    buf.into_iter().collect()
}

/// Type through `process_char` without the helpers' forced capabilities.
pub(super) fn type_raw(e: &mut Engine, s: &str) -> Vec<Action> {
    let mut actions = Vec::new();
    for c in s.chars() {
        actions.extend(e.process_char(c));
    }
    actions
}

pub(super) fn per_key_engine(mode: Mode) -> Engine {
    let mut e = engine(
        mode,
        Config {
            experimental_features: true,
            flow_report_wait: true,
            ..Config::default()
        },
    );
    e.set_uinput_available(true);
    e
}

/// `per_key_engine` with the Backspace row's second dropdown on "Lấy lại phím
/// dấu": a tone key typed last comes back before the delete model runs.
pub(super) fn per_key_engine_taking_the_key_back(mode: Mode) -> Engine {
    let mut e = engine(
        mode,
        Config {
            experimental_features: true,
            flow_report_wait: true,
            backspace_tone_follow_style: false,
            ..Config::default()
        },
    );
    e.set_uinput_available(true);
    e
}

/// Backdate the per-key batch's deadline and run the tick — the parked
/// commit becomes deliverable exactly as the main loop would deliver it.
pub(super) fn flush_per_key(e: &mut Engine) -> Vec<Action> {
    if let Some((deadline, _)) = e.per_key_park.as_mut() {
        *deadline = Instant::now() - Duration::from_millis(1);
    }
    e.tick()
}

/// Emoji tests must not depend on the developer's own `emoji.toml`: clear
/// the user table the engine loaded at startup.
pub(super) fn with_emoji(mode: Mode, config: Config) -> Engine {
    let mut e = engine(mode, config);
    e.emojis.set_entries(std::iter::empty());
    e
}

pub(super) fn tone_engine(method: MethodConfig, mode: Mode, tone: BackspaceToneConfig) -> Engine {
    let mut e = Engine::new(method.into(), mode);
    e.apply_config(&Config {
        mode: mode.into(),
        method,
        backspace_tone: tone,
        ..Config::default()
    });
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    e
}

/// `tone_engine` with the row's second dropdown on "Lấy lại phím dấu": a tone
/// key typed last comes back before the delete model runs.
pub(super) fn tone_engine_taking_the_key_back(
    method: MethodConfig,
    mode: Mode,
    tone: BackspaceToneConfig,
) -> Engine {
    let mut e = tone_engine(method, mode, tone);
    e.apply_config(&Config {
        mode: mode.into(),
        method,
        backspace_tone: tone,
        backspace_tone_follow_style: false,
        ..Config::default()
    });
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    e
}

/// The wrapper's output after typing `keys` and four Backspaces, under
/// `tone` — the exact screen sequence the wrapper decides.
pub(super) fn backspace_steps(tone: BackspaceToneConfig, keys: &str) -> Vec<String> {
    backspace_steps_with(tone, keys, false)
}

/// The same, with the Backspace row's second dropdown chosen: `take_back`
/// hands a tone key typed last back before the delete model runs.
pub(super) fn backspace_steps_with(
    tone: BackspaceToneConfig,
    keys: &str,
    take_back: bool,
) -> Vec<String> {
    let mut w = crate::bamboo_wrapper::BambooWrapper::new(
        crate::bamboo_wrapper::Method::Telex,
        bamboo_core::Config::default(),
    );
    for c in keys.chars() {
        w.process_char(c);
    }
    w.set_backspace_tone(tone);
    w.set_take_tone_key_back(take_back);
    let mut out = vec![w.output()];
    for _ in 0..4 {
        let _ = w.backspace();
        out.push(w.output());
    }
    out
}

/// The scripts that broke in the field, typed fast: a tone key, a doubled
/// tone key, an undone mark, English words, an English final consonant, a
/// word end that doubles a key. The slow second press keeps its own test,
/// which walks the same four modes.
/// Every inline mode must leave the same text for the same keys.
pub(super) const RISKY_SCRIPTS: &[(&str, &[(u64, char)])] = &[
    (
        "chao+f",
        &[(2, 'c'), (2, 'h'), (2, 'a'), (2, 'o'), (2, 'f'), (2, ' ')],
    ),
    (
        "pussh",
        &[(2, 'p'), (2, 'u'), (2, 's'), (2, 's'), (2, 'h'), (2, ' ')],
    ),
    ("caua", &[(2, 'c'), (2, 'a'), (2, 'u'), (2, 'a'), (2, ' ')]),
    (
        "hieenen",
        &[
            (2, 'h'),
            (2, 'i'),
            (2, 'e'),
            (2, 'e'),
            (2, 'n'),
            (2, 'e'),
            (2, 'n'),
            (2, ' '),
        ],
    ),
    (
        "sort soft",
        &[
            (2, 's'),
            (2, 'o'),
            (2, 'r'),
            (2, 't'),
            (2, ' '),
            (2, 's'),
            (2, 'o'),
            (2, 'f'),
            (2, 't'),
            (2, ' '),
        ],
    ),
    ("undone mark", &[(2, 't'), (2, 'o'), (2, 'o'), (2, ' ')]),
    (
        "word end double key",
        &[(2, 'c'), (2, 'a'), (2, 'c'), (2, 's'), (2, 's'), (2, ' ')],
    ),
];

pub(super) const INLINE_MODES: [Mode; 4] = [
    Mode::Preedit,
    Mode::Surrounding,
    Mode::Flow,
    Mode::ForwardBackspace,
];

/// Drive a real hold: the OS delay before the first repeat, then the
/// user's repeat interval. Returns (text on screen, injected deletes).
pub(super) fn apply_to_field(
    buf: &mut String,
    injected: &mut u32,
    actions: impl IntoIterator<Item = Action>,
    typed: Option<char>,
) {
    for a in actions {
        match a {
            Action::InjectBackspaces(n)
            | Action::DeleteBefore(n)
            | Action::ForwardBackspaces(n) => {
                *injected += n;
                let keep = buf.chars().count().saturating_sub(n as usize);
                *buf = buf.chars().take(keep).collect();
            }
            Action::DeleteSurrounding { offset, n } => {
                let len = buf.chars().count() as i64;
                let start = (len + offset as i64).max(0) as usize;
                let chars: Vec<char> = buf.chars().collect();
                let end = (start + n as usize).min(chars.len());
                let mut out: String = chars[..start].iter().collect();
                out.extend(chars[end..].iter());
                *buf = out;
            }
            Action::Commit(t) | Action::CommitNow(t) => buf.push_str(&t),
            Action::Forward => match typed {
                Some(c) => buf.push(c),
                // A forwarded key with no character is the real Backspace
                // handed back: the application deletes one itself.
                None => {
                    let keep = buf.chars().count().saturating_sub(1);
                    *buf = buf.chars().take(keep).collect();
                }
            },
            _ => {}
        }
    }
}

pub(super) fn hold_letter(
    e: &mut Engine,
    c: char,
    repeats: usize,
    interval_ms: u64,
    reset_at: Option<usize>,
) -> (String, u32) {
    let mut buf = String::new();
    let mut injected = 0;
    for i in 0..repeats {
        let gap = if i == 0 {
            0
        } else if i == 1 {
            500
        } else {
            interval_ms
        };
        std::thread::sleep(std::time::Duration::from_millis(gap));
        if reset_at == Some(i) {
            // A reset mid-hold: the echo/report path drops a composition it
            // can no longer trust. The physical key is still down.
            let _ = e.reset();
        }
        for a in e.process_char(c) {
            match a {
                Action::InjectBackspaces(n) => injected += n,
                Action::Commit(t) | Action::CommitNow(t) => buf.push_str(&t),
                Action::Forward => buf.push(c),
                _ => {}
            }
        }
        for a in flush_per_key(e) {
            if let Action::Commit(t) | Action::CommitNow(t) = a {
                buf.push_str(&t);
            }
        }
    }
    (buf, injected)
}

pub(super) fn hold_config() -> Config {
    Config {
        experimental_features: true,
        keep_repeats_raw: true,
        modern_tone_style: true,
        auto_correct: true,
        flow_per_key_delay_ms: 15,
        echo_apply_grace_ms: 20,
        flow_atomic_rewrite: true,
        ..Config::default()
    }
}

/// One Flow hold with a reset in the middle, at the given switches.
pub(super) fn reset_hold_session(mode: Mode, gate: bool, switch: bool) -> (String, u32) {
    let mut e = engine(
        mode,
        Config {
            experimental_features: gate,
            keep_repeats_raw: switch,
            ..Config::default()
        },
    );
    e.set_uinput_available(true);
    let mut buf = String::new();
    let mut injected = 0;
    for i in 0..8 {
        let gap = if i == 0 {
            0
        } else if i == 1 {
            500
        } else {
            30
        };
        std::thread::sleep(std::time::Duration::from_millis(gap));
        if i == 4 {
            let _ = e.reset();
        }
        for a in e.process_char('o') {
            match a {
                Action::InjectBackspaces(n) => injected += n,
                Action::Commit(t) | Action::CommitNow(t) => buf.push_str(&t),
                Action::Forward => buf.push('o'),
                _ => {}
            }
        }
        for a in flush_per_key(&mut e) {
            if let Action::Commit(t) | Action::CommitNow(t) = a {
                buf.push_str(&t);
            }
        }
    }
    (buf, injected)
}

/// Engine with the strip switch applied; unlike `engine` above this picks
/// the input method too — every preset serves the strip now that the pick
/// keys are `Alt`+digits and `` ` ``. The switch rides the experimental gate
/// (the engine bakes `experimental && suggest_words`), so a strip-on test
/// turns the gate on with it.
pub(super) fn suggest_engine(method: Method, mode: Mode, suggest_words: bool) -> Engine {
    let mut e = Engine::new(method, mode);
    e.apply_config(&Config {
        mode: mode.into(),
        suggest_words,
        experimental_features: true,
        ..Config::default()
    });
    // apply_config resets the method to the config default, exactly like it
    // resets the mode (see `engine` above); the caller wins again.
    e.set_method(method);
    e
}

/// Feed keys one at a time, keeping each key's action batch apart: the
/// strip assertions are per-key (quiet on the first char, open on the
/// second, hidden on the terminator). Clients here need only the preedit
/// capability — inline modes get their own surrounding-text feeder below.
pub(super) fn suggest_keys(e: &mut Engine, keys: &str) -> Vec<Vec<Action>> {
    if e.client().is_none() {
        e.set_client(Some("gtk4-im:test".into()));
    }
    e.set_capabilities(CAP_PREEDIT_TEXT);
    keys.chars().map(|c| e.process_char(c)).collect()
}

/// The strip actions in one key's batch, for the zero-leak assertions.
pub(super) fn strip_actions(actions: &[Action]) -> Vec<&Action> {
    actions
        .iter()
        .filter(|a| matches!(a, Action::UpdateCandidates { .. } | Action::HideCandidates))
        .collect()
}

/// The candidate list a batch carries, if any.
pub(super) fn candidates_of(actions: &[Action]) -> Option<&Vec<String>> {
    actions.iter().find_map(|a| match a {
        Action::UpdateCandidates { items, .. } => Some(items),
        _ => None,
    })
}

/// The committed sample model for the predict tests. Injected straight into
/// the engine's `model` field: an env override would be process-global and
/// leak into the concurrent legacy strip tests. The Arc matches the field's
/// shared-parse type; the sample bypasses the process-wide cache, so every
/// call parses its own (2 KB) fixture.
pub(crate) fn sample_model() -> std::sync::Arc<crate::predict::PredictModel> {
    // Test-only expect: the committed fixture's absence is the failure.
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/model-sample.bin");
    std::sync::Arc::new(
        crate::predict::open(&path).expect(
            "data/model-sample.bin missing — run tools/model/build-predict-model.py --sample",
        ),
    )
}

/// Engine with the strip switch on and the committed sample model injected:
/// the model's compounds, single words and next-word lists serve the strip.
pub(super) fn predict_engine(method: Method, mode: Mode) -> Engine {
    let mut e = suggest_engine(method, mode, true);
    e.model = Some(sample_model());
    e
}

/// The candidate a pick at `index` commits, off the list the strip emitted.
/// The list is model-built and deterministic for the fixture, but the pick
/// must still be checked against what the strip actually carried — never a
/// literal.
pub(super) fn picked_candidate(actions: &[Action], index: usize) -> String {
    let list =
        candidates_of(actions).unwrap_or_else(|| panic!("the strip offered a list: {actions:?}"));
    list.get(index)
        .unwrap_or_else(|| panic!("the list holds the picked index: {list:?}"))
        .clone()
}

/// The expected sentence-start accept-commit: the candidate with its first
/// character uppercased. Spelled out here instead of borrowed from
/// `capitalize_first`, so the check stays independent of the code it tests.
pub(super) fn capitalized(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

/// The word an `UpdateCandidates` action carries — the box's input line
/// source (the inline modes have no preedit signal to convert).
pub(super) fn word_of(actions: &[Action]) -> Option<&str> {
    actions.iter().find_map(|a| match a {
        Action::UpdateCandidates { word, .. } => Some(word.as_str()),
        _ => None,
    })
}

/// Feed keys like `suggest_keys` but with surrounding-text reports after
/// every key — the inline modes' delete transports (the protocol delete,
/// clamped to the report) need a client that reports its buffer.
pub(super) fn suggest_keys_st(e: &mut Engine, keys: &str) -> Vec<Vec<Action>> {
    if e.client().is_none() {
        e.set_client(Some("gtk4-im:test".into()));
    }
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    e.set_surrounding(String::new(), 0);
    let mut buf: Vec<char> = Vec::new();
    keys.chars()
        .map(|c| {
            let actions = e.process_char(c);
            for a in &actions {
                match a {
                    Action::DeleteBefore(n) => {
                        buf.truncate(buf.len().saturating_sub(*n as usize));
                    }
                    Action::DeleteSurrounding { offset, n } => {
                        let start = (buf.len() as i64 + *offset as i64).max(0) as usize;
                        let end = (start + *n as usize).min(buf.len());
                        buf.drain(start..end);
                    }
                    Action::Commit(t) => buf.extend(t.chars()),
                    _ => {}
                }
            }
            let text: String = buf.iter().collect();
            e.set_surrounding(text, buf.len() as u32);
            actions
        })
        .collect()
}

/// A strip engine with pick learning on, redirected away from the real
/// config dir: behavioral data from a test run must never touch the
/// owner's files.
pub(super) fn learn_engine(method: Method, mode: Mode) -> (Engine, crate::test_support::TempDir) {
    let mut e = suggest_engine(method, mode, true);
    e.apply_config(&Config {
        mode: mode.into(),
        suggest_words: true,
        experimental_features: true,
        ..Config::default()
    });
    e.set_method(method);
    e.model = Some(sample_model());
    let dir = learn_tmp("engine");
    e.learn_dir = dir.to_path_buf();
    e.picks = Some(crate::learn::UserPicks::load(&e.learn_dir));
    (e, dir)
}

pub(super) fn learn_tmp(tag: &str) -> crate::test_support::TempDir {
    // A fresh dir per call: the tests run on parallel threads and a shared
    // directory would let one test's wipe/delete race another's asserts.
    static SEQ: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    crate::test_support::TempDir::new(&format!("mangrs-learn-test-{tag}-{n}"))
}

/// An engine showing `word` in the application with the caret behind it, as
/// the client reports it after a click or after typing the word and moving
/// back to it. `armed` marks the caret move the feature waits for.
pub(super) fn retone_setup(word: &str, mode: Mode, on: bool, armed: bool) -> Engine {
    let mut e = Engine::new(Method::Telex, mode);
    e.apply_config(&Config {
        mode: mode.into(),
        retone_committed: if on {
            RetoneMode::Mark
        } else {
            RetoneMode::Off
        },
        experimental_features: true,
        ..Config::default()
    });
    e.set_method(Method::Telex);
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    // The client reports the caret *after* the move, which is the order the
    // feature insists on.
    if armed {
        e.note_caret_move();
    }
    e.set_surrounding(word.into(), word.chars().count() as u32);
    e
}

/// The same, with a caret placed inside the word instead of at its end.
pub(super) fn retone_setup_mid(word: &str, cursor: u32) -> Engine {
    let mut e = retone_setup(word, Mode::Preedit, true, true);
    e.set_surrounding(word.into(), cursor);
    e
}

/// The application typing the forwarded tone key at the caret, as its next
/// report shows it.
pub(super) fn land_key(e: &mut Engine, word: &str, key: char) -> Vec<Action> {
    let text = format!("{word}{key}");
    e.set_surrounding(text, word.chars().count() as u32 + 1)
}

pub(super) fn deleted_something(actions: &[Action]) -> bool {
    actions
        .iter()
        .any(|a| matches!(a, Action::DeleteBefore(_) | Action::ForwardBackspaces(_)))
}

/// Gõ một chuỗi trong Flow hai cách (không flush / flush sau mỗi phím) và trả
/// về chữ app nhận được — cùng phím phải ra cùng chữ.
pub(super) fn flow_two_ways(keys: &str) -> (String, String) {
    let mut out = Vec::new();
    for flush in [false, true] {
        let mut e = per_key_engine(Mode::Flow);
        let mut buf: Vec<char> = Vec::new();
        fn apply(buf: &mut Vec<char>, actions: &[Action]) {
            for a in actions {
                match a {
                    Action::DeleteBefore(n) | Action::InjectBackspaces(n) => {
                        buf.truncate(buf.len().saturating_sub(*n as usize))
                    }
                    Action::Commit(t) | Action::CommitNow(t) => buf.extend(t.chars()),
                    _ => {}
                }
            }
        }
        for c in keys.chars() {
            let actions = e.process_char(c);
            apply(&mut buf, &actions);
            e.set_surrounding(buf.iter().collect(), buf.len() as u32);
            if flush {
                let actions = flush_per_key(&mut e);
                apply(&mut buf, &actions);
                e.set_surrounding(buf.iter().collect(), buf.len() as u32);
            }
        }
        let actions = e.process_char(' ');
        apply(&mut buf, &actions);
        let actions = flush_per_key(&mut e);
        apply(&mut buf, &actions);
        out.push(buf.iter().collect::<String>());
    }
    (out[0].clone(), out[1].clone())
}

/// Gõ `keys`, flush cụm phím đúng một lần ngay sau ký tự thứ `at`. Chữ mà
/// lần flush đó gửi đi chỉ tới app SAU phím kế tiếp — đúng nhịp thật, và đúng
/// chỗ engine tưởng app đã có ký tự vừa gửi.
pub(super) fn flow_flush_at(keys: &str, at: usize) -> String {
    let mut e = per_key_engine(Mode::Flow);
    let mut buf: Vec<char> = Vec::new();
    let mut late: Vec<Action> = Vec::new();
    fn apply(buf: &mut Vec<char>, actions: &[Action]) {
        for a in actions {
            match a {
                Action::DeleteBefore(n) | Action::InjectBackspaces(n) => {
                    buf.truncate(buf.len().saturating_sub(*n as usize))
                }
                Action::Commit(t) | Action::CommitNow(t) => buf.extend(t.chars()),
                _ => {}
            }
        }
    }
    for (i, c) in keys.chars().enumerate() {
        if i > 0 && !late.is_empty() {
            apply(&mut buf, &late);
            late.clear();
            e.set_surrounding(buf.iter().collect(), buf.len() as u32);
        }
        let actions = e.process_char(c);
        apply(&mut buf, &actions);
        e.set_surrounding(buf.iter().collect(), buf.len() as u32);
        if i == at {
            late = flush_per_key(&mut e);
        }
    }
    let actions = e.process_char(' ');
    apply(&mut buf, &actions);
    apply(&mut buf, &late);
    let actions = flush_per_key(&mut e);
    apply(&mut buf, &actions);
    buf.iter().collect()
}

/// Gõ `keys` trong Flow khi app áp dụng chữ của engine chậm `lag` phím — đúng
/// nhịp thật (`tail="hiê"` trong khi app mới có `hi`). Trả về chữ app nhận.
pub(super) fn flow_typed_lagging_by(keys: &str, lag: usize) -> String {
    let mut e = per_key_engine(Mode::Flow);
    e.set_transport_types_text(true);
    let mut buf: Vec<char> = Vec::new();
    fn apply(buf: &mut Vec<char>, actions: &[Action]) {
        for a in actions {
            match a {
                Action::DeleteBefore(n) | Action::InjectBackspaces(n) => {
                    buf.truncate(buf.len().saturating_sub(*n as usize))
                }
                Action::Commit(t) | Action::CommitNow(t) => buf.extend(t.chars()),
                _ => {}
            }
        }
    }
    let mut queued: Vec<Vec<Action>> = Vec::new();
    for c in keys.chars() {
        queued.push(Vec::new());
        while queued.len() > lag {
            let oldest = queued.remove(0);
            apply(&mut buf, &oldest);
        }
        e.set_surrounding(buf.iter().collect(), buf.len() as u32);
        let mut actions = e.process_char(c);
        actions.extend(flush_per_key(&mut e));
        if let Some(q) = queued.last_mut() {
            q.extend(actions);
        }
    }
    for q in queued {
        apply(&mut buf, &q);
    }
    let actions = e.process_char(' ');
    apply(&mut buf, &actions);
    let actions = flush_per_key(&mut e);
    apply(&mut buf, &actions);
    buf.iter().collect()
}

/// Feed `keys` into a fresh engine of the same mode/config and return the
/// display, so a state can be compared with the composition its raw keys
/// describe.
pub(super) fn compose_only(mode: Mode, config: &Config, keys: &str) -> String {
    let mut e = engine(mode, config.clone());
    for c in keys.chars() {
        let _ = e.process_char(c);
    }
    e.wrapper.output()
}

/// Type `keys` the way a GTK client shows it: a `Commit` lands in the field,
/// an `UpdatePreedit` replaces the inline preedit at the caret, `HidePreedit`
/// drops it, and a forwarded key appends its own character. The final answer
/// is what the field holds, committed text plus whatever preedit is left —
/// which is what the user reads on screen and what `type_replay` got wrong for
/// the preedit mode (it ignored `UpdatePreedit` and counted the raw keys).
pub(super) fn type_field(mode: Mode, config: Config, keys: &str) -> String {
    let mut e = engine(mode, config);
    e.set_client(Some("gtk4-im:test".into()));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    let mut committed: Vec<char> = Vec::new();
    let mut preedit = String::new();
    for c in keys.chars() {
        let actions = e.process_char(c);
        let forwarded = actions.contains(&Action::Forward);
        for a in &actions {
            match a {
                Action::DeleteBefore(n) | Action::ForwardBackspaces(n) => {
                    committed.truncate(committed.len().saturating_sub(*n as usize))
                }
                Action::DeleteSurrounding { offset, n } => {
                    let start = (committed.len() as i64 + *offset as i64).max(0) as usize;
                    let end = (start + *n as usize).min(committed.len());
                    committed.drain(start..end);
                }
                Action::Commit(t) | Action::CommitNow(t) => {
                    committed.extend(t.chars());
                    preedit.clear();
                }
                Action::UpdatePreedit { text, .. } => preedit = text.clone(),
                Action::HidePreedit => preedit.clear(),
                _ => {}
            }
        }
        if forwarded {
            committed.push(c);
            preedit.clear();
        }
        let mut report: String = committed.iter().collect();
        report.push_str(&preedit);
        let len = report.chars().count() as u32;
        e.set_surrounding(report, len);
    }
    let mut out: String = committed.iter().collect();
    out.push_str(&preedit);
    out
}

/// The tone-key session after a hold: the letters on screen and the wrapper's
/// own view must be the same text. A tone key used to rewrite the held word
/// (`tooo` + `s` showed `tóo`) while the wrapper kept reporting the raw trail,
/// so the next key composed from something the user could not see.
pub(super) fn hold_then_tone(mode: Mode, switch: bool) -> (String, String) {
    let mut cfg = hold_config();
    cfg.keep_repeats_raw = switch;
    let mut e = engine(mode, cfg);
    e.set_uinput_available(true);
    let mut buf = String::new();
    let mut injected = 0;
    e.note_key_released();
    std::thread::sleep(std::time::Duration::from_millis(60));
    for c in ['t', 'o'] {
        let actions = e.process_char(c);
        apply_to_field(&mut buf, &mut injected, actions, Some(c));
        let flushed = flush_per_key(&mut e);
        apply_to_field(&mut buf, &mut injected, flushed, None);
    }
    for _ in 0..2 {
        std::thread::sleep(std::time::Duration::from_millis(30));
        let actions = e.process_char('o');
        apply_to_field(&mut buf, &mut injected, actions, Some('o'));
        let flushed = flush_per_key(&mut e);
        apply_to_field(&mut buf, &mut injected, flushed, None);
    }
    e.note_key_released();
    let actions = e.process_char('s');
    apply_to_field(&mut buf, &mut injected, actions, Some('s'));
    let flushed = flush_per_key(&mut e);
    apply_to_field(&mut buf, &mut injected, flushed, None);
    (buf, e.wrapper.output())
}

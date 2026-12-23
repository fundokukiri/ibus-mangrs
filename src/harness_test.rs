// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Real-input audit of the four display modes (test-only). The keystrokes a
//! Vietnamese typist really produces go through every mode into a stand-in
//! application, and the text on its screen is compared with what was typed
//! and with the other modes. Nothing here changes engine behaviour: a failing
//! test is a reproduced defect, named after the input that shows it.
//!
//! Script notation: a plain character types itself, `\u{8}` is Backspace,
//! `\n` Enter, `\t` Tab, `<` Left, `>` Right, `^` Home, `\u{7f}` Delete.

use crate::bamboo_wrapper::Method;
use crate::config::{BackspaceToneConfig, Config};
use crate::engine::{Action, Engine, Mode};
use crate::engine::{CAP_PREEDIT_TEXT, CAP_SURROUNDING_TEXT};
use std::time::{Duration, Instant};

const FREQ: &str = include_str!("../data/vietnamese-freq.dict");

const MODES: [Mode; 4] = [
    Mode::Preedit,
    Mode::Surrounding,
    Mode::Flow,
    Mode::ForwardBackspace,
];

/// The application the keys land in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Client {
    /// An in-process GTK client that reports its surrounding text.
    Direct,
    /// A Wayland client relayed by the compositor: its IBus context is
    /// gnome-shell's.
    Relay,
    /// A client that swallows every protocol delete (`DeleteSurroundingText`)
    /// and applies injected keys and commits: the "drop_delete" fault of the
    /// golden matrix.
    Swallower,
}

/// Where the main loop's ticks fall, and how long until the next key. The
/// engine reads the wall clock for one thing: a batch it just landed counts
/// as still in flight for 250 ms, and a report for three seconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pace {
    /// A pause after every key: every parked batch lands, and the next key
    /// comes long after the in-flight window closed.
    Slow,
    /// Every parked batch lands, but the next key comes inside the window: a
    /// quick hand, better than four keys a second.
    Steady,
    /// Keys keep coming while batches are parked; everything lands at the end.
    Fast,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Key {
    Char(char),
    Backspace,
    Enter,
    Tab,
    Left,
    Right,
    Home,
    Delete,
}

fn script_key(c: char) -> Key {
    match c {
        '\u{8}' => Key::Backspace,
        '\n' => Key::Enter,
        '\t' => Key::Tab,
        '<' => Key::Left,
        '>' => Key::Right,
        '^' => Key::Home,
        '\u{7f}' => Key::Delete,
        c => Key::Char(c),
    }
}

/// The twelve vowels in one fixed order; every tone row below follows it.
const PLAIN_VOWELS: &str = "aăâeêioôơuưy";
/// The Telex keys of each plain vowel: the letter, plus `w` for the breve
/// and the horn, twice for the circumflex.
const VOWEL_KEYS: [&str; 12] = [
    "a", "aw", "aa", "e", "ee", "i", "o", "oo", "ow", "u", "uw", "y",
];
/// The toned vowels, one row per tone key, in `PLAIN_VOWELS` order.
const TONED: [(&str, char); 5] = [
    ("àằầèềìòồờùừỳ", 'f'),
    ("áắấéếíóốớúứý", 's'),
    ("ảẳẩẻểỉỏổởủửỷ", 'r'),
    ("ãẵẫẽễĩõỗỡũữỹ", 'x'),
    ("ạặậẹệịọộợụựỵ", 'j'),
];

/// The Telex keys for one letter and the tone key it carries. `None` for
/// anything Telex does not type as a letter.
fn detype(c: char) -> Option<(String, Option<char>)> {
    if c == 'đ' {
        return Some(("dd".into(), None));
    }
    if let Some(i) = PLAIN_VOWELS.chars().position(|v| v == c) {
        return Some((VOWEL_KEYS[i].to_string(), None));
    }
    for (row, tone) in TONED {
        if let Some(i) = row.chars().position(|v| v == c) {
            return Some((VOWEL_KEYS[i].to_string(), Some(tone)));
        }
    }
    c.is_ascii_alphabetic().then(|| (c.to_string(), None))
}

/// The Telex keys a typist uses for `word`: each marked letter as its base
/// letter plus the mark key, and the tone key — last, or (`early`) right
/// after the last vowel group. `None` for a letter Telex cannot type.
fn telex(word: &str, early: bool) -> Option<String> {
    let mut keys = String::new();
    let mut tone = None;
    for c in word.chars() {
        let (letter, mark) = detype(c)?;
        keys.push_str(&letter);
        if mark.is_some() {
            tone = mark;
        }
    }
    if let Some(tone) = tone {
        let at = if early {
            keys.rfind(|c: char| "aeiouy".contains(c))? + 1
        } else {
            keys.len()
        };
        keys.insert(at, tone);
    }
    Some(keys)
}

/// A stand-in for the application, fed the way the server feeds a real one:
/// every action list goes through the same delivery rules `emit` applies
/// (injected Backspaces and their echoes, commits held behind those echoes,
/// protocol deletes gated on a report), the buffer applies the result, and
/// the application reports its text back after every change.
struct App {
    e: Engine,
    buf: Vec<char>,
    cursor: usize,
    preedit: String,
    /// Characters a delete asked for that the buffer did not hold.
    dropped: u32,
    /// Parked work the ticks could not drain.
    stuck: bool,
    /// Whether the application swallows protocol deletes.
    swallow: bool,
    /// The last action lists, when `TRACE` is on.
    log: Vec<String>,
    /// Every `RewriteByBackspace` delivered, with its commit.
    rewrites: Vec<String>,
    /// Protocol deletes the application swallowed so far.
    swallowed: u32,
}

thread_local! {
    /// X.com/Chrome on the Wayland relay leaves the caret at the character
    /// before the delete start after a negative-offset delete crosses it.
    static RELAY_OFFSET_CARET: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The relay forwards a Right press on a different channel than the
    /// protocol delete and commit, so the delete can arrive before the move.
    static RELAY_RIGHT_RACE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Injected Backspaces sent while the physical Backspace is still down
    /// are dropped by the relay (measured as ins ok=0 why=echo_stale).
    static RELAY_BACKSPACE_INJECT_DROP: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether the stand-in keeps the action lists for the trace probe.
static TRACE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// One configuration of the stand-in: `tone` is the "Xoá dấu bằng Backspace"
/// choice, the one setting that changes what a script with a Backspace shows.
fn new_app(mode: Mode, client: Client, tone: BackspaceToneConfig) -> App {
    new_app_with(mode, client, tone, false)
}

/// The same, with the Backspace row's second dropdown chosen: `take_back`
/// hands a tone key typed last back before the delete model runs.
fn new_app_with(mode: Mode, client: Client, tone: BackspaceToneConfig, take_back: bool) -> App {
    new_app_method(Method::Telex, mode, client, tone, take_back)
}

/// The engine's input method as the config names it.
fn method_config(method: Method) -> crate::config::MethodConfig {
    use crate::config::MethodConfig as M;
    match method {
        Method::Telex => M::Telex,
        Method::Vni => M::Vni,
        Method::Viqr => M::Viqr,
        Method::MsLayout => M::Microsoft,
        Method::Telex2 => M::Telex2,
        Method::TelexVni => M::TelexVni,
        Method::TelexVniViqr => M::TelexVniViqr,
        Method::VniFrench => M::VniFrench,
        Method::TelexW => M::TelexW,
    }
}

/// The same in another input method.
fn new_app_method(
    method: Method,
    mode: Mode,
    client: Client,
    tone: BackspaceToneConfig,
    take_back: bool,
) -> App {
    new_app_onsets(
        method,
        mode,
        client,
        tone,
        take_back,
        crate::config::ExtendedOnsetsConfig::Off,
    )
}

/// The same, with the "âm đầu mở rộng" row set to one of its three entries.
fn new_app_onsets(
    method: Method,
    mode: Mode,
    client: Client,
    tone: BackspaceToneConfig,
    take_back: bool,
    extended_onsets: crate::config::ExtendedOnsetsConfig,
) -> App {
    let mut e = Engine::new(method, mode);
    e.apply_config(&Config {
        method: method_config(method),
        mode: mode.into(),
        backspace_tone: tone,
        backspace_tone_follow_style: !take_back,
        extended_onsets,
        ..Config::default()
    });
    e.set_client(Some(
        match client {
            // The fault is the application's, not the context's.
            Client::Direct | Client::Swallower => "gtk4-im:test",
            Client::Relay => "gnome-shell",
        }
        .into(),
    ));
    e.set_capabilities(CAP_PREEDIT_TEXT | CAP_SURROUNDING_TEXT);
    // The owner's machine: /dev/uinput is writable.
    e.set_uinput_available(true);
    App {
        e,
        buf: Vec::new(),
        cursor: 0,
        preedit: String::new(),
        dropped: 0,
        stuck: false,
        swallow: client == Client::Swallower,
        log: Vec::new(),
        rewrites: Vec::new(),
        swallowed: 0,
    }
}

impl App {
    fn insert(&mut self, text: &str) {
        let at = self.cursor;
        for (i, c) in text.chars().enumerate() {
            self.buf.insert(at + i, c);
        }
        self.cursor = at + text.chars().count();
    }

    fn backspaces(&mut self, n: u32) {
        for _ in 0..n {
            if self.cursor > 0 {
                self.cursor -= 1;
                self.buf.remove(self.cursor);
            } else {
                self.dropped += 1;
            }
        }
    }

    /// The text the application shows: its buffer with the preedit at the caret.
    fn screen(&self) -> String {
        let mut s: String = self.buf[..self.cursor].iter().collect();
        s.push_str(&self.preedit);
        s.extend(&self.buf[self.cursor..]);
        s
    }

    /// `server::emit` over an ordered application: the injected Backspaces
    /// reach it before the commit that follows them.
    fn emit(&mut self, actions: &[Action]) {
        if TRACE.load(std::sync::atomic::Ordering::Relaxed) && !actions.is_empty() {
            self.log.push(format!("{actions:?}"));
        }
        let inject = self.e.uinput_available() && self.e.may_inject();
        let mut since_commit = 0u32;
        let mut injected = 0u32;
        let race = RELAY_RIGHT_RACE.with(|flag| flag.get());
        let drop_inject_on_backspace = RELAY_BACKSPACE_INJECT_DROP.with(|flag| flag.get())
            && actions.iter().any(|a| matches!(a, Action::Forward));
        let mut deferred_right = 0usize;
        for a in actions {
            match a {
                Action::Commit(text) => {
                    if deferred_right > 0 {
                        self.cursor = (self.cursor + deferred_right).min(self.buf.len());
                        deferred_right = 0;
                    }
                    if since_commit > 0 {
                        // Held until the Backspaces before it have echoed.
                        self.e.defer_commit(since_commit, text.clone());
                        since_commit = 0;
                    } else {
                        self.insert(text);
                    }
                }
                Action::CommitNow(text) => self.insert(text),
                Action::DeleteBefore(n) if inject && !self.e.x11_delete_without_report_ok() => {
                    self.backspaces(*n);
                    injected += *n;
                    since_commit += *n;
                }
                Action::DeleteBefore(n) => {
                    if !self.swallow && self.e.protocol_delete_ok() {
                        if race && *n as usize > self.cursor {
                            self.dropped += *n;
                        } else {
                            self.backspaces(*n);
                        }
                    } else {
                        self.dropped += *n;
                        self.swallowed += 1;
                    }
                }
                Action::DeleteSurrounding { offset, n } if inject => {
                    // Real Backspaces remove everything from the deletion
                    // start up to the caret.
                    let presses = (-(*offset as i64)).max(0) as u32;
                    self.backspaces(presses);
                    injected += presses;
                    since_commit += presses;
                }
                Action::DeleteSurrounding { offset, n } => {
                    if !self.swallow && self.e.surrounding_data_ok() {
                        let start = (self.cursor as i64 + *offset as i64).max(0) as usize;
                        let end = (start + *n as usize).min(self.buf.len());
                        let crossed = self.cursor >= start && self.cursor < end;
                        self.buf.drain(start..end);
                        if self.cursor > end {
                            self.cursor -= *n as usize;
                        } else {
                            self.cursor = self.cursor.min(start);
                        }
                        if RELAY_OFFSET_CARET.with(|flag| flag.get()) && *offset < 0 && crossed {
                            self.cursor = start.saturating_sub(1);
                        }
                    } else {
                        self.dropped += *n;
                        self.swallowed += 1;
                    }
                }
                Action::RewriteByBackspace { backspaces, commit } => {
                    self.rewrites
                        .push(format!("{backspaces} backspaces, commit {commit:?}"));
                    self.backspaces(*backspaces);
                    injected += *backspaces;
                    since_commit += *backspaces;
                    // `server::emit` has the same delivery rule for this
                    // action as for a `Commit` after injected Backspaces.
                    self.e.defer_commit(since_commit, commit.clone());
                    since_commit = 0;
                }
                Action::InjectBackspaces(n) | Action::InjectMarkerBackspaces(n) => {
                    if !drop_inject_on_backspace {
                        self.backspaces(*n);
                        injected += *n;
                    }
                }
                Action::ForwardBackspaces(n) => self.backspaces(*n),
                Action::ForwardRight(n) => {
                    if race {
                        deferred_right += *n as usize;
                    } else {
                        self.cursor = (self.cursor + *n as usize).min(self.buf.len());
                    }
                }
                Action::ForwardLeft(n) => self.cursor = self.cursor.saturating_sub(*n as usize),
                Action::UpdatePreedit { text, .. } => self.preedit = text.clone(),
                Action::HidePreedit => self.preedit.clear(),
                Action::Forward
                | Action::Consumed
                | Action::PostDelay(_)
                | Action::UpdateCandidates { .. }
                | Action::HideCandidates => {}
            }
        }
        if deferred_right > 0 {
            self.cursor = (self.cursor + deferred_right).min(self.buf.len());
        }
        // The server accounts the batch, then every injected Backspace comes
        // back as an echo the engine forwards.
        self.e.add_injected(injected);
        for _ in 0..injected {
            if self.e.take_injected_echo() {
                for text in self.e.note_echo_forwarded() {
                    let grace = Duration::from_millis(self.e.echo_apply_grace_ms());
                    self.e.park_commit(text, grace);
                }
            }
        }
    }

    fn report(&mut self) {
        let text: String = self.buf.iter().collect();
        let actions = self.e.set_surrounding(text.clone(), self.cursor as u32);
        self.emit(&actions);
        // Like the golden fake client: a swallower keeps its text, and the
        // same report comes again a frame later.
        if self.swallow && self.swallowed > 0 {
            let actions = self.e.set_surrounding(text, self.cursor as u32);
            self.emit(&actions);
        }
    }

    /// Run the main loop's ticks until nothing is parked: deadlines are
    /// backdated, as if the pause after the key had passed.
    fn settle(&mut self) {
        for _ in 0..8 {
            let mut pending = false;
            if let Some((at, _)) = self.e.per_key_park.as_mut() {
                *at = Instant::now() - Duration::from_millis(1);
                pending = true;
            }
            if let Some(at) = self.e.park_grace_until.as_mut() {
                *at = Instant::now() - Duration::from_millis(1);
                pending = true;
            }
            if let Some((at, _)) = self.e.deferred_fix.as_mut() {
                *at = Instant::now() - Duration::from_millis(1);
                pending = true;
            }
            for (at, _) in self.e.timed_commits.iter_mut() {
                *at = Instant::now() - Duration::from_millis(1);
                pending = true;
            }
            if self.e.has_held_inject() {
                pending = true;
            }
            if !pending {
                break;
            }
            let actions = self.e.tick();
            self.emit(&actions);
            // A real client reports its text once the batch has landed; a
            // key typed after that pause finds the fresh report waiting.
            self.report();
        }
        if self.e.has_deferred() || self.e.deferred_fix.is_some() {
            self.stuck = true;
        }
    }

    /// The pause between two keys of a real typist. The deadlines are
    /// backdated by `settle`; this ages the one record the engine times
    /// against the wall clock, so the next key sees what it would see after
    /// such a pause.
    fn pass_time(&mut self, pace: Pace) {
        let pause_ms = match pace {
            Pace::Slow => 4_000,
            // Inside the window: nothing to age.
            Pace::Steady | Pace::Fast => 0,
        };
        if let Some((at, _)) = self.e.in_flight_batch.as_mut() {
            *at = at
                .checked_sub(Duration::from_millis(pause_ms))
                .unwrap_or(*at);
        }
    }

    fn key(&mut self, key: Key) {
        self.key_event(key, true);
    }

    /// A repeated press of a held key: no release event between presses.
    fn key_held(&mut self, key: Key) {
        self.key_event(key, false);
    }

    fn key_event(&mut self, key: Key, release: bool) {
        self.log.clear();
        match key {
            Key::Char(c) => {
                let actions = self.e.process_char(c);
                let forwarded = actions.contains(&Action::Forward);
                self.emit(&actions);
                if forwarded {
                    self.insert(&c.to_string());
                }
            }
            Key::Backspace => {
                let actions = self.e.backspace();
                match actions {
                    Some(actions) => {
                        let forwarded = actions.contains(&Action::Forward);
                        self.emit(&actions);
                        if forwarded {
                            self.backspaces(1);
                        }
                    }
                    None => self.backspaces(1),
                }
                self.e.note_backspace_released();
            }
            key => {
                // An editing key ends the word: what the engine parked is
                // delivered, the engine resets and the application handles
                // the key itself.
                if !self.e.pending_echoes() {
                    for text in self.e.flush_deferred() {
                        self.insert(&text);
                    }
                }
                let actions = self.e.reset();
                if matches!(key, Key::Enter) {
                    self.e.note_enter();
                }
                self.emit(&actions);
                // The server holds an editing key while the reset's rewrite
                // is still parked; the tick settles it before the key lands.
                if self.e.has_deferred() {
                    self.settle();
                }
                match key {
                    Key::Enter => self.insert("\n"),
                    Key::Tab => self.insert("\t"),
                    Key::Left => self.cursor = self.cursor.saturating_sub(1),
                    Key::Right => self.cursor = (self.cursor + 1).min(self.buf.len()),
                    Key::Home => self.cursor = 0,
                    Key::Delete if self.cursor < self.buf.len() => {
                        self.buf.remove(self.cursor);
                    }
                    _ => {}
                }
                if matches!(key, Key::Left | Key::Right | Key::Home) {
                    self.e.note_caret_move();
                }
            }
        }
        if release {
            let actions = self.e.note_human_key_released();
            self.emit(&actions);
        }
        self.report();
    }
}

fn type_script(cfg: Config0, script: &str) -> App {
    let mut app = new_app_with(cfg.mode, cfg.client, cfg.tone, cfg.take_back);
    for c in script.chars() {
        app.key(script_key(c));
        // A fast typist's keys land inside one parked batch; the batch
        // still lands at the word end.
        after_key(&mut app, cfg.pace, c);
    }
    app.settle();
    app
}

/// What happens between this key and the next: the ticks a main loop would
/// run, then the typist's pause.
fn after_key(app: &mut App, pace: Pace, c: char) {
    if pace != Pace::Fast || c == ' ' {
        app.settle();
    }
    app.pass_time(pace);
}

/// One configuration a real desktop presents: the mode, the kind of client,
/// how fast the user types relative to the parked batches, and the "Xoá dấu
/// bằng Backspace" choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Config0 {
    mode: Mode,
    client: Client,
    pace: Pace,
    tone: BackspaceToneConfig,
    /// "Lấy lại phím dấu": a tone key typed last comes back first.
    take_back: bool,
}

/// Every configuration: the modes, clients, paces and Backspace choices
/// crossed.
fn configs(clients: &[Client], tones: &[BackspaceToneConfig]) -> Vec<Config0> {
    let mut out = Vec::new();
    for mode in MODES {
        for client in clients {
            for pace in [Pace::Slow, Pace::Steady, Pace::Fast] {
                for tone in tones {
                    out.push(Config0 {
                        mode,
                        client: *client,
                        pace,
                        tone: *tone,
                        take_back: false,
                    });
                }
            }
        }
    }
    out
}

/// The clients whose screen every mode must reproduce.
const HEALTHY: [Client; 2] = [Client::Direct, Client::Relay];

fn syllables() -> Vec<&'static str> {
    FREQ.lines()
        .filter_map(|line| line.split_once('\t').map(|(word, _)| word))
        .collect()
}

/// What the engine made of a syllable, next to its dictionary form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verdict {
    /// The screen shows the syllable as the dictionary spells it.
    Exact,
    /// The same letters and tone on another vowel: the dictionary's
    /// old-style spelling (`hoà`), the engine's the modern one (`hòa`).
    TonePlacement,
    /// Something else: a non-syllable the engine gave back as typed, or a
    /// spelling Telex does not type the way the dictionary spells it.
    Other,
}

/// A syllable's letters with every tone taken off.
fn untoned(word: &str) -> String {
    word.chars()
        .map(|c| {
            for (row, _) in TONED {
                if let Some(i) = row.chars().position(|v| v == c) {
                    return PLAIN_VOWELS.chars().nth(i).unwrap_or(c);
                }
            }
            c
        })
        .collect()
}

/// The tone key a syllable carries, when it has one.
fn tone_of(word: &str) -> Option<char> {
    TONED
        .iter()
        .find(|(row, _)| word.chars().any(|c| row.contains(c)))
        .map(|(_, tone)| *tone)
}

fn verdict(word: &str, shown: &str) -> Verdict {
    if word == shown {
        Verdict::Exact
    } else if untoned(word) == untoned(shown) && tone_of(word) == tone_of(shown) {
        Verdict::TonePlacement
    } else {
        Verdict::Other
    }
}

/// The screens the configurations produced, each with the configurations
/// that show it, in configuration order.
fn group(cfgs: &[Config0], shown: &[String]) -> Vec<(String, Vec<Config0>)> {
    let mut groups: Vec<(String, Vec<Config0>)> = Vec::new();
    for (cfg, screen) in cfgs.iter().zip(shown) {
        match groups.iter_mut().find(|(out, _)| out == screen) {
            Some((_, mine)) => mine.push(*cfg),
            None => groups.push((screen.clone(), vec![*cfg])),
        }
    }
    groups
}

/// The configurations behind one screen, compactly: a mode all of whose
/// configurations are there reads as the mode alone.
fn who(mine: &[Config0], all: &[Config0]) -> String {
    let mut parts: Vec<String> = Vec::new();
    for mode in MODES {
        let of_mode = |c: &Config0| c.mode == mode;
        if !mine.iter().any(of_mode) {
            continue;
        }
        if all.iter().filter(|c| of_mode(c)).count() == mine.iter().filter(|c| of_mode(c)).count() {
            parts.push(format!("{mode:?}"));
        } else {
            let each: Vec<String> = mine
                .iter()
                .filter(|c| of_mode(c))
                .map(|c| format!("{:?}/{:?}", c.client, c.pace))
                .collect();
            parts.push(format!("{mode:?} [{}]", each.join(", ")));
        }
    }
    parts.join(" + ")
}

/// One line per distinct screen: the text and the modes that show it.
fn describe(groups: &[(String, Vec<Config0>)], all: &[Config0]) -> String {
    groups
        .iter()
        .map(|(shown, mine)| format!("{shown:?} in {}", who(mine, all)))
        .collect::<Vec<_>>()
        .join("  |  ")
}

/// Every syllable through every healthy-client configuration, with the
/// default Backspace choice (no Backspace is typed). A finding is a syllable
/// the modes disagree about. What they agree on is counted against the
/// dictionary form and printed.
fn audit_corpus(early: bool) -> Vec<String> {
    let configs = configs(&HEALTHY, &[BackspaceToneConfig::WholeChar]);
    let words: Vec<(&str, String)> = syllables()
        .into_iter()
        .filter_map(|word| telex(word, early).map(|keys| (word, keys)))
        .collect();
    let mut findings: Vec<String> = Vec::new();
    for run in words.chunks(20) {
        // Words go through in short runs, each into a fresh application:
        // like a real client, the stand-in reports its whole text after
        // every key, and one 40,000-character document would cost more per
        // key than the typing itself.
        let script: String = run.iter().map(|(_, keys)| format!("{keys} ")).collect();
        let screens: Vec<String> = configs
            .iter()
            .map(|cfg| type_script(*cfg, &script).screen())
            .collect();
        let parts: Vec<Vec<&str>> = screens.iter().map(|s| s.split(' ').collect()).collect();
        // The first word the screens disagree on: everything after it may
        // only be shifted by it.
        let first = (0..run.len()).find(|&i| {
            let column: Vec<&str> = parts
                .iter()
                .map(|p| p.get(i).copied().unwrap_or(""))
                .collect();
            column.windows(2).any(|pair| pair[0] != pair[1])
        });
        let Some(i) = first else {
            continue;
        };
        let (word, keys) = &run[i];
        let alone: Vec<String> = configs
            .iter()
            .map(|cfg| type_script(*cfg, &format!("{keys} ")).screen())
            .collect();
        let groups = group(&configs, &alone);
        if groups.len() > 1 {
            findings.push(format!(
                "{word} typed as {keys:?}: {}",
                describe(&groups, &configs)
            ));
            continue;
        }
        let column: Vec<String> = parts
            .iter()
            .map(|p| p.get(i).copied().unwrap_or("").to_string())
            .collect();
        findings.push(format!(
            "{word} typed as {keys:?}: alone every mode shows {:?}, but as word {} of its run: {}",
            alone[0],
            i + 1,
            describe(&group(&configs, &column), &configs)
        ));
    }
    let mut placed = 0;
    let mut other: Vec<&str> = Vec::new();
    for (word, keys) in &words {
        // The screen ends with the typed space.
        let shown = type_script(configs[0], &format!("{keys} ")).screen();
        match verdict(word, shown.trim_end_matches(' ')) {
            Verdict::Exact => {}
            Verdict::TonePlacement => placed += 1,
            Verdict::Other => other.push(word),
        }
    }
    eprintln!(
        "{} syllables: {} come out in the modern tone placement, {} are not kept composed: {}",
        words.len(),
        placed,
        other.len(),
        other.join(" ")
    );
    findings
}
/// Every syllable of the frequency table, typed with the tone key last: the
/// four modes, both clients and all three paces show the same text.
#[test]
fn audit_syllables_agree_in_every_mode_tone_last() {
    let findings = audit_corpus(false);
    assert!(findings.is_empty(), "\n{}", findings.join("\n"));
}

/// The keys show as typed while typing, not only once a space lands.
#[test]
fn an_english_word_shows_its_keys_while_typing() {
    // `life` used to sit on screen as `lìe` until the space rewrote it: the
    // lenient prefix verdict kept a shape that cannot become a Vietnamese word.
    // Every mode but OFF, on the key that creates the shape: the three
    // streaming modes rewrite the word they have already committed.
    let modes = [
        Mode::Preedit,
        Mode::Surrounding,
        Mode::Flow,
        Mode::ForwardBackspace,
    ];
    for (keys, want) in [
        ("life", "life"),
        ("chief", "chief"),
        ("lift", "lift"),
        ("windowf", "windowf"),
    ] {
        for mode in modes {
            assert_eq!(
                screen_of(mode, Pace::Slow, keys),
                want,
                "{keys:?} in {mode:?}"
            );
        }
    }
    // A word that IS Vietnamese keeps composing on the way, and a valid word
    // English also produces stays Vietnamese (`list` -> `lít`).
    for (keys, want) in [
        ("tieengs", "tiếng"),
        ("hoaf", "hòa"),
        ("giemf", "gièm"),
        ("dduo", "đuo"),
        ("list", "lít"),
    ] {
        for mode in modes {
            assert_eq!(
                screen_of(mode, Pace::Slow, keys),
                want,
                "{keys:?} in {mode:?}"
            );
        }
    }
}

/// A real Vietnamese word keeps its marks; only English shapes go back to raw.
#[test]
fn a_vietnamese_word_keeps_its_marks_at_the_word_end() {
    // The core contract: the auto-restore must never turn a Vietnamese word
    // into its raw keys. Rows also pin what must NOT change with it: a valid
    // word English typing also produces (`list` -> `lít`); a doubled tone key
    // that leaves a mark shows the raw keys (`caaujj`), while one that drops
    // the mark still loses its key (`pussh` -> `push`).
    for (keys, want) in [
        ("chaof ", "chào "),
        ("hoaf ", "hòa "),
        ("hoafng ", "hoàng "),
        ("tieengs ", "tiếng "),
        ("vieejt ", "việt "),
        ("nguowif ", "người "),
        ("chuyeenj ", "chuyện "),
        ("xuoongs ", "xuống "),
        ("cuar ", "của "),
        ("nghieengs ", "nghiếng "),
        ("giemf ", "gièm "),
        ("dduo ", "dduo "),
        ("dduow ", "đươ "),
        ("list ", "lít "),
        ("test ", "tét "),
        ("most ", "mót "),
        ("pussh ", "push "),
        ("caaujj ", "caaujj "),
        ("raww ", "raw "),
    ] {
        for mode in [Mode::Preedit, Mode::Surrounding, Mode::ForwardBackspace] {
            assert_eq!(
                screen_of(mode, Pace::Slow, keys),
                want,
                "{keys:?} in {mode:?}"
            );
        }
    }
}

/// An English word whose tone key left a mark comes back as its raw keys.
#[test]
fn an_english_word_goes_back_to_its_keys() {
    // `life` used to commit `lìe`: the mark sat on a vowel a later vowel of the
    // cluster takes, the word was not a syllable, and bamboo's lenient prefix
    // verdict kept it composed. A word end extends nothing, so it restores.
    for (keys, want) in [
        ("life ", "life "),
        ("chief ", "chief "),
        ("bier ", "bier "),
        ("windowf ", "windowf "),
        ("left ", "left "),
    ] {
        for mode in [
            Mode::Preedit,
            Mode::Surrounding,
            Mode::Flow,
            Mode::ForwardBackspace,
        ] {
            assert_eq!(
                screen_of(mode, Pace::Slow, keys),
                want,
                "{keys:?} in {mode:?}"
            );
        }
    }
}

/// The same syllables with the tone key right after its vowel.
#[test]
fn audit_syllables_agree_in_every_mode_tone_early() {
    let findings = audit_corpus(true);
    assert!(findings.is_empty(), "\n{}", findings.join("\n"));
}

#[test]
fn telex_detypes_the_marks() {
    assert_eq!(telex("tiếng", false).as_deref(), Some("tieengs"));
    assert_eq!(telex("tiếng", true).as_deref(), Some("tieesng"));
    assert_eq!(telex("được", false).as_deref(), Some("dduwowcj"));
    assert_eq!(telex("nước", false).as_deref(), Some("nuwowcs"));
    assert_eq!(telex("hưởng", false).as_deref(), Some("huwowngr"));
    // `c` + `ầ` + `y`, built from the tone table: circumflex and tone together.
    assert_eq!(
        telex(&format!("c{}y", TONED[0].0.chars().nth(2).unwrap()), false).as_deref(),
        Some("caayf")
    );
    assert_eq!(telex("ba", false).as_deref(), Some("ba"));
}

/// Step-by-step trace of one script through one mode: every key with the
/// actions it produced, then the screen. For narrowing a reported defect.
#[test]
fn audit_probe_trace() {
    let script = std::env::var("MANGRS_AUDIT_SCRIPT").unwrap_or_else(|_| "giemf ".into());
    let mode = match std::env::var("MANGRS_AUDIT_MODE")
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "surrounding" => Mode::Surrounding,
        "flow" => Mode::Flow,
        "forwardbackspace" => Mode::ForwardBackspace,
        _ => Mode::Preedit,
    };
    let pace = match std::env::var("MANGRS_AUDIT_PACE")
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "fast" => Pace::Fast,
        "steady" => Pace::Steady,
        _ => Pace::Slow,
    };
    let tone = match std::env::var("MANGRS_AUDIT_TONE")
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "tonefirst" => BackspaceToneConfig::ToneFirst,
        "wholechar" => BackspaceToneConfig::WholeChar,
        "unikeywalk" => BackspaceToneConfig::UnikeyWalk,
        _ => BackspaceToneConfig::WholeCharRestore,
    };
    let client = match std::env::var("MANGRS_AUDIT_CLIENT")
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "relay" => Client::Relay,
        "swallower" => Client::Swallower,
        _ => Client::Direct,
    };
    let mut app = new_app(mode, client, tone);
    let mut lines = Vec::new();
    TRACE.store(true, std::sync::atomic::Ordering::Relaxed);
    lines.push(format!(
        "== {mode:?}/{client:?}/{pace:?}/{tone:?} script {script:?} =="
    ));
    for c in script.chars() {
        app.key(script_key(c));
        let mut log = Vec::new();
        after_key(&mut app, pace, c);
        log.push(format!(
            "tail={:?} raw={:?} park={:?} fix={:?} screen={:?}",
            app.e.tail,
            app.e.wrapper.raw(),
            app.e.per_key_park.as_ref().map(|(_, t)| t.clone()),
            app.e.deferred_fix.as_ref().map(|(_, t)| t.clone()),
            app.screen()
        ));
        log.push(format!("actions [{}]", app.log.join("][ ")));
        // Printed once the script is typed: the trace must not change the
        // timing it records.
        lines.push(format!("  {c:?}: {}", log.join("  ")));
    }
    app.settle();
    lines.push(format!(
        "  end: screen={:?} dropped={}",
        app.screen(),
        app.dropped
    ));
    TRACE.store(false, std::sync::atomic::Ordering::Relaxed);
    eprintln!("{}", lines.join("\n"));
}

/// Real typing beyond one word and a space: editing, punctuation, word
/// boundaries, numbers, other languages, the marks Telex shares with
/// letters. Every script goes through every configuration.
const SCENARIOS: &[(&str, &str)] = &[
    ("tone then backspace", "toanf\u{8} "),
    ("tone, backspace twice", "toanf\u{8}\u{8} "),
    ("tone, backspace x3", "toanf\u{8}\u{8}\u{8} "),
    ("dd backspace d", "dd\u{8}d "),
    ("dd backspace backspace d", "dd\u{8}\u{8}d "),
    ("tieng backspace", "tieengs\u{8} "),
    ("tieng backspace x2", "tieengs\u{8}\u{8} "),
    ("tieng backspace x3", "tieengs\u{8}\u{8}\u{8} "),
    ("tieng backspace x4", "tieengs\u{8}\u{8}\u{8}\u{8} "),
    ("word space backspace", "chaof \u{8}"),
    ("word space backspace x2", "chaof \u{8}\u{8}"),
    ("word space backspace s", "chaof \u{8}s"),
    ("word space backspace backspace f", "chaof \u{8}\u{8}f"),
    ("undo tone backspace", "ass\u{8} "),
    ("raww backspace", "raww\u{8} "),
    ("toool backspace", "toool\u{8} "),
    ("tone backspace flow word", "huongwf\u{8} "),
    ("undo horn backspace x3", "huongwrw\u{8}\u{8}\u{8} "),
    ("aaf backspace", "aaf\u{8} "),
    ("uw backspace", "uw\u{8} "),
    ("ow backspace", "ow\u{8} "),
    ("nawm backspace x3", "nawm\u{8}\u{8}\u{8} "),
    ("backspace across words", "chaof xin\u{8}\u{8}\u{8}\u{8} "),
    (
        "backspace into word",
        "vieetj nam\u{8}\u{8}\u{8}\u{8}\u{8}\u{8} ",
    ),
    (
        "backspace more than typed",
        "aaa\u{8}\u{8}\u{8}\u{8}\u{8}\u{8}",
    ),
    ("backspace on empty", "\u{8}\u{8}chao "),
    ("comma", "chao, "),
    ("period", "chao. "),
    ("question", "khong? "),
    ("exclaim", "khong! "),
    ("semicolon", "khong; "),
    ("colon", "khong: "),
    ("paren", "(chao) "),
    ("quotes", "\"chao\" "),
    ("dots", "chao... "),
    ("hyphen word", "ke-hoach "),
    ("email", "e-mail "),
    ("digit after word", "vieetj4 "),
    ("digit then word", "2chao "),
    ("date", "ngayf 25/12 "),
    ("percent", "100% "),
    ("unit", "50kg "),
    ("alphanum", "abc123 "),
    ("url https", "https://example.com/a?b=c "),
    ("url www", "www.example.com "),
    ("domain", "gmail.com "),
    ("double space", "a  b "),
    ("double dash", "a -- b "),
    ("caps word", "CHAOF "),
    ("capital word", "Chaof "),
    ("caps no mark", "CHAO "),
    ("camel", "NguyenVanA "),
    ("inner caps", "McDonald "),
    ("iPhone", "iPhone "),
    ("english hello", "hello world "),
    ("english university", "university "),
    ("english popular", "popular "),
    ("english question", "question "),
    ("english sequoia", "sequoia "),
    ("english huong", "huong "),
    ("english duong", "duong "),
    ("english thuong", "thuong "),
    ("english commit", "commit pushed "),
    ("english pushed", "pushed "),
    ("abbr dc", "dc "),
    ("abbr ko", "ko "),
    ("abbr bn", "bn "),
    ("abbr k", "k "),
    ("adr", "adr "),
    ("son", "son "),
    ("hue", "hue "),
    ("que", "que "),
    ("quy", "quy "),
    ("gia", "gia "),
    ("gi", "gi "),
    ("gin", "gin "),
    ("muoi", "muowif "),
    ("muon", "muown "),
    ("thuo", "thuowr "),
    ("ruoi", "ruowifo "),
    ("xuong", "xuwoongs "),
    ("huong w", "huongw "),
    ("aas", "aas "),
    ("aass", "aass "),
    ("ooo", "ooo "),
    ("aww", "aww "),
    ("oww", "oww "),
    ("uww", "uww "),
    ("eez", "eez "),
    ("enter after word", "tiengs\n"),
    ("enter after tone", "tieeng\n"),
    ("tab after word", "tiengs\t"),
    ("right after word", "tiengs>"),
    ("left after word", "tiengs<"),
    ("home after word", "tiengs^"),
    ("sentence 1", "Tooi yeu tieengs Viet. "),
    (
        "sentence 2",
        "Hoangf hon buoifi chieeuf, chuungs tooi ddj ra boorr bien. ",
    ),
    (
        "sentence 3",
        "Nguowif ddang huowngr thuoowcs neen thoai mai. ",
    ),
    ("sentence caps", "Xin chao, Tooi ten la Nam. "),
    ("space twice in text", "chao  toi "),
];

/// The screens a script produces, each with the configurations that show
/// it, in configuration order.
fn scenario_groups(script: &str, configs: &[Config0]) -> Vec<(String, Vec<Config0>)> {
    let shown: Vec<String> = configs
        .iter()
        .map(|cfg| type_script(*cfg, script).screen())
        .collect();
    group(configs, &shown)
}

/// The scripts whose Flow screen is meant to differ from the other modes:
/// erasing a word's terminator hands the word back to the composition, tone
/// included, "để sửa tiếp" (FEATURES-vi, "Backspace và xoá dấu"), so the
/// next mark key edits that word where the other modes start a new one. The
/// same rule keeps `đ` alive after its mark key is taken back, so the next
/// `d` composes it again (`dd` + Backspace + `d`).
const FLOW_KEEPS_THE_WORD_LIVE: &[&str] = &["chaof \u{8}s", "chaof \u{8}\u{8}f", "dd\u{8}d "];

/// Real typing beyond one word and a space: editing, punctuation, word
/// boundaries, numbers, other languages, the marks Telex shares with
/// letters. Except for the scripts Flow is documented to answer differently,
/// every configuration shows the same text for the same keys.
///
/// One client kind and one Backspace choice at a time: the choice is the
/// user's, and a client that swallows protocol deletes pays its own
/// documented differences.
/// One client and Backspace choice: what the three preedit-style modes
/// disagree about (a failure), and where Flow shows something else.
fn scenario_findings(client: Client, tone: BackspaceToneConfig) -> (Vec<String>, Vec<String>) {
    let configs = configs(&[client], &[tone]);
    let mut failures = Vec::new();
    let mut flow_notes = Vec::new();
    for (name, script) in SCENARIOS {
        let shown: Vec<String> = configs
            .iter()
            .map(|cfg| type_script(*cfg, script).screen())
            .collect();
        let mut others: Vec<(String, Vec<Config0>)> = Vec::new();
        let mut flow: Vec<(String, Vec<Config0>)> = Vec::new();
        for (cfg, screen) in configs.iter().zip(&shown) {
            let into = if cfg.mode == Mode::Flow {
                &mut flow
            } else {
                &mut others
            };
            match into.iter_mut().find(|(out, _)| out == screen) {
                Some((_, mine)) => mine.push(*cfg),
                None => into.push((screen.clone(), vec![*cfg])),
            }
        }
        let tag = format!("{name} ({script:?}) {client:?}/{tone:?}");
        if others.len() > 1 {
            failures.push(format!("{tag}: {}", describe(&others, &configs)));
        }
        // Flow runs on its own road (per-key rewrites, the word kept live
        // after an erased mark): reported, not asserted. The scripts below
        // are the documented ones; the rest are still open.
        if flow
            .iter()
            .any(|(screen, _)| !others.iter().any(|(other, _)| other == screen))
        {
            let documented = if FLOW_KEEPS_THE_WORD_LIVE.contains(script) {
                " [documented]"
            } else {
                ""
            };
            flow_notes.push(format!("{tag}{documented}: {}", describe(&flow, &configs)));
        }
    }
    (failures, flow_notes)
}

/// Both Backspace choices on the healthy clients: the three preedit-style
/// modes show the same text for every script, and where Flow shows another
/// one it is printed (never asserted).
#[test]
fn audit_scenarios_agree_in_every_mode() {
    let mut failures = Vec::new();
    let mut flow_notes = Vec::new();
    for client in HEALTHY {
        for tone in [
            BackspaceToneConfig::WholeChar,
            BackspaceToneConfig::WholeCharRestore,
        ] {
            let (f, n) = scenario_findings(client, tone);
            failures.extend(f);
            flow_notes.extend(n);
        }
    }
    if !flow_notes.is_empty() {
        eprintln!(
            "Flow differs from the other modes:\n{}",
            flow_notes.join("\n")
        );
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

/// The same sweep as a listing, the swallowing client included: every
/// script with the screens its configurations show. `MANGRS_AUDIT_ONLY`
/// keeps the names containing it, `MANGRS_AUDIT_CLIENT` one client kind.
#[test]
fn audit_probe_scenarios() {
    let only = std::env::var("MANGRS_AUDIT_ONLY").ok();
    let one = std::env::var("MANGRS_AUDIT_CLIENT").unwrap_or_default();
    let clients: Vec<Client> = [Client::Direct, Client::Relay, Client::Swallower]
        .into_iter()
        .filter(|c| one.is_empty() || format!("{c:?}") == one)
        .collect();
    let configs = configs(
        &clients,
        &[
            BackspaceToneConfig::WholeChar,
            BackspaceToneConfig::WholeCharRestore,
        ],
    );
    for (name, script) in SCENARIOS {
        if let Some(only) = &only {
            if !name.contains(only.as_str()) {
                continue;
            }
        }
        let groups = scenario_groups(script, &configs);
        if groups.len() == 1 {
            eprintln!(
                "-- {name}: all {} agree on {:?}",
                configs.len(),
                groups[0].0
            );
            continue;
        }
        eprintln!("-- {name}: {script:?}");
        eprintln!("   {}", describe(&groups, &configs));
    }
}

/// One script through one mode on a direct client with the default Backspace
/// choice: the screen it leaves.
fn screen_of(mode: Mode, pace: Pace, script: &str) -> String {
    screen_of_with(mode, pace, script, false)
}

/// The same, with the Backspace row's second dropdown on "Lấy lại phím dấu".
fn screen_of_taking_the_key_back(mode: Mode, pace: Pace, script: &str) -> String {
    screen_of_with(mode, pace, script, true)
}

fn screen_of_with(mode: Mode, pace: Pace, script: &str, take_back: bool) -> String {
    screen_of_tone(
        mode,
        pace,
        BackspaceToneConfig::WholeChar,
        take_back,
        script,
    )
}

/// The same with the tone model named, the way the dropdown sets it.
fn screen_of_tone(
    mode: Mode,
    pace: Pace,
    tone: BackspaceToneConfig,
    take_back: bool,
    script: &str,
) -> String {
    type_script(
        Config0 {
            mode,
            client: Client::Direct,
            pace,
            tone,
            take_back,
        },
        script,
    )
    .screen()
}

/// A word the composition cannot rebuild loses one character per Backspace.
#[test]
fn every_mode_deletes_one_character_from_a_fallback_word() {
    // `tooool` (t o o o o l) is raw-fallback text: the doubled `o` made `ô`,
    // the next `o` undid it, and bamboo shows the keys as typed. Backspace
    // used to recompose the remaining keys and rewrite the word into a
    // different text of the same length — `toool` -> `toooo` — which left the
    // composition poisoned and turned the keys after it into junk (`tóo`).
    for (keys, want) in [
        ("tooool\u{8} ", "tooo "),
        ("tooool\u{8}\u{8} ", "too "),
        ("tooool\u{8}\u{8}\u{8} ", "to "),
        ("tooool\u{8}s ", "tooos "),
        ("tooool\u{8}\u{8}s ", "toos "),
    ] {
        for mode in [
            Mode::Preedit,
            Mode::Surrounding,
            Mode::Flow,
            Mode::ForwardBackspace,
        ] {
            assert_eq!(
                screen_of(mode, Pace::Slow, keys),
                want,
                "{keys:?} in {mode:?}"
            );
        }
        // Every Backspace choice deletes a character too — the models differ
        // in what they delete, never in deleting nothing.
        for tone in [
            BackspaceToneConfig::ToneFirst,
            BackspaceToneConfig::WholeChar,
            BackspaceToneConfig::UnikeyWalk,
            BackspaceToneConfig::WholeCharRestore,
        ] {
            assert_eq!(
                screen_of_tone(Mode::Preedit, Pace::Slow, tone, false, keys),
                want,
                "{keys:?} with {tone:?}"
            );
        }
    }
    // The neighbours that already worked keep working: the fix must not turn
    // every doubled vowel into a released word.
    for (keys, want) in [
        ("toool\u{8} ", "too "),
        ("hoool\u{8} ", "hoo "),
        ("baaan\u{8} ", "baa "),
        ("vieetj\u{8} ", "việ "),
    ] {
        assert_eq!(screen_of(Mode::Preedit, Pace::Slow, keys), want, "{keys:?}");
    }
}

/// Flow's word end gives an extendable word back as the raw keys.
#[test]
fn flow_word_end_keeps_an_extendable_word_composed() {
    // Bamboo closes `gièm` as "not a word, but still extendable"
    // (`valid_prefix`), and the other modes keep such a word composed on
    // that verdict (`should_auto_restore`). Flow's word end reads "not a
    // word" alone and puts the raw keys back, so the tone the typist just
    // placed disappears at the space. Seven syllables of the frequency table
    // and its tone variants: gièm giém giép giẹm giẹp giẻm giẽm.
    for (keys, want) in [
        ("giemf ", "gièm "),
        ("gieps ", "giép "),
        ("giepj ", "giẹp "),
    ] {
        assert_eq!(
            screen_of(Mode::Preedit, Pace::Slow, keys),
            want,
            "{keys:?} in Preedit"
        );
        assert_eq!(
            screen_of(Mode::Flow, Pace::Slow, keys),
            want,
            "{keys:?} in Flow"
        );
    }
}

/// The Backspace row's second dropdown decides what a tone key typed last does.
#[test]
fn the_backspace_row_second_dropdown_decides_the_tone_key() {
    // The two answers, every mode, on the scripts the v1.3.2 fix was reported
    // for. "Theo kiểu xoá dấu" (the default) lets the model above run, so
    // "Xoá cả chữ" takes a screen character; "Lấy lại phím dấu" hands the tone
    // key back first.
    // A word the restore gave back to its keys is not in this list: the
    // screen holds no visible mark to take back, so both answers delete the
    // key the user sees (`ues` + Backspace is `ue` in every mode; see the
    // restored-word test below). The dropdown keeps its meaning on the words
    // that still carry a mark.
    for (keys, follow, take_back) in [
        ("tieengs\u{8} ", "tiến ", "tiêng "),
        ("hungf\u{8} ", "hùn ", "hung "),
    ] {
        for mode in [
            Mode::Preedit,
            Mode::Surrounding,
            Mode::Flow,
            Mode::ForwardBackspace,
        ] {
            assert_eq!(
                screen_of(mode, Pace::Slow, keys),
                follow,
                "{keys:?} in {mode:?} following the style"
            );
            assert_eq!(
                screen_of_taking_the_key_back(mode, Pace::Slow, keys),
                take_back,
                "{keys:?} in {mode:?} handing the key back"
            );
        }
    }
}

/// Backspace right after a tone key deletes the letter in Flow.
#[test]
fn flow_backspace_after_a_tone_key_takes_the_key_back() {
    // v1.3.2: "Backspace right after a tone key now takes that key back
    // instead of deleting the letter the user still needs: `u e s` (shown
    // `úe`) + Backspace gave a bare `ú`, now gives `ue`; `tiếng` + Backspace
    // gives `tiêng` rather than `tiến`. ... All four display modes." Flow
    // shows the composed word and hands the key to the application, which
    // deletes one screen character — the letter the tone key sits on.
    for (keys, want) in [
        ("ues\u{8} ", "ue "),
        ("tieengs\u{8} ", "tiêng "),
        ("tieengs\u{8}\u{8} ", "tiên "),
        ("aaf\u{8} ", "â "),
        ("huongwf\u{8} ", "hương "),
        ("toanf\u{8}\u{8} ", "toa "),
    ] {
        assert_eq!(
            screen_of_taking_the_key_back(Mode::Preedit, Pace::Slow, keys),
            want,
            "{keys:?} in Preedit"
        );
        assert_eq!(
            screen_of_taking_the_key_back(Mode::Flow, Pace::Slow, keys),
            want,
            "{keys:?} in Flow"
        );
    }
}

/// The same Backspace, fast enough that the word end is still parked.
#[test]
fn flow_backspace_after_a_tone_key_at_a_fast_pace_loses_a_letter() {
    // Two Backspaces inside one parked batch, before the first correction can
    // land: the second is one more character off the corrected word, not a
    // reason to drop the correction (`toàn` + two used to give `to `, and
    // `tiếng` + two `tiến`).
    for (keys, want) in [
        ("toanf\u{8}\u{8} ", "toa "),
        ("tieengs\u{8}\u{8} ", "tiên "),
        ("tieengs\u{8}\u{8}\u{8} ", "tiê "),
    ] {
        for mode in [Mode::Preedit, Mode::Flow] {
            assert_eq!(
                screen_of_taking_the_key_back(mode, Pace::Fast, keys),
                want,
                "{keys:?} in {mode:?} at a fast pace"
            );
        }
    }
}

/// A parked word disappears when a second word-ending key joins its batch.
#[test]
fn flow_keeps_a_parked_word_across_a_word_end() {
    // Two word-ending keys inside one parked batch — a burst the server
    // replays back-to-back, or a raised `flow_per_key_delay_ms`. The
    // terminator's batch is final, but the next word end (the space after a
    // comma, say) coalesces onto it as if it were still the same word and
    // replaces the parked text.
    for (keys, want) in [
        ("chao, ", "chao, "),
        ("ke-hoach ", "ke-hoach "),
        ("Tooi yeu tieengs Viet. ", "Tôi yeu tiếng Viet. "),
    ] {
        assert_eq!(
            screen_of(Mode::Preedit, Pace::Fast, keys),
            want,
            "{keys:?} in Preedit"
        );
        assert_eq!(
            screen_of(Mode::Flow, Pace::Fast, keys),
            want,
            "{keys:?} in Flow"
        );
    }
}

/// An address typed faster than the parked batch keeps its order.
#[test]
fn flow_keeps_a_url_in_order() {
    // The URL bypass hands every address character straight to the
    // application, so it overtook a batch still parked and the address came
    // out reordered (`//example.com/a?b=c https:`). The batch lands first
    // now, in the order the keys were typed.
    for keys in ["https://example.com/a?b=c ", "www.example.com "] {
        for mode in [Mode::Preedit, Mode::Flow] {
            assert_eq!(
                screen_of(mode, Pace::Fast, keys),
                keys,
                "{keys:?} in {mode:?} at a fast pace"
            );
        }
    }
}

/// A delete-swallowing client gets the same screen as a healthy one: the
/// drift repair and the key's own edit must not delete twice.
#[test]
fn surrounding_swallower_repair_keeps_the_word() {
    // A client that swallows protocol deletes, in Surrounding. Once the
    // engine knows, a drifted word is repaired with real Backspace presses
    // and the common suffix they remove typed back (`RewriteByBackspace`).
    // The server used to drop that commit; it now delivers it behind the
    // presses' echoes (pinned by
    // `server::tests::emit_rewrite_by_backspace_types_the_suffix_back`).
    // The key that surfaces the drift (the undoing third `o`) also carries
    // its own `DeleteBefore(1)` + `Commit("oo")` edit. That delete is
    // relative to the repaired tail, but the repair's commit lands behind
    // its presses, so an unfolded delete eats a letter of the prefix the
    // repair just restored (`ôoo` instead of `too`).
    let surrounding = Config0 {
        mode: Mode::Surrounding,
        client: Client::Swallower,
        pace: Pace::Slow,
        tone: BackspaceToneConfig::WholeChar,
        take_back: false,
    };
    assert_eq!(
        type_script(surrounding, "toool\u{8} ").screen(),
        "too ",
        "`toool` + Backspace + space on a client that swallows protocol deletes"
    );
}

/// A tone key that only moved the mark must not pile up in the raw keys: a
/// restore would write the whole pile into the application.
#[test]
fn a_retone_does_not_pile_up_raw_keys() {
    // The owner's sequence (measured live: fifteen raw keys for `lítf`), plus
    // a cycling run that ends on each tone key before a letter arrives.
    let pile = "lifsfsfsfsfsf";
    // The first script deletes into a word that is on screen as its raw keys,
    // and "Xóa từng ký tự" treats such text as plain: Flow releases it, so the
    // keys after the delete land literally instead of piling into a mark. The
    // other modes keep the composition, which is what this test is about.
    assert_eq!(
        screen_of(
            Mode::Flow,
            Pace::Slow,
            "lift\u{8}\u{8}\u{8}lit\u{8}fsfsfsfsfsfstf"
        ),
        "llifsfsfsfsfsfstf",
        "Flow deletes plain text one character at a time"
    );
    for (script, want) in [
        (pile, "lì"),
        ("lifsfsfsfsfsft", "lift"),
        ("lifsfsfsfsfsxt", "lixt"),
        ("lifsfsfsfsfsrt", "lirt"),
    ] {
        for mode in [Mode::Preedit, Mode::Surrounding, Mode::ForwardBackspace] {
            assert_eq!(
                screen_of(mode, Pace::Slow, script),
                want,
                "{script:?} in {mode:?}"
            );
        }
        // Flow is separate above: the delete hands the word over as plain text.
        assert_eq!(
            screen_of(Mode::Flow, Pace::Slow, script),
            want,
            "{script:?} in Flow"
        );
    }
    // A word that really is Vietnamese keeps its mark, however it was typed.
    for (script, want) in [("lifsfsfsfsfst", "lít"), ("lifsfsfsfsfsjt", "lịt")] {
        for mode in [Mode::Preedit, Mode::Surrounding, Mode::Flow] {
            assert_eq!(
                screen_of(mode, Pace::Slow, script),
                want,
                "{script:?} in {mode:?}"
            );
        }
    }
}

/// A legacy charset only re-encodes the text sent to the app: the same keys
/// through the same walk must leave the Unicode screen's exact encoding on
/// screen, in every mode, for every client and pace. A difference is a raw
/// leak or a delete count computed on the wrong form: the defect family the
/// pick, macro and word-end rounds fixed.
#[test]
fn audit_legacy_charset_replays_the_unicode_screen() {
    let configs = configs(&HEALTHY, &[BackspaceToneConfig::WholeChar]);
    let words: Vec<String> = syllables()
        .into_iter()
        .filter_map(|word| telex(word, false).map(|keys| format!("{keys} ")))
        .take(60)
        .collect();
    let script: String = words.concat();
    for cfg in &configs {
        let uni = type_script(*cfg, &script).screen();
        let mut app = new_app_with(cfg.mode, cfg.client, cfg.tone, cfg.take_back);
        app.e.apply_config(&Config {
            mode: cfg.mode.into(),
            charset: crate::config::CharsetConfig::Tcvn3,
            backspace_tone: cfg.tone,
            backspace_tone_follow_style: !cfg.take_back,
            ..Config::default()
        });
        for c in script.chars() {
            app.key(script_key(c));
            after_key(&mut app, cfg.pace, c);
        }
        app.settle();
        let leg = app.screen();
        let want = crate::bamboo_wrapper::encode(crate::bamboo_wrapper::Charset::Tcvn3, &uni);
        assert_eq!(
            leg, want,
            "mode={:?} client={:?} pace={:?} uni={uni:?} leg={leg:?}",
            cfg.mode, cfg.client, cfg.pace
        );
    }
}

/// A legacy charset re-encodes the text sent to the application and nothing
/// else: a literal bracket before the word stays on screen. The legacy
/// rewrite erased the whole tracked tail and committed only the encoded
/// word, so `[aa ` gave `© ` under TCVN3 in Surrounding and Forward
/// Backspace against `[© ` in Preedit and Flow.
#[test]
fn a_legacy_charset_keeps_a_literal_bracket_before_the_word() {
    use crate::config::{BracketConfig, CharsetConfig};
    for mode in MODES {
        for (script, want) in [
            ("[aa ", "[© "),
            ("[ab ", "[ab "),
            ("a [aa ", "a [© "),
            ("[aa. ", "[©. "),
            ("{aa ", "{© "),
            ("[aa\u{8} ", "[ "),
        ] {
            let mut app = new_app_method(
                Method::Telex,
                mode,
                Client::Direct,
                BackspaceToneConfig::WholeChar,
                false,
            );
            app.e.apply_config(&Config {
                method: method_config(Method::Telex),
                mode: mode.into(),
                bracket: BracketConfig::NonStart,
                charset: CharsetConfig::Tcvn3,
                ..Config::default()
            });
            for c in script.chars() {
                app.key(script_key(c));
                after_key(&mut app, Pace::Slow, c);
            }
            app.settle();
            assert_eq!(app.screen(), want, "{script:?} in {mode:?}");
        }
    }
}

/// Typing carries on after the mid-word restore to the raw keys. The modes
/// that commit every key must not write a character twice: `tired` came out
/// `tiired` because the key after the restore still counted its delete from
/// the composed word the restore had already erased.
#[test]
fn typing_carries_on_after_a_mid_word_restore() {
    // English words in the Vietnamese engine: each one composes a shape that
    // cannot become a Vietnamese word (`tỉ`, `pỉ`, `tỉ`), so the restore puts
    // the raw keys back mid-word, and the next letter follows it.
    // Both while the word is still open (the screen is what the typist
    // reads) and once the space lands it: Flow rewrites the whole word at
    // the word end, so a broken mid-word screen would hide behind the space.
    for word in ["tired", "pixel", "tireds", "tirer"] {
        for tail in ["", " "] {
            let script = format!("{word}{tail}");
            for mode in MODES {
                assert_eq!(
                    screen_of(mode, Pace::Steady, &script),
                    script,
                    "mode={mode:?} out={script:?}"
                );
            }
        }
    }
}

/// The committing modes show the raw keys while typing, at the same key the
/// preedit gives the word back: `tues` used to show `túe`, `user` `ủe`.
#[test]
fn every_mode_shows_the_raw_keys_before_the_space() {
    for word in ["tues", "dues", "user", "users", "hues", "ues", "uef", "uer"] {
        for tail in ["", " "] {
            let script = format!("{word}{tail}");
            for mode in MODES {
                assert_eq!(
                    screen_of(mode, Pace::Steady, &script),
                    script,
                    "mode={mode:?} out={script:?}"
                );
            }
        }
    }
}

/// One Backspace on a word the restore gave back deletes the letter on
/// screen, in every mode: there is no visible mark to take back, so the
/// Backspace row must not resurrect one. `ues` used to land on `ú` in the
/// preedit while the committing modes lost the tone.
#[test]
fn backspace_on_a_restored_word_deletes_the_letter_on_screen() {
    for (word, want) in [
        ("ues", "ue"),
        ("tues", "tue"),
        ("user", "use"),
        ("uef", "ue"),
        ("tired", "tire"),
    ] {
        for tail in ["", " "] {
            let script = format!("{word}\u{8}{tail}");
            let want = format!("{want}{tail}");
            for mode in MODES {
                for take_back in [false, true] {
                    assert_eq!(
                        screen_of_with(mode, Pace::Steady, &script, take_back),
                        want,
                        "mode={mode:?} take_back={take_back} in={script:?}"
                    );
                }
            }
        }
    }
}

/// One Backspace on a word the engine gave back to its keys: mid-word it
/// deletes the key on screen, and after a word end the terminator. Flow used
/// to swallow both, because the restored-keys record outlived its word and
/// sent the press at an empty word (`tues` + space + Backspace deleted
/// nothing, and cleared the tracked tail with it).
#[test]
fn backspace_after_a_restored_word() {
    for (script, want) in [
        ("tues`B`", "tue"),
        ("tues `B`", "tues"),
        ("tues `B``B`", "tue"),
        ("dues`B`", "due"),
        ("dues `B`", "dues"),
        ("ues `B``B``B`", "u"),
        ("tired `B`", "tired"),
        ("user`B``B`", "us"),
        // A word before it: the preedit holds the restored word alone, so the
        // press that empties it must not reach the application's text
        // (`a user` + four Backspaces left `a`, the space gone).
        ("a user`B``B``B``B`", "a "),
        ("a user`B``B``B``B``B`", "a"),
        ("user`B``B``B``B`", ""),
        ("a user`B``B``B`", "a u"),
    ] {
        let script = script.replace("`B`", "\u{8}");
        for mode in MODES {
            assert_eq!(
                screen_of(mode, Pace::Steady, &script),
                want,
                "mode={mode:?} in={script:?}"
            );
        }
    }
}

/// One script through one input method and mode on a direct client, at a
/// slow pace: the screen it leaves.
fn screen_in(method: Method, mode: Mode, script: &str) -> String {
    let mut app = new_app_method(
        method,
        mode,
        Client::Direct,
        BackspaceToneConfig::WholeChar,
        false,
    );
    for c in script.chars() {
        app.key(script_key(c));
        after_key(&mut app, Pace::Slow, c);
    }
    app.settle();
    app.screen()
}

/// A vowel after a kept word lands as typed. In the VNI family a digit that
/// marks nothing keeps its word (`ba` + `7`); the vowel typed next used to
/// make the wrapper replay the word's raw keys, the replay kept the word
/// again, and the replayed vowel asked for the same release until the two
/// calls had used up the stack.
#[test]
fn a_vowel_after_a_kept_word_lands_as_typed() {
    for method in [Method::Vni, Method::TelexVni, Method::TelexVniViqr] {
        for mode in MODES {
            for (keys, want) in [
                ("ba7a", "ba7a"),
                ("ba7a ", "ba7a "),
                // A digit that cannot extend a toned word.
                ("hao123456o ", "hạo6o "),
                // Backspace keeps the word a second time.
                ("ba7x\u{8}a ", "ba7a "),
            ] {
                assert_eq!(
                    screen_in(method, mode, keys),
                    want,
                    "{keys:?} in {method:?} in {mode:?}"
                );
            }
        }
    }
}

mod app_rule_tuning;
mod auto_capitalize;
mod backspace_held_char;
mod backspace_models;
mod bracket_backspace_recompose;
mod bracket_keys;
mod cancelled_mark_literal_tail;
mod charset_flow_tone_removal;
mod charset_flow_word_end;
mod double_space;
mod doubled_tone_key_raw;
mod em_dash;
mod em_dash_vni_french;
mod emoji_close_inline;
mod english_word_end;
mod extended_finals;
mod flow_atomic_first_word;
mod flow_backspace_legacy_model;
mod flow_backspace_legacy_retrack;
mod flow_key_right_after_backspace;
mod flow_loses_text_when_keys_arrive_close;
mod flow_raw_takeback;
mod flow_reset_pending;
mod flow_unikey_shape_backspace;
mod held_keys;
mod keep_repeats_flow;
mod kept_word_bracket_break;
mod legacy_midword_restore;
mod mark_key_repeated_apart_from_its_twin;
mod ms_layout_abbrev_override;
mod ms_layout_digit_types_a_letter;
mod pair_rewrite_after_caret_key;
mod preedit_backspace_shown_keys;
mod preedit_legacy_charset_display;
mod reopen_word_after_backspace;
mod restored_word_word_end;
mod retone_after_edit_key;
mod retone_at_word_start;
mod retone_flow_backspace;
mod retone_keep_position;
mod retone_relay_inside_word;
mod viqr_backspace_duplicate;
mod whole_char_backspace;
mod x11_no_surrounding_report;

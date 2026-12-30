// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! The only module that talks to `bamboo-core` directly.
//!
//! Keeping the dependency here means an upstream API change is a one-file
//! edit. `bamboo-core`'s `EditDelta` borrows the engine, so every method
//! below copies the delta into an owned `Edit` before returning.

use crate::config::BackspaceToneConfig;
use crate::debug_log;
use bamboo_core::{Charset as BambooCharset, Config, Engine, InputMethod, Mode};
use std::time::{Duration, Instant};

/// Above a typical deliberate double press, below mutter's default 500 ms
/// first-repeat delay: the gap that makes a repeated char an autorepeat.
const REPEAT_GAP_THRESHOLD: Duration = Duration::from_millis(400);

/// `keep_repeats_raw` release path: how long a press may follow the last one
/// and still count as the same hold. A real repeat comes at the keyboard's
/// rate (tens of ms, first one at the OS delay, under a second); a press that
/// long after the last one is a new press whose release the engine missed —
/// a key let go while a window lost focus.
const REPEAT_HOLD_CEILING: Duration = Duration::from_secs(1);

/// A release this soon after the press it belongs to is not a finger: it is
/// the key the engine injected itself coming back through `ProcessKeyEvent`
/// (Flow injects one key per letter, and the log shows those echoes arriving
/// 0-2 ms after the press while a human release is 30 ms or later). Counting
/// it would end the hold on every repeat the engine draws.
const INJECTED_RELEASE_WINDOW: Duration = Duration::from_millis(10);

/// One keystroke's effect on the text already on screen.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Edit {
    /// Number of Unicode scalar values to delete before inserting.
    pub delete_chars: usize,
    /// Text to insert after the deletion.
    pub insert: String,
}

impl Edit {
    pub fn is_empty(&self) -> bool {
        self.delete_chars == 0 && self.insert.is_empty()
    }
}

/// The autorepeat detector: the last real compose-feed char, when it
/// landed, and whether a hold is latched.
struct RepeatWatch {
    char: char,
    at: Instant,
    latched: bool,
}

/// Which input method the engine is configured for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Method {
    #[default]
    Telex,
    Vni,
    Viqr,
    MsLayout,
    Telex2,
    TelexVni,
    TelexVniViqr,
    VniFrench,
    TelexW,
}

impl Method {
    fn to_bamboo(self) -> InputMethod {
        match self {
            Method::Telex => InputMethod::telex(),
            Method::Vni => InputMethod::vni(),
            Method::Viqr => InputMethod::viqr(),
            Method::MsLayout => InputMethod::microsoft_layout(),
            Method::Telex2 => InputMethod::telex_2(),
            Method::TelexVni => InputMethod::telex_vni(),
            Method::TelexVniViqr => InputMethod::telex_vni_viqr(),
            Method::VniFrench => InputMethod::vni_french_layout(),
            Method::TelexW => InputMethod::telex_w(),
        }
    }
}

/// Output charset for committed text. `bamboo-core` ships all of these;
/// the menu/config expose them under short names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Charset {
    #[default]
    Unicode,
    Nfd,
    Tcvn3,
    Vni,
    Viqr,
    Viscii,
    Vps,
    Cp1258,
    Bkhcm,
    VietwareX,
    VietwareFull,
}

impl Charset {
    fn to_bamboo(self) -> BambooCharset {
        match self {
            Charset::Unicode => BambooCharset::Unicode,
            Charset::Nfd => BambooCharset::UnicodeCompound,
            Charset::Tcvn3 => BambooCharset::Tcvn3,
            Charset::Vni => BambooCharset::VniWindows,
            Charset::Viqr => BambooCharset::Viqr,
            Charset::Viscii => BambooCharset::Viscii,
            Charset::Vps => BambooCharset::Vps,
            Charset::Cp1258 => BambooCharset::Windows1258,
            Charset::Bkhcm => BambooCharset::Bkhcm1,
            Charset::VietwareX => BambooCharset::VietwareX,
            Charset::VietwareFull => BambooCharset::VietwareFull,
        }
    }
}

/// When a plain `w` turns into `ư`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum W2u {
    #[default]
    Disabled,
    NonStart,
    Everywhere,
}

/// When brackets type `ơ` and `ư`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Bracket {
    #[default]
    Disabled,
    NonStart,
    Everywhere,
}

/// Encode committed text. Legacy encodings are not one char per char (VNI's
/// `â` is `aâ`), so callers must count characters *after* encoding.
pub fn encode(charset: Charset, text: &str) -> String {
    bamboo_core::encode_charset(charset.to_bamboo(), text).into_owned()
}

/// Decode screen text from a legacy charset back to Unicode (the form the
/// wrapper's re-tracker reads).
pub fn decode(charset: Charset, text: &str) -> String {
    bamboo_core::decode_charset(charset.to_bamboo(), text).into_owned()
}

/// What the caller should do with a keystroke.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The key was consumed and produced this edit.
    Edit(Edit),
    /// The key was not Vietnamese input; pass it to the application unchanged.
    PassThrough,
    /// The key ended the composition (space, punctuation). Carries the word
    /// that was being composed, the raw keys that produced it, and how the
    /// result scores: `valid` is a complete Vietnamese syllable, `valid_prefix`
    /// also accepts a still-extendable one (`đuo`). Both are captured before
    /// the composition is cleared, so a caller that has not committed the word
    /// yet (preedit mode) can still decide.
    Finish {
        word: String,
        keys: WordKeys,
        valid: bool,
        valid_prefix: bool,
    },
}

/// The keys of the word that just ended: every press, and the ones that still
/// shape it — a tone key a later one replaced is no longer written back by a
/// restore.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WordKeys {
    pub raw: String,
    pub restore: String,
}

pub struct BambooWrapper {
    engine: Engine,
    method: Method,
    config: Config,
    /// Whether Vietnamese processing is on. English mode forwards every key.
    enabled: bool,
    /// Raw keys of the current word, tracked for macros and auto-restore.
    raw: String,
    /// One flag per character of `raw`: true when a later tone key took over
    /// the job this key did, so a restore leaves it out.
    raw_superseded: Vec<bool>,
    /// How many tone keys ran together, and where in `raw` that run started.
    /// Three or more is the user cycling the mark over one vowel (`f`/`s`
    /// toggling) and only the last key still shapes the word; two is how an
    /// English word carries them literally (`cursor`).
    tone_run: usize,
    tone_run_start: usize,
    /// Composition display override while bamboo's own output is poisoned.
    output_override: Option<String>,
    /// A mark was undone in the current word (`tô` + 'o' → `too`). Bamboo's
    /// internal state keeps the undone transformation hidden and resurfaces
    /// it on the next few keys ("too" + 'l' → "toool"), so later
    /// implausible deltas in this word fall back to plain appends.
    undo_in_word: bool,
    /// Whether the key that undid it was the same one typed just before: the
    /// method's own escape, where the lost character is what the user asked
    /// for (`pass`, `caaujj`). False means the repeat merely came away from
    /// its twin.
    undo_from_repeat: bool,
    /// After a repeated-key undo the rest of the word is literal letters:
    /// the undone key is gone and the next key must not re-compose the
    /// cancelled shape or the raw restore would write the extra key back
    /// (`dooomday` -> `đoomay`, `booomsday` -> `boómday`).
    literal_tail: bool,
    /// The last key took a mark off (`chào` + `f`, `cậu` + `j`, `ấm` + `a`),
    /// so the first Backspace of `wholechar_restore` pops it and the mark
    /// returns. One shot: consumed by that Backspace.
    undid_mark: bool,
    /// The current word is a Vietnamese abbreviation that bamboo's
    /// auto_correct reverted and the wrapper re-fixed (`ddc` → `đc`): not a
    /// valid syllable, so the word-end auto-restore must leave it alone.
    abbrev_fixed: bool,
    /// Experimental `keep_repeats_raw`: detected autorepeats stay raw.
    keep_repeats_raw: bool,
    /// The autorepeat detector (`keep_repeats_raw`).
    repeat_watch: Option<RepeatWatch>,
    /// `keep_repeats_raw`: a key release arrived since the last press. An
    /// autorepeat never sends one, so this — not a stopwatch — is what tells
    /// a held key from a deliberate double press.
    key_released: bool,
    /// `keep_repeats_raw`: a held key ended the word on this keystroke, so the
    /// screen must keep exactly what the hold streamed.
    hold_at_word_end: bool,
    /// `keep_repeats_raw`: any release has been seen. Clients that never
    /// forward a release (some XIM paths) keep the timing fallback.
    release_seen: bool,
    /// `keep_repeats_raw`: this keystroke re-established the raw trail —
    /// the trail override must survive the per-key clear only then.
    trail_live: bool,
    /// Flow `keep_repeats_raw`: hold a same-letter press after a release
    /// raw until the key goes up, so a hold cannot be cut by the injected
    /// delete a composed double needs.
    defer_doubles: bool,
    /// That deferred press is on screen (raw until release or repeat).
    deferred_double: bool,
    /// A repeat arrived while deferred: the key is held, not tapped.
    deferred_hold: bool,
    /// The deferred press was kept off screen; the first repeat adds it back.
    deferred_hidden: bool,
    /// `abbreviations` config: whether reverted non-syllable compositions
    /// get the dd→đ transform re-applied (đc, đk, đt, đg).
    abbrev: bool,
    /// The current word's composition was kept over bamboo's raw revert (a
    /// VNI-family digit could not extend a complete syllable, `hạo` + '6'):
    /// bamboo sits in its raw-append bypass, the visible output is the kept
    /// composition plus literal keys, and the word counts as valid so the
    /// word-end auto-restore cannot resurrect the consumed digits. Cleared
    /// with the other per-word flags on word end, reset, recomposition.
    kept_composition: bool,
    /// The last key made bamboo revert the whole composition to the raw keys
    /// (`tùng` + 'g' -> `tungfg`). The screen holds the keys, not the word, so
    /// the whole-character Backspace models recompose what is left instead of
    /// deleting one character of the raw text (`tungf` -> `tùng`).
    reverted_live: bool,
    /// True while a word is being composed (raw belongs to it).
    composing: bool,
    /// The text of a word this Backspace stopped composing: the caller has to
    /// hand it to the application when the word lived in the preedit.
    released: Option<String>,
    /// The composition output after the last operation (process, backspace,
    /// rebuild). `bamboo-core`'s `EditDelta` is relative to its internal
    /// `prev_preedit`, which `remove_last_output_char` does not refresh — so
    /// a keystroke right after a backspace would report a delete for a
    /// character that is already gone (the "backspace then type eats a
    /// letter" bug). We compute the delta ourselves against `last_output`.
    last_output: String,
    /// The engine wrote the word's raw keys over the composition mid-word.
    screen_raw: bool,
    /// The word bamboo-core finalized at the 32-slot overflow boundary
    /// (`Engine::just_committed`): from its side the word is committed text,
    /// and `output_str()` already reports only the fresh composition. The
    /// engine takes it on the same keystroke to land the word — commit it
    /// (preedit) or move it out of the tracked region (inline, uinput).
    pending_commit: Option<String>,
    /// How Backspace treats a tone-marked word. Set per keystroke by the
    /// engine (the uinput modes force `Off`); `Off` is the unikey undo.
    backspace_tone: BackspaceToneConfig,
    /// Whether a tone key typed last comes back before the delete model runs
    /// (`backspace_tone_follow_style` off). On by default: the model runs.
    take_tone_key_back: bool,
    /// Raw user keys of the word bamboo-core stashed at a clean word end,
    /// waiting for Backspace to reopen it from original transformations.
    reopen_raw: Option<String>,
    /// Experimental switch: expose the bamboo-core reopen stash at all.
    reopen_committed: bool,
}

/// What one Backspace model decided, so the caller knows whose press it is.
enum Backspace {
    /// The composition was rewritten to this edit.
    Edit(Edit),
    /// The model cannot express the shortened word: the word stops composing
    /// and the application's own press deletes the character.
    Released,
    /// This model has nothing to say; the unikey undo handles the press.
    Unikey,
}

/// Raw keys holding a bracket vowel need the live replay path: their case
/// and the per-key undo/bracket state live in the wrapper around
/// `process_char`, not in `feed_compose` alone.
fn has_bracket_key(keys: &str) -> bool {
    keys.chars().any(|c| matches!(c, '[' | ']' | '{' | '}'))
}

impl BambooWrapper {
    pub fn new(method: Method, config: Config) -> Self {
        let mut engine = Engine::with_config(method.to_bamboo(), config);
        // MăngRS never reads bamboo's retained full text; keeping it off
        // lets the reopen stash survive word ends without growing history.
        engine.set_full_text_tracking(false);
        Self {
            engine,
            method,
            config,
            enabled: true,
            raw: String::new(),
            raw_superseded: Vec::new(),
            tone_run: 0,
            tone_run_start: 0,
            output_override: None,
            undo_in_word: false,
            undo_from_repeat: false,
            literal_tail: false,
            undid_mark: false,
            abbrev_fixed: false,
            abbrev: true,
            keep_repeats_raw: false,
            repeat_watch: None,
            key_released: false,
            hold_at_word_end: false,
            release_seen: false,
            trail_live: false,
            defer_doubles: false,
            deferred_double: false,
            deferred_hold: false,
            deferred_hidden: false,
            kept_composition: false,
            reverted_live: false,
            composing: false,
            released: None,
            last_output: String::new(),
            screen_raw: false,
            pending_commit: None,
            backspace_tone: BackspaceToneConfig::ToneFirst,
            take_tone_key_back: false,
            reopen_raw: None,
            reopen_committed: false,
        }
    }

    pub fn set_reopen_committed(&mut self, on: bool) {
        self.reopen_committed = on;
        if !on {
            self.reopen_raw = None;
        }
    }

    /// How Backspace treats a tone-marked word (see `backspace`). The
    /// engine sets this per keystroke — the uinput modes force `Off`.
    pub fn set_backspace_tone(&mut self, tone: BackspaceToneConfig) {
        self.backspace_tone = tone;
    }

    /// Whether a trailing tone key is taken back before the delete model
    /// runs. The engine sets this from `backspace_tone_follow_style`.
    pub fn set_take_tone_key_back(&mut self, on: bool) {
        self.take_tone_key_back = on;
    }

    /// Returns whether the engine was rebuilt (the composition was reset).
    pub fn set_method(&mut self, method: Method) -> bool {
        if method != self.method {
            self.method = method;
            self.engine = Engine::with_config(method.to_bamboo(), self.config);
            self.engine.set_full_text_tracking(false);
            self.reopen_raw = None;
            self.raw.clear();
            self.last_output.clear();
            self.output_override = None;
            self.undo_in_word = false;
            self.literal_tail = false;
            self.undid_mark = false;
            self.kept_composition = false;
            self.reverted_live = false;
            self.repeat_watch = None;
            self.composing = false;
            self.pending_commit = None;
            true
        } else {
            false
        }
    }

    /// Returns whether the engine was rebuilt (the composition was reset).
    pub fn set_config(&mut self, config: Config) -> bool {
        if config != self.config {
            self.config = config;
            self.engine = Engine::with_config(self.method.to_bamboo(), config);
            self.engine.set_full_text_tracking(false);
            self.reopen_raw = None;
            self.raw.clear();
            self.last_output.clear();
            self.output_override = None;
            self.undo_in_word = false;
            self.literal_tail = false;
            self.undid_mark = false;
            self.kept_composition = false;
            self.repeat_watch = None;
            self.composing = false;
            self.pending_commit = None;
            true
        } else {
            false
        }
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        if !enabled {
            self.engine.reset();
            self.reopen_raw = None;
            self.raw.clear();
            self.last_output.clear();
            self.output_override = None;
            self.undo_in_word = false;
            self.literal_tail = false;
            self.undid_mark = false;
            self.kept_composition = false;
            self.repeat_watch = None;
            self.composing = false;
            self.pending_commit = None;
        }
        self.enabled = enabled;
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// The active input method, for method-specific decisions upstream.
    pub fn method(&self) -> Method {
        self.method
    }

    /// Load raw keystrokes back into the composition (the idle-commit
    /// re-entry): the engine replays them so tone keys can still transform
    /// the word — `rebuild_from_text` cannot, it builds marks without
    /// keystrokes and a following tone key starts a fresh word.
    pub fn replay_raw(&mut self, raw: &str) {
        if has_bracket_key(raw) {
            self.replay_live_keys(raw, false);
            return;
        }
        self.engine.reset();
        self.reopen_raw = None;
        self.raw = raw.to_string();
        self.raw_superseded.clear();
        self.composing = !raw.is_empty();
        self.undo_in_word = false;
        self.literal_tail = false;
        self.undid_mark = false;
        self.abbrev_fixed = false;
        self.kept_composition = false;
        self.reverted_live = false;
        self.repeat_watch = None;
        self.deferred_double = false;
        self.deferred_hold = false;
        self.deferred_hidden = false;
        self.output_override = None;
        self.screen_raw = false;
        self.last_output.clear();
        let mut output = String::new();
        for r in raw.chars() {
            output = self.feed_compose(r, false);
            // A replayed key sequence never exceeds the slots its own live
            // typing used (a pop removes keys, the tone strips and screen
            // re-tracks replay fitted words), so a boundary here cannot
            // happen; consume one anyway so state can never leak.
            let _ = self.pending_commit.take();
        }
        self.last_output = output;
    }

    /// Replay keys holding a bracket vowel through the live key path: the
    /// bracket's case and the per-key undo/bracket state come from
    /// `process_char`, and a fresh engine keeps an earlier uppercase bracket
    /// from turning `{` into lowercase `ơ` on recompose. Direct
    /// `feed_compose` replay is kept for ordinary words because the fallback
    /// word contract relies on it.
    fn replay_live_keys(&mut self, keys: &str, preserve_repeat: bool) -> String {
        let keep_repeats = self.keep_repeats_raw;
        let saved_repeat = self.repeat_watch.take();
        self.keep_repeats_raw = false;
        self.engine = Engine::with_config(self.method.to_bamboo(), self.config);
        self.engine.set_full_text_tracking(false);
        self.reopen_raw = None;
        self.raw.clear();
        self.raw_superseded.clear();
        self.tone_run = 0;
        self.tone_run_start = 0;
        self.output_override = None;
        self.undo_in_word = false;
        self.undo_from_repeat = false;
        self.literal_tail = false;
        self.undid_mark = false;
        self.abbrev_fixed = false;
        self.kept_composition = false;
        self.reverted_live = false;
        self.deferred_double = false;
        self.deferred_hold = false;
        self.deferred_hidden = false;
        self.screen_raw = false;
        self.composing = false;
        self.pending_commit = None;
        self.last_output.clear();
        for r in keys.chars() {
            let _ = self.process_char(r);
            let _ = self.pending_commit.take();
        }
        self.keep_repeats_raw = keep_repeats;
        if preserve_repeat {
            self.repeat_watch = saved_repeat;
        }
        self.output()
    }

    /// `abbreviations` config: keep the đ in reverted non-syllable
    /// compositions (`ddc` → `đc`). See the reversion fix in `process_char`.
    pub fn set_abbreviations(&mut self, on: bool) {
        self.abbrev = on;
    }

    /// Experimental `keep_repeats_raw`: autorepeats of the just-typed key
    /// stay raw instead of composing.
    /// A key went up: the next press of the same key is a new press, not the
    /// keyboard repeating it. Cheap on purpose — every release calls it.
    /// A release event a human produced, for tests that feed keys without
    /// real wall-clock pauses: the echo guard must not mistake it for the
    /// engine's own injected key coming back.
    #[cfg(test)]
    pub fn note_human_key_released(&mut self) {
        self.release_seen = true;
        self.key_released = true;
    }

    pub fn note_key_released(&mut self) -> bool {
        // Any release proves this client reports them, so the stopwatch
        // fallback can retire — even the echo of an injected key proves it.
        self.release_seen = true;
        // The engine's own injected key echoing back arrives while the finger
        // is still down: a hold must not read it as the user letting go.
        let echo = self
            .repeat_watch
            .as_ref()
            .is_some_and(|w| w.at.elapsed() <= INJECTED_RELEASE_WINDOW);
        if echo {
            return false;
        }
        self.key_released = true;
        true
    }

    /// Whether a detected key hold is streaming raw right now. The screen
    /// already shows those letters; a word-end restore would rewrite them
    /// under the finger, so it must wait until the hold ends.
    /// The word just ended on a keystroke that arrived while a key was held.
    pub fn hold_at_word_end(&self) -> bool {
        self.hold_at_word_end
    }

    pub fn hold_is_live(&self) -> bool {
        self.keep_repeats_raw && matches!(&self.repeat_watch, Some(w) if w.latched)
    }

    pub fn deferred_double_active(&self) -> bool {
        self.deferred_double
    }

    pub fn set_keep_repeats_raw(&mut self, on: bool) {
        self.keep_repeats_raw = on;
    }

    pub fn keep_repeats_raw_on(&self) -> bool {
        self.keep_repeats_raw
    }

    /// Flow only: defer a same-letter press after a release until key-up.
    pub fn set_defer_doubles(&mut self, on: bool) {
        self.defer_doubles = on;
    }

    /// The key went up: finish a deferred press with its composition (tap)
    /// or the raw trail (hold). Returns the text the engine must land.
    pub fn finish_deferred_double(&mut self) -> Option<String> {
        if !self.deferred_double {
            return None;
        }
        let held = self.deferred_hold || matches!(&self.repeat_watch, Some(w) if w.latched);
        self.deferred_double = false;
        self.deferred_hold = false;
        self.deferred_hidden = false;
        let want = if held {
            self.raw.clone()
        } else {
            self.engine.output_str().to_string()
        };
        self.output_override = held.then(|| want.clone());
        self.last_output = want.clone();
        self.kept_composition = false;
        Some(want)
    }

    /// Feed one in-word key to bamboo-core and return the visible output.
    ///
    /// Shared by `process_char`, the `backspace` recomposition and
    /// `replay_raw`: every path that replays raw keys must run the same
    /// guards, or a word kept in one path resurrects its raw keys through
    /// another (Backspace, the idle-commit re-entry). `timed` marks the
    /// real keystroke path — only it updates the autorepeat detector, so a
    /// replay's instant re-derivation never measures gaps.
    /// The character fed to bamboo-core for a key. The Microsoft layout
    /// types the capitals on its shifted digit row (`! @ # $ )` -> Ă Â Ê Ô
    /// Đ), but bamboo's DFA fast path rebuilds a rule's result from its
    /// lowercase form and the key's own case, and `!` is not uppercase, so
    /// every shifted word after the first came out lowercase. Feeding the
    /// capital directly keeps the case on both paths.
    fn ms_fed_char(&self, c: char) -> char {
        if self.method != Method::MsLayout {
            return c;
        }
        match c {
            '!' => 'Ă',
            '@' => 'Â',
            '#' => 'Ê',
            '$' => 'Ô',
            ')' => 'Đ',
            _ => c,
        }
    }

    fn feed_compose(&mut self, c: char, timed: bool) -> String {
        // The detector runs on real keystrokes only (timed): replays
        // re-feed chars instantly and must not measure gaps. Same char
        // past the threshold is a fresh hold; while latched, the ~30 ms
        // repeat cadence keeps it raw; a same-char gap under the
        // threshold without a latch is a deliberate double press.
        // A mark key that can still act is a mark, never a hold: `s` twice
        // undoes the tone, `w` twice takes the horn/breve off (`raw` + `w` ->
        // `ră` + `w` -> `raw`). Latching either as an autorepeat landed the
        // literal instead (`xinss`, `raww`) — the owner's slow double tap.
        let acts_on_a_vowel = self
            .output()
            .chars()
            .any(|w| is_vowel_letter(base_letter(w)));
        let horn_key = matches!(
            self.method,
            Method::Telex
                | Method::Telex2
                | Method::TelexW
                | Method::TelexVni
                | Method::TelexVniViqr
        ) && c.eq_ignore_ascii_case(&'w');
        let armed_tone = acts_on_a_vowel && (tone_keys(self.method).contains(&c) || horn_key);
        let mut repeat_raw = false;
        let mut defer_double = false;
        let deferred_was_active = self.deferred_double;
        if timed && self.keep_repeats_raw && c.is_alphabetic() && !armed_tone {
            let now = Instant::now();
            let same = matches!(&self.repeat_watch, Some(w) if w.char == c);
            let latched = match &self.repeat_watch {
                Some(w) if w.char == c => {
                    if self.release_seen {
                        // The keyboard's own answer: a press with no release
                        // since the last one is the key still being held, and
                        // a release in between is a deliberate double press —
                        // so `oo` composes as usual however slowly it is
                        // typed, and a hold stays raw however fast it repeats.
                        // The ceiling only bounds a release the engine never
                        // saw (the key went up while another window had focus).
                        !self.key_released && now.duration_since(w.at) <= REPEAT_HOLD_CEILING
                    } else {
                        let gap = now.duration_since(w.at);
                        (w.latched && gap < REPEAT_GAP_THRESHOLD) || gap >= REPEAT_GAP_THRESHOLD
                    }
                }
                _ => false,
            };
            // A same-letter press after a release may be the first press of
            // a hold: hold its composition until the key goes up, because an
            // injected delete now would reset the compositor's repeat timer
            // before the first repeat arrives.
            defer_double =
                self.defer_doubles && !latched && same && self.release_seen && self.key_released;
            self.repeat_watch = Some(RepeatWatch {
                char: c,
                at: now,
                latched,
            });
            repeat_raw = latched;
        }
        let shown_before =
            (defer_double || (deferred_was_active && repeat_raw)).then(|| self.output());
        self.key_released = false;
        // A fact about THIS keystroke, not the watch's latch: a non-
        // alphabetic mark key (VNI digits, Viqr punctuation) never
        // re-derives the detector, so keying the trail clear off the latch
        // would keep the stale override governing such a key.
        self.trail_live = repeat_raw || defer_double;
        // While a kept composition is live, bamboo-core sits in its raw
        // append bypass for this word: the key lands literally on the kept
        // word, and the engine only follows to stay in sync.
        let fed = self.ms_fed_char(c);
        if self.kept_composition {
            let prev = self.output();
            let _ = self.engine.process_key_edit(fed, Mode::Vietnamese);
            if self.engine.just_committed() {
                return self.resync_after_commit(c, prev);
            }
            // Bamboo dropped the composition on this key (a bracket that
            // breaks the word under the bracket option): there is no engine
            // state left to extend, so the caller's empty-output word break
            // closes the word instead of a kept override outliving it.
            if self.engine.output_str().is_empty() {
                // The kept word stands and this key becomes the word break;
                // the empty-output branch below keeps the override's text.
                return String::new();
            }
            let kept = format!("{}{}", self.output(), c);
            self.output_override = Some(kept.clone());
            return kept;
        }
        let prev = self.output();
        let prev_valid_word = !prev.is_empty() && self.engine.is_valid_word();
        let _ = self.engine.process_key_edit(fed, Mode::Vietnamese);
        if self.engine.just_committed() {
            return self.resync_after_commit(c, prev);
        }
        let mut new_output = self.engine.output_str().to_string();
        // The owner's `r a w w`: the second `w` undid the breve and the word
        // fell back to `raw`, while Unikey's convention is that a doubled
        // modifier key types itself (`ră` + `w` -> `răw`). bamboo-core undoes
        // the mark for every repeated mark key, so the horn repeat is taken
        // back here: the previous composition plus the literal key, and the
        // word is marked intentional so the word end does not restore the raw
        // keys over it.
        // bamboo's auto_correct reverts a composition that is not a valid
        // Vietnamese syllable back to the raw keys — and the common
        // abbreviations are not syllables: typing `ddc` ("đc" for "được")
        // had the dd→đ transform undone and came out as "ddc". Vietnamese
        // abbreviations keep their đ: when the raw keys start with the `dd`
        // rule and the composition was reverted to exactly those raw keys,
        // re-apply the transform. Real words ("ddau" → "đau") never hit
        // this — their compositions are valid and never reverted.
        if self.abbrev && new_output == self.raw && self.raw.starts_with("dd") && self.raw.len() > 2
        {
            debug_log::log("buf guard=abbreviation kept=d_stroke");
            new_output = format!("đ{}", &self.raw[2..]);
            self.output_override = Some(new_output.clone());
            self.abbrev_fixed = true;
        }
        // bamboo's auto_correct reverts the WHOLE composition to the raw
        // keys when the total stops being a valid prefix ("hạo" + '6'). The
        // rule layer already refused that key and appended it literally, so
        // the revert resurrects the digits consumed as marks ("hao123456").
        // A complete valid syllable before the key keeps its composition and
        // the key lands literally; a partial one keeps the revert — that is
        // what still returns Telex "street" to its raw keys. Only the
        // digit-mark presets are covered: Telex letter tone keys keep the
        // revert, which English typing leans on.
        if !self.abbrev_fixed
            && prev_valid_word
            && self.is_digit_mark_key(c)
            && (new_output == self.raw
                || (new_output == format!("{prev}{c}")
                    && self.raw.chars().count() > prev.chars().count() + 1))
        {
            debug_log::log("buf guard=auto_correct kept=word key=literal");
            if new_output == self.raw {
                new_output = format!("{prev}{c}");
            }
            self.output_override = Some(new_output.clone());
            self.kept_composition = true;
        }
        // Experimental `keep_repeats_raw`: a detected autorepeat stays raw
        // — no composition, no rewrite, no injected delete — so the
        // compositor's repeat timer keeps running and the hold streams
        // letters. The trail rides output_override like the kept-word
        // guard; bamboo's buffer still holds every char, so the next
        // composed key and Backspace stay exact. Last of the guards: its
        // override wins, a hold is always raw.
        if repeat_raw {
            if deferred_was_active || defer_double {
                // A hold that started after a released tap: keep the text
                // already on screen and append each raw repeat, so no delete
                // fires while the key is down.
                if let Some(shown) = shown_before {
                    if self.deferred_hidden {
                        new_output = format!("{shown}{c}{c}");
                    } else {
                        new_output = format!("{shown}{c}");
                    }
                }
                self.deferred_double = true;
                self.deferred_hold = true;
                self.deferred_hidden = false;
                self.output_override = Some(new_output.clone());
                self.kept_composition = false;
                debug_log::log("buf exp=raw_repeat held=1");
            } else {
                // The hold's own answer is the raw keys — not what the first two
                // presses composed. A hold that starts on top of a mark (`o`,
                // `o` -> `ô`, then the third `o` arrives with the finger still
                // down) drops that mark here, so the screen shows `ooo` and the
                // rest of the hold streams beside it.
                debug_log::log("buf exp=raw_repeat held=1");
                new_output = self.raw.clone();
                self.output_override = Some(new_output.clone());
                self.kept_composition = false;
            }
        } else if defer_double {
            // Keep the previous display while the key is down: showing the
            // raw `ee` frame before the release composes `ê` read as lag.
            if let Some(shown) = shown_before {
                new_output = shown;
            }
            self.deferred_double = true;
            self.deferred_hold = false;
            self.deferred_hidden = true;
            self.output_override = Some(new_output.clone());
            self.kept_composition = false;
            debug_log::log("buf exp=raw_repeat held=0");
        } else if deferred_was_active && self.deferred_double {
            self.deferred_double = false;
            self.deferred_hold = false;
        }
        new_output
    }

    /// The engine finalized the previous composition at the 32-slot overflow
    /// boundary (`Engine::just_committed`, bamboo-core 0.6.0 #41): the word
    /// became committed text and the current key was re-created on an empty
    /// composition. Hand the word to the engine to land, and re-track the
    /// current key as the new word's raw keys. The per-word guards after the
    /// feed describe a live composition — a digit mark key here would keep
    /// the one-char fresh word as a literal kept composition and make every
    /// following key literal — so the caller returns right away.
    fn resync_after_commit(&mut self, c: char, word: String) -> String {
        debug_log::log(&format!(
            "buf overflow=commit word_len={}",
            word.chars().count()
        ));
        self.pending_commit = Some(word);
        self.raw.clear();
        self.raw.push(c);
        self.composing = true;
        self.undo_in_word = false;
        self.literal_tail = false;
        self.undid_mark = false;
        self.abbrev_fixed = false;
        self.kept_composition = false;
        // The repeat watch survives the boundary: the physical key is still
        // down (the boundary fired mid-hold), and resetting it here made the
        // next repeat compose the pair and fire the injected rewrite that
        // killed the compositor's repeat for the rest of the hold.
        self.trail_live = false;
        self.output_override = None;
        // The tracked text is now the fresh composition only: the next delta
        // must append it after the committed word, never diff against it.
        self.last_output.clear();
        self.engine.output_str().to_string()
    }

    /// The word committed at the overflow boundary, waiting to be landed by
    /// the engine. One word per boundary, consumed on the same keystroke.
    pub fn take_pending_commit(&mut self) -> Option<String> {
        self.pending_commit.take()
    }

    /// Whether `c` is a digit mark key of the VNI-family presets — the keys
    /// that reach bamboo-core as in-word marks there.
    fn is_digit_mark_key(&self, c: char) -> bool {
        c.is_ascii_digit()
            && matches!(
                self.method,
                Method::Vni | Method::TelexVni | Method::TelexVniViqr
            )
    }

    /// Finish the open word without a terminator key: a shorthand that fired
    /// on its last key. Returns what the terminator branch of `process_char`
    /// returns and clears the composition the same way.
    pub fn finish_word(&mut self) -> (String, WordKeys, bool, bool) {
        let word = self.output();
        let valid = self.is_valid();
        let valid_prefix = self.is_valid_prefix();
        let restore = self.restore_raw();
        let keys = WordKeys {
            raw: std::mem::take(&mut self.raw),
            restore,
        };
        self.raw_superseded.clear();
        self.tone_run = 0;
        self.tone_run_start = 0;
        self.composing = false;
        self.engine.reset();
        self.reopen_raw = None;
        self.last_output.clear();
        self.output_override = None;
        self.abbrev_fixed = false;
        self.kept_composition = false;
        self.deferred_double = false;
        self.deferred_hold = false;
        self.deferred_hidden = false;
        self.hold_at_word_end = self.hold_is_live();
        self.repeat_watch = None;
        (word, keys, valid, valid_prefix)
    }

    /// Feed one character. The returned `Edit` describes how to rewrite the
    /// text already committed to the application.
    pub fn process_char(&mut self, c: char) -> Outcome {
        // A key typed now owns the screen; a word released before it is stale.
        self.released = None;
        // One keystroke's answer; the terminator branch below sets it again.
        self.hold_at_word_end = false;
        // Characters that never take part in Vietnamese words end the word.
        // bamboo-core would keep them in its buffer, which would make the
        // next edit delete them from the application. With a bracket mode on,
        // `[` `]` `{` `}` type vowels instead of ending the word.
        let bracket_key = matches!(c, '[' | ']' | '{' | '}')
            && self.config.bracket_mode != bamboo_core::BracketMode::Disabled;
        // Digits end the word for methods that do not use them as marks.
        // (bamboo-core clears its whole composition on a digit in Telex —
        // feeding it there deleted the word in the application. The Telex 2,
        // Telex W and French-VNI presets clear the same way.) The VNI-based
        // presets keep every digit in the composition — marks there, literal
        // else — so they must all reach bamboo-core.
        let digit_key = c.is_ascii_digit()
            && matches!(
                self.method,
                Method::Telex | Method::Viqr | Method::Telex2 | Method::VniFrench | Method::TelexW
            );
        // VIQR marks are punctuation keys: they must reach bamboo-core
        // instead of ending the word (unikey convention). `0` is VIQR's
        // remove-tone key — the only digit the method uses as a mark, so it
        // is exempt from the digit terminator too.
        // A VIQR mark only acts after a vowel: on `vn.` the dot is the
        // sentence's full stop, not a nặng mark with no vowel to land on.
        let viqr_mark_key = method_mark_key(self.method, c, self.raw.chars().any(is_vowel_letter));
        // The Microsoft layout types ư/ơ only through the bracket keys, so
        // they must reach bamboo-core for this method regardless of the
        // bracket option.
        let ms_bracket_key = self.method == Method::MsLayout && matches!(c, '[' | ']' | '{' | '}');
        // Its digit row types ă/â/ê/ô/đ and the shifted row the capitals: those
        // keys reach bamboo-core inside a word instead of ending it, and the
        // word end gives the keys back when the word lands on one.
        let ms_digit_key = ms_letter_key(self.method, c);
        // Telex 2 is the same idea with only `[`/`]` (its `}` stays a brace).
        let telex2_bracket_key = self.method == Method::Telex2 && matches!(c, '[' | ']');
        if (is_word_terminator(c) || digit_key)
            && !bracket_key
            && !viqr_mark_key
            && !ms_bracket_key
            && !ms_digit_key
            && !telex2_bracket_key
        {
            // The visible composition, not bamboo's internal string: after an
            // undone mark its state is poisoned ("tool" is "toool" inside)
            // and committing that would re-add the hidden character at the
            // word boundary ("tool" + space -> "toool").
            let word = self.output();
            // Both verdicts are read here: `engine.reset()` below clears the
            // composition, so a caller can no longer ask. `abbrev_fixed` counts
            // as valid, exactly like a real syllable — an abbreviation must not
            // be auto-restored to its raw keys.
            let valid = self.is_valid();
            let valid_prefix = self.is_valid_prefix();
            let restore = self.restore_raw();
            let reopenable = self.reopen_committed
                && !word.is_empty()
                && self.output_override.is_none()
                && !self.undo_in_word
                && !self.literal_tail
                && !self.undid_mark
                && !self.abbrev_fixed
                && !self.kept_composition
                && !self.reverted_live
                && !self.deferred_double
                && !self.deferred_hold
                && !self.deferred_hidden;
            let raw_keys = std::mem::take(&mut self.raw);
            if reopenable {
                self.reopen_raw = Some(raw_keys.clone());
                self.engine.commit();
            } else if self.reopen_committed && word.is_empty() && self.output_override.is_none() {
                // A literal terminator after a landed word keeps the stash
                // and its keys so Backspace can still reopen the word.
                self.engine.commit();
            } else {
                self.reopen_raw = None;
                self.engine.reset();
            }
            let keys = WordKeys {
                raw: raw_keys,
                restore,
            };
            self.raw_superseded.clear();
            self.tone_run = 0;
            self.tone_run_start = 0;
            self.composing = false;
            self.last_output.clear();
            self.output_override = None;
            self.abbrev_fixed = false;
            self.kept_composition = false;
            self.deferred_double = false;
            self.deferred_hold = false;
            // A terminator ends the word but not the key: mid-hold the finger
            // is still down, so the word-end restore must not rewrite the
            // letters already on screen (`ôooooooo` + space became
            // `ooooooooo`). The latch itself dies with the word — the next
            // word starts clean — but this key's answer is remembered.
            self.hold_at_word_end = self.hold_is_live();
            self.repeat_watch = None;
            return Outcome::Finish {
                word,
                keys,
                valid,
                valid_prefix,
            };
        }

        // First key of the next word clears the leftover raw keys — and the
        // undo flag, which describes exactly one word.
        if !self.composing {
            self.raw.clear();
            self.raw_superseded.clear();
            self.reopen_raw = None;
            // The restored-keys record describes one word too: left standing
            // after the word end it sent every Backspace into the restored
            // path with no keys to drop, which deleted nothing (Flow, `tues`
            // + space + Backspace).
            self.screen_raw = false;
            self.tone_run = 0;
            self.tone_run_start = 0;
            self.composing = true;
            self.undo_in_word = false;
            self.literal_tail = false;
            self.undid_mark = false;
            self.abbrev_fixed = false;
            self.kept_composition = false;
            // A new word is not a new key: mid-hold every repeat opens one,
            // and dropping the detector here composed the pair and fired the
            // rewrite that kills the compositor's repeat. The latch is only
            // ever set after a real hold pause, and with the switch off this
            // field is never set at all.
            if !self.keep_repeats_raw {
                self.repeat_watch = None;
            }
        }
        self.raw.push(c);

        if !self.enabled {
            return Outcome::PassThrough;
        }

        if self.literal_tail {
            self.raw_superseded.push(false);
            self.undid_mark = false;
            self.trail_live = false;
            self.key_released = false;
            let prev = self.output();
            let new_output = format!("{prev}{c}");
            let edit = self.delta_from_last(&new_output);
            self.output_override = Some(new_output.clone());
            self.last_output = new_output;
            return Outcome::Edit(edit);
        }

        // Was the word a complete syllable before this key: a revert to the
        // raw keys from a real word (`tùng` + 'g') is not the same as one
        // from a half-built shape (`pú` + 'h'). Only the former comes back on
        // Backspace.
        let prev_was_word = !self.last_output.is_empty() && self.engine.is_valid_word();
        let mut new_output = self.feed_compose(c, true);
        // bamboo-core breaks the word with an empty output when the key
        // cannot belong to it: a bracket under "not at word start" after a
        // word it cannot attach to, a closing bracket after a raw-reverted
        // word, a mark key at a word start. The word before the key is over
        // and the key is the application's literal, exactly like a
        // terminator: a bare key at a word start is forwarded as is; a longer
        // word closes through Finish so its commit/terminator path lands it
        // and the next word starts clean. Leaving the old word state alive
        // made the next key's delta delete the screen tail (`aior{x` came out
        // `x` in Preedit and Surrounding).
        if new_output.is_empty() && !self.raw.is_empty() {
            let single = self.raw.chars().count() == 1;
            self.raw.pop();
            self.raw_superseded.pop();
            let restore = self.restore_raw();
            // A kept composition or an abbreviation fix lives in the
            // override, not in the engine (bamboo reverted it to raw keys
            // and the guard put the shaped word back), so the replay below
            // cannot rebuild it: `ddm` shows `đm` and the bracket break must
            // keep that text like a space does.
            let shown_word = self.output_override.clone();
            let keys_raw = std::mem::take(&mut self.raw);
            self.output_override = None;
            self.engine.reset();
            if !single {
                for r in keys_raw.chars() {
                    let fed = self.ms_fed_char(r);
                    let _ = self.engine.process_key_edit(fed, Mode::Vietnamese);
                }
            }
            let word = shown_word.unwrap_or_else(|| self.output());
            let valid = self.is_valid();
            let valid_prefix = self.is_valid_prefix();
            self.raw_superseded.clear();
            self.tone_run = 0;
            self.tone_run_start = 0;
            self.composing = false;
            self.engine.reset();
            self.last_output.clear();
            self.output_override = None;
            self.abbrev_fixed = false;
            self.kept_composition = false;
            self.deferred_double = false;
            self.deferred_hold = false;
            self.undo_in_word = false;
            self.literal_tail = false;
            self.undid_mark = false;
            self.hold_at_word_end = self.hold_is_live();
            self.repeat_watch = None;
            if single {
                return Outcome::PassThrough;
            }
            return Outcome::Finish {
                word,
                keys: WordKeys {
                    raw: keys_raw,
                    restore,
                },
                valid,
                valid_prefix,
            };
        }
        // True when the text below came from a replay of the raw keys rather
        // than from this keystroke: the undo diff then only sees the whole
        // word revert, never a mark removal.
        let mut rebuilt = false;
        // The composition output can never be longer than the raw keystrokes
        // (marks combine characters, they never add). When it is, bamboo's
        // internal state is poisoned by an undone mark — "too" (undone "tô")
        // + 'l' resurfaces a hidden extra 'o' as "toool" — and replaying the
        // delta would corrupt the application text. Forward raw instead; the
        // resync below keeps the tracker on the raw text.
        if new_output.chars().count() > self.raw.chars().count() {
            debug_log::log(&format!(
                "buf rebuild why=longer out={} raw={}",
                new_output.chars().count(),
                self.raw.chars().count()
            ));
            rebuilt = true;
            self.engine.reset();
            for r in self.raw.chars() {
                let fed = self.ms_fed_char(r);
                let _ = self.engine.process_key_edit(fed, Mode::Vietnamese);
            }
            new_output = self.engine.output_str().to_string();
        }
        let mut edit = self.delta_from_last(&new_output);
        // The raw keys keep every press — the Backspace tone models walk back
        // through them (`hasfxjr` + Backspace lands on the previous tone) — but
        // a key that only moved the mark another tone key had already put there
        // does nothing any more, so a restore must not write it back: twelve
        // `f`/`s` presses left fifteen keys for a four-letter word.
        let tone_key = tone_keys(self.method).contains(&c);
        let moved_the_mark = tone_key && edit.delete_chars == 1 && {
            let before: Vec<char> = self.last_output.chars().collect();
            let after: Vec<char> = new_output.chars().collect();
            let moved = |a: &char, b: &char| a != b && is_tone_marked(*a) && is_tone_marked(*b);
            before.len() == after.len()
                && before
                    .iter()
                    .zip(&after)
                    .filter(|(a, b)| moved(a, b))
                    .count()
                    == 1
                && before
                    .iter()
                    .zip(&after)
                    .all(|(a, b)| a == b || strip_tone_char(*a) == strip_tone_char(*b))
        };
        if tone_key {
            if self.tone_run == 0 {
                self.tone_run_start = self.raw.chars().count().saturating_sub(1);
            }
            self.tone_run += 1;
            // From the third key on the presses are one tone being cycled and
            // only the newest key still shapes the word. Two keys stay apart:
            // an English word writes them literally (`cursor`).
            if moved_the_mark && self.tone_run >= 3 {
                let last = self.raw.chars().count();
                if let Some(flags) = self.raw_superseded.get_mut(self.tone_run_start..last - 1) {
                    flags.fill(true);
                }
            }
        } else {
            self.tone_run = 0;
            self.tone_run_start = 0;
        }
        self.raw_superseded.push(false);
        // After an undo, one keypress growing the text by more than one
        // character means the hidden state resurfaced ("too" + 'l' →
        // "toool"). Try a clean rebuild from the raw keys; if that is
        // poisoned too, fall back to a plain append of the raw key, which is
        // exactly what the user sees on screen.
        if self.undo_in_word && edit.insert.chars().count() as i64 - edit.delete_chars as i64 > 1 {
            debug_log::log(&format!(
                "buf rebuild why=delta net={}",
                edit.insert.chars().count() as i64 - edit.delete_chars as i64
            ));
            rebuilt = true;
            let app_text = self.last_output.clone();
            self.engine.reset();
            for r in self.raw.chars() {
                let fed = self.ms_fed_char(r);
                let _ = self.engine.process_key_edit(fed, Mode::Vietnamese);
            }
            let rebuilt_text = self.engine.output_str().to_string();
            let retry = self.delta_between(&app_text, &rebuilt_text);
            if retry.insert.chars().count() as i64 - retry.delete_chars as i64 <= 1 {
                self.last_output = rebuilt_text.clone();
                self.output_override = Some(rebuilt_text);
                edit = retry;
            } else {
                let mut app = app_text;
                app.push(c);
                self.last_output = app.clone();
                self.output_override = Some(app);
                edit = Edit {
                    delete_chars: 0,
                    insert: c.to_string(),
                };
            }
        } else if !self.kept_composition
            // A detected autorepeat's trail override IS the screen (the
            // hold streams raw letters); dropping it here would flip the
            // display back to bamboo's composed form mid-hold. trail_live
            // is a fact about THIS keystroke — a non-alphabetic mark key
            // never re-derives the detector and must still clear.
            && !(self.keep_repeats_raw && self.trail_live)
        {
            // An abbreviation's override is refreshed on every key that
            // still matches its raw keys; when bamboo outputs something else
            // (a shifted MS key feeds its capital, so the raw keys no longer
            // match) the old override is stale and hid the new output from
            // Preedit while the inline modes applied its edit (`dd{@` gave
            // `đ{` in Preedit, `dd{Â` inline).
            if self.output_override.as_deref() != Some(new_output.as_str()) {
                self.output_override = None;
                self.abbrev_fixed = false;
            }
        }
        // Mark removed while the same base letter comes back unmarked = the
        // user undid a mark (`tô` + 'o' → `too`). Same for the đ: `dd` forms
        // it and the next `d` undoes the rule (`đ` + 'd' → `dd`) — without
        // the flag the auto-restore would resurrect the raw keys (`ddd`)
        // over the composition, in every display mode. Bamboo's hidden
        // state then resurfaces on later keys of this word.
        // Skipped after a rebuild: the diff then compares the applied text
        // with the rebuilt one, and the auto_correct revert to the raw keys
        // looks exactly like an undo — re-arming the flag made the engine
        // treat later, ordinary Backspaces as the erase that restores.
        if !rebuilt {
            let common = self
                .last_output
                .chars()
                .zip(new_output.chars())
                .take_while(|(a, b)| a == b)
                .count();
            let deleted: Vec<char> = self.last_output.chars().skip(common).collect();
            let inserted: Vec<char> = new_output.chars().skip(common).collect();
            // The segment must be exactly the deleted letters without their
            // marks plus this key. An auto_correct revert to the raw keys also
            // drops the marks but leaves the whole raw run instead
            // (`tùng` + 'g' -> `tungfg`); reading that as an undo re-armed the
            // restore, and every later ordinary Backspace injected deletes.
            let mut expected: Vec<char> = deleted
                .iter()
                .map(|d| {
                    if matches!(*d, 'đ' | 'Đ') {
                        'd'
                    } else {
                        base_letter(*d)
                    }
                })
                .collect();
            expected.push(c.to_lowercase().next().unwrap_or(c));
            let inserted_lower: Vec<char> = inserted
                .iter()
                .map(|i| i.to_lowercase().next().unwrap_or(*i))
                .collect();
            if inserted_lower == expected
                && deleted
                    .iter()
                    .any(|d| is_marked(*d) || matches!(*d, 'đ' | 'Đ'))
            {
                debug_log::log("buf mark=undone");
                self.undo_in_word = true;
                let mut rev = self.raw.chars().rev();
                self.undo_from_repeat = rev
                    .next()
                    .zip(rev.next())
                    .is_some_and(|(a, b)| a.eq_ignore_ascii_case(&b));
                self.literal_tail = self.undo_from_repeat;
                self.undid_mark = true;
            }
            // The same undo where the letters keep a modifier or the tone
            // moves onto the new key (`cậu` + `j` -> `câuj`, `ấm` + `a` ->
            // `áma`): the rule above strips every mark, so it missed them.
            // Same letters as before the key, one mark fewer, key appended.
            // Only the one-shot Backspace restore reads this: `undo_in_word`
            // exempts a word from the raw-key restore, and ordinary typing
            // drops marks constantly (`dếp` + `e` shows `dépe`).
            self.undid_mark = false;
            if new_output.ends_with(c) {
                let text: Vec<char> = new_output
                    .chars()
                    .take(new_output.chars().count().saturating_sub(1))
                    .collect();
                let old_chars: Vec<char> = self.last_output.chars().collect();
                if old_chars.len() == text.len()
                    && old_chars
                        .iter()
                        .zip(&text)
                        .all(|(o, n)| base_letter(*o) == base_letter(*n))
                    && old_chars.iter().zip(&text).any(|(o, n)| o != n)
                {
                    debug_log::log("buf mark=undone shape=letters");
                    self.undid_mark = true;
                    // A doubled key (`caaujj`, `nexxt`) is the `pussh` shape:
                    // the word keeps bamboo's composition, so the word-end raw
                    // restore must not rewrite it — that rewrite needs
                    // injected deletes, which the input stack drops while the
                    // terminator key is still down (owner: `câujaaujj`).
                    // Ordinary mark moving (`dếp` + 'e' → `dépe`) is a
                    // different key and stays restorable.
                    let mut prev = self.raw.chars().rev();
                    let repeats = prev.next().is_some_and(|last| last == c)
                        && prev.next().is_some_and(|before| before == c);
                    if repeats {
                        self.undo_in_word = true;
                        // This block only ever fires on the doubled key.
                        self.undo_from_repeat = true;
                        self.literal_tail = true;
                        // A doubled tone key can leave a Vietnamese mark on an
                        // impossible word (`tiếng` + `s` -> `tiêngs`): show the
                        // raw keys at once while a mark remains; without one
                        // the typed-on form stays (`pussh` -> `push`).
                        if is_tone_letter(self.method, c)
                            && has_vietnamese_mark(&new_output)
                            && !self.is_valid_prefix()
                        {
                            let raw = self.raw.clone();
                            self.output_override = Some(raw.clone());
                            edit = self.delta_from_last(&raw);
                        }
                    }
                }
            }
        }

        // The key made bamboo revert the whole composition to the raw keys
        // (`tùng` + 'g' -> `tungfg`): the screen holds the keys, not the word.
        let mut raw_prev = self.raw.clone();
        raw_prev.pop();
        self.reverted_live = self.output_override.is_none()
            && prev_was_word
            && self.last_output.chars().count() >= 3
            && new_output == self.raw
            && !raw_prev.is_empty()
            && self.last_output != raw_prev;
        // Typing the same bracket key again undoes the vowel it typed:
        // bamboo returns the literal key in place of the vowel (`ơ` -> `[`).
        // Treat it like the doubled mark key's escape: the rest of the word
        // stays literal and the auto-restore must not give both keys back.
        if matches!(c, '[' | ']' | '{' | '}')
            && edit.delete_chars == 1
            && edit.insert == c.to_string()
            && self.raw.chars().rev().nth(1) == Some(c)
        {
            self.undo_in_word = true;
            self.undo_from_repeat = true;
            self.literal_tail = true;
        }
        if edit.is_empty() {
            // The deferred second press is held on the existing display until
            // key-up; forwarding it would show the raw pair the defer avoids.
            if self.deferred_double {
                self.last_output = self
                    .output_override
                    .clone()
                    .unwrap_or_else(|| self.raw.clone());
                return Outcome::Edit(Edit::default());
            }
            // The key is forwarded: the application appends the raw
            // character. Bamboo's own output can lag the raw keys (an undone
            // mark keeps "tooo" at "too"), so track the raw text the app
            // actually holds. An override wins: it is the text on screen.
            self.last_output = self
                .output_override
                .clone()
                .unwrap_or_else(|| self.raw.clone());
            Outcome::PassThrough
        } else {
            // Track what the user sees, not bamboo's poisoned output: after
            // an undone mark the fallback appended the raw key to `app_text`
            // ("toolb"), while bamboo still reports "tooolb". Trusting the
            // latter made the next key grow the preedit to "tooolb".
            self.last_output = self.output_override.clone().unwrap_or(new_output);
            Outcome::Edit(edit)
        }
    }

    /// Grapheme-level backspace over the composition.
    ///
    /// `remove_last_output_char` preserves marks on earlier letters, so the
    /// new output is not always the old one minus its last character:
    /// `hoàng` -> `hòa` moves the tone. When that happens the caller cannot
    /// replay a plain deletion; it must replace the whole word instead.
    pub fn backspace(&mut self) -> Option<Edit> {
        // A release belongs to the press that made it: the Flow transport
        // never reads `take_released`, and a value left here for hours came
        // back as a word the user never typed (the ghost word in a later
        // Preedit Backspace, across apps and mode changes).
        self.released = None;
        // The press recomposes the word: the screen is a composition again,
        // not the raw keys the restore left there (the engine asks
        // `screen_holds_raw_keys` first and lands that press itself).
        self.screen_raw = false;
        if !self.enabled || self.raw.is_empty() {
            return None;
        }
        // A repair-rebuilt composition has no raw keys; the whole-char
        // delete still applies to it through the raw-key encoder.
        if self.raw.is_empty() {
            if matches!(
                self.backspace_tone,
                BackspaceToneConfig::WholeChar | BackspaceToneConfig::WholeCharRestore
            ) && self.composing
                && !self.output().is_empty()
            {
                let old = self.output();
                let target: String = old.chars().take(old.chars().count() - 1).collect();
                let rebuilt = self
                    .encode_raw_keys(&target)
                    .map(|keys| {
                        self.replay_raw(&keys);
                        self.output() == target
                    })
                    .unwrap_or(false);
                if rebuilt {
                    return Some(Self::edit_between(&old, &target));
                }
            }
            return None;
        }
        let old = self.output();
        let old_raw = self.raw.clone();
        // A trailing tone key that is still ACTING is what the screen models
        // undo first, whatever the last visible letter is: the owner's `u e s`
        // shows `úe`, and deleting the last visible letter took the `e` off
        // and left a bare `ú` — as if the mark had always been there. The key
        // is only still acting while no undo happened (`ass` keeps the letter
        // delete) and the word carries the tone it produced.
        let screen_model = matches!(
            self.backspace_tone,
            BackspaceToneConfig::WholeChar | BackspaceToneConfig::WholeCharRestore
        );
        let tone_tail = self
            .raw
            .chars()
            .last()
            .is_some_and(|last| tone_keys(self.method).contains(&last.to_ascii_lowercase()));
        if self.take_tone_key_back
            && screen_model
            && tone_tail
            && has_tone_marker(&old)
            && !self.undid_mark
        {
            self.pop_one();
            return Some(Self::edit_between(&old, &self.output()));
        }
        // An undone mark comes back the same way in every model but "Xoá cả
        // chữ": popping the key restores it (`chaof` -> `chào`, `áma` -> `ấm`).
        // It needs a mark to come back to — a tone key typed last or a mark
        // still standing on the earlier letters. A doubled vowel's collapsed
        // `ô` counts as an undone mark too, and restoring that one rewrote the
        // word instead of deleting a character (`toool` -> `toooo`).
        let undid = std::mem::take(&mut self.undid_mark);
        let restore_undone = undid
            && !matches!(self.backspace_tone, BackspaceToneConfig::WholeChar)
            && (tone_tail || has_tone_marker(&old));
        // ToneFirst engages only on a word that visibly carries a tone; a
        // kept composition (`hạo6`) stays with the unikey undo — its digits
        // are literal text, not tone keys. WholeChar is the screen model and
        // applies to every word.
        let reverted_live = std::mem::take(&mut self.reverted_live);
        let decided = if restore_undone {
            Backspace::Unikey
        } else {
            match self.backspace_tone {
                // A kept composition's digits are literal text, not tone keys.
                BackspaceToneConfig::ToneFirst if self.kept_composition => Backspace::Unikey,
                BackspaceToneConfig::ToneFirst if has_tone_marker(&old) => self
                    .backspace_tone_first(&old)
                    .map_or(Backspace::Unikey, Backspace::Edit),
                // A word the last key reverted to its raw keys is not on
                // screen as a composition: dropping the stray key brings the
                // word back (`tùng` + 'g' + Backspace is `tùng`, not `tungf`).
                // "Xóa từng ký tự" keeps deleting the raw character.
                BackspaceToneConfig::WholeCharRestore if reverted_live => Backspace::Unikey,
                BackspaceToneConfig::WholeChar | BackspaceToneConfig::WholeCharRestore => {
                    self.backspace_whole_char(&old)
                }
                // ToneFirst without a tone keeps the unikey undo: its own
                // contract pops the key that made the letter (`â` -> `a`).
                BackspaceToneConfig::ToneFirst | BackspaceToneConfig::UnikeyWalk => {
                    Backspace::Unikey
                }
            }
        };
        match decided {
            Backspace::Edit(edit) => Some(edit),
            // Nothing composed: the caller forwards the press and the text on
            // screen loses the character the user asked for.
            Backspace::Released => None,
            Backspace::Unikey => {
                self.pop_one();
                let new = self.output();
                // The undo removes a raw key; it may move a mark, but the
                // letters stay. A pop that keeps the letter count and changes
                // them is the composition rewriting fallback text instead of
                // deleting (`tooool` -> `toooo`): hand the press over instead.
                if new.chars().count() < old.chars().count() || same_base_letters(&old, &new) {
                    Some(Self::edit_between(&old, &new))
                } else {
                    self.replay_raw(&old_raw);
                    self.release_composition(&old);
                    None
                }
            }
        }
    }

    /// Vietnamese IME convention (unikey): Backspace undoes the last typed
    /// KEY and the word recomposes from the remaining raw keys — removing
    /// a tone key removes the tone, removing a letter removes its letter
    /// ("mười" -> "mươi" -> "mườ"; retyping "if" gives "mười" back).
    /// Re-feeding the keys also keeps bamboo's transform stack consistent:
    /// remove_last_output_char left it stale, so a later key resurfaced
    /// hidden transforms nondeterministically ("toool"+BS stayed "tool",
    /// retype-after-BS corrupted marks — open-questions #9/#10).
    fn pop_one(&mut self) {
        self.raw_superseded.pop();
        // A hold's raw trail has output == raw; recomposition would
        // collapse the trailing pair ("oo" → "ô") and eat a second
        // visible char — keep the raw semantics. A marked word (output
        // != raw) recomposes as today, which lands back on the pre-hold
        // composition.
        let raw_trail = self.keep_repeats_raw
            && matches!(&self.repeat_watch, Some(w) if w.latched)
            && self.output() == self.raw;
        self.raw.pop();
        let keys = self.raw.clone();
        if has_bracket_key(&keys) {
            let mut new = self.replay_live_keys(&keys, true);
            if raw_trail {
                new = self.raw.clone();
                self.output_override = Some(new.clone());
            }
            self.last_output = new;
            if self.raw.is_empty() {
                self.composing = false;
            }
            return;
        }
        self.engine.reset();
        // The recomposition re-derives every guard from scratch — except the
        // hold detector: the finger may still be down, and a second Backspace
        // must keep popping the raw trail instead of recomposing it (`ooo`
        // recomposed to `ôo` and ate an extra visible character).
        self.output_override = None;
        self.kept_composition = false;
        self.literal_tail = false;
        self.deferred_double = false;
        self.deferred_hold = false;
        self.deferred_hidden = false;
        if !self.keep_repeats_raw {
            self.repeat_watch = None;
        }
        let mut new = String::new();
        let raw_chars: Vec<char> = self.raw.chars().collect();
        for c in raw_chars {
            new = self.feed_compose(c, false);
            // Same cannot-happen consume as in `replay_raw`: the popped raw
            // always fit the slots before.
            let _ = self.pending_commit.take();
        }
        if raw_trail {
            new = self.raw.clone();
            self.output_override = Some(new.clone());
        }
        self.last_output = new;
        // undo_in_word stays while raw keys are left: they may still contain
        // the undo sequence ("tooo"), so the poison guard must keep watching
        // this word. An empty composition is no word at all — the next key
        // opens a fresh one, and a flag left standing exempted that word from
        // its own raw restore (`left` stayed `lèt`).
        if self.raw.is_empty() {
            self.composing = false;
        }
    }

    /// The delete/insert replay shape the callers rewrite with: a pure
    /// suffix delete when the new text extends the old, else a whole
    /// replace.
    fn edit_between(old: &str, new: &str) -> Edit {
        let old_len = old.chars().count();
        let new_len = new.chars().count();
        if old.starts_with(new) {
            Edit {
                delete_chars: old_len - new_len,
                insert: String::new(),
            }
        } else {
            Edit {
                delete_chars: old_len,
                insert: new.to_string(),
            }
        }
    }

    /// ToneFirst: drop the method's tone keys from the raw — only where
    /// they can act (after the word's first vowel; the `s` of `as` is a
    /// letter) — and recompose: the word loses its tone in one Backspace
    /// while the letters stay (`hạ` -> `ha`).
    fn backspace_tone_first(&mut self, old: &str) -> Option<Edit> {
        let new_raw = strip_tone_keys(&self.raw, self.method);
        if new_raw.chars().count() == self.raw.chars().count() {
            return None;
        }
        self.replay_raw(&new_raw);
        let new = self.output();
        Some(Self::edit_between(old, &new))
    }

    /// WholeChar: the screen loses exactly one character — the marked one
    /// goes with its tone (`hạ` -> `h`), on long words too (`việt` ->
    /// `việ` -> `vi` -> `v`). Pop raw keys until the recomposition equals
    /// the shortened text; a text no raw prefix composes to (`hùng` ->
    /// `hùn`: the tone would have to survive its own key) is rebuilt from
    /// the text instead — the tone state dies with the deleted character
    /// either way.
    fn backspace_whole_char(&mut self, old: &str) -> Backspace {
        let target: String = old
            .chars()
            .take(old.chars().count().saturating_sub(1))
            .collect();
        let original = self.raw.clone();
        let mut matched = false;
        for _ in 0..original.chars().count() {
            self.pop_one();
            if self.output() == target {
                matched = true;
                break;
            }
        }
        if !matched {
            // No raw prefix composes to the shortened text (`hùng` -> `hùn`:
            // the tone key sits after the deleted letter, so every prefix is
            // tone-free). Rebuild the composition from the re-encoded keys
            // so the word stays live; presets the encoder does not cover,
            // and an encoding that does not round-trip, fall back to the
            // unikey undo.
            let rebuilt = self
                .encode_raw_keys(&target)
                .map(|keys| {
                    self.replay_raw(&keys);
                    self.output() == target
                })
                .unwrap_or(false);
            if !rebuilt {
                // Neither a raw prefix nor a rebuild reaches the shortened
                // word, so no key order this machine accepts types it: `choác`
                // minus `c` is `choá`, which it types `chóa`. Popping a raw key
                // there takes the tone key off and the screen loses the mark
                // instead of the character, so the press goes to the
                // application and deletes the one character it asked for.
                self.replay_raw(&original);
                self.release_composition(old);
                return Backspace::Released;
            }
        }
        let new = self.output();
        Backspace::Edit(Self::edit_between(old, &new))
    }

    /// Stop composing while the text stays on screen: the press that could not
    /// be expressed becomes the application's own Backspace.
    fn release_composition(&mut self, screen: &str) {
        self.engine.reset();
        // The text the application shows, not the raw replay's: bamboo does
        // not recompose fallback text the way the live keys did. The word is
        // the application's from here, so the next key's delta starts from
        // nothing instead of erasing it.
        self.released = Some(screen.to_string());
        self.last_output.clear();
        self.raw.clear();
        self.screen_raw = false;
        self.output_override = None;
        self.undo_in_word = false;
        self.literal_tail = false;
        self.undid_mark = false;
        self.kept_composition = false;
        self.composing = false;
        self.pending_commit = None;
    }

    /// The raw-key sequence that types `text` — the whole-char Backspace
    /// rebuilds its composition from it when no prefix of the typed raw
    /// recomposes to the shortened screen. Standard key order — the tone
    /// key right after the vowel nucleus — works with free tone marking on
    /// and off alike. `None` for the presets whose mark keys this does not
    /// cover (MsLayout brackets, the VniFrench AZERTY row): the caller
    /// falls back to the unikey undo.
    fn encode_raw_keys(&self, text: &str) -> Option<String> {
        let vowel_marks: &[(char, &str)] = match self.method {
            Method::MsLayout | Method::VniFrench => return None,
            Method::Vni => &[
                ('â', "a6"),
                ('ă', "a8"),
                ('ê', "e6"),
                ('ô', "o6"),
                ('ơ', "o7"),
                ('ư', "u7"),
            ],
            Method::Viqr => &[
                ('â', "a^"),
                ('ă', "a("),
                ('ê', "e^"),
                ('ô', "o^"),
                ('ơ', "o+"),
                ('ư', "u+"),
            ],
            // The telex family shares its vowel keys; the combined presets
            // accept them next to the digit keys.
            Method::Telex
            | Method::Telex2
            | Method::TelexW
            | Method::TelexVni
            | Method::TelexVniViqr => &[
                ('â', "aa"),
                ('ă', "aw"),
                ('ê', "ee"),
                ('ô', "oo"),
                ('ơ', "ow"),
                ('ư', "uw"),
            ],
        };
        let tone_keys: [&str; 5] = match self.method {
            Method::Vni => ["1", "2", "3", "4", "5"],
            Method::Viqr => ["'", "`", "?", "~", "."],
            // The telex family; the combined presets accept these letters.
            _ => ["s", "f", "r", "x", "j"],
        };
        let tone_class = |c: char| match c {
            'á' | 'ấ' | 'ắ' | 'é' | 'ế' | 'í' | 'ó' | 'ố' | 'ớ' | 'ú' | 'ứ' | 'ý' => {
                Some(0)
            }
            'à' | 'ầ' | 'ằ' | 'è' | 'ề' | 'ì' | 'ò' | 'ồ' | 'ờ' | 'ù' | 'ừ' | 'ỳ' => {
                Some(1)
            }
            'ả' | 'ẩ' | 'ẳ' | 'ẻ' | 'ể' | 'ỉ' | 'ỏ' | 'ổ' | 'ở' | 'ủ' | 'ử' | 'ỷ' => {
                Some(2)
            }
            'ã' | 'ẫ' | 'ẵ' | 'ẽ' | 'ễ' | 'ĩ' | 'õ' | 'ỗ' | 'ỡ' | 'ũ' | 'ữ' | 'ỹ' => {
                Some(3)
            }
            'ạ' | 'ậ' | 'ặ' | 'ẹ' | 'ệ' | 'ị' | 'ọ' | 'ộ' | 'ợ' | 'ụ' | 'ự' | 'ỵ' => {
                Some(4)
            }
            _ => None,
        };
        let mut frags: Vec<String> = Vec::new();
        let mut tone: Option<usize> = None;
        let mut last_vowel: Option<usize> = None;
        for ch in text.chars() {
            let lower = ch.to_lowercase().next().unwrap_or(ch);
            let upper = ch.is_uppercase();
            if let Some(class) = tone_class(lower) {
                tone = Some(class);
            }
            let base = strip_tone_char(lower);
            let shaped = |s: &str| {
                if upper {
                    s.to_uppercase()
                } else {
                    s.to_string()
                }
            };
            if let Some((_, keys)) = vowel_marks.iter().find(|(v, _)| *v == base) {
                last_vowel = Some(frags.len());
                frags.push(shaped(keys));
            } else if base == 'đ' {
                frags.push(shaped("dd"));
            } else {
                if is_vowel_letter(base) {
                    last_vowel = Some(frags.len());
                }
                frags.push(shaped(&base.to_string()));
            }
        }
        let mut out = String::with_capacity(text.len() * 3);
        for (i, frag) in frags.iter().enumerate() {
            out.push_str(frag);
            if Some(i) == last_vowel {
                if let Some(class) = tone {
                    out.push_str(tone_keys[class]);
                }
            }
        }
        Some(out)
    }

    /// Diff between the previous real composition output and `new`, as a
    /// suffix edit the application can replay.
    fn delta_from_last(&self, new: &str) -> Edit {
        self.delta_between(&self.last_output, new)
    }

    /// Suffix edit turning `old` into `new`.
    fn delta_between(&self, old: &str, new: &str) -> Edit {
        let common = old
            .chars()
            .zip(new.chars())
            .take_while(|(a, b)| a == b)
            .count();
        Edit {
            delete_chars: old.chars().count() - common,
            insert: new.chars().skip(common).collect(),
        }
    }

    /// Current composition text (empty when nothing is being composed).
    pub fn output(&self) -> String {
        match &self.output_override {
            Some(o) => o.clone(),
            None => self.engine.output_str().to_string(),
        }
    }

    /// Whether the current composition is a valid Vietnamese syllable — the
    /// same verdict `Outcome::Finish` carries, for word ends the engine
    /// decides itself (the idle timeout) where `process_char` is not involved.
    /// An abbreviation (`ddc` → `đc`) counts as valid: its đ must survive.
    /// So does a kept composition (`hạo6`): restoring its raw keys would
    /// resurrect the digits consumed as marks.
    pub fn is_valid(&self) -> bool {
        !self.output().is_empty()
            && (self.abbrev_fixed || self.kept_composition || self.engine.is_valid_word())
    }

    /// Valid, possibly incomplete syllable prefix — bamboo-core's
    /// `is_valid_prefix` (`IsValid(false)`), the verdict ibus-bamboo uses
    /// while typing; `is_valid` is the complete-syllable one. An abbreviation
    /// (`ddc` → `đc`) counts as a valid prefix, or the preedit would flash the
    /// raw keys and a click would commit them. Same for a kept composition
    /// (`hạo6`). Only meaningful while a composition is live.
    pub fn is_valid_prefix(&self) -> bool {
        !self.output().is_empty()
            && (self.abbrev_fixed || self.kept_composition || self.engine.is_valid_prefix())
    }

    /// Whether the word on screen is a composition bamboo was told to hold
    /// back instead of reverting it (the keep switch or the VNI digit guard).
    pub fn kept_composition(&self) -> bool {
        self.kept_composition
    }

    /// The text of the word the last Backspace released, once: the preedit
    /// transport has to commit it before the application's own press lands.
    pub fn take_released(&mut self) -> Option<String> {
        self.released.take()
    }

    pub fn has_composition(&self) -> bool {
        !self.engine.output_str().is_empty()
    }

    /// Load `text` as if the last word had been typed with it, so the next
    /// keys edit that word. Used by the surrounding-text repair path.
    pub fn rebuild(&mut self, text: &str) {
        self.engine.rebuild_from_text(text);
        self.reopen_raw = None;
        self.last_output = self.engine.output_str().to_string();
        self.raw.clear();
        self.composing = true;
    }

    /// The engine rewrote the screen itself (the mid-word auto-restore to the
    /// raw keys): the tracked output is now that text, or the next key's delta
    /// counts its delete from a word the screen no longer holds (`tired` came
    /// out `tiired`). From here the raw keys are the text for the rest of the
    /// word, whatever bamboo composes over them.
    pub fn resync_output_to(&mut self, text: &str) {
        self.last_output = text.to_string();
        self.screen_raw = true;
    }

    /// Record that the screen already holds the word's raw keys without
    /// moving the delta base: the preedit shows those keys, and the wrapper's
    /// own last output must stay bamboo's, or the next key's empty edit turns
    /// into a forwarded raw key that lands before the preedit (`rguerrilla`).
    pub fn note_screen_raw(&mut self) {
        self.screen_raw = true;
    }

    /// Whether the screen already holds this word's raw keys, so a later mark
    /// key must not recompose them into a shorter word (`tirer` -> `tier`).
    /// The word end asks this after the terminator emptied `raw`.
    /// The last key reverted the whole composition to its raw keys
    /// (`tùng` + 'g' -> `tungfg`): the screen holds the keys, not the word.
    pub fn reverted_live(&self) -> bool {
        self.reverted_live
    }

    pub fn extended_finals(&self) -> bool {
        self.config.extended_finals
    }

    pub fn screen_holds_raw_keys(&self) -> bool {
        self.screen_raw
    }

    /// The same, for a word that is still being typed: a Backspace may only
    /// take the restored path while there are keys left to drop.
    pub fn restored_word_live(&self) -> bool {
        self.screen_raw && !self.raw.is_empty()
    }

    /// Load the composition from `keys` as if the word had been typed with
    /// them: a Backspace inside a word the restore gave back deletes one key
    /// and the rest recomposes. The caller owns the screen state.
    pub fn reload_raw(&mut self, keys: &str) {
        if has_bracket_key(keys) {
            self.replay_live_keys(keys, true);
            self.last_output = self.output();
            return;
        }
        self.raw.clear();
        self.raw_superseded.clear();
        self.engine.reset();
        self.reopen_raw = None;
        self.output_override = None;
        self.kept_composition = false;
        self.undo_in_word = false;
        self.literal_tail = false;
        self.undid_mark = false;
        self.screen_raw = false;
        self.deferred_double = false;
        self.deferred_hold = false;
        self.deferred_hidden = false;
        self.composing = !keys.is_empty();
        for r in keys.chars() {
            self.raw.push(r);
            self.raw_superseded.push(false);
            let _ = self.feed_compose(r, false);
        }
        self.last_output = self.output();
    }

    /// After skipped deletes (no delete transport) the application still
    /// shows the raw keystrokes; re-align the delta tracking to them so the
    /// next key's edit replays against the text the app actually holds.
    /// (Otherwise raw-forwarded mark keys desync the tracker and a later key
    /// commits garbage — the "toool" bug.)
    pub fn resync_output_to_raw(&mut self) {
        self.last_output = self.raw.clone();
    }

    /// Whether a mark was undone in the current word (`tô` + 'o' → `too`,
    /// `tê` + 'e' → `tee`), or the đ (`dd` forms it, the next `d` undoes it:
    /// `đ` + 'd' → `dd`). The raw keys then diverge from the composed word
    /// on purpose — bamboo marks such words invalid, but auto-restore must
    /// not "fix" them back to the raw keys.
    /// The last key undid a mark (either shape): the one-shot restore.
    pub fn undid_mark(&self) -> bool {
        self.undid_mark
    }

    /// The same flag, consumed: the engine's own undo-mark branch reads it too,
    /// and a second Backspace must not restore the mark again.
    pub fn take_undid_mark(&mut self) -> bool {
        std::mem::take(&mut self.undid_mark)
    }

    /// Whether that undo came from the method's own escape, the same key
    /// pressed right after itself. False means it took away a mark the user
    /// did not aim at (`lists`, `a.m.`), and the word keeps its raw keys.
    pub fn undo_from_a_repeat(&self) -> bool {
        self.undo_in_word && self.undo_from_repeat
    }

    pub fn undo_in_word(&self) -> bool {
        self.undo_in_word
    }

    /// The raw keystrokes of the current word.
    pub fn raw(&self) -> &str {
        &self.raw
    }

    /// The raw keys without the ones a later tone key made redundant: what a
    /// restore writes back to the application. The full `raw` stays for the
    /// Backspace tone models, which walk back through every press.
    pub fn restore_raw(&self) -> String {
        // A raw key that did not go through the ordinary path (a replay, an
        // escape) leaves the mask short; those keys are never superseded.
        let keys: Vec<char> = self.raw.chars().collect();
        keys.iter()
            .enumerate()
            .filter(|(i, _)| {
                !self.raw_superseded.get(*i).copied().unwrap_or(false)
                    // A cycled tone stays inside one vowel group. A vowel typed
                    // after the run means the run was letters, not a tone
                    // (`girfriend` keeps both its `f` and its `r`).
                    || keys[*i + 1..].iter().any(|c| {
                        is_vowel_letter(strip_tone_char(*c).to_lowercase().next().unwrap_or(*c))
                    })
            })
            .map(|(_, c)| *c)
            .collect()
    }

    /// Rebuild a LIVE composition from screen text: replay the keys the
    /// re-encoder derives and verify the composition reproduces the screen.
    /// The Flow Backspace experiment uses it to re-track a committed
    /// word's shortened screen, so the next mark key keeps editing the
    /// word. `false` for the presets the re-encoder does not cover
    /// (MsLayout, VniFrench) and any screen it cannot reproduce — the
    /// caller keeps the word as plain text.
    pub fn retrack_from_screen(&mut self, screen: &str) -> bool {
        if screen.is_empty() {
            return false;
        }
        let Some(keys) = self.encode_raw_keys(screen) else {
            return false;
        };
        self.replay_raw(&keys);
        self.output() == screen && self.has_composition()
    }

    /// Reopen the word bamboo-core stashed at a clean word end, rebuilt from
    /// its original transformations instead of re-encoding the screen text.
    /// Returns the reopened composition, or `None` when no fresh stash is
    /// waiting (the caller falls back to re-tracking the screen).
    pub fn reopen_last_committed(&mut self) -> Option<String> {
        if !self.reopen_committed {
            return None;
        }
        let raw = self.reopen_raw.take()?;
        if !self.engine.reopen_last_committed() {
            return None;
        }
        let output = self.engine.output_str().to_string();
        self.raw = raw;
        self.raw_superseded = vec![false; self.raw.chars().count()];
        self.tone_run = 0;
        self.tone_run_start = 0;
        self.output_override = None;
        self.undo_in_word = false;
        self.undo_from_repeat = false;
        self.literal_tail = false;
        self.undid_mark = false;
        self.abbrev_fixed = false;
        self.kept_composition = false;
        self.reverted_live = false;
        self.screen_raw = false;
        self.deferred_double = false;
        self.deferred_hold = false;
        self.deferred_hidden = false;
        self.trail_live = false;
        self.released = None;
        self.pending_commit = None;
        self.composing = true;
        self.last_output = output.clone();
        Some(output)
    }

    pub fn reset(&mut self) {
        self.engine.reset();
        self.reopen_raw = None;
        // Focus changes and config reloads go through here; a parked release
        // must not cross them (that is how it reached another application).
        self.released = None;
        self.last_output.clear();
        self.raw.clear();
        self.output_override = None;
        self.undo_in_word = false;
        self.literal_tail = false;
        self.undid_mark = false;
        self.kept_composition = false;
        self.reverted_live = false;
        self.deferred_double = false;
        self.deferred_hold = false;
        self.deferred_hidden = false;
        // The repeat detector describes the physical key, not the
        // composition: a reset mid-hold (an untrusted echo report, a focus
        // bounce, a reload) must not turn the next repeat into a fresh word,
        // or the pair composes and the injected rewrite kills the
        // compositor's own repeat. Its 400 ms gap test still ends a stale
        // hold. With the switch off the watch is never set, so nothing here
        // changes for a user who leaves it off.
        if !self.keep_repeats_raw {
            self.repeat_watch = None;
        }
        self.composing = false;
        self.pending_commit = None;
    }

    pub fn commit(&mut self) {
        self.engine.commit();
    }
}

/// Characters that end a Vietnamese word. bamboo-core keeps punctuation in
/// its buffer, but an IME must commit and let the application see the key.
/// The unmarked base letter of a Vietnamese vowel (`ô` → `o`, `ạ` → `a`).
/// Whether the text carries a tone diacritic — horn, circumflex and breve
/// alone do not count (`hôm` counts as tone-free).
pub(crate) fn has_tone_marker(text: &str) -> bool {
    text.chars().any(is_tone_marked)
}

fn is_tone_marked(c: char) -> bool {
    matches!(
        c.to_lowercase().next(),
        Some(
            'á' | 'à'
                | 'ả'
                | 'ã'
                | 'ạ'
                | 'ấ'
                | 'ầ'
                | 'ẩ'
                | 'ẫ'
                | 'ậ'
                | 'é'
                | 'è'
                | 'ẻ'
                | 'ẽ'
                | 'ẹ'
                | 'ế'
                | 'ề'
                | 'ể'
                | 'ễ'
                | 'ệ'
                | 'í'
                | 'ì'
                | 'ỉ'
                | 'ĩ'
                | 'ị'
                | 'ó'
                | 'ò'
                | 'ỏ'
                | 'õ'
                | 'ọ'
                | 'ố'
                | 'ồ'
                | 'ổ'
                | 'ỗ'
                | 'ộ'
                | 'ớ'
                | 'ờ'
                | 'ở'
                | 'ỡ'
                | 'ợ'
                | 'ú'
                | 'ù'
                | 'ủ'
                | 'ũ'
                | 'ụ'
                | 'ứ'
                | 'ừ'
                | 'ử'
                | 'ữ'
                | 'ự'
                | 'ý'
                | 'ỳ'
                | 'ỷ'
                | 'ỹ'
                | 'ỵ'
        )
    )
}

/// Whether a tone mark sits on the `u` of a `uo`/`ue` cluster (`củo`, `ủe`).
/// Vietnamese writes those clusters `uô`/`uơ`/`uê`, which carry the tone on
/// the second vowel, so a mark on the `u` before an `o`/`e` is not a
/// Vietnamese shape — yet bamboo's prefix check calls it extendable and the
/// raw restore stayed off (`cursor` -> `củo`). The shape is narrow on
/// purpose: a mark on the first vowel is right for `hòa`, `hoè`, `thuỷ`,
/// `mùa` and `của`; `ư` before `o` is a real partial state (`ươi`); and the
/// `oo` of an English word (`tool`) is a different cluster.
/// A tone on the first vowel of a cluster that Vietnamese types with a modified
/// vowel (`củo`, `ủe`, `lìe` from `life`, `ýe` from `yes`): such a shape is not a
/// word and cannot become one. Everything else keeps its verdict — `gièm` (tone
/// on the last vowel), `mùa`/`chào` (tone on the first, which is correct there),
/// `thièn` (a real VNI word), and a modified first vowel, where `ư` + `o` is a
/// real partial state (`ươi`).
pub(crate) fn has_misplaced_tone(word: &str) -> bool {
    matches!(
        tone_cluster(word).as_deref(),
        Some("uo" | "ue" | "ie" | "ye")
    )
}

/// A letter Vietnamese never writes (`w`, `f`, `j`, `z`) surviving literally in
/// the composed word: the user pressed it as a key and the composition left it
/// as itself. Telex turns a marker key into a Vietnamese letter or drops it
/// (`nhw` -> `như`, `raww` -> `raw`), so a literal one means the word is not
/// Vietnamese — `windowf` and `windờ` (from `windowf`) both carry one.
pub(crate) fn has_foreign_letter(word: &str) -> bool {
    word.chars()
        .any(|c| matches!(c.to_lowercase().next(), Some('w' | 'f' | 'j' | 'z')))
}

/// The same, but the foreign letter must not be the last character: a key that
/// just arrived is still being decided (Telex `w` is the horn key, and the
/// wrapper may undo it on the next key — `huỏngw`), while a letter already
/// behind another one was left literal by the composition (`windờ`).
fn has_buried_foreign_letter(word: &str) -> bool {
    let mut chars = word.chars();
    chars.next_back();
    let head: String = chars.collect();
    has_foreign_letter(&head)
}

/// A tone on the `i` of an `ie` cluster, which no Vietnamese word writes
/// (`iê` carries it on the second vowel): `life` typed on Telex leaves `lìe`
/// and can never become a word, so even a mode that streams every key can go
/// back to the raw keys on the key that creates it. The other clusters
/// `has_misplaced_tone` names (`ua`, `ia`, `uo`, `ue`) are legitimate
/// trajectories — the user's tone key arrives before the final vowel and
/// bamboo moves it later (`ues` -> `uế`, `mùa`, `mía`) — so those wait for the
/// word end, where nothing can move any more.
pub(crate) fn has_buried_foreign_tone(word: &str) -> bool {
    has_tone_marker(word) && has_buried_foreign_letter(word)
}

pub(crate) fn has_impossible_tone(word: &str) -> bool {
    matches!(tone_cluster(word).as_deref(), Some("ie"))
}

/// Every vowel group a Vietnamese syllable can carry, modifiers kept (`iê`,
/// `ươ`, `uô`). A group outside this list cannot become a word at all.
const NUCLEI: &[&str] = &[
    "a", "ă", "â", "e", "ê", "i", "o", "ô", "ơ", "u", "ư", "y", "ai", "ao", "au", "ay", "âu", "ây",
    "eo", "êu", "ia", "iê", "iu", "oa", "oă", "oe", "oi", "ôi", "ơi", "ua", "uâ", "uê", "ui", "uô",
    "uơ", "uy", "ưa", "ưi", "ưu", "ươ", "ưo", "yê", "ya", "oo", "iêu", "yêu", "oai", "oao", "oay",
    "oeo", "uây", "uôi", "uya", "uyê", "uyu", "ươi", "ươu",
];

/// The consonants a Vietnamese syllable can end with. `k` never closes one
/// (only `c` does), and no other letter closes a syllable.
const FINALS: &[&str] = &["c", "ch", "m", "n", "ng", "nh", "p", "t"];

/// The composed word carries a vowel group or a final that no Vietnamese
/// syllable writes: `yes` leaves `ýe`, `ask` leaves `ák`, `dduo` leaves `đuo`.
/// The lenient prefix verdict keeps those composed while the word is still
/// being typed, but at the word end nothing can turn them into a word, so the
/// raw keys are what the user meant.
pub(crate) fn has_impossible_rhyme(word: &str) -> bool {
    let Some((nucleus, final_part)) = rhyme_parts(word) else {
        return false;
    };
    !NUCLEI.contains(&nucleus.as_str()) || impossible_final(&nucleus, &final_part)
}

/// The word ends on a consonant no syllable writes. Unlike a vowel group, a
/// typed final cannot be repaired by a later key, so this one decides while the
/// word is still being typed: `ask` gives its keys back at the `k`.
pub(crate) fn has_impossible_final(word: &str) -> bool {
    match rhyme_parts(word) {
        Some((nucleus, final_part)) => impossible_final(&nucleus, &final_part),
        None => false,
    }
}

/// "Âm cuối mở rộng" lets `g`, `k`, `nk`, `h` stand for the standard finals
/// `ng`, `c`, `nh`, `nh` (`nhữg` as `những`, `khók` as `khóc`): the checks
/// below ask whether the word can be Vietnamese, so they read the standard
/// final when the row is on.
pub(crate) fn standard_final_word(word: &str) -> String {
    let Some((_, final_part)) = rhyme_parts(word) else {
        return word.to_string();
    };
    let standard = match final_part.as_str() {
        "g" => "ng",
        "k" => "c",
        "nk" | "h" => "nh",
        _ => return word.to_string(),
    };
    let stem_len = word.chars().count() - final_part.chars().count();
    let stem: String = word.chars().take(stem_len).collect();
    format!("{stem}{standard}")
}

/// Whether a Microsoft-layout word ends on a digit row key that maps to a
/// letter (`1`, `2`, `3`, `4`, `0` = ă, â, ê, ô, đ, and their shifted
/// capitals `!`, `@`, `#`, `$`, `)`): that key was a number or punctuation,
/// not a letter. Followed by the rest of the word it stays a letter (`0i`,
/// `n1ng`, `ti3ng8`); the word ending on it is what gives the keys back
/// (`3.14`, `x1`, `01.`, `hello!`).
pub(crate) fn ms_digit_word_end(method: Method, word: &str, raw: &str) -> bool {
    method == Method::MsLayout
        && word != raw
        && matches!(
            raw.chars().last(),
            Some('1' | '2' | '3' | '4' | '0' | '!' | '@' | '#' | '$' | ')')
        )
}

fn impossible_final(nucleus: &str, final_part: &str) -> bool {
    if final_part.is_empty() || FINALS.contains(&final_part) {
        return false;
    }
    // The Central Highlands write a proper name with `ă` and `k` (`Đắk Lắk`),
    // the one `k` a Vietnamese syllable can end on.
    !(final_part == "k" && nucleus == "ă")
}

/// The vowel group carrying the tone and the consonants after it, tones
/// stripped and letters lowercased. `None` when the word holds a digit: that is
/// a literal key the user kept (`hạo6` in VNI), not a letter of any syllable.
fn rhyme_parts(word: &str) -> Option<(String, String)> {
    if word.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    let letters: Vec<char> = word
        .chars()
        .map(|c| strip_tone_char(c).to_lowercase().next().unwrap_or(c))
        .collect();
    let last = letters.iter().rposition(|c| is_vowel_letter(*c))?;
    let mut first = last;
    while first > 0 && is_vowel_letter(letters[first - 1]) {
        first -= 1;
    }
    // `gi` and `qu` carry a vowel of their own: `gièm` is `gi` + `èm`, and the
    // `u` of `qu` belongs to the onset (`quiét` is `qu` + `iét`).
    if first > 0 && first < last {
        match (letters[first - 1], letters[first]) {
            ('g', 'i') | ('q', 'u') => first += 1,
            _ => {}
        }
    }
    Some((
        letters[first..=last].iter().collect(),
        letters[last + 1..].iter().collect(),
    ))
}

/// The plain letters of the vowel cluster whose first vowel carries a tone,
/// when that first vowel is `u` or `i` written plainly (a modified `ư` is a
/// real partial state: `ư` + `o` is `ươi`).
fn tone_cluster(word: &str) -> Option<String> {
    let chars: Vec<char> = word.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if !is_vowel_letter(base_letter(chars[i])) {
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len() && is_vowel_letter(base_letter(chars[i])) {
            i += 1;
        }
        let cluster = &chars[start..i];
        // Lowercased: `LIFE` leaves `LÌE`, the same misplaced mark as `lìe`.
        let plain = |c: char| strip_tone_char(c).to_lowercase().next().unwrap_or(c);
        let first = plain(cluster[0]);
        // The tone must sit on the first vowel, and that vowel must be the
        // plain letter: a modified one (`ư`) is a real partial state.
        // `y` counts as well: `ýe` from `yes` is the same misplaced mark, and no
        // Vietnamese word starts a `ye` cluster with a tone on the `y`.
        if first == cluster[0].to_lowercase().next().unwrap_or(cluster[0])
            || !matches!(first, 'u' | 'i' | 'y')
        {
            continue;
        }
        let letters: String = cluster.iter().map(|c| plain(*c)).collect();
        if matches!(letters.as_str(), "uo" | "ue" | "ie" | "ye") {
            return Some(letters);
        }
    }
    None
}

/// Whether the character is a Vietnamese vowel letter — the arming mark of
/// `strip_tone_keys`: a tone key only acts after a vowel.
pub(crate) fn is_vowel_letter(c: char) -> bool {
    matches!(
        c.to_lowercase().next(),
        Some('a' | 'ă' | 'â' | 'e' | 'ê' | 'i' | 'o' | 'ô' | 'ơ' | 'u' | 'ư' | 'y')
    )
}

/// The same for a letter that may carry a tone (`ắ`, `ự`, `ở`).
pub(crate) fn is_vowel(c: char) -> bool {
    is_vowel_letter(strip_tone_char(c))
}

/// The method's tone-key characters. Horn/breve/circumflex keys (`w`, `6`,
/// `ow`...) are not tone keys — a tone skip must keep the vowel shape.
pub(crate) fn tone_keys(method: Method) -> &'static [char] {
    match method {
        Method::Telex | Method::Telex2 | Method::TelexW => &['s', 'f', 'x', 'j', 'r'],
        Method::Vni | Method::VniFrench | Method::MsLayout => &['1', '2', '3', '4', '5'],
        Method::Viqr => &['\'', '`', '?', '~', '.'],
        Method::TelexVni => &['s', 'f', 'x', 'j', 'r', '1', '2', '3', '4', '5'],
        Method::TelexVniViqr => &[
            's', 'f', 'x', 'j', 'r', '1', '2', '3', '4', '5', '\'', '`', '?', '~', '.',
        ],
    }
}

/// The key that takes a tone off instead of typing it: `z` for every Telex
/// family preset, `0` for VNI, VIQR and the MS layout. The retone accepts it
/// beside the tone keys — the owner's rule is that a tone key over the mark a
/// word already has leaves the mark alone, and this key is how the mark comes
/// off.
pub(crate) fn remove_mark_keys(method: Method) -> &'static [char] {
    match method {
        Method::Telex | Method::Telex2 | Method::TelexW | Method::TelexVni => &['z'],
        Method::Vni | Method::VniFrench | Method::MsLayout | Method::Viqr => &['0'],
        Method::TelexVniViqr => &['z', '0'],
    }
}

/// `text` without its tone marks (`chào` -> `chao`, hooks kept), for the
/// features that must leave the letters alone.
pub(crate) fn without_tone(text: &str) -> String {
    text.chars().map(strip_tone_char).collect()
}

/// The tone-stripped, horn-keeping base of a vowel (`ề` -> `ê`, `ậ` ->
/// `â`, `à` -> `a`) — the raw-key encoder's per-character counterpart of
/// `has_tone_marker`. Uppercase marked vowels keep their case (`CHÀO` ->
/// `CHAO`): a word typed with Caps Lock must lose its mark the same way.
pub(crate) fn strip_tone_char(c: char) -> char {
    let lower = c.to_lowercase().next().unwrap_or(c);
    let base = match lower {
        'á' | 'à' | 'ả' | 'ã' | 'ạ' => 'a',
        'ấ' | 'ầ' | 'ẩ' | 'ẫ' | 'ậ' => 'â',
        'ắ' | 'ằ' | 'ẳ' | 'ẵ' | 'ặ' => 'ă',
        'é' | 'è' | 'ẻ' | 'ẽ' | 'ẹ' => 'e',
        'ế' | 'ề' | 'ể' | 'ễ' | 'ệ' => 'ê',
        'í' | 'ì' | 'ỉ' | 'ĩ' | 'ị' => 'i',
        'ó' | 'ò' | 'ỏ' | 'õ' | 'ọ' => 'o',
        'ố' | 'ồ' | 'ổ' | 'ỗ' | 'ộ' => 'ô',
        'ớ' | 'ờ' | 'ở' | 'ỡ' | 'ợ' => 'ơ',
        'ú' | 'ù' | 'ủ' | 'ũ' | 'ụ' => 'u',
        'ứ' | 'ừ' | 'ử' | 'ữ' | 'ự' => 'ư',
        'ý' | 'ỳ' | 'ỷ' | 'ỹ' | 'ỵ' => 'y',
        other => other,
    };
    if base == lower {
        c
    } else if c.is_uppercase() {
        base.to_uppercase().next().unwrap_or(base)
    } else {
        base
    }
}

/// Drop the tone keys that can act — everything after the word's first
/// vowel; a tone-key character before any vowel is a letter (`as`, `sas`).
fn strip_tone_keys(raw: &str, method: Method) -> String {
    let keys = tone_keys(method);
    let mut out = String::with_capacity(raw.len());
    let mut armed = false;
    for c in raw.chars() {
        if keys.contains(&c) && armed {
            continue;
        }
        if is_vowel_letter(c) {
            armed = true;
        }
        out.push(c);
    }
    out
}

/// The same letters, marks aside: a unikey pop may move a mark, never a letter.
pub(crate) fn same_base_letters(a: &str, b: &str) -> bool {
    a.chars().map(base_letter).eq(b.chars().map(base_letter))
}

fn base_letter(c: char) -> char {
    let l = c.to_lowercase().next().unwrap_or(c);
    match l {
        'á' | 'à' | 'ả' | 'ã' | 'ạ' | 'ă' | 'â' | 'ấ' | 'ầ' | 'ẩ' | 'ẫ' | 'ậ' => {
            'a'
        }
        'é' | 'è' | 'ẻ' | 'ẽ' | 'ẹ' | 'ê' | 'ế' | 'ề' | 'ể' | 'ễ' | 'ệ' => 'e',
        'í' | 'ì' | 'ỉ' | 'ĩ' | 'ị' => 'i',
        'ó' | 'ò' | 'ỏ' | 'õ' | 'ọ' | 'ô' | 'ố' | 'ồ' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ớ' | 'ờ' | 'ở'
        | 'ỡ' | 'ợ' => 'o',
        'ú' | 'ù' | 'ủ' | 'ũ' | 'ụ' | 'ư' | 'ứ' | 'ừ' | 'ử' | 'ữ' | 'ự' => 'u',
        'ý' | 'ỳ' | 'ỷ' | 'ỹ' | 'ỵ' => 'y',
        other => other,
    }
}

/// Whether the character carries a Vietnamese mark (`ô`, `ạ`, `đ`, …).
fn is_marked(c: char) -> bool {
    base_letter(c) != c.to_lowercase().next().unwrap_or(c) || c == 'đ' || c == 'Đ'
}

/// Whether the text still carries any Vietnamese mark (`ô`, `ạ`, `đ`, ...).
fn has_vietnamese_mark(text: &str) -> bool {
    text.chars().any(is_marked)
}

fn is_tone_letter(method: Method, c: char) -> bool {
    c.is_ascii_alphabetic() && tone_keys(method).contains(&c.to_ascii_lowercase())
}

/// A punctuation key that acts as a mark for a method: it only takes that
/// role after a vowel, so a bare `vn.` or `vn-` still ends the word.
pub(crate) fn method_mark_key(method: Method, c: char, has_vowel: bool) -> bool {
    match method {
        Method::Viqr => {
            (has_vowel && matches!(c, '\'' | '`' | '?' | '~' | '.' | '^' | '+' | '*' | '('))
                || c == '0'
        }
        // The combined preset drops `+` (literal there, probed) and marks
        // `.` (nặng) — which pure Telex keeps as a sentence separator.
        Method::TelexVniViqr => {
            has_vowel && matches!(c, '\'' | '`' | '?' | '~' | '.' | '^' | '*' | '(')
        }
        // The French-layout VNI preset marks on the AZERTY digit row
        // characters it actually implements: huyền hỏi ngã nặng.
        Method::VniFrench => has_vowel && matches!(c, '"' | '\'' | '(' | '-'),
        _ => false,
    }
}

/// A digit-row key that types a letter in the Microsoft layout rather than
/// ending the word (`!` is ă, not punctuation, in that method).
pub(crate) fn ms_letter_key(method: Method, c: char) -> bool {
    method == Method::MsLayout
        && matches!(c, '1' | '2' | '3' | '4' | '0' | '!' | '@' | '#' | '$' | ')')
}

pub fn is_word_terminator(c: char) -> bool {
    matches!(
        c,
        ' ' | '\t'
            | '\n'
            | '\r'
            | '.'
            | ','
            | ';'
            | ':'
            | '!'
            | '?'
            | '"'
            | '\''
            | '('
            | ')'
            | '['
            | ']'
            | '{'
            | '}'
            | '<'
            | '>'
            | '/'
            | '\\'
            | '|'
            | '@'
            | '#'
            | '$'
            | '%'
            | '^'
            | '&'
            | '*'
            | '-'
            | '+'
            | '='
            | '~'
            | '`'
            | '_'
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use bamboo_core::{BracketMode, W2uMode};

    fn wrapper(method: Method) -> BambooWrapper {
        BambooWrapper::new(method, Config::default())
    }

    fn type_str(w: &mut BambooWrapper, s: &str) -> Vec<Edit> {
        let mut edits = Vec::new();
        for c in s.chars() {
            if let Outcome::Edit(e) = w.process_char(c) {
                edits.push(e);
            }
        }
        edits
    }

    #[test]
    fn telex_produces_vietnamese() {
        let mut w = wrapper(Method::Telex);
        type_str(&mut w, "tieengs");
        assert_eq!(w.output(), "tiếng");
    }

    #[test]
    fn overflow_boundary_hands_the_word_over_and_appends() {
        // bamboo-core 0.6.0 (#41): past the 32-slot transformation limit the
        // engine commits the word and re-creates the current key on an empty
        // composition. The wrapper must hand the committed word over and
        // keep every later delta appending the fresh word — a delete here
        // erases committed text on screen (the "xóa trắng").
        let mut w = wrapper(Method::Telex);
        let mut committed = String::new();
        let mut last_edit = None;
        for i in 0..40 {
            match w.process_char('b') {
                Outcome::Edit(e) => {
                    if !committed.is_empty() {
                        assert_eq!(e.delete_chars, 0, "key {i} deletes committed text");
                    }
                    last_edit = Some(e);
                }
                Outcome::PassThrough => {}
                Outcome::Finish { .. } => panic!("letters do not end words"),
            }
            if let Some(word) = w.take_pending_commit() {
                assert!(committed.is_empty(), "one boundary word per composition");
                committed = word;
            }
        }
        assert!(
            !committed.is_empty(),
            "40 plain keys must cross the 32-slot boundary"
        );
        // Nothing was lost: the committed word plus the fresh composition
        // cover every key typed.
        assert_eq!(committed.chars().count() + w.output().chars().count(), 40);
        let e = last_edit.expect("the last key produced an edit");
        assert_eq!(e.delete_chars, 0);
        assert_eq!(e.insert, "b");
        // The word ends normally at the space, and the next word still
        // composes — no boundary state poisons it.
        let len = w.output().chars().count();
        match w.process_char(' ') {
            Outcome::Finish { word, .. } => assert_eq!(word, "b".repeat(len)),
            o => panic!("the space must finish the word: {o:?}"),
        }
        for c in "vieejt".chars() {
            w.process_char(c);
        }
        assert_eq!(w.output(), "việt");
    }

    #[test]
    fn retrack_from_screen_rebuilds_a_live_composition() {
        // The mark-editing goal: a committed word's shortened screen comes
        // back as a live composition, and the next tone key REPLACES the
        // mark (`tùn` + `s` -> `tún`), like editing in Preedit.
        let mut w = wrapper(Method::Telex);
        type_str(&mut w, "tungf");
        assert_eq!(w.output(), "tùng");
        w.reset();
        assert!(!w.has_composition(), "the committed word is dead");
        assert!(w.retrack_from_screen("tùn"));
        assert!(w.has_composition());
        assert_eq!(w.output(), "tùn");
        w.process_char('s');
        assert_eq!(w.output(), "tún", "the tone key replaces the mark");
        // VNI re-encodes through its digit keys.
        let mut v = wrapper(Method::Vni);
        assert!(v.retrack_from_screen("tùn"));
        assert_eq!(v.output(), "tùn");
        // Presets the re-encoder does not cover fall back to plain text.
        let mut m = wrapper(Method::MsLayout);
        assert!(!m.retrack_from_screen("tùn"));
        assert!(!m.has_composition());
        // Plain latin recomposes too (it is just letters).
        assert!(w.retrack_from_screen("abc"));
        assert_eq!(w.output(), "abc");
    }

    #[test]
    fn abbreviation_keeps_the_dd_transform() {
        let mut w = wrapper(Method::Telex);
        type_str(&mut w, "ddc");
        assert_eq!(w.output(), "đc");
        // The word-end auto-restore must not undo the abbreviation: the
        // finished word is "đc", not the raw keys.
        if let Outcome::Finish {
            word, keys, valid, ..
        } = w.process_char(' ')
        {
            assert_eq!(word, "đc");
            assert_eq!(keys.raw, "ddc");
            assert!(valid, "abbrev_fixed must skip auto-restore");
        } else {
            panic!("space must finish the word");
        }
    }

    #[test]
    fn abbreviation_fix_is_togglable() {
        let mut w = wrapper(Method::Telex);
        w.set_abbreviations(false);
        type_str(&mut w, "ddc");
        assert_eq!(w.output(), "ddc", "off: bamboo's raw reversion stands");
        let mut w = wrapper(Method::Telex);
        w.set_abbreviations(true);
        type_str(&mut w, "ddk");
        assert_eq!(w.output(), "đk");
    }

    #[test]
    fn real_dd_words_are_untouched_by_the_abbrev_fix() {
        let mut w = wrapper(Method::Telex);
        type_str(&mut w, "ddau");
        assert_eq!(w.output(), "đau");
        let mut w = wrapper(Method::Telex);
        type_str(&mut w, "ddung");
        assert_eq!(w.output(), "đung");
    }

    #[test]
    fn edits_describe_rewrites() {
        let mut w = wrapper(Method::Telex);
        type_str(&mut w, "tieeng");
        // Typing the tone key rewrites the tail rather than appending.
        let Outcome::Edit(e) = w.process_char('s') else {
            panic!("expected edit")
        };
        assert!(e.delete_chars > 0, "tone key should delete: {e:?}");
        assert_eq!(w.output(), "tiếng");
    }

    #[test]
    fn space_ends_the_word() {
        let mut w = wrapper(Method::Telex);
        type_str(&mut w, "vieejt");
        assert_eq!(
            w.process_char(' '),
            Outcome::Finish {
                word: "việt".into(),
                keys: WordKeys {
                    raw: "vieejt".into(),
                    restore: "vieejt".into()
                },
                valid: true,
                valid_prefix: true
            }
        );
        assert_eq!(w.output(), "", "composition must be cleared");
    }

    #[test]
    fn underscore_ends_the_word() {
        // bamboo-core clears its whole composition on '_' (output becomes
        // empty), which deleted the word in the application; '_' must act as
        // a word terminator instead.
        let mut w = wrapper(Method::Telex);
        type_str(&mut w, "tung");
        assert_eq!(
            w.process_char('_'),
            Outcome::Finish {
                word: "tung".into(),
                keys: WordKeys {
                    raw: "tung".into(),
                    restore: "tung".into()
                },
                valid: true,
                valid_prefix: true
            }
        );
    }

    #[test]
    fn finish_carries_validity() {
        let mut w = wrapper(Method::Telex);
        type_str(&mut w, "window");
        let Outcome::Finish { word, valid, .. } = w.process_char(' ') else {
            panic!("expected finish");
        };
        assert_eq!(word, "window");
        assert!(!valid, "english word is not a Vietnamese syllable");
    }

    #[test]
    fn plain_ascii_passes_through_in_english_mode() {
        let mut w = wrapper(Method::Telex);
        w.set_enabled(false);
        assert_eq!(w.process_char('a'), Outcome::PassThrough);
    }

    #[test]
    fn whole_char_encoder_round_trips_every_marked_vowel() {
        // The whole-char Backspace rebuilds non-composable text through the
        // raw-key encoder — every tone-marked vowel must compose back to
        // exactly the text it was encoded from, on every covered method.
        for method in [
            Method::Telex,
            Method::Vni,
            Method::Viqr,
            Method::TelexVni,
            Method::TelexVniViqr,
        ] {
            for c in [
                'á', 'à', 'ả', 'ã', 'ạ', 'ấ', 'ầ', 'ẩ', 'ẫ', 'ậ', 'ắ', 'ằ', 'ẳ', 'ẵ', 'ặ', 'é',
                'è', 'ẻ', 'ẽ', 'ẹ', 'ế', 'ề', 'ể', 'ễ', 'ệ', 'í', 'ì', 'ỉ', 'ĩ', 'ị', 'ó', 'ò',
                'ỏ', 'õ', 'ọ', 'ố', 'ồ', 'ổ', 'ỗ', 'ộ', 'ớ', 'ờ', 'ở', 'ỡ', 'ợ', 'ú', 'ù', 'ủ',
                'ũ', 'ụ', 'ứ', 'ừ', 'ử', 'ữ', 'ự', 'ý', 'ỳ', 'ỷ', 'ỹ', 'ỵ',
            ] {
                let word = format!("h{c}n");
                let mut w = wrapper(method);
                let keys = w
                    .encode_raw_keys(&word)
                    .unwrap_or_else(|| panic!("{method:?}: {word} must encode"));
                w.replay_raw(&keys);
                assert_eq!(w.output(), word, "{method:?} {keys:?}");
            }
        }
    }

    #[test]
    fn whole_char_encoder_round_trips_uppercase() {
        let mut w = wrapper(Method::Telex);
        let keys = w.encode_raw_keys("HÙN").expect("encoded");
        w.replay_raw(&keys);
        assert_eq!(w.output(), "HÙN", "{keys:?}");
    }

    #[test]
    fn backspace_is_a_pure_deletion() {
        let mut w = wrapper(Method::Telex);
        w.set_backspace_tone(BackspaceToneConfig::UnikeyWalk);
        type_str(&mut w, "vieejt");
        assert_eq!(w.output(), "việt");
        let e = w.backspace().expect("edit");
        assert_eq!(e.insert, "", "backspace must not re-insert text");
        assert_eq!(e.delete_chars, 1);
        assert_eq!(w.output(), "việ");
    }

    #[test]
    fn backspace_undoes_the_last_key_like_unikey() {
        // unikey convention: Backspace pops the last raw KEY and the word
        // recomposes — removing the tone key drops the tone, removing a
        // letter shortens the word ("hoàng" -> "hoang" -> "hoan" -> "hoa").
        let mut w = wrapper(Method::Telex);
        type_str(&mut w, "hoangf");
        assert_eq!(w.output(), "hoàng");
        assert_eq!(
            w.backspace(),
            Some(Edit {
                delete_chars: 5,
                insert: "hoang".into()
            })
        );
        assert_eq!(w.output(), "hoang");
        assert_eq!(
            w.backspace(),
            Some(Edit {
                delete_chars: 1,
                insert: String::new()
            })
        );
        assert_eq!(w.output(), "hoan");
        assert_eq!(
            w.backspace(),
            Some(Edit {
                delete_chars: 1,
                insert: String::new()
            })
        );
        assert_eq!(w.output(), "hoa");
    }

    #[test]
    fn backspace_rebuild_keeps_later_keys_clean() {
        // The poison class behind open-questions #9/#10: with
        // remove_last_output_char the stack went stale and a later key
        // resurfaced hidden transforms ("toool"+BS stayed "tool",
        // "muowif"+BS+BS+"if" became "mừi", "hieeur"+BS+BS+"u" became "hiu").
        // {b} stands for one backspace.
        for (keys, expected) in [
            ("toool", "tool"),
            ("toool{b}", "too"),
            ("toool{b}l", "tool"),
            ("muowif{b}{b}if", "mười"),
            ("hieeur{b}{b}u", "hiêu"),
        ] {
            let mut w = wrapper(Method::Telex);
            let mut keys = keys.chars().peekable();
            while let Some(c) = keys.next() {
                if c == '{' {
                    let mut name = String::new();
                    for nc in keys.by_ref() {
                        if nc == '}' {
                            break;
                        }
                        name.push(nc);
                    }
                    assert_eq!(name, "b");
                    w.backspace();
                } else {
                    w.process_char(c);
                }
            }
            let got = w.output();
            assert_eq!(got, expected, "keys={keys:?}");
        }
    }

    #[test]
    fn backspace_on_empty_is_none() {
        let mut w = wrapper(Method::Telex);
        assert!(w.backspace().is_none());
    }

    #[test]
    fn vni_uses_digits_for_tones() {
        let mut w = wrapper(Method::Vni);
        type_str(&mut w, "tie6ng1");
        assert_eq!(w.output(), "tiếng");
    }

    #[test]
    fn vni_digit_that_cannot_extend_keeps_the_syllable() {
        // "hạo" + '6': the circumflex cannot apply, bamboo's auto_correct
        // reverts the whole composition to the raw keys and resurrects the
        // digits consumed as tones ("hao123456"). The word keeps its
        // composed form and the key lands literally (unikey convention).
        let mut w = wrapper(Method::Vni);
        type_str(&mut w, "hao12345");
        assert_eq!(w.output(), "hạo");
        let Outcome::Edit(e) = w.process_char('6') else {
            panic!("expected an edit");
        };
        assert_eq!(e.delete_chars, 0, "the word must not be rewritten");
        assert_eq!(e.insert, "6");
        assert_eq!(w.output(), "hạo6");
        // The word counts as valid: no auto-restore to the raw keys.
        if let Outcome::Finish {
            word,
            keys,
            valid,
            valid_prefix,
        } = w.process_char(' ')
        {
            assert_eq!(word, "hạo6");
            assert_eq!(keys.raw, "hao123456");
            assert!(valid && valid_prefix);
        } else {
            panic!("space must finish the word");
        }
    }

    #[test]
    fn kept_word_survives_later_keys_and_backspaces() {
        let mut w = wrapper(Method::Vni);
        type_str(&mut w, "hao123456");
        assert_eq!(w.output(), "hạo6");
        // The next key stays literal on the kept word.
        type_str(&mut w, "x");
        assert_eq!(w.output(), "hạo6x");
        // Backspace recomposes from the raw keys: the guard re-fires.
        w.backspace();
        assert_eq!(w.output(), "hạo6");
        w.backspace();
        assert_eq!(w.output(), "hạo");
        // The tone cycle still works on the recomposed word.
        let _ = w.process_char('1');
        assert_eq!(w.output(), "háo");
    }

    #[test]
    fn combined_digit_presets_keep_the_syllable_too() {
        for m in [Method::TelexVni, Method::TelexVniViqr] {
            let mut w = wrapper(m);
            type_str(&mut w, "hao12345");
            assert_eq!(w.output(), "hạo", "{m:?}");
            type_str(&mut w, "6");
            assert_eq!(w.output(), "hạo6", "{m:?}");
        }
    }

    #[test]
    fn inapplicable_digit_stays_literal_from_scratch() {
        // Without consumed marks the revert equals the literal append —
        // "hao6" comes out the same either way.
        let mut w = wrapper(Method::Vni);
        type_str(&mut w, "hao6");
        assert_eq!(w.output(), "hao6");
    }

    #[test]
    fn english_digit_runs_keep_the_revert() {
        // English typing has no consumed marks: the guard never fires and
        // the raw keys survive verbatim.
        let mut w = wrapper(Method::Vni);
        type_str(&mut w, "abc123");
        assert_eq!(w.output(), "abc123");
        let mut w = wrapper(Method::TelexVni);
        type_str(&mut w, "abc123");
        assert_eq!(w.output(), "abc123");
    }

    #[test]
    fn telex_letter_marks_keep_the_revert() {
        // bamboo-core 0.5.5 keeps a completed syllable when a mark key is
        // refused instead of reverting to the raw keys, so the refused `f`
        // (now also an onset consonant) lands literally on the word. The VNI
        // digit presets are covered by the wrapper's own guard below.
        let mut w = wrapper(Method::Telex);
        type_str(&mut w, "vieejt");
        assert_eq!(w.output(), "việt");
        type_str(&mut w, "f");
        assert_eq!(w.output(), "việtf");
    }

    #[test]
    fn replay_raw_applies_the_shared_guards() {
        // The idle-commit re-entry replays the raw keys through the same
        // feed: the abbreviation shows composed and a kept word recomposes.
        let mut w = wrapper(Method::Telex);
        w.replay_raw("ddc");
        assert_eq!(w.output(), "đc");
        assert!(w.is_valid());
        let mut w = wrapper(Method::Vni);
        w.replay_raw("hao123456");
        assert_eq!(w.output(), "hạo6");
        assert!(w.is_valid());
    }

    #[test]
    fn microsoft_layout_types_vietnamese() {
        let mut w = wrapper(Method::MsLayout);
        // Microsoft layout appends marked vowels: 3=ê, 8=sắc.
        type_str(&mut w, "ti3ng8");
        assert_eq!(w.output(), "tiếng");
    }

    fn out(m: Method, keys: &str) -> String {
        let mut w = wrapper(m);
        type_str(&mut w, keys);
        w.output()
    }

    /// Does the wrapper end the word at `c` (all methods type `a` first)?
    fn word_ended_at(m: Method, c: char) -> bool {
        let mut w = wrapper(m);
        type_str(&mut w, "a");
        matches!(w.process_char(c), Outcome::Finish { .. })
    }

    #[test]
    fn telex2_horn_brackets_reach_bamboo() {
        // The preset's own horn keys reach bamboo-core even with the bracket
        // option off (ms-layout behaviour).
        assert_eq!(out(Method::Telex2, "t["), "tơ");
        assert_eq!(out(Method::Telex2, "t]"), "tư");
        assert_eq!(out(Method::Telex2, "tieengs"), "tiếng");
        assert_eq!(out(Method::Telex2, "window"), "window");
    }

    #[test]
    fn digit_terminators_per_method() {
        // Presets whose composition a digit clears must end the word first
        // (the VNI-based presets keep every digit in the composition).
        for m in [
            Method::Telex,
            Method::Viqr,
            Method::Telex2,
            Method::VniFrench,
            Method::TelexW,
        ] {
            assert!(word_ended_at(m, '1'), "{m:?}");
        }
        for m in [Method::Vni, Method::TelexVni, Method::TelexVniViqr] {
            assert!(!word_ended_at(m, '1'), "{m:?}");
        }
    }

    #[test]
    fn combined_presets_route_marks_and_literals() {
        assert_eq!(out(Method::TelexVni, "aa1"), "ấ");
        assert_eq!(out(Method::TelexVni, "d9"), "đ");
        assert_eq!(out(Method::TelexVniViqr, "a'"), "á");
        assert_eq!(out(Method::TelexVniViqr, "a."), "ạ");
        assert_eq!(out(Method::TelexVniViqr, "oo*"), "ơ");
        assert_eq!(out(Method::TelexVniViqr, "as0"), "a");
        // `+` is literal in the combined preset, so it ends the word.
        assert!(word_ended_at(Method::TelexVniViqr, '+'));
    }

    #[test]
    fn vni_french_marks_on_azerty_row() {
        assert_eq!(out(Method::VniFrench, "a\""), "à");
        assert_eq!(out(Method::VniFrench, "a'"), "ả");
        assert_eq!(out(Method::VniFrench, "a("), "ã");
        assert_eq!(out(Method::VniFrench, "a-"), "ạ");
        // The preset transforms nothing else — plain Telex keys stay raw.
        assert_eq!(out(Method::VniFrench, "tieengs"), "tieengs");
    }

    #[test]
    fn telex_w_z_removes_tone() {
        assert_eq!(out(Method::TelexW, "asz"), "a");
        assert_eq!(out(Method::TelexW, "tieengs"), "tiếng");
        assert_eq!(out(Method::TelexW, "ew"), "ew");
    }

    #[test]
    fn every_charset_encodes_vietnamese() {
        // One word carrying a toned vowel in the coda and a capital: the bytes
        // are pinned from the charset tables this build carries, so a
        // bamboo-core bump or an edited `to_bamboo` that moves a byte fails
        // here instead of shipping a charset whose words come out wrong in
        // silence.
        for (charset, want) in [
            (Charset::Unicode, "tiếng Việt"),
            (Charset::Tcvn3, "tiÕng ViÖt"),
            (Charset::Vni, "tieáng Vieät"),
            (Charset::Viqr, "tie^'ng Vie^.t"),
            (Charset::Viscii, "tiªng Vi®t"),
            (Charset::Vps, "ti‰ng ViŒt"),
            (Charset::Cp1258, "tiêìng Viêòt"),
            (Charset::Bkhcm, "tiäng Vièt"),
            (Charset::VietwareX, "tiãúng Viãût"),
            (Charset::VietwareFull, "tiÕng ViÖt"),
        ] {
            assert_eq!(encode(charset, "tiếng Việt"), want, "{charset:?}");
            // Plain ASCII survives every table: a charset that mangles `abc`
            // corrupts every word, not only the toned ones.
            assert_eq!(encode(charset, "abc 123"), "abc 123", "{charset:?}");
        }
        // NFD decomposes instead of changing letters (bamboo keeps the vowel
        // precomposed and splits off the tone).
        assert_eq!(
            encode(Charset::Nfd, "tiếng Việt"),
            "tiê\u{301}ng Viê\u{323}t"
        );
    }

    #[test]
    fn a_released_word_does_not_outlive_its_press() {
        // Flow's press hands the word to the application and parks the text;
        // nothing reads it there. Left parked, it landed in whatever the user
        // typed next — hours later, another app, another mode.
        let parked = || {
            let mut w = wrapper(Method::Telex);
            type_str(&mut w, "tooool");
            w.set_backspace_tone(BackspaceToneConfig::WholeChar);
            assert!(w.backspace().is_none(), "the press is handed over");
            w
        };
        let mut w = parked();
        assert_eq!(w.take_released().as_deref(), Some("toool"));
        let mut w = parked();
        w.backspace();
        assert!(
            w.take_released().is_none(),
            "a second press revived the old word"
        );
        let mut w = parked();
        w.process_char('c');
        assert!(
            w.take_released().is_none(),
            "a new key revived the old word"
        );
        let mut w = parked();
        w.reset();
        assert!(w.take_released().is_none(), "a reset kept the old word");
    }

    #[test]
    fn an_emptied_composition_is_a_new_word() {
        // Deleting the whole word must not leave the undo flag behind: it
        // describes one word, and the next word started from empty cannot
        // inherit it. Live: `leff` (undo), four Backspaces, `left` — the
        // word-end restore skipped and `lèt` stayed on screen.
        let mut w = wrapper(Method::Telex);
        type_str(&mut w, "leff");
        assert!(w.undo_in_word(), "the double key undid the mark");
        for _ in 0..4 {
            let _ = w.backspace();
        }
        assert_eq!(w.raw(), "");
        assert_eq!(w.output(), "");
        assert!(!w.undo_in_word(), "no word is left to hold the flag");
        type_str(&mut w, "left");
        assert!(!w.undo_in_word(), "the new word starts clean");
        assert_eq!(w.restore_raw(), "left", "the keys come back, not `lèt`");
    }

    #[test]
    fn a_replaced_tone_key_leaves_the_raw_keys() {
        // Twelve alternating `f`/`s` presses used to leave fifteen raw keys
        // for `li` + `t`, and a word-end restore then wrote all of them into
        // the application. From the third press on it is one cycled tone.
        let mut w = wrapper(Method::Telex);
        type_str(&mut w, "lif");
        assert_eq!(w.restore_raw(), "lif");
        type_str(&mut w, "s");
        // Two tone keys in a row stay apart: an English word writes them out
        // (`cursor` keeps both its `r` and its `s`).
        assert_eq!(w.restore_raw(), "lifs");
        type_str(&mut w, "fsfsfsfsfs");
        assert_eq!(
            w.restore_raw(),
            "lis",
            "from the third press on the run is one cycled tone"
        );
        // The full raw keeps every press: the Backspace tone models walk it.
        assert_eq!(w.raw(), "lifsfsfsfsfsfs");
        type_str(&mut w, "tf");
        assert_eq!(
            w.restore_raw(),
            "listf",
            "a letter between the marks keeps both sides"
        );
        // An English word whose two tone letters are literal keeps both.
        let mut w = wrapper(Method::Telex);
        type_str(&mut w, "cursor");
        assert_eq!(w.restore_raw(), "cursor");
        // An undone mark is two keys the user really pressed (`pussh`): the
        // mark leaves, so both keys survive.
        let mut w = wrapper(Method::Telex);
        type_str(&mut w, "pussh");
        assert_eq!(w.restore_raw(), "pussh");
    }

    #[test]
    fn a_tone_before_a_later_vowel_of_the_cluster_is_misplaced() {
        // English shapes the mark keys leave behind (`lìe` from `life`).
        for word in ["lìe", "chìe", "củo", "ủe"] {
            assert!(has_misplaced_tone(word), "{word:?}");
        }
        // Vietnamese shapes that must survive: the tone on the cluster's last
        // vowel, a modified first vowel (`ư` + `o` is `ươi` in the making), and
        // a word whose tone travels to the second vowel (`hoàng`).
        for word in ["gièm", "hoàng", "ứo", "buyẻ", "mùa", "chào"] {
            assert!(!has_misplaced_tone(word), "{word:?}");
        }
    }

    #[test]
    fn w2u_modes_affect_plain_w() {
        for (config_w2u, expected) in [(W2uMode::NonStart, "như"), (W2uMode::Everywhere, "như")] {
            let config = Config::builder().w2u_mode(config_w2u).build();
            let mut w = BambooWrapper::new(Method::Telex, config);
            type_str(&mut w, "nhw");
            assert_eq!(w.output(), expected);
        }
        // Disabled keeps `w` (telex needs `uw` for `ư`).
        let mut w = wrapper(Method::Telex);
        type_str(&mut w, "nhw");
        assert_eq!(w.output(), "nhw");
    }

    #[test]
    fn bracket_modes_type_vowels() {
        let config = Config::builder()
            .bracket_mode(BracketMode::NonStart)
            .build();
        let mut w = BambooWrapper::new(Method::Telex, config);
        // Not at the start of a word: `t[` -> `tơ`.
        type_str(&mut w, "t[");
        assert_eq!(w.output(), "tơ");
        // At the start of a word the bracket stays a bracket (NonStart).
        let mut w = BambooWrapper::new(
            Method::Telex,
            Config::builder()
                .bracket_mode(BracketMode::NonStart)
                .build(),
        );
        type_str(&mut w, "[");
        assert_eq!(w.output(), "");
    }
}

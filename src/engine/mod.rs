// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Protocol-independent engine state machine.
//!
//! Translates IBus key events into a list of [`Action`]s. Nothing here knows
//! about D-Bus, so the whole layer is unit-testable.
//!
//! # Display modes
//!
//! * **Preedit** — the factory default. The application shows the
//!   composition inline with an underline. Each keystroke sends
//!   `UpdatePreeditText`; nothing is committed until the word ends.
//! * **Surrounding** — commit as you type, no underline: text is committed
//!   to the application immediately and rewritten with the best working
//!   delete transport. When the application reports surrounding text, the
//!   engine verifies the report against what it believes it committed and
//!   repairs drift (swallowed deletes, edits the application made).
//!
//! The removed NonPreedit mode was merged into Surrounding: it was the same
//! commit-as-you-type contract without the verification, and the mode
//! resolution walk already served both identically. Old `nonpreedit` config
//! keys and app rules alias to Surrounding.
//!
//! Per-application rules (`AppRule`) can force a mode for a matched client;
//! clients without a rule fall back to the built-in heuristic.

use std::time::{Duration, Instant, SystemTime};

use crate::app_tuning::Tuning;
use crate::bamboo_wrapper::{encode, BambooWrapper, Charset, Method, Outcome};
use crate::config::{AppRule, AutocompleteFix, BackspaceToneConfig, Config, ExtendedOnsetsConfig};
use crate::debug_log::{self, brief};
use crate::emoji::UserEmoji;
use crate::macros::Macros;

mod adaptive;
mod helpers;
mod process;
use process::CandidateEnd;
mod retone;
mod surrounding;

#[cfg(test)]
mod backspace_probe;
#[cfg(test)]
mod keys_workload_probe;
mod scoring;
#[cfg(test)]
pub(crate) mod tests;
#[cfg(test)]
mod x_probe;

use self::helpers::*;

/// Display mode, selected in the GUI/menu and persisted in the config file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    /// Show the composition inline until the word ends.
    // The enum's Default mirrors the config's factory default mode.
    #[default]
    Preedit,
    /// Commit as you type, no underline: every key commits immediately and
    /// the rewrite deletes ride the best working transport; with a
    /// surrounding-text report the engine also verifies the report and
    /// repairs drift. The removed NonPreedit mode shared this arm.
    Surrounding,
    /// Typed keys coalesce into one short-lived batch, landed after
    /// `flow_per_key_delay_ms`; a mark change rewrites the tail with injected
    /// Backspaces, or one protocol delete plus a commit when the atomic
    /// switch is on. The removed Turbo mode (this without the app-autofill hold-back)
    /// shared this arm, the removed Select mode (whose Shift+Left
    /// select-and-erase became this Backspace erase) too, and the removed
    /// SmoothForward mode (the same contract on the ordered forward
    /// transport) as well: with a backend it types exactly this, and
    /// without one the walk's ForwardBackspace fallback keeps its
    /// no-`/dev/uinput` property.
    Flow,
    /// Non-preedit whose tail rewrite deletes by forwarding Backspace key
    /// events through IBus instead of `DeleteSurroundingText` — works in
    /// clients that drop the protocol delete and where `/dev/uinput` cannot
    /// reach (mutter-relayed Wayland). ibus-bamboo's ForwardKeyEvent I.
    /// The removed ForwardSelect mode (ForwardKeyEvent II, the select-then-
    /// erase contract) shared the forward transport; its apps land here.
    ForwardBackspace,
    /// Vietnamese processing off; macros still run, auto-capitalize does
    /// not (the gap analysis documented this drift — keep the comment true).
    Off,
}

/// What the first navigation key does while a preedit commit is pending on
/// a mutter-relayed context (the `nav_key_while_preedit` config key).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NavKeyWhilePreedit {
    /// Consume the key: the commit lands while the caret is still in place,
    /// the next press moves the caret.
    Swallow,
    /// Send the commit and the key in one reply (ibus-bamboo's sequence):
    /// the caret moves on the first press. The shipped default.
    #[default]
    Forward,
    /// Consume the key and re-emit it as ForwardKeyEvent signals after the
    /// commit; the ordered connection delivers the commit first.
    Replay,
}

impl NavKeyWhilePreedit {
    /// Tolerant parse like the GUI language value: an unknown value keeps
    /// the default instead of failing the whole config file. A saved
    /// `swallow` keeps swallowing.
    pub fn from_config_value(value: &str) -> Self {
        match value {
            "swallow" => Self::Swallow,
            "replay" => Self::Replay,
            _ => Self::Forward,
        }
    }
}

/// One thing the server must tell IBus to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Insert text at the cursor.
    Commit(String),
    /// Remove `chars` characters immediately before the cursor.
    DeleteBefore(u32),
    /// Remove `n` characters starting `offset` characters before the cursor.
    DeleteSurrounding { offset: i32, n: u32 },
    /// For clients proven to drop the protocol delete: press Backspace
    /// `backspaces` times (real key events through /dev/uinput) and commit
    /// `commit` afterwards. Backspaces delete from the cursor, so the
    /// common suffix inside the word is removed too and re-typed.
    RewriteByBackspace { backspaces: u32, commit: String },
    /// Replace the visible preedit string.
    UpdatePreedit { text: String, cursor: u32 },
    /// Clear the preedit string.
    HidePreedit,
    /// Let the application handle the key (return `false` from ProcessKeyEvent).
    Forward,
    /// The key was consumed; do nothing further.
    Consumed,
    /// The `·` style's completion delete: type the marker, then press Backspace
    /// `n` times through /dev/uinput. Only the browser-completion path emits it,
    /// so an ordinary rewrite never types a dot.
    InjectMarkerBackspaces(u32),
    /// Press Backspace `n` times through /dev/uinput, paced — the uinput
    /// modes' word-end rewrite. Emitted only when injection is possible
    /// (mode resolution guarantees it); the server falls back to the
    /// protocol delete if the device died mid-session.
    InjectBackspaces(u32),
    /// Walk the caret `n` characters right through IBus `ForwardKeyEvent` —
    /// the experimental retone's "caret to end of line", which only the
    /// protocol can move (nothing else can set a caret position).
    ForwardRight(u32),
    /// Walk the caret `n` characters left through IBus `ForwardKeyEvent` —
    /// the experimental retone's "keep position", returning from the end of
    /// the rewritten word to the place the user typed.
    ForwardLeft(u32),
    /// Press Backspace `n` times by forwarding the key events through IBus
    /// (`ForwardKeyEvent`) — the ForwardBackspace mode's delete transport.
    /// Unlike `/dev/uinput` this reaches every client, including
    /// mutter-relayed Wayland contexts; unlike the protocol delete it works
    /// in clients that drop `DeleteSurroundingText`.
    ForwardBackspaces(u32),
    /// Idle pause (ms) after a uinput rewrite, before the app sees more keys.
    PostDelay(u64),
    /// Emit CommitText immediately, bypassing the injected-echo deferral —
    /// the per-key batch's parked commit. Its deletes were injected and
    /// their echoes accounted when the batch armed; a normal Commit here
    /// would defer behind that stale count and land ~150 ms late.
    CommitNow(String),
    /// Show the suggestion strip with these candidate words — the full
    /// ≤25-item list for the in-flight word. The server renders it as an
    /// IBus lookup table (the app-rule picker's precedent) and pages it with
    /// its pager controls; the selection digits are intercepted while it is
    /// up. The word rides along for the box's input line: the inline modes
    /// have no preedit signal to convert, so the action is the only source
    /// of the word-in-flight there.
    UpdateCandidates { word: String, items: Vec<String> },
    /// Close the suggestion strip: the word ended, the table has nothing
    /// for the word, or the composition was dropped.
    HideCandidates,
}

/// The last App Rule lookup, so a keystroke does not re-walk the rule list:
/// the two name sources, the shell-UI flag they were judged with, and the
/// mode they resolved to.
struct RuleCache {
    app: Option<String>,
    client: Option<String>,
    shell_ui: bool,
    mode: Option<Mode>,
}

/// `retone_committed`: a tone key typed at the end of a committed
/// word, out with the application as plain text until its report proves where
/// it landed (see `retone`).
enum PendingRetone {
    Key {
        /// The key as typed. The word, the delete count and the proof that the
        /// key landed all come from the report *after* it: a click's report
        /// carries the caret from before the click, and the application's
        /// report window changes between reports, so nothing before the key
        /// can be compared.
        key: char,
    },
    Move(PendingRetoneMove),
}

/// A relay retone whose Right key was sent to put the caret at the word end:
/// the delete and commit wait for the report that proves the move landed. The
/// relay forwards keys on a different channel than the protocol delete, so a
/// delete in the same batch can arrive first and be dropped as out of range
/// (`xisnxín chào các cậu`).
struct PendingRetoneMove {
    expected_cursor: u32,
    start: usize,
    end: usize,
    n: u32,
    landed: String,
    after: usize,
    rest: usize,
    mode: Mode,
}

/// What a rewrite delete should look like in the next report: `healthy` when
/// both halves landed, `swallowed` when only the insert did. `base` is the
/// text it was counted from, so a report whose window moved or that already
/// shows the new word cannot be mistaken for the swallowed shape.
pub(super) struct DeleteProof {
    pub healthy: usize,
    pub swallowed: usize,
    pub base: String,
    pub insert_len: usize,
}

/// An immediate shorthand expansion waiting for a Backspace before any other
/// key: the press erases the expansion and puts the raw keys without the last
/// one back as the live word (`tks` -> `thanks`, Backspace -> `tk`).
#[derive(Clone)]
pub(super) struct MacroRevert {
    /// The expansion text on screen (encoded).
    pub shown: String,
    /// The raw keys minus the last key.
    pub raw: String,
    /// The mode the expansion landed in.
    pub mode: Mode,
}

pub struct Engine {
    pub(crate) wrapper: BambooWrapper,
    mode: Mode,
    /// The focused application's name from sources beyond the IBus client
    /// string (the focus extension for Wayland apps, the X active window for
    /// X11) — used ONLY for rule matching. Transport decisions keep using
    /// `client`, so a relayed client keeps its mutter-safe delete handling
    /// even after it is named.
    app_name: Option<String>,
    /// The focus extension answered this focus-in and named nothing: the
    /// compositor's own UI holds the keyboard (its search field, Alt+F2).
    /// Only then is the bare relay client (`gnome-shell`) an app the user can
    /// mean — without the extension that string is every Wayland app.
    shell_ui_focused: bool,
    /// The focus extension answered this focus-in at all (installed, enabled
    /// and reachable). False means nothing names Wayland-native apps.
    extension_answered: bool,
    /// IBus capabilities reported by the client, from `SetCapabilities`.
    caps: u32,
    /// True while a preedit string is on screen, so we only send `HidePreedit`
    /// when there is something to hide.
    preedit_visible: bool,
    /// A Backspace left the raw keys on screen and no key composed since, so
    /// the text the user sees is those keys and not a syllable built from them
    /// (`lists`, one Backspace, a space used to commit `lít`).
    word_keys_on_screen: bool,
    /// The preedit shows the raw keys because the mid-word restore put them
    /// there, so the word end lands them and not the composed shape (`perest`
    /// showed `perest` and the space landed `pết`).
    preedit_shows_keys: bool,
    /// Full visible text before the latest key.
    prev_screen: String,
    /// The word before the latest key was a valid syllable.
    prev_screen_valid: bool,
    /// The latest action was a typed key, so the next Backspace removes it.
    last_was_key: bool,
    /// `client` from `FocusInId`, e.g. `gtk4-im:chrome`. `None` before the
    /// first focus.
    client: Option<String>,
    /// Charset for text sent to the application.
    charset: Charset,
    /// Encoded text the engine believes sits right before the cursor in the
    /// application (the current word, or the macro/restore replacement).
    pub(crate) tail: String,
    /// The word screen text right before the last terminator key: erasing
    /// that terminator with Backspace brings the word back live for editing,
    /// as Flow does with its tracked region. It survives the keys of a word
    /// typed after the terminator and erased again; a literal outside a word
    /// or a reset drops it.
    reopen_word: Option<String>,
    /// The reopen word was a raw-restored screen whose retrack failed
    /// (`uwuw`): each later Backspace removes one of its characters, and the
    /// press that leaves a retrackable screen re-arms the word.
    reopen_restored: bool,
    /// The reopen word is raw screen text whose legacy decoding would map it
    /// to another letter (VIQR raw `dd` against encoded `đ`), so retrack it
    /// without decoding.
    reopen_plain: bool,
    /// The reopened word was a raw-restored screen, so inline Backspace keeps
    /// the shortened screen raw instead of recomposing it (`use`, not `úe`).
    reopen_raw_screen: bool,
    /// A reopened word is being erased by Backspace; once its composition is
    /// gone, the next Backspace may bring the word before its terminator back.
    reopen_erasing: bool,
    /// Screen characters typed after that terminator that are not part of a
    /// live word: a Backspace erases them before the terminator itself.
    reopen_literals: u32,
    /// The Unicode word Flow last landed with its terminator: a legacy
    /// encoding can lose a letter's case (`Ò` and `ò` share a TCVN3 byte), so
    /// reopening the word uses this instead of decoding the screen back.
    flow_unicode_word: Option<String>,
    /// Screen word landed by the last `on_finish_inner` call, read by the
    /// terminator key path to arm `reopen_word`.
    landed_after_finish: Option<String>,
    /// That landed word is raw screen text whose legacy decoding would map it
    /// to another letter.
    landed_plain: bool,
    /// That landed word was the restored raw keys on screen.
    landed_raw_screen: bool,
    /// Flow's tracked tail is raw screen text whose legacy decoding would map
    /// it to another letter (VIQR raw `dd` against encoded `đ`).
    tail_plain: bool,
    /// Last `SetSurroundingText(text, cursor_pos)` from the client.
    surrounding: Option<(String, u32)>,
    /// The last repair delete sent, to recognize clients that swallow it.
    repair_delete: Option<(i32, u32)>,
    /// Last emitted character, for `--`, double space and auto-capitalization.
    last_char: Option<char>,
    /// True while the next word starts a sentence (after `.`, `!`, `?`,
    /// Enter — spaces in between keep the flag).
    capitalize_next: bool,
    /// True while the character before the last space ends a sentence (`.`,
    /// `!`, `?`): the double space rule does not add a second period there.
    /// Separate from `capitalize_next` so Enter starts a sentence for
    /// capitalization without changing the double space rule.
    sentence_end: bool,
    /// The word that just started begins a sentence. The uinput modes only
    /// see the finished word, so the decision is taken at the first key.
    cap_word: bool,
    /// Set once the client has been proven to drop DeleteSurroundingText:
    /// the server then injects real Backspace keys instead of the signal.
    delete_dropped: bool,
    /// Whether the last report described the word we committed (or the
    /// shorter one we typed on the way to it). Chrome reports only its
    /// tab-search box while the Docs canvas holds the text, so a report
    /// existing is not proof that a delete reaches what we wrote.
    report_tracks_tail: bool,
    /// Verdicts from earlier focus sessions, keyed by client and app name, so
    /// walking back into an app that swallows rewrite deletes does not pay for
    /// the wrong first word again. Cleared by a client reset: that is the
    /// click signal, and nothing else can tell us the app changed.
    delete_verdicts: std::collections::HashMap<String, bool>,
    /// Delivery proof for the last rewrite delete: `(expected prefix length
    /// when the delete lands, expected when it is swallowed)`. The next ST
    /// report settles it — a report matching the swallowed shape proves the
    /// client drops rewrite deletes, and (without uinput) the following
    /// words leave delete-based rewriting. Skipped for pure deletions,
    /// where a stale report is indistinguishable from a swallowed one.
    awaiting_delete_proof: Option<DeleteProof>,
    /// How many reports have shown the swallowed shape for the pending
    /// proof. One is not enough: GTK reports the intermediate state (the
    /// commit landed, the delete still pending) and the next report carries
    /// the real text, so a single report made the engine declare a healthy
    /// client delete-dropped — and the cached verdict then stopped every
    /// protocol delete until the process restarted (`tungf` for every word).
    delete_proof_seen: u8,
    /// Whether /dev/uinput is usable — deletions for clients without
    /// surrounding-text data go through key injection instead.
    uinput_available: bool,
    /// True from the moment the resolution walk downgrades a Flow request
    /// to ForwardBackspace for lack of an injection backend. Every
    /// `effective_mode` run clears it first and re-sets it on a Flow
    /// downgrade, so it always describes the last resolution; the paced
    /// backend re-request reads it.
    flow_needs_backend: bool,
    /// One-time gate for the Flow fallback log line: once per session,
    /// not per resolution.
    flow_fallback_logged: bool,
    surround_fallback_logged: bool,
    /// The selected injection backend is routed by the compositor itself
    /// (Libei / wlr virtual keyboard), so the relay ban on injection does
    /// not apply to it — see `deletes_allowed`.
    injection_relay_safe: bool,
    /// Set by the server from the held transport: it types a rewrite's word
    /// itself (the wlroots virtual keyboard), so the word and the deletes it
    /// serves travel one channel and need no wait between them.
    transport_types_text: bool,
    /// Backspace keys injected through uinput that will echo back as
    /// ProcessKeyEvent; those must be forwarded untouched.
    pending_injected: u32,
    /// Commits that must wait until their injected Backspaces have been
    /// forwarded to the client: `(flush_after_echoes, text)`. The injected
    /// keys travel through the compositor while a CommitText signal goes
    /// straight over D-Bus — without deferral the commit outruns the
    /// backspace and the echo then deletes the freshly committed word
    /// (seen as "the accent flashes and reverts").
    deferred: Vec<(u32, String)>,
    /// How many injected-backspace echoes have been forwarded so far; drives
    /// `deferred` flush thresholds.
    echoes_forwarded: u32,
    /// When the last batch of injections happened — echoes that have not
    /// come back within the stale window are treated as lost.
    last_inject: Option<Instant>,
    /// Commits parked until a wall-clock deadline. On a mutter relay the
    /// commit channel reaches the client a beat ahead of the key events,
    /// so a rewrite commit must be emitted past the last delete of its
    /// batch even though every echo has already been forwarded; the
    /// server parks them here and the main-loop tick emits them.
    pub(crate) timed_commits: Vec<(Instant, String)>,
    /// The per-key display's single in-flight batch: the parked commit
    /// whose text each new key REPLACES (coalescing). Kept apart from
    /// `timed_commits` so a macro/emoji park from another producer can
    /// never be clobbered by a per-key replace. `None` = no batch in
    /// flight; the next key starts one.
    pub(crate) per_key_park: Option<(Instant, String)>,
    /// Evidence about the parked batch, read only while one is parked and
    /// reset when the next batch parks (the base it is read against is
    /// `in_flight_landed`): whether a report arrived since the batch went
    /// out, whether one still showed that base (the deletes never applied
    /// there), and whether the stale pass ruled the batch's echoes lost.
    park_reported: bool,
    park_lost: bool,
    park_echo_lost: bool,
    /// What the screen tail should be once the parked batch's injected
    /// Backspaces have landed. `Some` while the batch carries deletes; a
    /// report ending with it confirms the deletes applied and lets the
    /// commit go out before the echo-apply grace expires.
    pub(crate) park_after_delete: Option<String>,
    /// A report already showed the parked batch's deletes applied.
    pub(crate) park_applied: bool,
    /// The fallback wait after the parked batch's last injected echo; the
    /// commit must not go out before this unless `park_applied` is set.
    pub(crate) park_grace_until: Option<Instant>,
    /// When the last injected-backspace echo was forwarded. Drives the
    /// server's guard for commits emitted outside a tick.
    last_echo_at: Option<Instant>,
    /// The parked correction above came from a Backspace that took a tone key
    /// back, so a second press is one more character off that word (the
    /// undone-mark correction is not: there a repeat means deleting).
    fix_from_tone_key: bool,
    /// The pending Flow correction came from the ToneFirst/UnikeyWalk branch
    /// that only removed the tone while the user's Backspace shrank the
    /// screen, so a second fast press steps back from the corrected word.
    fix_from_tone_model: bool,
    /// The parked batch above carries a finished word, so the text parked
    /// next belongs to a later word (`chao,` then a space). A word end
    /// rewrites the whole parked region instead of only its own word.
    park_spans_word: bool,
    /// The last per-key batch handed to the application, with the moment it
    /// went out. A report written before it landed must not shrink the base:
    /// the batch is already on its way (both channels keep their order), so
    /// counting from the shorter screen re-sends text the client will get
    /// twice — the owner's `hiêên`. Expires with `IN_FLIGHT_MAX_MS`.
    pub(crate) in_flight_batch: Option<(Instant, String)>,
    /// What the application certainly holds while that batch is in flight:
    /// the tail minus the pending insert, as `per_key_coalesce` computed it
    /// when the batch armed (the screen state before the batch's deletes
    /// land). Read by the server's focus-bounce stash; meaningful only while
    /// `per_key_park` is `Some` (the getter gates on it).
    in_flight_landed: String,
    // --- settings, mirrors of the config file ---
    app_rules: Vec<AppRule>,
    auto_restore: bool,
    /// Which rare onsets count as Vietnamese: z and p, f, j and w, or none.
    extended_onsets: ExtendedOnsetsConfig,
    /// `flow_atomic_rewrite`: Flow rewrites with the protocol
    /// delete in one dispatch (see `atomic_rewrite_to`).
    flow_atomic_rewrite: bool,
    /// `reopen_last_committed`: reopen landed words from bamboo-core's
    /// stashed transformations for every method and mode.
    reopen_last_committed: bool,
    /// Experimental `flow_report_wait`: Flow waits for the client's report
    /// to confirm the injected deletes landed, with the echo grace as the
    /// fallback; off restores the immediate commit.
    flow_report_wait: bool,
    /// Experimental `forward_report_delete`: ForwardBackspace takes the
    /// protocol delete when the report describes our own word.
    forward_report_delete: bool,
    em_dash: bool,
    auto_capitalize: bool,
    double_space_period: bool,
    macro_enabled: bool,
    /// A Backspace edited the current word: the word-end macro expansion is
    /// skipped until this word ends (unless the timing previews after it).
    macro_blocked: bool,
    macro_timing: crate::config::MacroTimingConfig,
    capitalize_macro: bool,
    macro_in_off_mode: bool,
    macro_expand_valid_words: bool,
    time_format: String,
    date_format: String,
    pub(crate) macros: Macros,
    /// The immediate shorthand expansion the next Backspace may take back.
    pub(super) macro_revert: Option<MacroRevert>,
    /// An expansion shown on its last key in an inline mode, kept as a
    /// preview: the next ordinary key takes it back to the raw keys and
    /// continues the word (as Preedit does), while a word end lands it.
    inline_macro_preview: Option<(String, String)>,
    /// A shorthand revert waiting for the user's Backspace to go up: its
    /// deletes are injected Backspace presses, which the input stack drops
    /// while the same key is still held down.
    pub(crate) deferred_macro_revert: Option<(Instant, MacroRevert)>,
    /// An inline Backspace rewrite (a mark coming back on a key-delete-only
    /// client such as Google Docs) held until the Backspace goes up, for the
    /// same reason: its deletes are injected presses.
    deferred_inline_backspace: Option<(Instant, Vec<Action>)>,
    /// mtimes of the auxiliary files behind the fields above: apply_config
    /// runs on every focus change, so each file is reloaded only when it
    /// changed on disk.
    macros_mtime: Option<SystemTime>,
    /// Preedit shown without the underline attribute.
    hide_underline: bool,
    /// Opt-in: protocol deletes to direct clients that advertise
    /// surrounding-text support without ever reporting their text.
    x11_delete_without_report: bool,
    /// Opt-in: keep Preedit for XIM clients, whose server draws the preedit.
    preedit_for_xim: bool,
    /// Experimental: navigation-key behavior while a preedit commit is
    /// pending (the server reads this per keystroke).
    nav_key_while_preedit: NavKeyWhilePreedit,
    /// `retone_committed`: a tone key repairs the committed word
    /// at the caret (see `retone`). Off by default, under the experimental
    /// gate.
    retone: crate::config::RetoneMode,
    /// The caret move waiting for a tone key: when it happened. Only written
    /// while the feature is on.
    retone_armed_at: Option<Instant>,
    /// The arm came from a click. A click's report still carries the caret
    /// from before the click (measured live), so the two pre-checks that read
    /// it mean nothing there: only the report after the key decides.
    retone_armed_click: bool,
    /// A tone key typed at the end of a committed word, out with the
    /// application as plain text until its report proves where it landed (see
    /// `retone`). Rewriting from a believed caret instead removed the wrong
    /// characters (measured live).
    pending_retone: Option<PendingRetone>,
    /// Uinput pacing (ms): text/commit step, Backspace gap, post-rewrite idle.
    backspace_interval_ms: u64,
    post_delay_ms: u64,
    /// The two parked-commit graces (ms): the general one and the shorter
    /// one for a client that deletes with real keys every time.
    echo_apply_grace_ms: u64,
    key_delete_grace_ms: u64,
    /// Send the repeat of a held Backspace instead of leaving it to the
    /// session's pass-through.
    forward_repeat_delete: bool,
    /// Focus-bounce window and marker pause (ms).
    focus_bounce_ms: u64,
    marker_wait_ms: u64,
    /// Custom lost-echo stale window (ms); the built-in default applies
    /// while the switch is off. Too small risks flushing the deferred
    /// commit over late echoes (lost characters); too large makes every
    /// word appear late in apps that never route injected keys back.
    echo_stale_ms: u64,
    /// Longest measured echo round trip since startup; the stale window adds
    /// `ECHO_STALE_MARGIN_MS` on top so a slow machine raises it by itself.
    echo_roundtrip_ms: Option<u64>,
    /// Commit a paused preedit word after `idle_commit_ms` of no keys (0 = off).
    idle_commit_ms: u64,
    /// How long the per-key batch stays parked before it lands. Plain
    /// config: the delay row stands alone in the Tuning tab, outside the
    /// experimental gate.
    flow_per_key_delay_ms: u64,
    /// How long the Backspace correction waits before rewriting the screen
    /// (ms); 0 means the first main-loop wake. Plain config: the delay row
    /// stands alone in the Tuning tab, outside the experimental gate.
    flow_backspace_restore_delay_ms: u64,
    /// The landed screen region before the current per-key word (`chào `
    /// while a stray `f` sits after it). The Backspace restore uses it to
    /// give a finished word back to the composition when the stray key is
    /// erased. Filled at every per-key word start, and only consulted by
    /// the Backspace path.
    landed_region: String,
    /// Whether the last character of `landed_region` closed a word (`1` in
    /// `ma1`): digits end the word without being terminator characters, so
    /// the Backspace that erases one has to know from this flag.
    landed_region_ends_word: bool,
    /// The `. ` in `landed_region` came from the Flow double-space rewrite,
    /// not from a typed period and space: erasing the word after it returns
    /// the caret to that space so another space triggers the same rule.
    landed_double_space: bool,
    /// Whether the current per-key region has produced no composition change
    /// yet — a lone key over a finished word (`f`) is litter, not a word, so
    /// erasing it may restore the region behind it. A real word clears this
    /// on its first composing key.
    region_plain: bool,
    /// Screen correction waiting for the user's Backspace to land: the text
    /// the tracked region must read, once the main loop wakes. See
    /// `DEFERRED_FIX_MS` for why it cannot be emitted with the key.
    pub(crate) deferred_fix: Option<(Instant, String)>,
    /// The user's Backspace is physically down. Injected Backspaces sent while
    /// it is (the deferred fix included) never reach the application, so the
    /// fix waits for the release — the server reports it.
    backspace_down: bool,
    /// Flow injected deletes produced while Backspace is still down: the
    /// input stack drops injected Backspaces until the key is up, so they
    /// wait for the tick after the release (or the deferred timeout when the
    /// release never arrives). The parked commit waits behind them.
    held_inject_actions: Vec<Action>,
    held_inject_at: Option<Instant>,
    /// Raw-key count at the moment a key undid a mark. The restore only fires
    /// while nothing has been typed or deleted since: `undo_in_word` stays set
    /// for the whole word (the wrapper's poison guard), so without this every
    /// later Backspace looked like an undone-mark erase — measured live, it
    /// re-marked the word while the user was deleting it.
    undo_key_at: Option<usize>,
    /// The last character in `tail` is the key that finished the word (a
    /// digit, for the presets that end a word on one). The Backspace that
    /// erases it deletes a character; it is not an edit of the word under it.
    tail_ends_word: bool,
    /// The literal text `tail` held when the current word started (`[` for a
    /// bracket kept literal before the word): the legacy-charset rewrite
    /// replaces only the word after it.
    tail_prefix: String,
    /// How Backspace treats a tone-marked word; pushed into the wrapper per
    /// keystroke because the uinput modes force the unikey undo.
    backspace_tone: BackspaceToneConfig,
    /// Whether that rule also decides what a tone key typed last does, or the
    /// key comes back first (`backspace_tone_follow_style`).
    backspace_tone_follow_style: bool,
    /// When the last key reached the engine — the idle-commit clock. Only
    /// stamped while the feature is on, so the off path costs nothing.
    last_key_at: Option<Instant>,
    /// The word an idle commit just committed: `(raw keys, encoded word,
    /// reopened)`. The next word character re-enters the composition
    /// (un-commit with a protocol delete, replay the raw keys) so the word
    /// continues as if the pause never happened. `reopened` marks a word a
    /// Backspace brought back, which also re-enters on a terminator. Cleared
    /// by any terminator, backspace, focus loss or state reset.
    idle_committed: Option<(String, String, bool)>,
    /// Display mode locked for the word being typed. The daemon flips
    /// capabilities 1ms apart around focus changes and not at all on quick
    /// refocus; re-resolving the mode mid-word flips preedit↔non-preedit
    /// under the user's hands (duplicated or invisible text). Locked at the
    /// first key of a word, released when the word ends.
    word_mode: Option<Mode>,
    /// The rewrite route this word started on (`flow_atomic_rewrite`): a word
    /// never switches between the protocol delete and the per-key route, which
    /// is how `các cậu` came out `cauậu` when Chrome's report flapped.
    atomic_word: Option<bool>,
    /// The word being typed follows a URL/email/path character: keep it raw
    /// until the next terminator (URL/email/path bypass).
    url_word: bool,
    /// The bypass was opened by real URL evidence (`://` or `www.`) — the
    /// whole address stays raw until a sentence boundary (see
    /// `URL_SPAN_KEEP`). False is the per-word bypass after `/ @ . _`.
    url_span: bool,
    /// The word that just ended was scheme-like and its terminator was `:`:
    /// the next `/` completes `://` and opens the URL span.
    scheme_pending: bool,
    /// The word that just ended was `www` and its terminator was `.`: the
    /// next word character opens the URL span.
    www_pending: bool,
    /// Keep words raw after URL/email/path characters (`bypass_url`).
    bypass_url: bool,
    /// Emoji shortcodes on: a word after `:` composes like any word and a
    /// closing `:` rewrites `:name:` to the emoji (see `emoji_close_rewrite`).
    emoji_enabled: bool,
    /// The word being typed is an emoji shortcode candidate (`:name:`). The
    /// word composes like any word; the flag only matters at its end — the
    /// closing ':' looks the raw keys up and rewrites the shown text to the
    /// emoji, any other end (or erasing the word) just drops the flag.
    emoji_word: bool,
    /// The user's emoji table, reloaded by mtime like the macros.
    emojis: UserEmoji,
    emoji_mtime: Option<SystemTime>,
    /// Tail char count when the current raw-forward word armed — the
    /// `url_word`/`emoji_word` span is everything pushed after it. A
    /// Backspace that erases the span releases the bypass (terminators were
    /// the only release before, so deleting a mis-typed word after `:` left
    /// typing raw until space/enter). The per-key tail spans whole words
    /// (`x:abc`), so an empty tail is not the signal — the arm point is.
    raw_word_start: usize,
    /// The app appended suggestion text after the caret mid-word (Chrome's
    /// inline autocomplete). Its rewrite delete is dropped and repairs crash
    /// mutter, so show the following words as preedit — no delete needed.
    suggestions: bool,
    /// The last report was a selection starting where our text ends and running
    /// to the end of the line: the browser's own completion. One Backspace then
    /// spends itself on it, so the raw style needs one more than its own
    /// characters. Every caret-only report clears it — text after the caret is
    /// ordinary mid-line editing, and reading it as a completion ate letters
    /// (`ngoai` → `ngại`, `push` → `pusú`).
    completion_selection: bool,
    /// Cached `client_rule_mode` result keyed on the name pair that produced
    /// it. Resolution lowercases the pattern and the target and the key path
    /// asks for the mode more than once per keystroke; the cache turns that
    /// into two string compares. The key covers `app_name`/`client` changes
    /// by itself; `apply_config` clears it because the rules changed.
    rule_cache: Option<RuleCache>,
    /// Per-app timing overrides from the config, keyed by rule pattern.
    app_tuning: crate::app_tuning::AppTuning,
    /// The focused app's overrides; refreshed whenever `rule_cache` is.
    rule_tuning: Tuning,
    /// The global config as last applied: a rule's overrides are laid over
    /// this, never over a previous rule's values.
    base_config: crate::config::Config,
    /// The rule whose overrides are in force, so a focus change only redoes
    /// the work when the rule really changed (never in the key path).
    rule_overrides: Option<String>,
    /// True once a config has been applied: without one there is nothing to
    /// lay an override over, and `Engine::new` alone must stay untouched.
    base_ready: bool,
    /// Experimental: the extra wait learnt from late echo round trips, one
    /// learner per rule pattern (empty key: apps no rule covers), so a slow
    /// app cannot quietly slow every other one down.
    adaptive: std::collections::BTreeMap<String, adaptive::AdaptiveWait>,
    /// The pattern the focused app matches — the key into `adaptive`.
    adaptive_key: String,
    adaptive_enabled: bool,
    /// First injection of the current burst and how many keys it holds: the
    /// round trip is measured from the burst's start, and a single-key burst
    /// is too noisy to learn from.
    burst_start: Option<Instant>,
    burst_count: u32,
    /// Suggestion strip (`suggest_words`): a candidate list is
    /// currently on the client's screen. Gates the hide-on-word-end paths
    /// and makes the accept path a no-op once the strip is gone.
    suggest_open: bool,
    /// A pick asked for with Alt held, waiting for Alt's release: only then
    /// may its injected Backspaces go out (see `ask_pick`).
    pending_pick: Option<usize>,
    /// The character this key carries, for the strip's landed-word gate; and
    /// whether that key was the single space that just ended a word.
    strip_key: Option<char>,
    strip_landing: bool,
    /// The strip's display choice: the word-in-flight shows only in the
    /// floating box (default), in both places (mirror), or only inline
    /// beside the table.
    /// The word the last inline word end or accepted candidate committed —
    /// the context the strip's next round keys on (phase 2). Cleared with
    /// the rest of the word state on focus loss / reset.
    last_committed_word: Option<String>,
    /// The word before `last_committed_word` — the pair (this, last) is the
    /// trigram context the state-B scorer keys on. Shifts with every new
    /// context word, clears alongside it.
    prev_committed_word: Option<String>,
    /// The `suggest_words` switch, mirrored like the other settings — the
    /// one strip switch: the model's compounds, single words and next-word
    /// lists all serve under it.
    suggest_words: bool,
    /// Which languages the strip may offer (`suggest_language`), mirrored like
    /// the switch above; `both` is the shipped behaviour.
    suggest_language: crate::config::SuggestLanguageConfig,
    /// The `dodge_inline_autocomplete` switch: a shipped setting, not one of
    /// the experimental features.
    dodge_inline_autocomplete: bool,
    /// Which address-bar fix runs under that switch (see `AutocompleteFix`).
    autocomplete_fix: AutocompleteFix,
    /// Pick learning, baked with `suggest_words` — picks land in the
    /// config dir's TSV files and buy an in-band bonus only while that is
    /// on.
    suggest_learn: bool,
    /// The pick files' home: the config dir, set at every config apply;
    /// tests point it at a tempdir so behavioral data never touches the
    /// owner's files.
    learn_dir: std::path::PathBuf,
    /// Pick-driven personalization state: `Some` while `suggest_learn` is
    /// baked on (recording + in-band bonus), `None` writes nothing.
    picks: Option<crate::learn::UserPicks>,
    /// The focused field's content purpose is PASSWORD/PIN — the strip
    /// never opens and nothing is learned there. Set by the server's
    /// ContentType handler, cleared on focus loss.
    password_quiet: bool,
    /// The prediction model opened at the last config apply: its compounds
    /// serve the state-A list and its n-grams the state-B surface; `None`
    /// (no model file) keeps the strip legacy-only. The Arc shares the
    /// process-wide cached parse (predict.rs) — tests construct hundreds of
    /// engines, and config reloads re-apply, so a fresh open per apply would
    /// rescan and resort the whole vocabulary every time.
    pub(crate) model: Option<std::sync::Arc<crate::predict::PredictModel>>,
}

/// `IBUS_CAP_PREEDIT_TEXT` and `IBUS_CAP_SURROUNDING_TEXT` from ibustypes.h.
/// A strip candidate as `(surface, pair, unigram)`: how often the model saw
/// it right after the word just committed, then how common it is on its own.
type Rated = (String, u32, u32);

pub(crate) const CAP_PREEDIT_TEXT: u32 = 1 << 0;

/// `GtkInputPurpose`/`IBusInputPurpose` values delivered through the
/// engine's ContentType property — PASSWORD and PIN close the strip and
/// the learning files; TERMINAL (10) keeps ordinary typing.
pub const PURPOSE_PASSWORD: u32 = 8;
pub const PURPOSE_PIN: u32 = 9;
pub(crate) const CAP_SURROUNDING_TEXT: u32 = 1 << 5;

/// Safety net for clients that are neither covered by an `AppRule` nor by the
/// config file but drop `DeleteSurroundingText`. Chromium's
/// `ui/gtk/input_method_context_impl_gtk.cc` connects only `commit` and
/// `preedit-*`, so a `DeleteSurroundingText` sent there is dropped and the
/// next commit appends: `tieengs` comes out as `tieêngs`. Electron inherits
/// the same code.
const FALLBACK_NO_DELETE_SURROUNDING: &[&str] = &[
    "chrome", "chromium", "electron", "code", "brave", "msedge", "vivaldi", "slack", "discord",
];

/// While a URL span is open (armed by a `://` scheme or `www.`), these word
/// terminators belong to the address and keep it raw; any other terminator
/// (space, Enter, `, ; ! " '` …) ends the span and typing composes again.
/// Only real URL evidence opens the span — no built-in character starts a
/// bypass by itself, so punctuation in prose never blocks marks.
const URL_SPAN_KEEP: &[char] = &[
    '/', ':', '@', '.', '_', '~', '=', '#', '&', '%', '?', '-', '+',
];

/// RFC 3986 scheme shape: an ASCII letter, then letters, digits, `+`, `-`
/// or `.`. Every scheme passes so custom app links (`spotify://`,
/// `zoommtg://`) open the span too; in prose a colon is followed by a
/// space, not by `//`.
fn is_scheme_like(s: &str) -> bool {
    let mut chars = s.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

/// A raw word the prediction model knows as English: Backspace deletes one
/// character of it like an editor, it is not a Vietnamese word a stray key
/// hurt and should put back.
pub(crate) fn is_english_word(
    model: &Option<std::sync::Arc<crate::predict::PredictModel>>,
    word: &str,
) -> bool {
    let Some(model) = model else {
        return false;
    };
    let lower = word.to_ascii_lowercase();
    model
        .id_of(&lower)
        .is_some_and(|id| model.flags(id) & crate::predict::FLAG_EN_WORD != 0)
}

impl Engine {
    /// How long injected-key echoes may be missing before they count as
    /// lost and deferred commits flush anyway (ibus-bamboo's pacing
    /// ballpark). One shared value: the key handlers and the main-loop
    /// tick must agree or a lost echo holds the commit for different
    /// lengths of time — both read it through `echo_stale()`.
    pub const DEFAULT_ECHO_STALE_MS: u64 = 5;
    pub const ECHO_STALE_MARGIN_MS: u64 = 5;

    /// Floor for the two parked graces. A commit emitted in the same breath
    /// as its deletes overtakes them on a mutter relay (`titiến`), so a
    /// config value of 0 is not honoured.
    pub const MIN_PARK_MS: u64 = 5;
    /// The highest a single wait may reach through adaptive learning. Past
    /// this the number is the user's own choice and lag must not add to it.
    pub const ADAPTIVE_TOTAL_MAX_MS: u64 = 200;

    /// This context's parked-commit grace: the Docs-class grace for a client
    /// whose report never described our word (every mark key pays it), the
    /// general one everywhere else.
    pub fn echo_apply_grace_ms(&self) -> u64 {
        let global = if self.key_delete_only() {
            self.key_delete_grace_ms
        } else {
            self.echo_apply_grace_ms
        };
        let app = if self.key_delete_only() {
            self.rule_tuning.key_delete_grace_ms
        } else {
            self.rule_tuning.echo_apply_grace_ms
        };
        let base = app.unwrap_or(global).max(Self::MIN_PARK_MS);
        base + self.extra_wait_ms(base)
    }

    /// How long a focus-out in the middle of a burst is held back.
    pub fn focus_bounce_ms(&self) -> u64 {
        self.rule_tuning
            .focus_bounce_ms
            .unwrap_or(self.focus_bounce_ms)
    }

    /// Pause between the trial `.` marker and the Backspaces behind it.
    pub fn marker_wait_ms(&self) -> u64 {
        self.rule_tuning
            .marker_wait_ms
            .unwrap_or(self.marker_wait_ms)
    }

    /// How long the Flow Backspace correction waits before rewriting the
    /// screen after the application applied the user's own Backspace.
    /// Backspaces the engine injects while that key is still being handled
    /// never reach the application (measured: 3 injected presses, no echo,
    /// only the commit landed), so the rewrite must wait until the physical
    /// key is long gone.
    pub const DEFERRED_FIX_MS: u64 = 150;
    /// How long a report that shows less of our word than we believe may
    /// still be a report written before our own flush landed. The echo window
    /// above covers the transport; this one covers the *client*, which in
    /// Firefox's Facebook editor applied a commit 400 ms late and then
    /// reported the pre-flush text. Past the echo window that stale report
    /// became the rewrite's base — it matched only the word's last letter, so
    /// the base was `c` and the insert `ác `, and the tail the screen already
    /// held was typed a second time (the owner's `Xinn chào cácác`).
    const REPORT_TRAILS_FLUSH_MS: u128 = 3_000;
    /// How long a flushed batch is still assumed to be on its way.
    const IN_FLIGHT_MS: u128 = 250;

    pub fn new(method: Method, mode: Mode) -> Self {
        let mut engine = Self {
            wrapper: BambooWrapper::new(method, bamboo_core::Config::default()),
            mode,
            caps: 0,
            preedit_visible: false,
            word_keys_on_screen: false,
            preedit_shows_keys: false,
            prev_screen: String::new(),
            prev_screen_valid: false,
            last_was_key: false,
            client: None,
            charset: Charset::Unicode,
            tail: String::new(),
            reopen_word: None,
            reopen_restored: false,
            reopen_plain: false,
            reopen_raw_screen: false,
            reopen_erasing: false,
            reopen_literals: 0,
            flow_unicode_word: None,
            landed_after_finish: None,
            landed_plain: false,
            landed_raw_screen: false,
            tail_plain: false,
            surrounding: None,
            repair_delete: None,
            last_char: None,
            app_name: None,
            shell_ui_focused: false,
            extension_answered: false,
            app_rules: Vec::new(),
            auto_restore: true,
            extended_onsets: ExtendedOnsetsConfig::Off,
            flow_atomic_rewrite: true,
            reopen_last_committed: true,
            flow_report_wait: false,
            forward_report_delete: false,
            em_dash: false,
            auto_capitalize: false,
            double_space_period: false,
            macro_enabled: true,
            macro_blocked: false,
            capitalize_macro: true,
            macro_in_off_mode: false,
            macro_expand_valid_words: false,
            macro_timing: crate::config::MacroTimingConfig::Preview,
            time_format: "%H:%M".into(),
            date_format: "%d/%m/%Y".into(),
            macros: Macros::load(),
            macro_revert: None,
            inline_macro_preview: None,
            deferred_macro_revert: None,
            deferred_inline_backspace: None,
            macros_mtime: None,
            hide_underline: false,
            x11_delete_without_report: false,
            preedit_for_xim: false,
            nav_key_while_preedit: NavKeyWhilePreedit::default(),
            retone: crate::config::RetoneMode::Off,
            retone_armed_at: None,
            retone_armed_click: false,
            pending_retone: None,
            delete_dropped: false,
            report_tracks_tail: false,
            delete_verdicts: std::collections::HashMap::new(),
            awaiting_delete_proof: None,
            delete_proof_seen: 0,
            uinput_available: false,
            flow_needs_backend: false,
            flow_fallback_logged: false,
            surround_fallback_logged: false,
            injection_relay_safe: false,
            transport_types_text: false,
            pending_injected: 0,
            deferred: Vec::new(),
            echoes_forwarded: 0,
            last_inject: None,
            timed_commits: Vec::new(),
            per_key_park: None,
            park_reported: false,
            park_lost: false,
            park_echo_lost: false,
            park_after_delete: None,
            park_applied: false,
            park_grace_until: None,
            last_echo_at: None,
            fix_from_tone_key: false,
            fix_from_tone_model: false,
            park_spans_word: false,
            in_flight_batch: None,
            in_flight_landed: String::new(),
            word_mode: None,
            atomic_word: None,
            url_word: false,
            url_span: false,
            scheme_pending: false,
            www_pending: false,
            bypass_url: true,
            emoji_enabled: false,
            emoji_word: false,
            raw_word_start: 0,
            emojis: UserEmoji::load(),
            emoji_mtime: None,
            suggestions: false,
            completion_selection: false,
            rule_cache: None,
            app_tuning: Default::default(),
            rule_tuning: Tuning::default(),
            base_config: crate::config::Config::default(),
            rule_overrides: None,
            base_ready: false,
            adaptive: Default::default(),
            adaptive_key: String::new(),
            adaptive_enabled: false,
            burst_start: None,
            burst_count: 0,
            capitalize_next: false,
            sentence_end: false,
            cap_word: false,
            backspace_interval_ms: 1,
            post_delay_ms: 1,
            echo_apply_grace_ms: 20,
            key_delete_grace_ms: 10,
            focus_bounce_ms: 100,
            forward_repeat_delete: true,
            marker_wait_ms: 5,
            echo_stale_ms: crate::config::Config::default().echo_stale_ms,
            echo_roundtrip_ms: None,
            idle_commit_ms: 0,
            flow_per_key_delay_ms: crate::config::Config::default().flow_per_key_delay_ms,
            flow_backspace_restore_delay_ms: crate::config::Config::default()
                .flow_backspace_restore_delay_ms,
            landed_region: String::new(),
            landed_region_ends_word: false,
            landed_double_space: false,
            region_plain: false,
            deferred_fix: None,
            backspace_down: false,
            held_inject_actions: Vec::new(),
            held_inject_at: None,
            undo_key_at: None,
            tail_ends_word: false,
            tail_prefix: String::new(),
            backspace_tone: BackspaceToneConfig::ToneFirst,
            backspace_tone_follow_style: true,
            last_key_at: None,
            idle_committed: None,
            suggest_open: false,
            pending_pick: None,
            strip_key: None,
            strip_landing: false,
            suggest_learn: false,
            last_committed_word: None,
            prev_committed_word: None,
            suggest_words: false,
            suggest_language: crate::config::SuggestLanguageConfig::Both,
            dodge_inline_autocomplete: true,
            autocomplete_fix: AutocompleteFix::Raw,
            learn_dir: std::path::PathBuf::new(),
            picks: None,
            password_quiet: false,
            model: None,
        };
        engine.apply_config(&Config::default());
        // apply_config applies the config's method/mode; the caller wins here.
        engine.wrapper.set_method(method);
        engine.mode = mode;
        engine
    }

    /// Apply the on-disk config: input method, tone style, free marking,
    /// display features, macros and per-app rules. Returns the
    /// actions needed to keep a visible composition alive: the rebuild and
    /// mode switch below swap the bamboo engine underneath it, so a pending
    /// word must be committed first or it silently disappears (config
    /// hot-reload or a menu change mid-word).
    pub fn apply_config(&mut self, config: &Config) -> Vec<Action> {
        let mut actions = Vec::new();
        let pending = self.wrapper.output().to_string();
        if self.preedit_commit_pending() {
            // Word-end path: a macro expands and an invalid word is restored,
            // exactly as on a terminator. No key is forwarded here.
            let keys = crate::bamboo_wrapper::WordKeys {
                raw: self.wrapper.raw().to_string(),
                restore: self.wrapper.restore_raw(),
            };
            let valid = self.wrapper.is_valid();
            let valid_prefix = self.wrapper.is_valid_prefix();
            // A shortcode candidate word never word-macro-expands here.
            let candidate = if self.emoji_word {
                CandidateEnd::Word
            } else {
                CandidateEnd::None
            };
            let mut finished = self.on_finish(
                Mode::Preedit,
                pending.clone(),
                keys,
                valid,
                valid_prefix,
                candidate,
            );
            finished.retain(|a| !matches!(a, Action::Forward));
            actions.extend(finished);
            self.wrapper.reset();
            self.tail.clear();
            self.repair_delete = None;
            self.release_word_mode();
            // The in-flight word is gone: a strip left open would offer
            // candidates for text that just committed.
            actions.extend(self.suggest_step());
        }
        let (method, requested) = config.engine_settings();
        let mode = requested;
        let mut rebuilt = self.wrapper.set_config(config.bamboo_config());
        rebuilt |= self.wrapper.set_method(method);
        if rebuilt {
            self.tail.clear();
            self.reopen_word = None;
            self.reopen_restored = false;
            self.reopen_plain = false;
            self.reopen_raw_screen = false;
            self.tail_plain = false;
            self.reopen_erasing = false;
        }
        self.app_rules = config.app_rules.clone();
        self.app_tuning = config.app_tuning.clone();
        self.base_config = config.clone();
        self.rule_overrides = None;
        self.base_ready = true;
        // The cached rule resolution belongs to the previous rule set.
        self.rule_cache = None;
        self.rule_tuning = Tuning::default();
        // The experimental master gate: with it off every experimental
        // feature is forced off here, no matter what its own switch says —
        // the switches and values stay saved for when the gate reopens.
        let experimental = config.experimental_features;
        // One key now: the restore switch the window shows.
        self.auto_restore = config.auto_correct;
        self.extended_onsets = config.extended_onsets;
        self.flow_atomic_rewrite = config.flow_atomic_rewrite;
        self.set_flow_report_wait(experimental && config.flow_report_wait);
        self.forward_report_delete = experimental && config.forward_report_delete;
        self.reopen_last_committed = config.reopen_last_committed;
        self.wrapper
            .set_reopen_committed(self.reopen_last_committed);
        self.em_dash = config.em_dash;
        self.auto_capitalize = config.auto_capitalize;
        self.double_space_period = config.double_space_period;
        self.macro_enabled = config.macro_enabled;
        self.macro_timing = config.macro_timing;
        self.capitalize_macro = config.capitalize_macro;
        self.macro_in_off_mode = config.macro_in_off_mode;
        self.macro_expand_valid_words = config.macro_expand_valid_words;
        self.x11_delete_without_report = config.x11_delete_without_report;
        self.preedit_for_xim = config.preedit_for_xim;
        // The caret choice applies like every config value; a saved
        // `swallow` keeps swallowing.
        self.nav_key_while_preedit =
            NavKeyWhilePreedit::from_config_value(&config.nav_key_while_preedit);
        self.time_format = config.time_format.clone();
        self.date_format = config.date_format.clone();
        // Reload the auxiliary files only when they changed on disk (see the
        // mtime fields above).
        let macros_time = file_time(Macros::path().as_deref());
        if macros_time != self.macros_mtime {
            self.macros = Macros::load();
            self.macros_mtime = macros_time;
        }
        // The model opens once per config apply — a fresh open here is the
        // model's reload path (the file changes only at install) — and feeds
        // the strip's compounds and n-grams; `None` keeps it legacy-only.
        self.model = crate::predict::locate_shared();
        self.wrapper.set_abbreviations(config.abbreviations);
        self.wrapper.set_keep_repeats_raw(config.keep_repeats_raw);
        self.suggest_words = config.suggest_words;
        self.suggest_language = config.suggest_language;
        self.retone = config.retone_committed;
        self.dodge_inline_autocomplete = config.dodge_inline_autocomplete;
        self.autocomplete_fix = config.autocomplete_fix;
        // Learning has no switch of its own: it rides the suggestion switch,
        // so an open strip always personalizes and a closed one touches
        // nothing.
        self.suggest_learn = self.suggest_words;
        self.learn_dir = crate::user_dirs::config_dir()
            .map(|d| d.join("ibus-mangrs"))
            .unwrap_or_default();
        if self.suggest_learn {
            // Keep unflushed picks across a config reload; a fresh switch-on
            // loads the files once.
            let keep = self.picks.take();
            self.picks =
                Some(keep.unwrap_or_else(|| crate::learn::UserPicks::load(&self.learn_dir)));
        } else {
            // Off: picks made while the switch was on still count — flush,
            // then stop recording. Nothing is deleted (the GUI's clear
            // button owns that).
            if let Some(mut picks) = self.picks.take() {
                picks.flush();
            }
        }
        // Display-only choice: it shapes nothing while the strip is off, so
        // it rides without the gate bake-in.
        self.hide_underline = config.hide_underline;
        self.backspace_interval_ms = config.backspace_interval_ms;
        self.post_delay_ms = config.post_delay_ms;
        self.echo_apply_grace_ms = config.echo_apply_grace_ms;
        self.key_delete_grace_ms = config.key_delete_grace_ms;
        self.focus_bounce_ms = config.focus_bounce_ms;
        self.forward_repeat_delete = config.forward_repeat_delete;
        self.marker_wait_ms = config.marker_wait_ms;
        // No experimental gate: the switch sits on "Tùy chỉnh gõ" and reads
        // exactly as it is set.
        self.adaptive_enabled = config.adaptive_wait_enabled;
        if !self.adaptive_enabled {
            self.adaptive.clear();
        }
        self.echo_stale_ms = config.echo_stale_ms;
        self.idle_commit_ms = config.idle_commit_ms;
        // The per-key park delay: plain config, no gate bake-in.
        self.flow_per_key_delay_ms = config.flow_per_key_delay_ms;
        // The Backspace correction's wait: plain config too — the retrack
        // and mark-restore it paces are standard behavior, not experiments.
        self.flow_backspace_restore_delay_ms = config.flow_backspace_restore_delay_ms;
        // The restore state describes one per-key word boundary; a reload can
        // land mid-word, so it starts clean.
        self.landed_region.clear();
        self.landed_region_ends_word = false;
        self.landed_double_space = false;
        self.region_plain = false;
        self.deferred_fix = None;
        self.fix_from_tone_key = false;
        self.fix_from_tone_model = false;
        self.undo_key_at = None;
        self.backspace_tone = config.backspace_tone;
        self.backspace_tone_follow_style = config.backspace_tone_follow_style;
        if self.idle_commit_delay_ms() == 0 {
            self.idle_committed = None;
        }
        self.bypass_url = config.bypass_url;
        self.emoji_enabled = config.emoji_enabled;
        self.emoji_word = false;
        self.url_word = false;
        self.url_span = false;
        self.scheme_pending = false;
        self.www_pending = false;
        self.raw_word_start = 0;
        let emoji_time = file_time(UserEmoji::path().as_deref());
        if emoji_time != self.emoji_mtime {
            self.emojis = UserEmoji::load();
            self.emoji_mtime = emoji_time;
        }
        if debug_log::enabled() {
            debug_log::log(&format!(
                "cfg applied mode={mode:?} exp={} del={} keyonly={} st={} relay={} uinput={} auto_restore={}",
                u8::from(config.experimental_features),
                u8::from(self.deletes_allowed()),
                u8::from(self.key_delete_only()),
                u8::from(self.surrounding_data_ok()),
                u8::from(self.relay_context()),
                u8::from(self.uinput_available),
                u8::from(self.auto_restore),
            ));
        }
        self.set_mode(mode);
        self.set_charset(config.charset.into());
        // Apply the focused app's tuning now: a Reset/click that arrives
        // before the first key must see the per-app retone (and every other
        // override), not the global value until effective_mode runs.
        let _ = self.client_rule_mode();
        // A reload can close the strip's gate (switch off, a mode without a
        // pick transport): a strip left open would accept selections the gate
        // no longer allows.
        if !self.suggest_active() && std::mem::take(&mut self.suggest_open) {
            actions.push(Action::HideCandidates);
        }
        actions
    }

    pub fn set_mode(&mut self, mode: Mode) {
        if mode != self.mode {
            self.wrapper.reset();
            self.tail.clear();
            self.idle_committed = None;
            self.reopen_word = None;
            self.reopen_restored = false;
            self.reopen_plain = false;
            self.reopen_raw_screen = false;
            self.tail_plain = false;
            self.reopen_erasing = false;
            self.mode = mode;
        }
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn set_method(&mut self, method: Method) {
        if self.wrapper.set_method(method) {
            self.tail.clear();
            self.reopen_word = None;
            self.reopen_restored = false;
            self.reopen_plain = false;
            self.reopen_raw_screen = false;
            self.tail_plain = false;
            self.reopen_erasing = false;
        }
    }

    pub fn set_charset(&mut self, charset: Charset) {
        if charset != self.charset {
            self.wrapper.reset();
            self.tail.clear();
            self.idle_committed = None;
            self.reopen_word = None;
            self.reopen_restored = false;
            self.reopen_plain = false;
            self.reopen_raw_screen = false;
            self.tail_plain = false;
            self.reopen_erasing = false;
            self.charset = charset;
        }
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.wrapper.set_enabled(enabled);
    }

    pub fn is_enabled(&self) -> bool {
        self.wrapper.is_enabled()
    }

    pub fn set_capabilities(&mut self, caps: u32) {
        self.caps = caps;
    }

    pub fn has_surrounding_text_cap(&self) -> bool {
        self.caps & CAP_SURROUNDING_TEXT != 0
    }

    /// Whether the preedit string should be sent without the underline.
    pub fn hide_underline(&self) -> bool {
        self.hide_underline
    }

    /// Navigation-key behavior while a preedit commit is pending.
    pub fn nav_key_while_preedit(&self) -> NavKeyWhilePreedit {
        self.nav_key_while_preedit
    }

    /// The text we believe is committed right before the cursor.
    pub fn tail(&self) -> &str {
        &self.tail
    }

    /// The focused application identifier, if known (`gtk4-im:chrome`).
    pub fn client(&self) -> Option<&str> {
        self.client.as_deref()
    }

    /// Uinput pacing, from the config (ms between rewrite steps).
    pub fn backspace_interval_ms(&self) -> u64 {
        self.rule_tuning
            .backspace_interval_ms
            .unwrap_or(self.backspace_interval_ms)
            // Only a hair wider: a visibly slower delete is worse than the
            // characters a longer gap would save.
            + self.extra_wait_ms(
                self.rule_tuning
                    .backspace_interval_ms
                    .unwrap_or(self.backspace_interval_ms),
            )
            .div_ceil(10)
            .min(4)
    }

    pub fn post_delay_ms(&self) -> u64 {
        let base = self.rule_tuning.post_delay_ms.unwrap_or(self.post_delay_ms);
        base + self.extra_wait_ms(base)
    }

    /// The experimental wait learnt from late echo round trips (ms); zero
    /// while the switch is off. It never pushes one wait past `TOTAL_MAX_MS`:
    /// a value already that large is the user's choice, not a machine lag.
    fn extra_wait_ms(&self, base: u64) -> u64 {
        if !self.adaptive_enabled {
            return 0;
        }
        let learnt = self
            .adaptive
            .get(&self.adaptive_key)
            .map(|a| u64::from(a.extra_ms()))
            .unwrap_or(0);
        learnt.min(Self::ADAPTIVE_TOTAL_MAX_MS.saturating_sub(base))
    }

    /// Effective idle-commit pause; zero disables the feature.
    fn idle_commit_delay_ms(&self) -> u64 {
        self.rule_tuning
            .idle_commit_ms
            .unwrap_or(self.idle_commit_ms)
    }

    /// The lost-echo stale window: the custom value when the switch is on,
    /// else the built-in default. The key handlers and the main-loop tick
    /// must read the SAME value or a lost echo holds the commit for
    /// different lengths of time — both go through this getter.
    pub fn echo_stale(&self) -> Duration {
        let base = self.rule_tuning.echo_stale_ms.unwrap_or(self.echo_stale_ms);
        let learned = self
            .echo_roundtrip_ms
            .map(|ms| ms.saturating_add(Self::ECHO_STALE_MARGIN_MS));
        Duration::from_millis(learned.map(|ms| base.max(ms)).unwrap_or(base))
    }

    /// The per-key display's park delay: the user value clamped to a
    /// sane ceiling. Zero is allowed by owner decision — a too-low value
    /// can only reorder text for the user who set it; the two server-side
    /// rewrite parks stay on the built-in constant and are not tunable.
    pub fn per_key_delay(&self) -> Duration {
        Duration::from_millis(
            self.rule_tuning
                .flow_per_key_delay_ms
                .unwrap_or(self.flow_per_key_delay_ms)
                .clamp(0, 500),
        )
    }

    /// The client dropped the protocol delete at least once; the server
    /// should inject real key events for deletions from now on.
    pub fn delete_dropped(&self) -> bool {
        self.drops_deletes()
    }

    /// Record that `n` Backspace keys were injected; their echoes must be
    /// forwarded, not processed. Called once the injection returned.
    pub fn add_injected(&mut self, n: u32) {
        if n > 0 {
            if self.pending_injected == 0 {
                // A fresh burst: the round trip to learn from is this key's,
                // not the last one's — measuring the last key hid the lag.
                self.burst_start = Some(Instant::now());
                self.burst_count = 0;
            }
            if self.flow_report_wait {
                self.last_echo_at = None;
                if self.per_key_park.is_some() {
                    self.park_applied = false;
                    self.park_grace_until = None;
                }
            }
            self.pending_injected += n;
            self.burst_count += n;
            self.last_inject = Some(Instant::now());
            // The injection blocked this thread for its whole pacing, so the
            // per-key batch waits from its last Backspace: counted from the
            // key press, a four-key erase had no wait left and its commit
            // reached the client before the echoes were answered — the
            // compositor forwards a key only after that, so the keys erased
            // the new text instead of the old.
            let due = Instant::now() + self.per_key_delay();
            if let Some((deadline, _)) = &mut self.per_key_park {
                *deadline = (*deadline).max(due);
            }
        }
    }

    /// True when injected backspaces have not echoed back within `max` — they
    /// are considered lost (apps that receive injected keys without routing
    /// them through ibus): the pending-echo counter is dropped or real
    /// Backspaces would be eaten as echoes forever, and any deferred commits
    /// become deliverable. Needs no deferred queue — a bare injection (e.g.
    /// Backspace while composing) leaves the counter stuck just the same.
    /// Idempotent: false when nothing is stale.
    pub fn take_stale_injection(&mut self, max: Duration) -> bool {
        let mut stale = false;
        if self.pending_injected > 0 {
            if let Some(t) = self.last_inject {
                if t.elapsed() > max {
                    debug_log::log(&format!(
                        "ins ok=0 why=echo_stale ms={} n={}",
                        t.elapsed().as_millis(),
                        self.pending_injected
                    ));
                    self.pending_injected = 0;
                    self.last_inject = None;
                    if self.flow_report_wait {
                        self.last_echo_at = None;
                        if self.per_key_park.is_some() {
                            self.park_grace_until = None;
                        }
                    }
                    // The echo never came: not a calm rewrite, and the lag
                    // was not measurable — start over rather than learn.
                    self.burst_start = None;
                    self.burst_count = 0;
                    self.adaptive
                        .entry(self.adaptive_key.clone())
                        .or_default()
                        .begin();
                    stale = true;
                    // The parked batch's deletes are part of this count:
                    // their echoes were just ruled lost.
                    if self.per_key_park.is_some() {
                        self.park_echo_lost = true;
                    }
                }
            }
        }
        stale
    }

    /// Consume one injected-backspace echo. True when the key is an echo and
    /// must go to the application untouched.
    pub fn take_injected_echo(&mut self) -> bool {
        if self.pending_injected > 0 {
            self.pending_injected -= 1;
            let measured = self
                .burst_start
                .or(self.last_inject)
                .map(|start| start.elapsed().as_millis() as u64);
            if let Some(ms) = measured {
                self.echo_roundtrip_ms = Some(self.echo_roundtrip_ms.unwrap_or(0).max(ms));
            }
            if self.adaptive_enabled {
                if let Some(ms) = measured {
                    let entry = self.adaptive.entry(self.adaptive_key.clone()).or_default();
                    let was = entry.extra_ms();
                    if self.burst_count >= 2 {
                        entry.observe_roundtrip(ms);
                    } else {
                        // One key is jitter, not a signal: mark the rewrite as
                        // lagging so it cannot decay the wait either.
                        entry.note_lag();
                    }
                    let now = entry.extra_ms();
                    if now != was && debug_log::enabled() {
                        debug_log::log(&format!(
                            "adapt extra={now} ms={ms} why=roundtrip burst={}",
                            self.burst_count
                        ));
                    }
                }
                if self.pending_injected == 0 {
                    let entry = self.adaptive.entry(self.adaptive_key.clone()).or_default();
                    let was = entry.extra_ms();
                    entry.settle();
                    let now = entry.extra_ms();
                    if now != was && debug_log::enabled() {
                        debug_log::log(&format!("adapt extra={now} why=calm"));
                    }
                    self.burst_start = None;
                    self.burst_count = 0;
                }
            }
            if self.flow_report_wait {
                self.last_echo_at = Some(Instant::now());
                if self.pending_injected == 0 && self.per_key_park.is_some() {
                    let grace = Duration::from_millis(self.echo_apply_grace_ms());
                    self.park_grace_until = Some(Instant::now() + grace);
                }
            }
            true
        } else {
            false
        }
    }

    /// Injected backspace echoes still expected to come back.
    pub fn pending_echoes(&self) -> bool {
        self.pending_injected > 0
    }

    /// Injected actions held back while the physical Backspace is down.
    pub fn has_held_inject(&self) -> bool {
        !self.held_inject_actions.is_empty()
    }

    /// Whether a word is still being composed, so a transient focus loss
    /// should keep it rather than reset it.
    pub fn has_live_word(&self) -> bool {
        !self.tail.is_empty() || !self.wrapper.output().is_empty()
    }

    /// How many injected-backspace echoes are still owed.
    pub fn pending_echo_count(&self) -> u32 {
        self.pending_injected
    }

    /// Whether the experimental Flow report wait is active for this word.
    pub fn flow_report_wait(&self) -> bool {
        self.flow_report_wait
    }

    /// How much of the echo-apply grace remains after the last forwarded
    /// echo. `None` while echoes are still pending or once the grace is over.
    pub fn echo_grace_remaining(&self) -> Option<Duration> {
        if !self.flow_report_wait || self.pending_injected > 0 {
            return None;
        }
        let at = self.last_echo_at?;
        let grace = Duration::from_millis(self.echo_apply_grace_ms());
        let elapsed = at.elapsed();
        (elapsed < grace).then(|| grace - elapsed)
    }

    /// Queue `text` to be committed only after `n` more injected-backspace
    /// echoes have been forwarded to the client (D-Bus signals and compositor
    /// key events have no shared ordering — see field docs).
    pub fn defer_commit(&mut self, n: u32, text: String) {
        let threshold = self.echoes_forwarded + n;
        debug_log::log(&format!(
            "buf commit=defer why=echoes n={n} len={}",
            text.chars().count()
        ));
        self.deferred.push((threshold, text));
    }

    /// Record that one injected backspace was forwarded; returns commits whose
    /// Backspaces have all been delivered, in order.
    pub fn note_echo_forwarded(&mut self) -> Vec<String> {
        self.echoes_forwarded += 1;
        let mut ready = Vec::new();
        while self
            .deferred
            .first()
            .is_some_and(|(t, _)| self.echoes_forwarded >= *t)
        {
            let (_, text) = self.deferred.remove(0);
            debug_log::log(&format!(
                "buf commit=defer len={} how=flush",
                text.chars().count()
            ));
            ready.push(text);
        }
        ready
    }

    /// Drop the wait and return everything queued (echoes may have been
    /// lost — a focus change or a real key arriving means delivering late is
    /// better than never).
    pub fn flush_deferred(&mut self) -> Vec<String> {
        if !self.held_inject_actions.is_empty() {
            return Vec::new();
        }
        let mut all: Vec<String> = self
            .deferred
            .drain(..)
            .map(|(_, text)| {
                debug_log::log(&format!(
                    "buf commit=defer len={} how=flush forced=1",
                    text.chars().count()
                ));
                text
            })
            .collect();
        // A forced flush ignores the deadline: the context is going away
        // and nobody will tick for it — delivering late beats never.
        all.extend(self.timed_commits.drain(..).map(|(_, text)| {
            debug_log::log(&format!(
                "buf commit=defer len={} how=timed forced=1",
                text.chars().count()
            ));
            text
        }));
        // A batch whose echoes were ruled lost must not be forced out:
        // its insert assumes deletes that the evidence says never applied.
        // The gate decides it — drop, or flush when no report channel
        // contradicts.
        if !(self.per_key_park.is_some() && self.park_echo_lost) {
            if let Some((_, text)) = self.per_key_park.take() {
                self.park_after_delete = None;
                self.park_applied = false;
                self.park_grace_until = None;
                self.last_echo_at = None;
                // The forced flush just handed this batch to the application:
                // a reset right after it must not count the still-stale
                // report as the screen and re-send the same word.
                self.in_flight_batch = Some((Instant::now(), text.clone()));
                debug_log::log(&format!(
                    "buf commit=defer len={} how=per_key forced=1",
                    text.chars().count()
                ));
                all.push(text);
            }
        }
        all
    }

    pub fn has_deferred(&self) -> bool {
        !self.deferred.is_empty()
            || !self.timed_commits.is_empty()
            || !self.held_inject_actions.is_empty()
            || self.per_key_park.is_some()
    }

    /// The commit texts still parked (deferred behind echoes, timed parks,
    /// the per-key insert), in park order. Read-only: the server's
    /// focus-bounce stash captures them without disturbing the delivery.
    pub fn parked_commits(&self) -> Vec<&str> {
        let mut texts: Vec<&str> = self.deferred.iter().map(|(_, t)| t.as_str()).collect();
        texts.extend(self.timed_commits.iter().map(|(_, t)| t.as_str()));
        if let Some((_, t)) = &self.per_key_park {
            texts.push(t);
        }
        texts
    }

    /// What the application certainly holds while the per-key batch is in
    /// flight — the state the focus-bounce stash anchors its reconcile on.
    /// `None` whenever no per-key batch is parked, so a value left over from
    /// a landed batch can never be read.
    pub fn in_flight_landed(&self) -> Option<&str> {
        self.per_key_park
            .is_some()
            .then_some(self.in_flight_landed.as_str())
    }

    /// Re-anchor the believed tail after the server repaired the screen
    /// outside the key path (the focus-bounce reconcile): the next word's
    /// coalesce diffs against this belief.
    pub fn reanchor_tail(&mut self, tail: String) {
        self.tail = tail;
    }

    /// Hold `text` back for `delay` before it may be emitted: the relay
    /// applies forwarded keys a beat behind the commit channel, so the
    /// rewrite commit waits past the deletes it depends on.
    pub fn park_commit(&mut self, text: String, delay: Duration) {
        debug_log::log(&format!(
            "buf commit=park ms={} len={}",
            delay.as_millis(),
            text.chars().count()
        ));
        self.timed_commits.push((Instant::now() + delay, text));
    }

    /// Parked commits whose deadline has passed, in park order.
    fn take_due_commits(&mut self) -> Vec<String> {
        let now = Instant::now();
        let (due, later): (Vec<_>, Vec<_>) = self
            .timed_commits
            .drain(..)
            .partition(|(deadline, _)| *deadline <= now);
        self.timed_commits = later;
        due.into_iter().map(|(_, text)| text).collect()
    }

    /// The parked batch's deletes were ruled lost and the evidence agrees:
    /// a report since the batch still shows its base (the keys never
    /// applied there), or no report came at all from a client that does
    /// report — the GNOME Shell overview search, which swallowed the keys
    /// whole and turned `chao` + `f` into `chaoào` (owner, 12/12). The
    /// base the batch was counted from is `in_flight_landed`.
    fn park_batch_lost(&self) -> bool {
        self.park_echo_lost
            && (self.park_lost
                || (!self.park_reported
                    && (self.surrounding.is_some() || self.caps & CAP_SURROUNDING_TEXT != 0)))
    }

    /// Drop the parked batch whose deletes never applied: the word stays
    /// exactly as the user typed it (unmarked), the tail rolls back to the
    /// screen the batch was counted from, and the next report resyncs.
    fn drop_lost_park(&mut self) {
        let (_, text) = self.per_key_park.take().unwrap();
        self.park_after_delete = None;
        self.park_applied = false;
        self.park_grace_until = None;
        debug_log::log(&format!(
            "buf flush=per_key ok=0 why=deletes_lost len={}",
            text.chars().count()
        ));
        self.tail = self.in_flight_landed.clone();
        if let Some(c) = self.tail.chars().last() {
            self.note_char(c);
        }
    }

    /// Discard the parked batch without emitting anything: the caller owns
    /// the text (the focus-bounce stash) or has decided the context is going
    /// away. The evidence flags die with the batch.
    pub fn discard_per_key_park(&mut self) {
        self.per_key_park = None;
        self.park_reported = false;
        self.park_lost = false;
        self.park_echo_lost = false;
        self.park_after_delete = None;
        self.park_applied = false;
        self.park_grace_until = None;
    }

    /// The per-key batch's parked commit, past its deadline. Emitted as
    /// `CommitNow` once a client report confirms the deletes landed, or
    /// after the echo-apply grace expires when no report arrives: echoes
    /// only prove the keys reached IBus, not that the application applied
    /// them before a D-Bus commit overtakes the last one (owner's `chàao`).
    fn take_due_per_key_commit(&mut self) -> Option<Action> {
        if !self.held_inject_actions.is_empty() {
            return None;
        }
        let now = Instant::now();
        match &self.per_key_park {
            Some((deadline, _)) if *deadline <= now => {
                // Executed after the grace has already elapsed.
                if self.pending_injected > 0 {
                    return None;
                }
                // The echoes were ruled lost and the evidence agrees the
                // deletes never applied: the insert would land on the
                // un-erased word. Drop the batch instead.
                if self.park_batch_lost() {
                    self.drop_lost_park();
                    return None;
                }
                if self.flow_report_wait && self.park_after_delete.is_some() && !self.park_applied {
                    if let Some(until) = self.park_grace_until {
                        if now < until {
                            return None;
                        }
                    }
                }
                let had_deletes = self.flow_report_wait && self.park_after_delete.is_some();
                let (_, text) = self.per_key_park.take().unwrap();
                self.park_after_delete = None;
                self.park_applied = false;
                self.park_grace_until = None;
                // A report-confirmed commit goes out before the grace and
                // the server's CommitNow guard must let it through; the
                // fallback path has already waited the grace out.
                if had_deletes {
                    self.last_echo_at = None;
                }
                debug_log::log_text(&format!("buf flush=per_key text={:?}", text));
                self.in_flight_batch = Some((Instant::now(), text.clone()));
                Some(Action::CommitNow(text))
            }
            _ => None,
        }
    }

    /// Whether the server can inject keys (called once at startup).
    /// The selected transport types a rewrite's word itself, so its deletes
    /// and that word share one channel and no wait is needed between them.
    pub fn set_transport_types_text(&mut self, types: bool) {
        self.transport_types_text = types;
    }

    /// See `set_transport_types_text`.
    pub fn transport_types_text(&self) -> bool {
        self.transport_types_text
    }

    pub fn set_uinput_available(&mut self, available: bool) {
        self.uinput_available = available;
    }

    /// Test hook: pretend the app appended suggestion text after the caret.
    #[cfg(test)]
    pub fn set_suggestions(&mut self, suggestions: bool) {
        self.suggestions = suggestions;
    }

    /// Whether real Backspace keys can be injected as the delete transport.
    pub fn uinput_available(&self) -> bool {
        self.uinput_available
    }

    /// Whether the last resolution downgraded Flow for lack of an
    /// injection backend: every `effective_mode` run clears the flag
    /// first and re-sets it on a Flow downgrade (the paced backend
    /// re-request reads it).
    pub fn flow_needs_backend(&self) -> bool {
        self.flow_needs_backend
    }

    /// Mark the selected injection backend as compositor-routed (Libei /
    /// wlr virtual keyboard): the compositor itself routes those key
    /// events to the focused client, so the relay ban does not apply.
    pub fn set_injection_relay_safe(&mut self, safe: bool) {
        self.injection_relay_safe = safe;
    }

    /// Whether the selected injection backend is compositor-routed.
    pub fn injection_relay_safe(&self) -> bool {
        self.injection_relay_safe
    }

    /// Forget everything believed about the focused client's text buffer.
    ///
    /// Called on focus changes. The new context may not support surrounding
    /// text at all; keeping the previous client's data made the engine send
    /// protocol `DeleteSurroundingText` to a context that never reported a
    /// buffer, which segfaults mutter (the GNOME Shell search-bar logout).
    pub fn clear_buffer_state(&mut self) {
        self.held_inject_actions.clear();
        self.held_inject_at = None;
        self.surrounding = None;
        self.repair_delete = None;
        self.delete_dropped = false;
        self.report_tracks_tail = false;
        self.suggestions = false;
        self.completion_selection = false;
        self.awaiting_delete_proof = None;
    }

    /// Deletion through the IBus protocol is only safe when the client has
    /// actually **reported** surrounding text in this focus session — mutter
    /// then knows the buffer. The capability bit is NOT usable as the signal:
    /// the daemon flips it (0b1001 ↔ 0b101001 in the logs) without the data
    /// flow changing, and on a quick unfocus/refocus it is not re-sent at
    /// all. A report, by contrast, proves the report channel works.
    pub fn surrounding_data_ok(&self) -> bool {
        self.surrounding.is_some()
    }

    /// True when the IBus client id names no application. Every XIM client is
    /// reported as the hard-coded `xim` (ibus-x11 creates all of its input
    /// contexts with that name — `client/x11/main.c`), so an app rule can only
    /// ever match it by accident; the compositor extension or `xprop` has to
    /// name those apps for rules to work.
    pub fn client_name_is_opaque(&self) -> bool {
        self.client.as_deref() == Some("xim")
    }

    /// Clients whose IBus context is owned by the compositor: every Wayland
    /// client is relayed by mutter and shows up as `gnome-shell`; `fake` is
    /// the daemon's hotkey context; `None` means no FocusInId arrived —
    /// indistinguishable from a relay, so treated as one.
    pub fn relay_context(&self) -> bool {
        match self.client.as_deref() {
            None => true,
            Some(c) => {
                let prgname = c.split_once(':').map_or(c, |(_, p)| p);
                prgname == "gnome-shell" || prgname == "mutter" || prgname == "fake"
            }
        }
    }

    /// Whether real Backspace keys may be injected. **Never for mutter-relayed
    /// contexts**: the injected keys do not reach the application there
    /// ("xin chaà" session — raw text kept, commit appended), while the
    /// protocol delete demonstrably works on that path. A `None` client is an
    /// XIM/XWayland app that never sent `FocusInId`; its keys and injected
    /// backspaces do arrive (Sublime Text, JetBrains XToolkit), so it is not
    /// lumped in with the relay. A compositor-routed backend is exempt: the
    /// compositor itself routes its key events, so they cannot be lost the
    /// way device-injected ones are (same exemption as `deletes_allowed`).
    pub fn may_inject(&self) -> bool {
        // The browser-family foreign-report case is exempt from the relay ban:
        // it has no other delete transport, and the same injected keys are
        // what the X11 session has always used in that app.
        let key_delete_only = self.key_delete_only();
        (key_delete_only || !self.injection_forbidden() || self.injection_relay_safe)
            && (key_delete_only || self.drops_deletes() || self.surrounding.is_none())
    }

    /// Whether an injected key reaches this client at all: the relay ban
    /// clears only for a compositor-routed backend.
    fn injection_reaches_client(&self) -> bool {
        !self.injection_forbidden() || self.injection_relay_safe
    }

    /// Contexts where injected key events are known to be lost.
    fn injection_forbidden(&self) -> bool {
        match self.client.as_deref() {
            None => false,
            Some(c) => {
                let prgname = c.split_once(':').map_or(c, |(_, p)| p);
                prgname == "gnome-shell" || prgname == "mutter" || prgname == "fake"
            }
        }
    }

    /// Clients whose IBus context is owned by the compositor (mutter relays
    /// every Wayland client's text-input; the context id shows up as
    /// `gnome-shell`). Normal rewrite deletes work on this path, but a
    /// **repair** delete sent right after the application rewrote its own
    /// buffer segfaults mutter (coredump 02:37: Chrome omnibox autocomplete,
    /// shell dead 1.1s after the repair) — the compositor applies it against
    /// a buffer it has not caught up with. Repairs are skipped there.
    fn repair_delete_forbidden(&self) -> bool {
        self.relay_context()
    }

    /// Record the focused application (`gtk4-im:chrome`, ...) from `FocusInId`.
    pub fn set_client(&mut self, client: Option<String>) {
        // ibus-daemon reports its hotkey-only context as `fake` between two
        // real focus changes. It never receives typing, but focus can move on
        // to a context without surrounding text (GNOME Shell search) while
        // the last real client's data is still held — stale data re-enables
        // protocol deletes there. Keep the name for app rules, drop the rest.
        if client.as_deref() == Some("fake") {
            self.clear_buffer_state();
            return;
        }
        if client != self.client {
            self.wrapper.reset();
            self.tail.clear();
            self.reopen_word = None;
            self.reopen_restored = false;
            self.reopen_plain = false;
            self.reopen_raw_screen = false;
            self.tail_plain = false;
            self.reopen_erasing = false;
            self.clear_buffer_state();
            // A new client invalidates the previous app's name; the server
            // re-resolves it right after the focus lookup.
            self.app_name = None;
            self.client = client;
        }
    }

    /// The application received Enter: the key ends the word and goes
    /// straight to the client, so `note_char` never sees the newline. The
    /// next letter starts a sentence and takes the capital.
    pub fn note_enter(&mut self) {
        self.note_char('\n');
    }

    /// After an inline Backspace shortened the composition, the last
    /// remaining character decides the sentence state again: a composed
    /// punctuation key erased here (`?` in VIQR) must not keep the next
    /// word capitalized, while a `?` still on screen keeps its boundary.
    pub(super) fn note_after_erase(&mut self, last: Option<char>) {
        match last {
            Some(c) => self.note_char(c),
            None => {
                self.last_char = None;
                self.capitalize_next = false;
                self.sentence_end = false;
            }
        }
    }

    /// Record a character the application received, updating the
    /// auto-capitalization window (`. `, `! `, `? `, Enter).
    fn note_char(&mut self, c: char) {
        self.last_char = Some(c);
        match c {
            '.' | '!' | '?' => {
                self.capitalize_next = true;
                self.sentence_end = true;
            }
            '\n' | '\r' => {
                self.capitalize_next = true;
                self.sentence_end = false;
            }
            ' ' | '\t' => {}
            _ => {
                self.capitalize_next = false;
                self.sentence_end = false;
            }
        }
    }

    /// Remember URL evidence from the word that just ended: a scheme-like
    /// word closed by `:` (the next `/` completes `://`) or the literal
    /// `www` closed by `.` opens a raw URL span on the next key (see the
    /// arming block in `process_char`). Both word-end paths feed it; any
    /// other terminator discards the evidence.
    fn note_url_pending(&mut self, raw: &str, c: char) {
        match c {
            ':' if is_scheme_like(raw) => self.scheme_pending = true,
            '.' if raw.eq_ignore_ascii_case("www") => self.www_pending = true,
            _ => {
                self.scheme_pending = false;
                self.www_pending = false;
            }
        }
    }

    /// The focused application's name from the focus extension or the X
    /// active window. Rule matching only — see the field docs.
    pub fn set_app_name(&mut self, name: Option<String>) {
        if self.app_name != name {
            // A proof belongs to the context it was measured in; the cache
            // restores it when this app comes back.
            self.delete_dropped = false;
            self.report_tracks_tail = false;
        }
        self.app_name = name;
    }

    /// The cache key for this context: the IBus client id plus the focus
    /// extension's app name. On Wayland the id is the same `gnome-shell` for
    /// every app, so the app name is what actually separates contexts.
    fn delete_verdict_key(&self) -> Option<String> {
        let client = self.client.as_deref()?;
        Some(format!(
            "{client}|{}",
            self.app_name.as_deref().unwrap_or("")
        ))
    }

    /// Remember that this context swallows rewrite deletes, and forget every
    /// verdict on a client reset (the only signal that the app may have
    /// changed).
    fn note_delete_verdict(&mut self, dropped: bool) {
        if let Some(key) = self.delete_verdict_key() {
            self.delete_verdicts.insert(key, dropped);
        }
    }

    /// Drop the cached verdicts; called when the client resets.
    pub fn forget_delete_verdicts(&mut self) {
        self.delete_verdicts.clear();
    }

    /// Whether this context swallows rewrite deletes: proven in this focus
    /// session, or measured earlier for the same client and app. The second
    /// half is the whole of R5 — walking back into such an app no longer pays
    /// for another wrong first word.
    pub fn drops_deletes(&self) -> bool {
        self.delete_dropped
            || self
                .delete_verdict_key()
                .and_then(|key| self.delete_verdicts.get(&key).copied())
                .unwrap_or(false)
    }

    /// The name set by `set_app_name`, for callers outside the engine (the
    /// app-rule picker needs the same target the rules will match against).
    pub fn app_name(&self) -> Option<&str> {
        self.app_name.as_deref()
    }

    /// Whether the compositor's own UI, not an app, currently holds the
    /// keyboard — see the field docs.
    pub fn set_shell_ui_focused(&mut self, focused: bool) {
        self.shell_ui_focused = focused;
    }

    pub fn shell_ui_focused(&self) -> bool {
        self.shell_ui_focused
    }

    /// Whether the focus extension answered this focus-in — see the field docs.
    pub fn set_extension_answered(&mut self, answered: bool) {
        self.extension_answered = answered;
    }

    pub fn extension_answered(&self) -> bool {
        self.extension_answered
    }

    /// Mode forced by an `AppRule` matching the focused client, if any.
    /// The rule target is `app_name` (the focus extension / X active window)
    /// when present, else the IBus client string. The special pattern `none`
    /// matches clients with neither — the only way to target them, since
    /// there is no name to substring-match.
    fn client_rule_mode(&mut self) -> Option<Mode> {
        // Cache hit without cloning: every field compares by reference.
        if let Some(cached) = &self.rule_cache {
            if self.app_name.as_deref() == cached.app.as_deref()
                && self.client.as_deref() == cached.client.as_deref()
                && self.shell_ui_focused == cached.shell_ui
            {
                return cached.mode;
            }
        }
        let effective = self.rule_target_name();
        let mode = crate::config::app_rule_mode(&self.app_rules, effective).map(Mode::from);
        let tuning = crate::app_tuning::resolve(&self.app_tuning, &self.app_rules, effective);
        let key = crate::app_tuning::matched_pattern(&self.app_rules, effective)
            .unwrap_or_default()
            .to_string();
        self.rule_tuning = tuning;
        self.adaptive_key = key.clone();
        // Only touch the wrapper when this rule overrides something, or when
        // the previous rule did and its values must go back.
        if self.base_ready
            && (!self.rule_tuning.is_empty() || self.rule_overrides.is_some())
            && self.rule_overrides.as_deref() != Some(key.as_str())
        {
            self.rule_overrides = Some(key);
            self.apply_rule_overrides();
        }
        self.rule_cache = Some(RuleCache {
            app: self.app_name.clone(),
            client: self.client.clone(),
            shell_ui: self.shell_ui_focused,
            mode,
        });
        mode
    }

    /// Set the report-wait flag and drop any evidence from the old route so
    /// toggling it mid-word cannot hold or release a commit on stale state.
    fn set_flow_report_wait(&mut self, on: bool) {
        self.flow_report_wait = on;
        if !on {
            self.park_after_delete = None;
            self.park_applied = false;
            self.park_grace_until = None;
            self.last_echo_at = None;
        }
    }

    /// Lay the focused rule's overrides over the global config and put the
    /// result in force. One pass per rule change — the wrapper, the flags and
    /// the parser's settings all come from the same overlaid config, so a
    /// setting the engine reads per key needs no second code path.
    fn apply_rule_overrides(&mut self) {
        let mut effective = self.base_config.clone();
        self.rule_tuning.apply_to(&mut effective);
        let (method, _) = effective.engine_settings();
        if self.wrapper.set_config(effective.bamboo_config()) | self.wrapper.set_method(method) {
            self.tail.clear();
            self.reopen_word = None;
            self.reopen_restored = false;
            self.reopen_plain = false;
            self.reopen_raw_screen = false;
            self.tail_plain = false;
            self.reopen_erasing = false;
        }
        self.wrapper.set_abbreviations(effective.abbreviations);
        // The experimental gate governs the shared value only: a per-app
        // override is the user's explicit answer for this one app, so it
        // applies whether or not the gate is open.
        let experimental = effective.experimental_features;
        let gated = |key: &str, value: bool| {
            if self.rule_tuning.bool_of(key).is_some() {
                value
            } else {
                experimental && value
            }
        };
        self.wrapper
            .set_keep_repeats_raw(effective.keep_repeats_raw);
        self.auto_restore = effective.auto_correct;
        self.extended_onsets = effective.extended_onsets;
        self.flow_atomic_rewrite = effective.flow_atomic_rewrite;
        self.flow_report_wait = gated("flow_report_wait", effective.flow_report_wait);
        self.forward_report_delete =
            gated("forward_report_delete", effective.forward_report_delete);
        self.reopen_last_committed = effective.reopen_last_committed;
        self.wrapper
            .set_reopen_committed(self.reopen_last_committed);
        if !self.flow_report_wait {
            self.park_after_delete = None;
            self.park_applied = false;
            self.park_grace_until = None;
            self.last_echo_at = None;
        }
        self.em_dash = effective.em_dash;
        self.auto_capitalize = effective.auto_capitalize;
        self.double_space_period = effective.double_space_period;
        self.macro_enabled = effective.macro_enabled;
        self.capitalize_macro = effective.capitalize_macro;
        self.macro_in_off_mode = effective.macro_in_off_mode;
        self.macro_expand_valid_words = effective.macro_expand_valid_words;
        self.macro_timing = effective.macro_timing;
        self.preedit_for_xim = effective.preedit_for_xim;
        self.nav_key_while_preedit =
            NavKeyWhilePreedit::from_config_value(&effective.nav_key_while_preedit);
        self.suggest_words = effective.suggest_words;
        self.suggest_language = effective.suggest_language;
        self.retone = effective.retone_committed;
        self.suggest_learn = self.suggest_words;
        if self.suggest_learn {
            let keep = self.picks.take();
            self.picks =
                Some(keep.unwrap_or_else(|| crate::learn::UserPicks::load(&self.learn_dir)));
        } else if let Some(mut picks) = self.picks.take() {
            picks.flush();
        }
        self.dodge_inline_autocomplete = effective.dodge_inline_autocomplete;
        self.autocomplete_fix = effective.autocomplete_fix;
        self.hide_underline = effective.hide_underline;
        self.forward_repeat_delete = effective.forward_repeat_delete;
        self.bypass_url = effective.bypass_url;
        self.emoji_enabled = effective.emoji_enabled;
        self.backspace_tone = effective.backspace_tone;
        self.backspace_tone_follow_style = effective.backspace_tone_follow_style;
        self.set_charset(effective.charset.into());
        self.adaptive_enabled = effective.adaptive_wait_enabled;
        if !self.adaptive_enabled {
            self.adaptive.clear();
        }
        if self.idle_commit_delay_ms() == 0 {
            self.idle_committed = None;
        }
    }

    /// The name App Rules match against: the resolved app name, else the
    /// client string — except a compositor relay, which names the shell only
    /// while the extension says the shell's own UI holds the keyboard.
    /// Without the extension that string is every relayed Wayland app, so a
    /// rule for the shell would otherwise switch the whole desktop off.
    fn rule_target_name(&self) -> Option<&str> {
        if let Some(name) = self.app_name.as_deref() {
            return Some(name);
        }
        let client = self.client.as_deref()?;
        let relay = matches!(client, "gnome-shell" | "mutter");
        (!relay || self.shell_ui_focused).then_some(client)
    }

    /// True when the focused app drops `DeleteSurroundingText`, so non-preedit
    /// rewriting would duplicate characters there.
    fn client_cannot_delete_surrounding(&self) -> bool {
        // The IBus client id names the toolkit, not the app: on Wayland mutter
        // relays every client as `gnome-shell`, so a browser is only visible
        // through the name the focus extension reported
        // (`wayland:google-chrome`). A `.desktop` name arrives capitalised.
        [self.client.as_deref(), self.app_name()]
            .into_iter()
            .flatten()
            .any(|name| {
                let prgname = name.split_once(':').map_or(name, |(_, p)| p);
                let lower = prgname.to_lowercase();
                FALLBACK_NO_DELETE_SURROUNDING
                    .iter()
                    .any(|p| lower.contains(p))
            })
    }

    /// Delete-based rewriting is only safe once the client has actually
    /// reported surrounding text: mutter segfaults applying
    /// DeleteSurroundingText to a client whose buffer it never saw
    /// (g_utf8_offset_to_pointer out of bounds — the "logout while typing a
    /// tone mark" crash). Without a report the only alternative is key
    /// injection — and never on relayed contexts, where injected keys are
    /// lost. A compositor-routed backend (Libei / wlr virtual keyboard) is
    /// exempt from that ban: the compositor itself routes those events to
    /// the focused client, so the relay race cannot arise. Also several
    /// clients silently drop the protocol delete, which used to duplicate
    /// words.
    /// Whether a browser client should delete with real keys: the experimental
    /// switch is on and this is a client that drops the protocol delete. The
    /// Whether a browser's inline completion is selected at our caret — the
    /// experimental switch turned a selection report that starts exactly
    /// where we left the caret into this evidence (see
    /// `set_surrounding_with_anchor`). The protocol delete is the only
    /// transport that reaches our own characters while that selection
    /// stands, so every rewrite takes it.
    /// R6, under the same switch: type a marker so the browser drops its
    /// inline completion before the delete, instead of relying on the protocol
    /// delete reaching our characters. Browsers only — an app that reports its
    /// buffer would see the marker in the next report.
    pub fn marker_delete(&self) -> bool {
        // Only the marker style types the `·`, and only while the browser's own
        // completion is on screen — the reference's rule (ArecaIME replaces the
        // selection with the dot). Typing it for every rewrite put a dot before
        // each delete, which showed up as a blinking dot that erased nothing
        // (owner's log 09/12 11:2x: `del marker=dot` on a plain `pu` → `pú`).
        self.dodge_inline_autocomplete
            && self.autocomplete_fix == AutocompleteFix::Marker
            && self.completion_selection_stands()
    }

    /// Marker style rewrite: report whether the marker must be typed and
    /// spend the completion-selection evidence with it, so a later rewrite
    /// in the same word cannot pay for the selection again.
    pub fn take_marker_delete(&mut self) -> bool {
        let marker = self.marker_delete();
        if marker {
            self.completion_selection = false;
        }
        marker
    }

    fn autocomplete_selection(&self) -> bool {
        self.dodge_inline_autocomplete && self.suggestions && self.protocol_delete_ok()
    }

    /// Whether the last report was the browser's own completion selection.
    pub(super) fn completion_selection_stands(&self) -> bool {
        self.dodge_inline_autocomplete && self.suggestions && self.completion_selection
    }

    /// A browser-family client whose report never described the word we
    /// committed. Chrome reports its tab-search box (`text="_"`) while the
    /// Docs canvas holds the typed word, so the protocol delete lands in that
    /// other widget and the document keeps the old text (every word stacked:
    /// `Xin chaoào`). The X11 session already deletes such a field with real
    /// key presses (no report at all there); on Wayland the relay ban and the
    /// foreign report were both satisfied, so nothing deleted.
    /// True when the last report described our own word: the proof that a
    /// protocol delete would reach the widget holding it.
    pub(super) fn report_describes_our_word(&self) -> bool {
        self.report_tracks_tail
    }

    /// The client's own report is the truth about the screen. When it shows
    /// less of our word than we assume, a delete count taken from the
    /// assumption eats characters the client has not applied yet: the
    /// owner's `caua` lost the word's `c` to exactly that gap, because the
    /// just-flushed `u` sat in the same dispatch as the rewrite.
    /// A report that stops exactly one batch short of `assumed` was written
    /// before that batch landed; the base stays at `assumed`.
    pub(super) fn batch_still_in_flight(&self, reported: &str, assumed: &str) -> bool {
        let Some((at, batch)) = self.in_flight_batch.as_ref() else {
            return false;
        };
        if at.elapsed().as_millis() > Self::IN_FLIGHT_MS || batch.is_empty() {
            return false;
        }
        let expected: String = assumed
            .chars()
            .take(
                assumed
                    .chars()
                    .count()
                    .saturating_sub(batch.chars().count()),
            )
            .collect();
        reported == expected
    }

    /// Whether a report that shows less of our word than we believe is still
    /// describing the screen from before our own last flush. While it is,
    /// `reported_base` must not be trusted as the rewrite's base: the client
    /// is behind us, not ahead, and rewriting from its text types a tail the
    /// screen already holds (the owner's Facebook session: the space's
    /// coalesce took the stale report's last letter as the base and appended
    /// `ác ` to a word that already ended in `các`).
    pub(super) fn report_trails_our_flush(&self, reported_len: usize, assumed_len: usize) -> bool {
        let Some((at, _)) = self.in_flight_batch.as_ref() else {
            return false;
        };
        reported_len < assumed_len && at.elapsed().as_millis() <= Self::REPORT_TRAILS_FLUSH_MS
    }

    pub(super) fn reported_base(&self, assumed: &str) -> Option<String> {
        let (text, cursor) = self.surrounding.as_ref()?;
        let end = text
            .char_indices()
            .nth(*cursor as usize)
            .map_or(text.len(), |(byte, _)| byte);
        let actual: Vec<char> = text[..end].chars().collect();
        let tail: Vec<char> = self.tail.chars().collect();
        let max = tail.len().min(actual.len());
        // Longest suffix of the reported text that our word starts with: a
        // report ending somewhere else (`...xabc`) says nothing about us.
        for n in (1..=max).rev() {
            let suffix = &actual[actual.len() - n..];
            if tail.starts_with(suffix) {
                let seen: String = suffix.iter().collect();
                // Only a shorter report may shrink the base; a longer one
                // counts a commit we have not sent yet.
                return (seen.chars().count() < assumed.chars().count()).then_some(seen);
            }
        }
        None
    }

    pub(super) fn key_delete_only(&self) -> bool {
        self.client_cannot_delete_surrounding() && !self.report_tracks_tail
    }

    fn deletes_allowed(&self) -> bool {
        self.protocol_delete_ok()
            || (self.uinput_available
                && (self.key_delete_only()
                    || !self.injection_forbidden()
                    || self.injection_relay_safe))
    }

    /// Whether a Preedit re-entry may erase the committed word it is
    /// reopening: the protocol delete with a report that proves the word is
    /// still there (clamped), or — when an XIM client sent no report at all
    /// and uinput can press keys — the Backspace injection on the word a
    /// Backspace just reopened.
    pub(super) fn preedit_reentry_delete_ok(&self, need: u32, reopened: bool) -> bool {
        (self.protocol_delete_ok() && self.clamp_delete(need) == need)
            || (reopened
                && need > 0
                && self.surrounding.is_none()
                && self.uinput_available
                && self.injection_reaches_client())
    }

    /// Whether the protocol delete may be sent right now.
    ///
    /// A report is the proof that mutter knows the client's buffer, and a
    /// delete sent to a relayed context without one segfaulted the compositor
    /// (02:37, Chrome omnibox). A DIRECT client applies the delete in its own
    /// process instead (GTK clamps it), so with the opt-in the report is not
    /// required there — ibus-bamboo's surrounding mode deletes that way for
    /// every client, which is what makes X11 apps like Sublime work.
    pub fn protocol_delete_ok(&self) -> bool {
        // A report that never described our own text is not proof that a
        // delete reaches it: this client erases with real keys instead.
        if self.key_delete_only() {
            return false;
        }
        self.surrounding_data_ok()
            || (self.x11_delete_without_report
                && self.caps & CAP_SURROUNDING_TEXT != 0
                && !self.relay_context())
    }

    /// The direct-client X11 opt-in without a report: protocol deletes are
    /// allowed, no delete has been seen swallowed, and no report exists.
    /// Whether Flow can rewrite through the atomic protocol route for the
    /// current client, so a same-letter press needs no key-up deferral.
    pub(super) fn flow_atomic_route_ready(&self) -> bool {
        self.flow_atomic_rewrite
            && self.protocol_delete_ok()
            && (self.surrounding_data_ok() || self.x11_delete_without_report_ok())
            && !self.key_delete_only()
            && !self.drops_deletes()
    }

    pub fn x11_delete_without_report_ok(&self) -> bool {
        self.x11_delete_without_report
            && self.caps & CAP_SURROUNDING_TEXT != 0
            && !self.relay_context()
            && !self.key_delete_only()
            && !self.drops_deletes()
            && !self.surrounding_data_ok()
    }

    /// Resolve the mode actually used for the focused client: the capability
    /// fallback walk. Rules feed `requested` like the configured mode does;
    /// the walk then serves the request with the best delete transport the
    /// client allows, ending at the forwarded Backspace transport that
    /// reaches every client. `&mut self` because the rule resolution is
    /// cached (see `client_rule_mode`).
    fn effective_mode(&mut self) -> Mode {
        // The flag describes the last resolution: a Flow downgrade here is
        // cleared by any later run that finds a backend.
        self.flow_needs_backend = false;
        let can_preedit = self.caps & CAP_PREEDIT_TEXT != 0;
        let ruled = self.client_rule_mode();
        let requested = ruled.unwrap_or(self.mode);
        if requested == Mode::Off {
            return Mode::Off;
        }
        if forwards_delete(requested) {
            return requested;
        }
        // Inline autocomplete: the app appended suggestion text after the
        // caret, and its rewrite delete is dropped (repairing crashes
        // mutter). Show the following words as preedit so no rewrite delete
        // is needed. Unruled clients only — a rule pins its mode.
        if ruled.is_none() && self.suggestions && can_preedit && self.relay_context() {
            return Mode::Preedit;
        }
        match requested {
            // Preedit is unusable when the client cannot render it — except
            // for XIM clients, which report no preedit capability even
            // though the XIM server draws the preedit itself
            // (`XIMPreeditPosition`: ibus-x11 shows it in its own window).
            // Downgrading them turned every word into raw keystrokes; the
            // opt-in keeps preedit, as ibus-bamboo does. Without the
            // capability the request walks on to the commit-as-you-type
            // contract below.
            Mode::Preedit => {
                if can_preedit || (self.preedit_for_xim && self.client_name_is_opaque()) {
                    Mode::Preedit
                } else {
                    self.commit_as_you_type_walk(can_preedit, ruled.is_none())
                }
            }
            // The commit-as-you-type contract: the walk picks the best
            // delete transport for the client.
            Mode::Surrounding => self.commit_as_you_type_walk(can_preedit, ruled.is_none()),
            // The uinput modes press real keys through /dev/uinput. Without
            // the virtual device the walk downgrades to the forwarded
            // transport and remembers it (the paced backend re-request
            // reads it).
            Mode::Flow => {
                if self.uinput_available {
                    Mode::Flow
                } else {
                    self.flow_needs_backend = true;
                    if !self.flow_fallback_logged {
                        self.flow_fallback_logged = true;
                        debug_log::log("del mode=forward why=no_backend");
                    }
                    Mode::ForwardBackspace
                }
            }
            // Terminal: carries its own delete transport, walks nowhere.
            Mode::ForwardBackspace => Mode::ForwardBackspace,
            // Unreachable: Off returned first. Kept for exhaustiveness.
            Mode::Off => requested,
        }
    }

    /// The commit-as-you-type contract served by the best working delete
    /// transport, in preference order. `unruled` gates the built-in
    /// delete-dropper list: a rule's whole point is to bypass that
    /// fallback (`config_rule_bypasses_the_delete_fallback`).
    fn commit_as_you_type_walk(&mut self, can_preedit: bool, unruled: bool) -> Mode {
        // Clients known to drop DeleteSurroundingText keep today's outcome:
        // the word shows inline instead of being duplicated.
        if unruled && can_preedit && self.client_cannot_delete_surrounding() {
            return Mode::Preedit;
        }
        // A report (or the direct-client opt-in) proves the protocol delete
        // safe, with drift repair as today. A client PROVEN to swallow
        // rewrite deletes skips it: the terminal transport below serves it.
        if self.protocol_delete_ok() && !self.drops_deletes() {
            return Mode::Surrounding;
        }
        // No usable report yet: injected Backspaces serve when a backend
        // exists (the deletes_allowed gate decides per keystroke, unchanged)
        // — but only for a client that carries the word inline at all. A
        // caps-0 context (XIM, XWayland toolkits) renders no preedit and
        // reports nothing: the inline rewrite has no proof it lands there,
        // while the forwarded transport below reaches it by contract.
        // A backend existing is not the same as it reaching this client: a
        // mutter relay refuses injected keys for the context it owns, and a
        // terminal there has no report either. Choosing Surrounding anyway
        // left every mark key without a transport and the raw Telex letters
        // on screen (`chaof`), so the walk takes the same gate the delete
        // does and hands the word to the forwarded transport instead.
        // Narrowed to the client that has no other path: it never sent a
        // report (a terminal) and is not one of the delete-dropper apps the
        // exemption above covers. Those keep today's choice — a report, even
        // a foreign one, still proves something about the client.
        let terminal_ish = self.surrounding.is_none() && !self.client_cannot_delete_surrounding();
        if self.uinput_available
            && can_preedit
            && (self.injection_reaches_client() || !terminal_ish)
        {
            return Mode::Surrounding;
        }
        if self.uinput_available && can_preedit && !self.surround_fallback_logged {
            self.surround_fallback_logged = true;
            debug_log::log("del mode=forwardbackspace why=relay");
        }
        // Terminal: the forwarded transport reaches clients with no report
        // and no backend (mutter-relayed Wayland, XIM) — never preedit.
        Mode::ForwardBackspace
    }

    /// Mode for the current keystroke: the word-locked mode when a word is in
    /// flight, else the freshly resolved one (and lock it for this word).
    fn key_mode(&mut self) -> Mode {
        match self.word_mode {
            Some(m) => m,
            None => {
                let m = self.effective_mode();
                self.word_mode = Some(m);
                m
            }
        }
    }

    /// Whether a pick would erase the held word with real key events — the
    /// case a held modifier poisons: they reach the application as
    /// `Alt+Backspace`, which deletes nothing ("xin chao" plus an Alt+1 pick
    /// left "xin chaochào"). A preedit pick only commits, and a state-B pick
    /// has no held word to erase, so both may run inline.
    pub fn pick_needs_modifier_release(&self) -> bool {
        !self.wrapper.output().is_empty() && self.word_mode.unwrap_or(self.mode) != Mode::Preedit
    }

    /// A pick asked for with a modifier held waits for that modifier's
    /// release: the Backspaces it injects arrive at the application with the
    /// modifier still down, which drops them as `Alt+Backspace`.
    pub fn ask_pick(&mut self, index: usize) {
        self.pending_pick = Some(index);
    }

    /// Take the pick waiting for its modifier's release.
    pub fn take_pending_pick(&mut self) -> Option<usize> {
        self.pending_pick.take()
    }

    /// Release the word-mode lock (word ended or state reset).
    fn release_word_mode(&mut self) {
        self.word_mode = None;
        self.atomic_word = None;
    }

    /// The user's Backspace went up. Injected Backspaces are only delivered
    /// once this happened, so the deferred screen correction waits for it.
    pub fn note_backspace_released(&mut self) {
        self.backspace_down = false;
    }

    /// Any key went up. `keep_repeats_raw` tells a held key from a deliberate
    /// double press with this, not with a stopwatch: an autorepeat arrives as
    /// a press with no release in between.
    pub fn note_key_released(&mut self) -> Vec<Action> {
        if !self.wrapper.note_key_released() {
            return Vec::new();
        }
        self.finish_deferred_double()
    }

    /// Test-only: a human key release without the injected-echo guard's
    /// wall-clock delay.
    #[cfg(test)]
    pub fn note_human_key_released(&mut self) -> Vec<Action> {
        self.wrapper.note_human_key_released();
        self.finish_deferred_double()
    }

    /// A Flow same-letter press held raw until key-up: the tap composes now,
    /// and a hold lands its raw trail (the delete happens after the key is up,
    /// so the compositor's repeat is not cut).
    fn finish_deferred_double(&mut self) -> Vec<Action> {
        let Some(want) = self.wrapper.finish_deferred_double() else {
            return Vec::new();
        };
        debug_log::log("buf exp=double released=1");
        self.per_key_coalesce(want)
    }

    /// The Backspace was forwarded: the application's buffer lost its last
    /// character. The per-key features keyed on `last_char` (em-dash,
    /// double space, the emoji/URL arms) must not fire on the deleted
    /// character — their pair-rewrite would delete real text in front of it
    /// ("a-" BS "-" turned the whole "a-" into "—"). `tail` mirrors the
    /// screen for the raw forwarders, so its last char is the new context;
    /// when it holds nothing of ours the context is unknown and stays empty.
    fn note_backspace_forwarded(&mut self) {
        // A space or tab carries the sentence state of the character before
        // it; deleting it leaves that character before the caret, so the next
        // word still starts a sentence (`chao.  ` Backspace `tieengs`).
        let erased_spacing = matches!(self.last_char, Some(' ' | '\t'));
        // A double-space period is part of the landed region (`. `): erasing
        // the word after it returns the caret to that space, so the next
        // space still sees it. A plain earlier word/separator keeps the old
        // None behavior that leaves two spaces alone.
        let after_double_space = self.landed_double_space && self.landed_region.ends_with(". ");
        self.last_char = self.tail.chars().last().or_else(|| {
            after_double_space
                .then(|| self.landed_region.chars().last())
                .flatten()
        });
        self.tail_ends_word = false;
        if !erased_spacing {
            self.capitalize_next = false;
            self.sentence_end = false;
        }
        // A Backspace ends the word whose first key asked for the capital; a
        // restored earlier word must not inherit that decision (`a.b` two
        // Backspaces then a key gave `A ` in Flow against `a ` elsewhere).
        self.cap_word = false;
        // The deleted character invalidates pending URL evidence too.
        self.scheme_pending = false;
        self.www_pending = false;
        // A Backspace that erased the whole raw-forward span kills the
        // bypass: terminators were the only release, so deleting a word
        // typed after `:` left every following letter raw until space/enter.
        // A partial delete keeps it — the word is still on screen.
        if (self.url_word || self.emoji_word) && self.tail.chars().count() <= self.raw_word_start {
            self.url_word = false;
            self.url_span = false;
            self.emoji_word = false;
            self.raw_word_start = 0;
        }
    }

    /// Reopen the last cleanly committed word from bamboo-core's own stash
    /// when its composition still matches `screen`; a mismatch resets the
    /// wrapper so the caller can fall back to re-tracking the screen.
    fn reopen_from_stash(&mut self, screen: &str) -> bool {
        match self.wrapper.reopen_last_committed() {
            Some(shown) if shown == screen => true,
            Some(_) => {
                self.wrapper.reset();
                false
            }
            None => false,
        }
    }

    /// Reopen a landed word by its displayed screen text. With the
    /// experimental switch on, try bamboo-core's stashed original
    /// transformations first; the screen re-encoder stays the fallback and
    /// the only path when the switch is off.
    fn reopen_screen(&mut self, screen: &str) -> bool {
        if screen.is_empty() {
            return false;
        }
        if self.reopen_last_committed && self.reopen_from_stash(screen) {
            return true;
        }
        self.wrapper.retrack_from_screen(screen)
    }

    /// Bring a landed inline word back live from its screen text. Returns
    /// true when the screen retracked and the reopen state is armed for the
    /// next key; Flow and OFF own no reopen record here.
    fn reopen_inline_word(&mut self, mode: Mode, word: &str) -> bool {
        if word.is_empty() || self.wrapper.has_composition() {
            return false;
        }
        if mode == Mode::Preedit {
            let screen = if self.charset == Charset::Unicode || self.reopen_plain {
                word.to_string()
            } else {
                crate::bamboo_wrapper::decode(self.charset, word)
            };
            if self.reopen_screen(&screen) {
                let raw = self.wrapper.raw().to_string();
                self.wrapper.reset();
                self.tail.clear();
                self.landed_region.clear();
                self.landed_region_ends_word = false;
                self.landed_double_space = false;
                self.region_plain = false;
                self.idle_committed = Some((raw, word.to_string(), true));
                self.reopen_word = None;
                self.reopen_restored = false;
                self.reopen_plain = false;
                self.reopen_raw_screen = false;
                self.reopen_erasing = true;
                self.note_backspace_forwarded();
                self.note_retone_after_backspace();
                return true;
            }
            // A failed retrack leaves the wrapper replayed; reset it so the
            // next key does not compose from it.
            self.wrapper.reset();
            self.release_word_mode();
            return false;
        }
        if matches!(mode, Mode::Surrounding | Mode::ForwardBackspace) {
            if self.reopen_screen(word) {
                // The screen holds the legacy encoding, not the Unicode word:
                // the next edit deletes by it.
                self.tail = encode(self.charset, word);
                self.word_mode = Some(mode);
                // A raw-restored screen (`useo`) must stay raw through the
                // mark-first Backspace models, not recompose `s` into `úe`.
                if self.reopen_raw_screen {
                    self.wrapper.note_screen_raw();
                    self.reopen_raw_screen = false;
                }
                self.landed_region.clear();
                self.landed_region_ends_word = false;
                self.landed_double_space = false;
                self.region_plain = false;
                // Remember the screen word while it is still live: a
                // Backspace that cannot compose the shortened screen releases
                // the composition and keeps shortening the record instead.
                self.reopen_word = Some(word.to_string());
                self.reopen_restored = true;
                self.reopen_erasing = true;
                self.note_backspace_forwarded();
                self.note_retone_after_backspace();
                return true;
            }
            self.wrapper.reset();
            self.release_word_mode();
        }
        false
    }

    /// Deleting a terminator from the screen with no reopen record left
    /// (the record belonged to the word just erased) brings the word before
    /// that terminator back live from the client's report, the way Flow's
    /// tracked screen already does.
    fn reopen_inline_before_terminator(&mut self, mode: Mode) -> bool {
        if self.wrapper.has_composition() || self.reopen_word.is_some() || self.reopen_restored {
            return false;
        }
        let Some((text, cursor)) = self.surrounding.clone() else {
            return false;
        };
        let prefix: String = text.chars().take(cursor as usize).collect();
        let mut chars = prefix.chars();
        let Some(last) = chars.next_back() else {
            return false;
        };
        // An editing key (Enter, Tab) closes the word; erasing its newline
        // must not bring the word back live (`aa ` Backspace Enter Backspace
        // `s` typed `ấ` in Preedit and Flow against `âs` inline).
        if !crate::bamboo_wrapper::is_word_terminator(last) || matches!(last, '\n' | '\r' | '\t') {
            return false;
        }
        let before: String = chars.collect();
        let word: String = before
            .chars()
            .rev()
            .take_while(|c| !c.is_whitespace() && !crate::bamboo_wrapper::is_word_terminator(*c))
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        if word.is_empty() {
            return false;
        }
        self.reopen_inline_word(mode, &word)
    }

    /// A Backspace that reopened the word before its terminator: keep the
    /// application's own delete and refresh the strip for the live word.
    fn backspace_reopened_word_actions(&mut self, mode: Mode) -> Option<Vec<Action>> {
        if mode == Mode::Preedit {
            return None;
        }
        let mut actions = vec![Action::Forward];
        actions.extend(self.suggest_step_after_erase());
        Some(actions)
    }

    /// Backspace over the composition. Returns `None` when there is nothing
    /// composed, so the application handles the key itself.
    pub fn backspace(&mut self) -> Option<Vec<Action>> {
        // The user is deleting, not rewriting: the completion selection's extra
        // key belongs to our own rewrite and must never ride this key. Chrome's
        // search box showed why — `push` + Backspace came out `pusú`, because
        // the standing suggestion made the delete spend a character of our own.
        self.completion_selection = false;
        // A press while the key is already down is the auto-repeat of a held
        // Backspace: the one case a relayed client's pass-through drops.
        let repeating = self.backspace_down;
        // The key is physically down until the server reports the release.
        self.backspace_down = true;
        // The idle-commit clock, like process_char.
        if self.idle_commit_delay_ms() > 0 {
            self.last_key_at = Some(Instant::now());
        }
        // A word in flight follows the word-mode lock: a mid-word mode
        // re-resolution (capability flip, inline suggestions) must not send
        // the Backspace down a different branch than the keys around it —
        // process_char locks for the same reason. With no composition there
        // is no lock, and resolving here must not create one.
        let mode = if self.wrapper.has_composition() {
            self.key_mode()
        } else {
            self.effective_mode()
        };
        // A shorthand that landed on its last key: this Backspace takes the
        // expansion back to the raw keys without the last one. When the
        // revert needs injected Backspace presses, it waits for this key's
        // release: injected presses sent while the same key is held never
        // reach the application (Google Docs: the delete burst timed out and
        // the commit landed on top of the old word).
        self.inline_macro_preview = None;
        if let Some(revert) = self.macro_revert.take() {
            if self.revert_waits_for_release(revert.mode) {
                // The press is consumed here, so there is no own delete to
                // let land first: the rewrite is ready as soon as the key is
                // up (the stored instant only anchors the missed-release
                // fallback).
                self.deferred_macro_revert = Some((Instant::now(), revert));
                return Some(Vec::new());
            }
            return Some(self.revert_macro(revert));
        }
        // A fresh press while the previous macro revert waited for its key
        // release applies the revert and still owns this delete; swallowing
        // it left the reverted last key behind (`vn` + two quick Backspaces).
        if !repeating {
            if let Some((_, revert)) = self.deferred_macro_revert.take() {
                let mut actions = self.revert_macro(revert);
                self.backspace_down = false;
                match self.backspace() {
                    Some(mut rest) => {
                        actions.append(&mut rest);
                        return Some(actions);
                    }
                    None => {
                        actions.push(Action::Forward);
                        return Some(actions);
                    }
                }
            }
        }
        // A held Backspace's repeats wait too: the revert lands on release.
        if self.deferred_macro_revert.is_some() || self.deferred_inline_backspace.is_some() {
            return Some(Vec::new());
        }
        // Vietnamese processing is off; the app owns the Backspace.
        if mode == Mode::Off {
            return None;
        }
        self.macro_blocked = true;
        // The tone-skip belongs to committed-text transports: the uinput
        // modes show the raw keys, and a skipped tone would desync the
        // screen from the wrapper. They keep the unikey undo.
        self.wrapper.set_backspace_tone(if mode == Mode::Flow {
            BackspaceToneConfig::UnikeyWalk
        } else {
            self.backspace_tone
        });
        self.wrapper
            .set_take_tone_key_back(!self.backspace_tone_follow_style);
        // One Backspace inside a word the restore gave back to its keys: the
        // screen holds those keys, so the press deletes the last one and the
        // rest recomposes, with no tone model applied — there is no visible
        // mark to take back. `ues` used to reach `ú` in the preedit and `uue`
        // in the committing modes with the tone-key dropdown on.
        let first_after_key = self.last_was_key;
        self.last_was_key = false;
        let allowed_model = matches!(self.backspace_tone, BackspaceToneConfig::WholeCharRestore)
            || (matches!(self.backspace_tone, BackspaceToneConfig::WholeChar)
                && !self.backspace_tone_follow_style);
        let english_word = is_english_word(&self.model, self.wrapper.raw());
        let raw_reverted = allowed_model
            && first_after_key
            && self.prev_screen_valid
            && !self.prev_screen.is_ascii()
            && !self.prev_screen.contains(' ')
            && !self.wrapper.raw().is_empty()
            && !self.wrapper.raw().chars().any(|c| c.is_ascii_digit())
            && (self.preedit_shows_keys
                || self.wrapper.screen_holds_raw_keys()
                || self.wrapper.output() == self.wrapper.raw());
        if self.wrapper.restored_word_live() || raw_reverted {
            // An English word the model knows (`cheese`, `there`) is the user's
            // own text, not a Vietnamese word a stray key hurt: the press
            // deletes one character of it like an editor.
            return Some(self.backspace_restored(
                mode,
                first_after_key && allowed_model && !english_word,
                first_after_key && allowed_model,
            ));
        }
        // Flow: the application owns the on-screen text under the per-key
        // display, so the Backspace passes through with a reverse-mapped
        // raw buffer — the user's real key, the one transport the relay
        // never drops — and bamboo follows so the composition stays
        // tracked (unikey convention: Backspace undoes the last raw key).
        if mode == Mode::Flow {
            let mut actions = self.backspace_per_key();
            // Experimental retone: every Flow path that leaves the caret
            // behind a committed word arms it, including the early plain
            // pass-through returns inside `backspace_per_key`.
            self.note_retone_after_backspace();
            // The erased word is still on screen and still served per key, so
            // the word-mode lock has to hold: the word end released it, and
            // everything downstream reads it — the pick's erase transport and
            // its Alt deferral. Left unlocked, a pick fell back to the
            // configured mode and, on a Preedit config with a Flow rule,
            // committed without erasing ("xin chaochào").
            if !self.current_word().is_empty() {
                self.word_mode = Some(Mode::Flow);
            }
            // The Backspace changed the screen word: the strip follows it
            // down (list for the shorter word, hide once it is gone) — the
            // same contract as the other modes' Backspace arms.
            actions.extend(self.suggest_step_after_erase());
            actions.extend(self.preview_macro_after_backspace(mode));
            process::merge_adjacent_actions(&mut actions);
            return Some(actions);
        }
        let edit = self.wrapper.backspace();
        // A Backspace the composition could not express: the word stops
        // composing. When it lived in the preedit the application has none of
        // it yet, so it is committed first and the key that follows deletes
        // one character of it (`toool` + Backspace leaves `tooo`).
        if edit.is_none() {
            if let Some(text) = self.wrapper.take_released() {
                // The word is the application's now: nothing of it is ours to
                // erase or rewrite, so a key typed next appends instead of
                // rebuilding the word over it (`tooool` + Backspace + `s` is
                // `tooos`, not `s`).
                self.tail.clear();
                self.landed_region.clear();
                self.landed_region_ends_word = false;
                self.landed_double_space = false;
                self.region_plain = false;
                // The released text sits between the old terminator and the
                // caret now: the word before that terminator can no longer
                // be reopened by a later Backspace. A reopened word being
                // shortened instead keeps its raw record for the next press.
                if self.reopen_restored {
                    let word = self.reopen_word.take().unwrap_or_default();
                    let remaining = replace_tail(&word, 1, "");
                    if remaining.is_empty() {
                        self.reopen_restored = false;
                    } else {
                        self.reopen_word = Some(remaining);
                    }
                } else {
                    // Keep the shorter screen word so the next Backspace can
                    // retrack what remains live (`owg` -> `ow` -> `o`), as
                    // Flow's tracked screen already does. A typed key drops it.
                    let remaining = replace_tail(&text, 1, "");
                    if remaining.is_empty() {
                        self.reopen_word = None;
                        self.reopen_restored = false;
                    } else {
                        self.reopen_word = Some(remaining);
                        self.reopen_restored = true;
                    }
                    self.reopen_plain = false;
                    self.reopen_raw_screen = false;
                    // The released word shrinks as literal screen text; once
                    // it is gone the next Backspace may reopen the word
                    // before its terminator from the report (Telex 2 / W
                    // restored words often never retrack on the way down).
                    self.reopen_erasing = self.reopen_restored;
                }
                self.reopen_literals = 0;
                self.release_word_mode();
                self.note_backspace_forwarded();
                if mode == Mode::Preedit {
                    self.preedit_visible = false;
                    let committed = encode(self.charset, &text);
                    debug_log::log(&format!("del mode=preedit why=released mode={mode:?}"));
                    return Some(vec![
                        Action::HidePreedit,
                        Action::Commit(committed),
                        Action::Forward,
                    ]);
                }
                debug_log::log(&format!("del mode=forward why=released mode={mode:?}"));
                return None;
            }
        }
        let Some(edit) = edit else {
            // Nothing composed: the application deletes one of its own
            // characters, so the tracked tail has to shrink with it. Left
            // stale, the next macro rewrite deleted more characters than the
            // client held (an out-of-range delete, mutter aborts on it).
            // Nothing composed: the application deletes one of its own
            // characters. A relayed client that reports no text never sees
            // the pass-through press of a held key (measured: 91 presses, no
            // deletion, until the key was released), so the repeat is sent as
            // a forwarded key event instead. The first press of the hold keeps
            // the pass-through exactly as before.
            // Measured in the owner's logs for a terminal and for Firefox in
            // three modes: the repeat presses reach the engine, the app deletes
            // one character and then ignores the rest until the key is released
            // (86 presses, one deletion) — the report of that app's own text
            // proves the deletion, not the pass-through. A key the engine sends
            // itself does land there.
            // Deleting a word terminator brings the word before it back live,
            // the way Flow's tracked region does: the screen already holds
            // the word, so the next key edits it instead of starting fresh.
            // Taken only when the press reaches the terminator: a press that
            // deletes our own composed word, or a literal typed after the
            // terminator, leaves the record standing.
            if self.reopen_word.is_some() && self.reopen_literals > 0 {
                self.reopen_literals -= 1;
            } else if let Some(word) = self.reopen_word.take() {
                if self.reopen_restored {
                    let remaining = replace_tail(&word, 1, "");
                    if !remaining.is_empty() && self.reopen_inline_word(mode, &remaining) {
                        return self.backspace_reopened_word_actions(mode);
                    }
                    if remaining.is_empty() {
                        self.reopen_restored = false;
                    } else {
                        self.reopen_word = Some(remaining);
                        self.release_word_mode();
                    }
                } else if self.reopen_inline_word(mode, &word) {
                    return self.backspace_reopened_word_actions(mode);
                } else {
                    // The landed word is raw-restored screen text
                    // (`uwuw`): keep it and shorten it one character per
                    // Backspace until a retrackable screen remains.
                    self.reopen_word = Some(word);
                    self.reopen_restored = true;
                    self.release_word_mode();
                }
            }
            // A Backspace over an idle-committed word whose re-entry is
            // waiting: erase the committed word and show the shortened
            // composition, so the next key keeps editing it. Without the
            // protocol delete the plain pass-through below stays.
            if let Some((raw, committed, reopened)) = self.idle_committed.take() {
                let need = committed.chars().count() as u32;
                if mode == Mode::Preedit && self.preedit_reentry_delete_ok(need, reopened) {
                    self.wrapper.replay_raw(&raw);
                    if let Some(edit) = self.wrapper.backspace() {
                        let text = self.preedit_text();
                        let mut actions = Vec::new();
                        if need > 0 {
                            actions.push(Action::DeleteBefore(need));
                        }
                        if text.is_empty() {
                            self.preedit_visible = false;
                        } else {
                            self.preedit_visible = true;
                            let text = self.preedit_display(&text);
                            let cursor = text.chars().count() as u32;
                            actions.push(Action::UpdatePreedit { text, cursor });
                        }
                        let _ = edit;
                        self.note_backspace_forwarded();
                        actions.extend(self.suggest_step_after_erase());
                        return Some(actions);
                    }
                    self.wrapper.reset();
                    if reopened {
                        let remaining = replace_tail(&committed, 1, "");
                        if !remaining.is_empty() {
                            self.reopen_word = Some(remaining);
                            self.reopen_restored = true;
                        }
                    }
                } else {
                    self.idle_committed = Some((raw, committed, reopened));
                }
            }
            let forward_repeat =
                repeating && self.forward_repeat_delete && self.injection_forbidden();
            if !forward_repeat && self.reopen_erasing && self.reopen_inline_before_terminator(mode)
            {
                return self.backspace_reopened_word_actions(mode);
            }
            if forward_repeat {
                debug_log::log(&format!("del mode=forward why=repeat mode={mode:?}"));
            } else {
                debug_log::log(&format!("del mode=forward why=empty mode={mode:?}"));
            }
            self.tail = replace_tail(&self.tail, 1, "");
            self.note_backspace_forwarded();
            // Experimental retone: the caret was backed out of the text after
            // a word, so a tone key typed now fixes that word instead of
            // starting a new one (`Xin chao` + `f` -> `Xin chào`).
            self.note_retone_after_backspace();
            // The user is erasing an idle-committed word — re-entering it
            // would resurrect text they are deleting.
            self.idle_committed = None;
            if forward_repeat {
                // A real key event, never `Action::Forward`: that one emits
                // nothing and the server turns it into the same pass-through
                // the relay drops (measured: 399 repeats and not one character
                // deleted). Always the forwarded key event: an injected
                // Backspace works on Google Docs but its echo takes ~60 ms,
                // and the burst buffer holds the next 30 ms repeat until it
                // arrives, halving the hold's delete rate (measured in the
                // owner's log: one delete per ~60 ms against ~30 ms in Flow).
                return Some(vec![Action::ForwardBackspaces(1)]);
            }
            return None;
        };
        if self.reopen_restored {
            self.reopen_word = None;
            self.reopen_restored = false;
        }
        if !self.wrapper.has_composition() {
            self.release_word_mode();
            // Erasing the whole candidate word drops the shortcode flag.
            self.emoji_word = false;
        }
        // A Backspace that emptied the composition leaves the caret right
        // after a committed word: the next tone key repairs that word, as it
        // already does in Flow.
        self.note_retone_after_backspace();
        match mode {
            Mode::Preedit => {
                let logical = self.preedit_text_after_backspace();
                let last = logical.chars().last().or_else(|| self.tail.chars().last());
                self.note_after_erase(last);
                let mut actions = if logical.is_empty() {
                    self.preedit_visible = false;
                    vec![Action::HidePreedit]
                } else {
                    let text = self.preedit_display(&logical);
                    let cursor = text.chars().count() as u32;
                    vec![Action::UpdatePreedit { text, cursor }]
                };
                // The Backspace changed the in-flight word: the strip
                // follows it down (list for the shorter word, or hide once
                // nothing completes it).
                actions.extend(self.suggest_step_after_erase());
                Some(actions)
            }
            // Off is gated above. Keeps the match exhaustive.
            Mode::Off => None,
            Mode::Flow => None,
            Mode::Surrounding | Mode::ForwardBackspace => {
                // This client never described our text (Docs in Chrome), so an
                // engine-side delete only shrinks our model while the screen
                // keeps the word: four Backspaces ate the composition and the
                // fifth was the first the application ever saw. Forward the key
                // and let the application delete its own character — the one
                // transport this editor honours — and keep the model in step
                // through the same bookkeeping the untransportable delete uses.
                // A rewrite (a mark coming back with «Xoá & hoàn dấu») cannot
                // be a forwarded delete: it is held until the key is up, when
                // its injected presses land.
                if self.key_delete_only() && !forwards_delete(mode) {
                    if !edit.insert.is_empty() && self.charset == Charset::Unicode {
                        let actions = self.inline_backspace_rewrite(mode, &edit);
                        self.deferred_inline_backspace = Some((Instant::now(), actions));
                        return Some(Vec::new());
                    }
                    debug_log::log("del mode=forward why=key_delete_only");
                    self.tail = replace_tail(&self.tail, 1, "");
                    self.note_backspace_forwarded();
                    let mut actions = vec![Action::Forward];
                    actions.extend(self.suggest_step_after_erase());
                    return Some(actions);
                }
                if !self.deletes_allowed() && !forwards_delete(mode) {
                    // The delete cannot reach the application: forward the
                    // Backspace so the app deletes the last character itself.
                    // Without a transport the screen holds the raw keys (mark
                    // keys are raw-forwarded, so no tone can move), which is
                    // exactly what the wrapper's raw-key undo models.
                    debug_log::log("del mode=forward why=no_transport");
                    self.tail = replace_tail(&self.tail, 1, "");
                    self.note_backspace_forwarded();
                    // The word the strip is showing changed (or is gone): the
                    // step closes it when the gate no longer allows a pick.
                    let mut actions = vec![Action::Forward];
                    actions.extend(self.suggest_step_after_erase());
                    return Some(actions);
                }
                let mut actions = if self.charset == Charset::Unicode {
                    self.inline_backspace_rewrite(mode, &edit)
                } else {
                    let mut actions = self.rewrite(mode);
                    if !actions.is_empty() && actions != vec![Action::Consumed] {
                        let last = self.tail.chars().last();
                        self.note_after_erase(last);
                    }
                    actions.extend(self.suggest_step_after_erase());
                    actions
                };
                actions.extend(self.preview_macro_after_backspace(mode));
                process::merge_adjacent_actions(&mut actions);
                Some(actions)
            }
        }
    }

    /// Whether a preedit composition is pending that an editing key would
    /// commit right now. On relayed (mutter) contexts the commit and the
    /// forwarded key travel different transports, so a burst of arrow keys
    /// can move the caret before the commit lands — the word is then
    /// inserted mid-text ("em tên tùng" → "etùngm tên").
    pub fn preedit_commit_pending(&mut self) -> bool {
        // The visible preedit itself is what matters: capabilities can flip
        // mid-word and would otherwise make this report false while the word
        // is still on screen.
        !self.wrapper.output().is_empty()
            && (self.preedit_visible || self.effective_mode() == Mode::Preedit)
    }

    /// Commit whatever is composed and clear state. Used before the
    /// application sees a terminator or an editing key, and on a config
    /// reload. A client `Reset` does NOT come here: the preedit is sent with
    /// `IBUS_ENGINE_PREEDIT_COMMIT`, so the client committed the word itself
    /// before the Reset arrived (`on_client_reset`).
    pub fn reset(&mut self) -> Vec<Action> {
        // Decide before hiding: a visible preedit must be committed even when
        // a capability flip resolves the mode to non-preedit now.
        let mode = self.effective_mode();
        let commit_preedit = self.preedit_visible || mode == Mode::Preedit;
        // A Flow Backspace correction is still waiting for its delay: the
        // editing key ends the word now, so the corrected form is the word
        // to finish, not the pre-correction text on screen.
        let deferred_fix = if mode == Mode::Flow {
            self.deferred_fix.take().map(|(_, fix)| fix)
        } else {
            None
        };
        let pending_fix = deferred_fix.is_some();
        let pending = deferred_fix.unwrap_or_else(|| self.wrapper.output().to_string());
        debug_log::log(&format!(
            "ctx reset preedit={} pending={} commit_preedit={commit_preedit}",
            self.preedit_visible,
            !pending.is_empty()
        ));
        let mut actions = Vec::new();
        // In non-preedit modes the text is already in the application; only a
        // preedit composition still needs committing, through the word-end
        // path (macros expand, invalid words restore). Must run before
        // `drop_pending_word` resets the wrapper.
        if commit_preedit && !pending.is_empty() {
            let keys = crate::bamboo_wrapper::WordKeys {
                raw: self.wrapper.raw().to_string(),
                restore: self.wrapper.restore_raw(),
            };
            let valid = self.wrapper.is_valid();
            let valid_prefix = self.wrapper.is_valid_prefix();
            // A shortcode candidate word never word-macro-expands here.
            let candidate = if self.emoji_word {
                CandidateEnd::Word
            } else {
                CandidateEnd::None
            };
            let mut finished = self.on_finish(
                Mode::Preedit,
                pending.clone(),
                keys,
                valid,
                valid_prefix,
                candidate,
            );
            finished.retain(|a| !matches!(a, Action::Forward));
            actions.extend(finished);
        } else if !pending.is_empty() {
            // The committing modes write their text key by key, so Enter, Tab
            // and a caret key left the composed shape on screen where a space
            // would have given the keys back: `yes` then Enter stayed `ýe`.
            // The word end answers the same question here, and a word that
            // needs no rewrite emits nothing.
            if mode != Mode::Off {
                let keys = crate::bamboo_wrapper::WordKeys {
                    raw: self.wrapper.raw().to_string(),
                    restore: self.wrapper.restore_raw(),
                };
                let valid = self.wrapper.is_valid();
                let valid_prefix = self.wrapper.is_valid_prefix();
                let mut finished = if mode == Mode::Flow {
                    // Flow has already written the word through its per-key
                    // batch; ending on an editing key goes through the same
                    // coalesce as a space, without the terminator, so a
                    // pending correction or auto-restore rewrites the screen
                    // instead of appending the word a second time.
                    let old_word_chars = if pending_fix {
                        // Replace the word currently on screen: the pending
                        // correction is the new text, not the old word's
                        // length. Keep a tracked prefix only when the
                        // correction is word-local (`chaoff` + Enter).
                        let keep_prefix = !self.tail_prefix.is_empty()
                            && self.tail.starts_with(self.tail_prefix.as_str())
                            && !pending.starts_with(self.tail_prefix.as_str());
                        let prefix_len = if keep_prefix {
                            self.tail_prefix.chars().count()
                        } else {
                            0
                        };
                        self.tail.chars().count().saturating_sub(prefix_len)
                    } else {
                        encode(self.charset, &pending).chars().count()
                    };
                    self.on_finish_uinput(
                        mode,
                        pending.clone(),
                        keys,
                        (valid, valid_prefix),
                        None,
                        old_word_chars,
                    )
                } else {
                    let candidate = if self.emoji_word {
                        CandidateEnd::Word
                    } else {
                        CandidateEnd::None
                    };
                    self.on_finish(mode, pending.clone(), keys, valid, valid_prefix, candidate)
                };
                finished.retain(|a| !matches!(a, Action::Forward));
                actions.extend(finished);
            }
        }
        let last = self.tail.chars().last();
        actions.extend(self.drop_pending_word(true));
        if mode == Mode::Flow {
            if let Some(c) = last {
                self.note_char(c);
            }
        }
        actions
    }

    /// Clear the composition and all word state WITHOUT committing anything.
    /// Used on a client `Reset` and a focus change, where the client has
    /// already committed the preedit itself (`IBUS_ENGINE_PREEDIT_COMMIT`).
    ///
    /// `hide_preedit` is false on a focus change: the client owns the preedit
    /// display there and clears it itself, and our own `HidePreedit` can arrive
    /// before the client's commit in clients that handle `FocusOut` first —
    /// it would wipe the very word they are about to commit. ibus-bamboo's
    /// `FocusOut` is a no-op for the same reason.
    pub fn drop_pending_word(&mut self, hide_preedit: bool) -> Vec<Action> {
        self.wrapper.reset();
        let mut actions = if hide_preedit {
            self.hide_if_visible()
        } else {
            let _ = std::mem::take(&mut self.preedit_visible);
            Vec::new()
        };
        self.tail.clear();
        self.reopen_word = None;
        self.flow_unicode_word = None;
        self.landed_after_finish = None;
        self.landed_region.clear();
        self.landed_region_ends_word = false;
        self.landed_double_space = false;
        self.region_plain = false;
        self.deferred_fix = None;
        self.fix_from_tone_key = false;
        self.fix_from_tone_model = false;
        self.undo_key_at = None;
        self.repair_delete = None;
        self.release_word_mode();
        self.macro_blocked = false;
        self.url_word = false;
        self.url_span = false;
        self.scheme_pending = false;
        self.www_pending = false;
        self.emoji_word = false;
        self.raw_word_start = 0;
        self.idle_committed = None;
        self.macro_revert = None;
        self.inline_macro_preview = None;
        self.deferred_macro_revert = None;
        self.deferred_inline_backspace = None;
        self.held_inject_actions.clear();
        self.held_inject_at = None;
        // The experimental retone belongs to the caret move that just happened:
        // any editing key or reset ends it (an arm that outlived the move let a
        // plain letter through to the application, measured live).
        self.pending_retone = None;
        if self.retone.is_on() {
            self.retone_armed_at = None;
            self.retone_armed_click = false;
        }
        self.prev_committed_word = None;
        self.last_committed_word = None;
        // The strip rides the in-flight word; the word is gone here, and a
        // strip left open would offer candidates for text that no longer
        // exists. The lookup-table hide, unlike the preedit one, is safe on
        // focus loss — the client does not own that display.
        if std::mem::take(&mut self.suggest_open) {
            actions.push(Action::HideCandidates);
        }
        actions
    }

    /// End the in-flight word because the app-rule picker is opening (the
    /// pick must never land mid-composition: apply_config on a live word
    /// desynced tail and wrapper — lost letters, duplicated words). Preedit
    /// clients hold nothing on the wire yet — the preedit is only a display —
    /// so the composed text commits here, exactly what is shown; inline
    /// clients already hold their raw characters, so only the bookkeeping
    /// drops and the screen keeps what it shows.
    pub fn end_word_for_picker(&mut self) -> Vec<Action> {
        let mut actions = Vec::new();
        if self.preedit_visible {
            let logical = self.preedit_text();
            let text = self.preedit_display(&logical);
            if !text.is_empty() {
                actions.push(Action::Commit(text));
            }
        }
        // Flow's last batch may still be parked: land it before the picker's
        // glyph commits at the caret, or the tail text flushes after the
        // glyph and the word reads `ch` glyph `ào` (the same order rule the
        // pick enforces before its erase).
        if let Some((_, text)) = self.per_key_park.take() {
            actions.push(Action::CommitNow(text));
        }
        actions.extend(self.drop_pending_word(true));
        actions
    }

    /// Bookkeeping for text the server commits outside the key path (the
    /// pickers' insertions): `last_char` and the capitalize window must
    /// follow what the application received, or the next word mis-reads
    /// the context — a pick right after a literal ':' would leave the emoji
    /// shortcode branch armed and the next word would type raw.
    pub fn note_committed(&mut self, text: &str) {
        if let Some(c) = text.chars().last() {
            self.note_char(c);
        }
    }

    /// The single gate every strip branch consults: the switch on and a mode
    /// whose delete transport can rewrite the held word. The pick keys are
    /// `Alt`+digits and `` ` ``, so no preset's digit tone keys are in the
    /// way.
    /// Whether the strip may open for a word served in `mode`: preedit owns
    /// its display (the client holds nothing on the wire — the pick commits
    /// over it), the inline modes hold the composed text in the application
    /// — a pick rewrites it, so the mode's own delete transport must be able
    /// to. Without one the strip never opens: a pick would duplicate the
    /// word the field already shows.
    fn strip_possible(&self, mode: Mode) -> bool {
        match mode {
            Mode::Preedit => true,
            Mode::Surrounding => self.deletes_allowed(),
            // Forwarded Backspace keys reach every client — that is the
            // mode's whole delete contract.
            Mode::ForwardBackspace => true,
            Mode::Flow => self.uinput_available,
            Mode::Off => false,
        }
    }

    fn suggest_active(&self) -> bool {
        self.suggest_words && self.strip_possible(self.word_mode.unwrap_or(self.mode))
    }

    /// The context bonus for the in-flight word's prefix range: the last
    /// committed word's bigram rows whose follower sits inside the range,
    /// keyed by row id. A keyed row outranks the strangers of its band —
    /// typing `c` right after `xin ` keeps `chào` at the top of the c*
    /// rows, however frequent the others are. Empty without a model, a
    /// context word, or a context that is not a model token.
    fn context_pairs(
        &self,
        model: &crate::predict::PredictModel,
    ) -> std::collections::HashMap<u32, u32> {
        let Some(last) = self.last_committed_word.as_deref() else {
            return std::collections::HashMap::new();
        };
        let Some(id) = model.id_of(last) else {
            return std::collections::HashMap::new();
        };
        model.bigram_iter(id).collect()
    }

    /// The state-A candidate list for the in-flight word — the MODEL only,
    /// no table completions and no corrections on any path. Page 1 has a fixed shape, so the digits `1`-`5` always
    /// mean the same thing:
    ///
    /// * slots 1-3 — single words: the model's VN syllables for the toneless
    ///   prefix (context bonus first, then unigram frequency), then its EN
    ///   rows on a pure-ASCII prefix (`hel` offers `hello`; `hè` excludes EN
    ///   outright);
    /// * slot 4 — the strongest compound, two or three words (`sinh` shows
    ///   `sinh viên`);
    /// * slot 5 — a keyword-matching emoji when the word has one, else the
    ///   second compound.
    ///
    /// Past slot 5 the leftovers follow in the same band order, for the
    /// strip's pages. The learning bonus (the personalization task) stays
    /// inside these bands too — it reorders within a band, never across one.
    /// One builder for the strip emit and the pick path, so the two can
    /// never drift apart: the pick indexes into the list the strip emitted.
    fn state_a_candidates(&self, word: &str) -> Vec<String> {
        let cap = crate::suggest::MAX_CANDIDATES;
        // A strip pinned to one language never asks the other band: an
        // English-only editor keeps its slots for English instead of the
        // Vietnamese syllables of a half-typed word.
        let wants = |language| self.suggest_language == language;
        let (singles, compounds) = if wants(crate::config::SuggestLanguageConfig::English) {
            (Vec::new(), Vec::new())
        } else {
            self.vn_material(word)
        };
        let en = if wants(crate::config::SuggestLanguageConfig::Vietnamese) {
            Vec::new()
        } else {
            self.en_candidates(word)
        };
        // A prefix the model knows nothing about is a mistyped word: the
        // embedded syllable table's distance-1 neighbours ("sinhh" finds
        // "sinh") fill the slots the model left empty. The table scan is the
        // only edit-distance work on the key path, so it runs only here —
        // and only when no band matched, or its near misses would bury the
        // rows the model does know (`hel` losing `hello` to `hè`).
        let corrections: Vec<(String, u32)> = if singles.is_empty()
            && compounds.is_empty()
            && en.is_empty()
            && !wants(crate::config::SuggestLanguageConfig::English)
            && word.chars().count() >= 3
        {
            crate::suggest::SuggestTable::embedded()
                .candidates_within(word, 1)
                .into_iter()
                .map(|candidate| (candidate.word, candidate.freq))
                .filter(|(candidate, _)| candidate != word)
                .collect()
        } else {
            Vec::new()
        };
        let mut emoji: Vec<String> = crate::emoji::glyphs_for_word(word)
            .into_iter()
            .take(crate::emoji::STRIP_EMOJI_CAP)
            .map(str::to_string)
            .collect();
        // The word slots in order of how common each candidate is: the
        // model's own counts decide, so a strong compound like `sinh viên`
        // outranks the rare `sính` spellings of the same prefix, and inside
        // its own band a common English word outranks a rare one. The VN
        // band stays ahead of the EN band: mixed by count alone, the short
        // prefixes drown in English (`h` offered he/have/has, no Vietnamese
        // at all in the probe).
        let mut words: Vec<Rated> = singles.into_iter().chain(compounds).collect();
        words.extend(
            corrections
                .into_iter()
                .map(|(surface, freq)| (surface, 0, freq)),
        );
        // The personal picks multiply that commonness: a word the user keeps
        // picking climbs inside its band, while a far more common one keeps
        // its lead until the picks add up.
        let picks = self.picks.as_ref();
        let context = self.last_committed_word.as_deref();
        let score = |row: &Rated| f64::from(row.2) * picks.map_or(1.0, |p| p.lift(&row.0, context));
        words.sort_by(|a, b| {
            b.1.cmp(&a.1)
                .then_with(|| {
                    score(b)
                        .partial_cmp(&score(a))
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .then_with(|| a.0.cmp(&b.0))
        });
        // The EN band keeps following the VN one (see above), ranked the same
        // way.
        words.extend(en);
        // Page 1: the most common words, the keyword emoji holding the last
        // slot. No padding — a thin prefix shows a short page instead of an
        // empty slot.
        let word_slots = if emoji.is_empty() {
            crate::suggest::STRIP_PAGE_SIZE
        } else {
            crate::suggest::STRIP_PAGE_SIZE - 1
        };
        let mut out: Vec<String> = Vec::new();
        let mut rest: Vec<String> = Vec::new();
        let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
        for (surface, _, _) in words {
            // One listing per surface: the same word reaches the list from
            // two bands or from the compound stream.
            if !seen.insert(surface.clone()) {
                continue;
            }
            if out.len() < word_slots {
                out.push(surface);
            } else {
                rest.push(surface);
            }
        }
        if !emoji.is_empty() {
            out.push(emoji.remove(0));
        }
        out.extend(rest);
        out.extend(emoji);
        out.truncate(cap);
        out
    }

    /// The model's VN material for the in-flight word as `(single words,
    /// compounds)`, each `Rated` and ranked: the pair count with the landed
    /// context first (typing `xin ch` puts `chào` on top, `196` pairs), the
    /// unigram then deciding the rest — with no context every pair is zero
    /// and commonness alone ranks the list. The prefix match alone filters
    /// language: VN syllables never start an English prefix (`hel` finds
    /// none) and vice versa.
    fn vn_material(&self, word: &str) -> (Vec<Rated>, Vec<Rated>) {
        let Some(model) = self.model.as_ref() else {
            return (Vec::new(), Vec::new());
        };
        let (start, end) = model.prefix_range(word);
        let pairs = self.context_pairs(model);
        let pair_of = |id: u32| pairs.get(&id).copied().unwrap_or(0);
        let mut singles: Vec<(u32, String, u32, u32)> = (start..end)
            .map(|row| row as u32)
            .filter(|&id| model.flags(id) & crate::predict::FLAG_VN_SYLLABLE != 0)
            .map(|id| {
                (
                    id,
                    model.surface(id).to_string(),
                    pair_of(id),
                    model.unigram(id),
                )
            })
            .filter(|(_, surface, _, _)| surface != word)
            // A landed word narrows the band to what the model actually saw
            // after it: no random neighbour of the typed prefix.
            .filter(|&(_, _, pair, _)| pairs.is_empty() || pair > 0)
            .collect();
        singles.sort_by(|a, b| {
            b.2.cmp(&a.2)
                .then_with(|| b.3.cmp(&a.3))
                .then_with(|| a.1.cmp(&b.1))
        });
        let mut compounds: Vec<Rated> = model
            .compounds_for_prefix(&crate::suggest::toneless(word))
            .into_iter()
            .map(|(surface, strength)| {
                let pair = model.id_of(&surface).map_or(0, pair_of);
                (surface, pair, strength)
            })
            .collect();
        compounds.sort_by(|a, b| {
            b.1.cmp(&a.1)
                .then_with(|| b.2.cmp(&a.2))
                .then_with(|| a.0.cmp(&b.0))
        });
        (
            singles
                .into_iter()
                .map(|(_, surface, pair, unigram)| (surface, pair, unigram))
                .collect(),
            compounds,
        )
    }

    /// The EN band: the model's EN-word rows whose toneless key starts with
    /// the typed prefix, the typed word itself excluded. Empty unless the
    /// word is pure ASCII — a Vietnamese letter or tone mark anywhere
    /// excludes EN (`hè` never offers `hello`).
    fn en_candidates(&self, word: &str) -> Vec<Rated> {
        if !word.chars().all(|c| c.is_ascii_alphabetic()) {
            return Vec::new();
        }
        let Some(model) = self.model.as_deref() else {
            return Vec::new();
        };
        let (start, end) = model.prefix_range(&crate::suggest::toneless(word));
        let pairs = self.context_pairs(model);
        let mut rows: Vec<(u32, String, u32, u32)> = (start as u32..end as u32)
            .filter(|id| model.flags(*id) & crate::predict::FLAG_EN_WORD != 0)
            .map(|id| {
                (
                    id,
                    model.surface(id).to_string(),
                    pairs.get(&id).copied().unwrap_or(0),
                    model.unigram(id),
                )
            })
            .filter(|(_, surface, _, _)| surface != word)
            .filter(|&(_, _, pair, _)| pairs.is_empty() || pair > 0)
            .collect();
        // The same rule the VN band follows: the context pair leads, the rest
        // falls back to frequency with the learning bonus riding on it.
        let picks = self.picks.as_ref();
        let context = self.last_committed_word.as_deref();
        let score = |row: &(u32, String, u32, u32)| {
            row.3 as f64 * picks.map_or(1.0, |p| p.lift(&row.1, context))
        };
        rows.sort_by(|a, b| {
            b.2.cmp(&a.2)
                .then_with(|| {
                    score(b)
                        .partial_cmp(&score(a))
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .then_with(|| a.1.cmp(&b.1))
        });
        rows.into_iter()
            .map(|(_, surface, pair, uni)| (surface, pair, uni))
            .collect()
    }

    /// The focused field's IBus content purpose (the server's ContentType
    /// handler). Only the two hidden-entry purposes quiet the strip — and
    /// with it the learning path; typing itself composes exactly the same.
    pub fn set_content_purpose(&mut self, purpose: u32) {
        self.password_quiet = purpose == PURPOSE_PASSWORD || purpose == PURPOSE_PIN;
    }

    /// Whether the focused field is a password/PIN entry (server tests and
    /// debug logging read this; the engine itself consults the flag inline).
    pub fn password_quiet(&self) -> bool {
        self.password_quiet
    }

    /// The strip refresh after a key changed the in-flight word: emit the
    /// word's full candidate list while it has any, hide once the word is
    /// gone or the table offers nothing. Called only where the word really
    /// changed (the Edit/Finish arms, the Backspace path) — a key that
    /// leaves the word untouched must not re-emit and reset the server's
    /// page.
    /// The strip after a Backspace: it follows the shorter word down and
    /// closes once the box holds nothing. The landed-word list (state B) is
    /// the landing surface — reached after an erase it would offer next-word
    /// candidates under an empty input box (`xin ch` erased to nothing listed
    /// `lỗi`, `được`, `phép`).
    fn suggest_step_after_erase(&mut self) -> Vec<Action> {
        // The landed surface ends with the space it came from: a Backspace
        // that takes that space back leaves the caret right after the word,
        // where the next-word list would commit into it ("xin" then a pick
        // of "xinh đẹp" gave "xinxinh đẹp").
        self.strip_landing = false;
        if self.wrapper.output().is_empty() {
            if std::mem::take(&mut self.suggest_open) {
                return vec![Action::HideCandidates];
            }
            return Vec::new();
        }
        self.suggest_step()
    }

    /// The word the screen holds: the composition, or — in a uinput mode
    /// whose per-key batch already landed it — the tail that mirrors that
    /// word on screen. A tail ending in a space is not a word in flight: the
    /// caret sits after the landing space, and the landed list owns it.
    fn current_word(&self) -> String {
        let word = self.wrapper.output();
        if word.is_empty() && !self.tail.is_empty() && !self.tail.ends_with(' ') {
            return self.tail.clone();
        }
        word
    }

    fn suggest_step(&mut self) -> Vec<Action> {
        // A password field: the strip never opens — and with it the accept
        // path (learning) is unreachable. Typing itself is untouched.
        if self.password_quiet {
            if std::mem::take(&mut self.suggest_open) {
                return vec![Action::HideCandidates];
            }
            return Vec::new();
        }
        if !self.suggest_active() {
            // The gate turned off while the strip is up (a config reload mid-
            // word): close it here so no stale strip survives to accept picks.
            if std::mem::take(&mut self.suggest_open) {
                return vec![Action::HideCandidates];
            }
            return Vec::new();
        }
        // The landed-word surface (nothing in flight) is the state-B
        // next-word list; from the FIRST typed letter on, the list is the
        // context+prefix fusion of state A. The old below-two-chars silence
        // was the old full-table scan guard — the model's bounded
        // range scan has no such degenerate case, and a frozen context list
        // that ignores the letter being typed reads as a hung strip.
        let word = self.current_word();
        let state_b = word.is_empty();
        // The landed-word list is the one a single space opens: after any
        // other mark with nothing in flight (`chao`, `.`, a second space) the
        // list would predict the next word of text the punctuation moved on
        // from, so the strip closes instead.
        if state_b && !self.strip_landing {
            if std::mem::take(&mut self.suggest_open) {
                return vec![Action::HideCandidates];
            }
            return Vec::new();
        }
        let items = if state_b {
            self.state_b_candidates(
                self.prev_committed_word.as_deref(),
                self.last_committed_word.as_deref().unwrap_or(""),
            )
        } else {
            self.state_a_candidates(&word)
        };
        if items.is_empty() {
            // Idle keys cost nothing: the hide fires only on the open→closed
            // edge, everything else is a no-op.
            if self.suggest_open {
                self.suggest_open = false;
                return vec![Action::HideCandidates];
            }
            return Vec::new();
        }
        self.suggest_open = true;
        // The box's input line: the word being typed, or — on the state-B
        // surface — the context word the predictions continue.
        let display_word = if state_b {
            self.last_committed_word.clone().unwrap_or_default()
        } else {
            word.clone()
        };
        vec![Action::UpdateCandidates {
            word: display_word,
            items,
        }]
    }

    /// The state-B next-word list for the pair `(prev, last)` — the
    /// interpolated Kneser-Ney ranking of [`scoring::fused_state_b`]: the
    /// pair's trigram rows lead (or the last word's bigram rows when no
    /// pair is known), and the lower tiers join through each tier's gamma,
    /// down to the model's unigram stream. Surfaces only, capped. Empty when
    /// there is no model, the last word is not a model token, or nothing
    /// follows it — the strip then goes quiet.
    fn state_b_candidates(&self, prev: Option<&str>, last: &str) -> Vec<String> {
        let Some(model) = self.model.as_deref() else {
            return Vec::new();
        };
        let Some(id2) = model.id_of(last) else {
            return Vec::new();
        };
        let bigram_rows: Vec<(u32, u32)> = model.bigram_iter(id2).collect();
        let bigram_total: u32 = bigram_rows.iter().map(|(_, c)| c).sum();
        let disc_bigram = model.discounts(2);
        let disc_trigram = model.discounts(3);
        // The pair's trigram rows take the context seat when they exist;
        // otherwise the bigram rows are the context tier and no backoff
        // tier exists (the evaluator's one-token shape).
        let pair = prev
            .and_then(|w| model.id_of(w))
            .map(|id1| model.trigram_iter(id1, id2).collect::<Vec<(u32, u32)>>());
        let (ctx, backoff) = match &pair {
            Some(rows) if !rows.is_empty() => {
                let total: u32 = rows.iter().map(|(_, c)| c).sum();
                (
                    scoring::Tier {
                        rows,
                        total: total as f64,
                        disc: disc_trigram,
                    },
                    scoring::Tier {
                        rows: &bigram_rows,
                        total: bigram_total as f64,
                        disc: disc_bigram,
                    },
                )
            }
            _ => (
                scoring::Tier {
                    rows: &bigram_rows,
                    total: bigram_total as f64,
                    disc: disc_bigram,
                },
                scoring::Tier {
                    rows: &[],
                    total: 1.0,
                    disc: crate::predict::DISCOUNT_FALLBACK,
                },
            ),
        };
        let picks = self.picks.as_ref();
        let lift =
            |id: u32| -> f64 { picks.map_or(1.0, |p| p.lift(model.surface(id), Some(last))) };
        let ids = scoring::fused_state_b(
            ctx,
            backoff,
            scoring::UniStream {
                order: model.uni_order(),
                count: |id| model.unigram(id),
                total: model.uni_total() as f64,
            },
            |x, y| model.surface(x).cmp(model.surface(y)),
            lift,
            crate::suggest::MAX_CANDIDATES,
        );
        ids.into_iter()
            .map(|id| model.surface(id).to_string())
            .collect()
    }

    /// Commit the strip candidate at `index` — the position in the FULL
    /// list the last `UpdateCandidates` carried (the server pages the list
    /// and maps page + label to this global index; the digit never reaches
    /// the engine, so the in-flight word — and the list — still match).
    /// Resets the composition through the same word-end state drop and
    /// records the candidate as the context word. A closed strip or an
    /// out-of-range index is a race between the server's strip state and
    /// the engine's (the word moved on between the last update and the
    /// key): commit nothing rather than a stale or wrong word — the caller
    /// forwards the key instead.
    pub fn accept_candidate(&mut self, index: usize) -> Vec<Action> {
        if !self.suggest_open || self.password_quiet {
            return Vec::new();
        }
        let word = self.current_word();
        if word.is_empty() {
            // State B: nothing is in flight — the strip holds the last
            // committed word's next-word list and the pick commits that
            // word wholesale, then closes the strip.
            return self.accept_state_b(index);
        }
        let Some(candidate) = self.state_a_candidates(&word).into_iter().nth(index) else {
            return Vec::new();
        };
        // The width the screen holds: a legacy charset spells a mark with
        // more characters than the Unicode word (`víe` -> `vi'e` in VIQR),
        // so the count must come off the encoded word — the same model the
        // tail mirrors — or every marked pick in an inline mode is refused
        // and the pick key types into the document.
        let replaced = encode(self.charset, &word).chars().count();
        // Learning records the PICKED candidate — never the keystrokes —
        // with the ranking context (the last committed word) as the pair
        // key. A quiet (password) field never reaches this: the gate above.
        if let Some(picks) = self.picks.as_mut() {
            picks.record_pick(&candidate, self.last_committed_word.as_deref());
        }
        // The candidate replaces the word wholesale: no macro, no
        // auto-restore — exactly what the strip offered. The commit is
        // charset-encoded like every word end. A sentence-start word takes
        // the composition path's own capitalization decision (`cap_word`,
        // recorded at the word's first key), first character only. The word
        // in flight shows the case the user typed (`CHAO`, `Chao`); the
        // strip offers dictionary forms, so the pick carries that pattern
        // over — a caps pick used to come out lowercase (`CHÀO` for `CHAO`,
        // owner, 12/12). The all-caps shape subsumes the capitalize above.
        let word = case_following(&word, &candidate);
        let word = if std::mem::take(&mut self.cap_word) {
            capitalize_first(&word)
        } else {
            word
        };
        let text = format!("{} ", encode(self.charset, &word));
        // The mode the word was served in decides the rewrite: preedit holds
        // nothing on the wire (drop and commit), the inline modes hold the
        // composed text in the application — the pick erases it through the
        // mode's own delete transport first, exactly like the inline word-end
        // rewrites (macro, emoji). Without a transport the commit would land
        // on top of the held word and duplicate it; the strip gate never
        // opens there, and a race is refused rather than committed.
        let mode = self.word_mode.unwrap_or(self.mode);
        if !self.strip_possible(mode) {
            return Vec::new();
        }
        let inline = mode != Mode::Preedit;
        // The erase length comes off the tail (the screen the transports
        // model) — `drop_pending_word` clears it, so read it first. Flow's
        // last batch may still be parked: land it before the erase so the
        // Backspaces count against the screen they model. The tracked tail
        // may carry the literal prefix before the word (`[` from bracket,
        // `". "` from double space, or a fast Flow batch's punctuation);
        // only the word after that prefix is the pick's to erase.
        let held = self
            .tail
            .strip_prefix(self.tail_prefix.as_str())
            .map_or_else(|| self.tail.chars().count(), |rest| rest.chars().count());
        // The width comes off the tail, which mirrors the screen: it has to
        // be exactly the word being replaced. A stale tail (a focus switch,
        // an application that edited its own text) would otherwise erase
        // into the sentence before it — refused rather than committed.
        if inline && held > 0 && held != replaced {
            return Vec::new();
        }
        let parked = if mode == Mode::Flow {
            self.per_key_park.take()
        } else {
            None
        };
        let mut actions = self.drop_pending_word(true);
        if let Some((_, parked_text)) = parked {
            actions.push(Action::CommitNow(parked_text));
        }
        if inline && held > 0 {
            if mode == Mode::Flow {
                // Flow's transport is the injected Backspaces (see the
                // per-key coalesce), paced like every Flow rewrite. A standing
                // browser completion selection takes one of them, and the
                // marker style pays for it the same way every other rewrite
                // does.
                let mut n = held as u32;
                let marker = self.completion_selection_stands() && self.marker_delete();
                if self.completion_selection_stands() {
                    n += 1;
                    self.completion_selection = false;
                }
                actions.push(if marker {
                    Action::InjectMarkerBackspaces(n)
                } else {
                    Action::InjectBackspaces(n)
                });
                let post = self.post_delay_ms();
                if post > 0 {
                    actions.push(Action::PostDelay(post));
                }
            } else {
                actions.push(self.delete_action(mode, held as u32, text.chars().count()));
            }
        }
        // The context word is the commit as it landed — like `on_finish`
        // recording the word as Finish carried it, capital included. The
        // space rides the commit (ibus intelligent pinyin's shape: a pick
        // ends the word and the next one starts fresh), so the context stays
        // the bare word for the next round's ranking.
        self.prev_committed_word = self.last_committed_word.take();
        self.last_committed_word = Some(word);
        // The candidate's last char (the space) is now on screen: keep the
        // capitalize window and `last_char` in step, like every committed
        // word — a space re-opens the em-dash/double-space windows.
        self.note_committed(&text);
        actions.push(Action::Commit(text));
        actions
    }

    /// The state-B pick: nothing is in flight, so the candidate commits
    /// wholesale — a plain commit, no delete transport exists or is needed —
    /// and becomes the next context word. The strip closes: a pick ends the
    /// session, and a next-word list would appear only after the user types.
    fn accept_state_b(&mut self, index: usize) -> Vec<Action> {
        let Some(context) = self.last_committed_word.clone() else {
            return Vec::new();
        };
        let Some(candidate) = self
            .state_b_candidates(self.prev_committed_word.as_deref(), &context)
            .into_iter()
            .nth(index)
        else {
            return Vec::new();
        };
        // The pair (context, picked) is exactly what the state-B bonus reads.
        if let Some(picks) = self.picks.as_mut() {
            picks.record_pick(&candidate, Some(&context));
        }
        let text = format!("{} ", encode(self.charset, &candidate));
        // The pick's trailing space re-opens the em-dash/double-space
        // windows like every committed word.
        self.note_committed(&text);
        let mut actions = vec![Action::Commit(text)];
        self.prev_committed_word = self.last_committed_word.take();
        self.last_committed_word = Some(candidate);
        // The pick ends the strip: the list after a pick is the next word's
        // guess, and the owner wants it gone until the next letter asks for
        // one (it used to chain in place).
        self.suggest_open = false;
        actions.push(Action::HideCandidates);
        actions
    }

    /// The client `Reset` method. GTK fires it when the user clicks in a text
    /// field and on focus changes. The preedit is sent with
    /// `IBUS_ENGINE_PREEDIT_COMMIT`, so GTK has already committed the pending
    /// word to the field itself before this Reset arrives — committing again
    /// here would duplicate it. Only the internal composition is cleared,
    /// exactly like ibus-bamboo's `Reset`.
    pub fn on_client_reset(&mut self) -> Vec<Action> {
        debug_log::log("buf drop why=client_reset");
        // The reset drops the old word and the old arm; a click in the text
        // field is the one caret move no key reports, so it arms after.
        let actions = self.drop_pending_word(true);
        self.note_caret_click();
        actions
    }

    /// The client `FocusOut`/`Disable`/`FocusOutId`. The preedit is sent with
    /// `IBUS_ENGINE_PREEDIT_COMMIT`, so the client commits the pending word
    /// itself on the way out and clears its own preedit display; the engine
    /// only discards its internal composition — no commit, and no HidePreedit,
    /// which in clients that handle `FocusOut` before committing could arrive
    /// first and wipe the very word they are about to commit (ibus-bamboo's
    /// `FocusOut` is a no-op for the same reason).
    pub fn focus_out(&mut self) -> Vec<Action> {
        // The purpose belongs to the field we just left: without this, one
        // password field would quiet every later normal field until the
        // daemon happened to resend a ContentType.
        self.password_quiet = false;
        debug_log::log("buf drop why=focus_out");
        self.drop_pending_word(false)
    }

    /// Server-loop tick: flush deferred commits whose injected-key echoes
    /// never came back — the uinput rewrite's commit would otherwise never
    /// land when the user simply stops typing (the word stays raw latin).
    /// With `idle_commit` on, a preedit word left alone past the configured
    /// pause commits here too, through the normal word-end path (macros,
    /// auto-restore, capitalization — exactly like a terminator); the next
    /// word character can re-enter the composition via `idle_committed`.
    pub fn tick(&mut self) -> Vec<Action> {
        let mut actions = Vec::new();
        // Pick files flush on tick — the key path never writes — and
        // re-read when a file moved underneath us (external edit, the
        // GUI's clear button).
        if let Some(picks) = self.picks.as_mut() {
            picks.flush();
            picks.reload_if_changed();
        }
        let mut held_flushed = false;
        if !self.held_inject_actions.is_empty() {
            let overdue = self
                .held_inject_at
                .is_some_and(|at| at.elapsed() >= Duration::from_millis(Self::DEFERRED_FIX_MS * 4));
            if !self.backspace_down || overdue {
                let held = std::mem::take(&mut self.held_inject_actions);
                self.held_inject_at = None;
                actions.extend(held);
                held_flushed = true;
            }
        }
        // Parked commits past their deadline become deliverable here —
        // the main loop woke for exactly this deadline (ms_until_tick).
        for text in self.take_due_commits() {
            debug_log::log(&format!("buf flush=timed len={}", text.chars().count()));
            debug_log::log_text(&format!("buf flush=timed text={:?}", text));
            actions.push(Action::Commit(text));
        }
        if !held_flushed {
            if let Some(action) = self.take_due_per_key_commit() {
                debug_log::log("buf flush=per_key");
                actions.push(action);
            }
        }
        // The Flow Backspace's correction: by now the user's own
        // Backspace has landed, so injected deletes reach the application —
        // but only once the key is UP. Injected Backspaces sent while it is
        // still down are dropped by the input stack (measured in the owner's
        // log: no echo, only the parked commit landed). A release the engine
        // never sees (focus loss) must not leave the fix hanging, so a long
        // overdue fire is allowed.
        if let Some((deadline, want)) = self.deferred_fix.clone() {
            let overdue =
                Instant::now() >= deadline + Duration::from_millis(Self::DEFERRED_FIX_MS * 4);
            if deadline <= Instant::now() && (!self.backspace_down || overdue) {
                self.deferred_fix = None;
                self.fix_from_tone_key = false;
                self.fix_from_tone_model = false;
                debug_log::log("del mode=backspace why=deferred_fix");
                actions.extend(self.per_key_coalesce_after_backspace(want));
            }
        }
        if let Some((deadline, revert)) = self.deferred_macro_revert.clone() {
            let overdue =
                Instant::now() >= deadline + Duration::from_millis(Self::DEFERRED_FIX_MS * 4);
            if !self.backspace_down || overdue {
                self.deferred_macro_revert = None;
                debug_log::log("del mode=backspace why=deferred_revert");
                actions.extend(self.revert_macro(revert));
            }
        }
        if let Some((deadline, _)) = &self.deferred_inline_backspace {
            let overdue =
                Instant::now() >= *deadline + Duration::from_millis(Self::DEFERRED_FIX_MS * 4);
            if !self.backspace_down || overdue {
                if let Some((_, pending)) = self.deferred_inline_backspace.take() {
                    debug_log::log("del mode=backspace why=deferred_inline");
                    actions.extend(pending);
                }
            }
        }
        if self.take_stale_injection(self.echo_stale()) {
            for text in self.flush_deferred() {
                actions.push(Action::Commit(text));
            }
        }
        // The floor keeps a hand-edited 0 from committing between every
        // keystroke; the GUI range starts at 300 ms.
        let idle_raw = self
            .rule_tuning
            .idle_commit_ms
            .unwrap_or(self.idle_commit_ms);
        let idle_ms = idle_raw.max(50);
        if idle_raw > 0
            && self.preedit_commit_pending()
            && self
                .last_key_at
                .is_some_and(|t| t.elapsed().as_millis() as u64 >= idle_ms)
        {
            let pending = self.wrapper.output().to_string();
            let keys = crate::bamboo_wrapper::WordKeys {
                raw: self.wrapper.raw().to_string(),
                restore: self.wrapper.restore_raw(),
            };
            let valid = self.wrapper.is_valid();
            let valid_prefix = self.wrapper.is_valid_prefix();
            let candidate = if self.emoji_word {
                CandidateEnd::Word
            } else {
                CandidateEnd::None
            };
            let mut finished = self.on_finish(
                Mode::Preedit,
                pending.clone(),
                keys,
                valid,
                valid_prefix,
                candidate,
            );
            finished.retain(|a| !matches!(a, Action::Forward));
            // The raw keys must be read before reset() clears them: the
            // re-entry replays them, and a raw read after the reset saved an
            // empty string, so the re-entry deleted the committed word and
            // the word was lost.
            self.idle_committed = Some((
                self.wrapper.raw().to_string(),
                encode(self.charset, &pending),
                false,
            ));
            self.wrapper.reset();
            self.tail.clear();
            self.repair_delete = None;
            self.release_word_mode();
            debug_log::log(&format!("buf commit=idle len={}", pending.chars().count()));
            actions.extend(finished);
            // The in-flight word is gone: close the strip with the commit
            // (the next word's first key would hide it only one key later).
            actions.extend(self.suggest_step());
        }
        actions
    }

    /// Milliseconds the main loop should wait before the next `tick` — the
    /// lost-echo stale window, the idle-commit deadline, or None when
    /// nothing is pending (the loop falls back to its 1 s poll).
    pub fn ms_until_tick(&self) -> Option<u64> {
        // The stale window wakes the loop for lost-echo flushes.
        let stale_ms = self.echo_stale().as_millis();
        let mut deadlines: Vec<u64> = Vec::new();
        if self.pending_injected > 0 {
            if let Some(t) = self.last_inject {
                deadlines.push(stale_ms as u64 - t.elapsed().as_millis().min(stale_ms) as u64);
            }
        }
        if !self.held_inject_actions.is_empty() {
            if !self.backspace_down {
                deadlines.push(1);
            } else if let Some(at) = self.held_inject_at {
                let wait = Duration::from_millis(Self::DEFERRED_FIX_MS * 4)
                    .saturating_sub(at.elapsed())
                    .as_millis()
                    .max(1) as u64;
                deadlines.push(wait);
            }
        }
        // The idle-commit deadline: a paused preedit word must wake the loop.
        let idle_raw = self
            .rule_tuning
            .idle_commit_ms
            .unwrap_or(self.idle_commit_ms);
        if idle_raw > 0 && self.preedit_visible && !self.wrapper.output().is_empty() {
            if let Some(t) = self.last_key_at {
                let idle_ms = idle_raw.max(50) as u128;
                deadlines.push(idle_ms.saturating_sub(t.elapsed().as_millis()).max(1) as u64);
            }
        }
        // The earliest parked-commit deadline must wake the loop for its
        // timed flush.
        if let Some((deadline, _)) = self.timed_commits.iter().min_by_key(|(d, _)| *d) {
            deadlines.push(
                deadline
                    .saturating_duration_since(Instant::now())
                    .as_millis()
                    .max(1) as u64,
            );
        }
        if let Some((deadline, _)) = &self.per_key_park {
            let mut due = *deadline;
            if self.flow_report_wait
                && self.pending_injected == 0
                && !self.park_applied
                && self.park_after_delete.is_some()
            {
                if let Some(until) = self.park_grace_until {
                    due = due.max(until);
                }
            }
            deadlines.push(
                due.saturating_duration_since(Instant::now())
                    .as_millis()
                    .max(1) as u64,
            );
        }
        if let Some((deadline, _)) = &self.deferred_fix {
            // While the Backspace is still down the fix cannot land; the
            // release event itself wakes the loop, so do not spin on it.
            if !self.backspace_down {
                deadlines.push(
                    deadline
                        .saturating_duration_since(Instant::now())
                        .as_millis()
                        .max(1) as u64,
                );
            }
        }
        if let Some((deadline, _)) = &self.deferred_macro_revert {
            let ms = if self.backspace_down {
                // The release wakes the loop; this only covers a release we
                // never see.
                (*deadline + Duration::from_millis(Self::DEFERRED_FIX_MS * 4))
                    .saturating_duration_since(Instant::now())
                    .as_millis()
                    .max(1) as u64
            } else {
                1
            };
            deadlines.push(ms);
        }
        if let Some((deadline, _)) = &self.deferred_inline_backspace {
            let ms = if self.backspace_down {
                (*deadline + Duration::from_millis(Self::DEFERRED_FIX_MS * 4))
                    .saturating_duration_since(Instant::now())
                    .as_millis()
                    .max(1) as u64
            } else {
                1
            };
            deadlines.push(ms);
        }
        deadlines.into_iter().min().map(|ms| ms.max(1))
    }

    fn hide_if_visible(&mut self) -> Vec<Action> {
        if std::mem::take(&mut self.preedit_visible) {
            vec![Action::HidePreedit]
        } else {
            Vec::new()
        }
    }
}

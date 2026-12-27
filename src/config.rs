// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! TOML configuration, shared between the engine and the GTK4 settings app.
//!
//! Location: `$XDG_CONFIG_HOME/ibus-mangrs/config.toml`, falling back to
//! `~/.config/ibus-mangrs/config.toml`.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::bamboo_wrapper::{Bracket, Charset, Method, W2u};
use crate::engine::Mode;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Whether Vietnamese processing is on. The GUI's on/off toggle writes here.
    pub enabled: bool,
    pub method: MethodConfig,
    pub mode: ModeConfig,
    /// Charset used for committed text (`Unicode` by default).
    pub charset: CharsetConfig,
    /// Standard (new) tone placement: `hòa` vs traditional `hoà`.
    pub modern_tone_style: bool,
    /// Allow tone marks typed anywhere in the word (`hoangf` -> `hoàng`).
    pub free_tone_marking: bool,
    /// Fall back to raw characters for invalid syllables.
    pub auto_correct: bool,
    /// Extended finals (bamboo-core 0.6.0, off by default): `g`, `k`, `h`,
    /// `nk` stand in for the finals `ng`, `c`, `nh`, so a tone lands the
    /// same typed before or after the final (`nhuwgx` -> `nhữg`). English
    /// words ending in these letters may change (`book` -> `bôk`).
    pub extended_finals: bool,
    /// Which rare onsets count as Vietnamese: off keeps z and p words out
    /// and leaves f, j, w unable to start a syllable, z & p lets the two
    /// loanword onsets compose, and all four adds f, j, w through
    /// bamboo-core's extended onsets (`fos` -> `fó`).
    pub extended_onsets: ExtendedOnsetsConfig,
    /// Experimental: after a complete valid syllable, a plain-letter key
    /// bamboo-core cannot extend reverts the composition to the raw keys
    /// (`tùng` + `g` -> `tungfg`). On: the word stays and the key appends
    /// literally (`tùngg`). A kept word is exempt from the word-end
    /// auto-restore, so the cost when on is English words whose prefix
    /// composes a marked syllable (`soft` -> `sòt`). Off by default.
    /// An autorepeat of the key just typed (same char, a gap of 400 ms or
    /// more) streams raw letters instead of composing — holding a vowel
    /// yields `oooo…` like a plain keyboard and never fires the injected
    /// rewrite that resets the compositor's repeat timer. Off by default.
    pub keep_repeats_raw: bool,
    /// Flow's rewrites (a mark typed, changed, or restored) go out as one
    /// protocol delete plus one commit in the same action list, so the
    /// application draws a single frame instead of the half-deleted word.
    /// On by default; clients without a usable surrounding report keep the
    /// per-key route.
    pub flow_atomic_rewrite: bool,
    /// Experimental: Flow's per-key commit waits until the app's report
    /// confirms the injected Backspaces landed, with the echo-apply grace as
    /// the fallback when the app sends no report. Off by default: the commit
    /// goes out once the echoes arrive, which can overtake the last
    /// Backspace (`chaoff` -> `chàao`).
    pub flow_report_wait: bool,
    /// Experimental: ForwardBackspace takes the protocol delete when the
    /// client's report describes our own word, instead of forwarding the
    /// Backspaces. Some browsers drop the commit sent after forwarded
    /// Backspaces; this routes the rewrite the way that lands there. It can
    /// make Forward feel like Flow, so it stays off by default.
    pub forward_report_delete: bool,
    /// Reopening a landed word after Backspace uses bamboo-core's
    /// last-committed transformations for every input method and display
    /// mode, instead of re-encoding the displayed screen text. On by default.
    /// Off: the screen re-encoder stays the only path.
    pub reopen_last_committed: bool,
    /// A tone key repairs a word that is already committed.
    /// Put the caret inside or at the end of the word (an arrow key or a
    /// click) and type the tone key: `chao` + `f` gives `chào`, `chào` + `s`
    /// gives `cháo`, and the same key again takes the mark off. Only the
    /// mark changes — letters, `w` and the digit marks keep their normal
    /// typing. Needs a client that reports its surrounding text. Off by
    /// default.
    #[serde(default, deserialize_with = "retone_mode_from_toml")]
    pub retone_committed: RetoneMode,
    /// The suggestion strip — while a word is in flight, the
    /// prediction model's two-word compounds and single words trail it,
    /// next-word predictions follow a landed word, and a digit key picks
    /// one. Needs the prediction model file installed; off by
    /// default. Serves every preset: the pick keys are `Alt`+digits and
    /// `` ` ``, leaving each preset's own digit tone keys alone.
    pub suggest_words: bool,
    /// Which languages the strip may suggest in, beside the switch above: an
    /// English-only editor can keep the strip without Vietnamese words
    /// crowding its English ones. No effect while `suggest_words` is off.
    #[serde(default)]
    pub suggest_language: SuggestLanguageConfig,
    /// Experimental: a browser's deletes for the ForwardBackspace mode ride
    /// real Backspace keys through the injection backend instead of forwarded
    /// key events. Measured on Ubuntu 26.04 with IBus 1.5.34: Chrome drops both
    /// the protocol delete and the forwarded pair, so Google Docs doubled every
    /// word (`Xin chaoào cacác banạn`) while the same build on Arch is correct.
    /// Experimental: a browser's inline autocomplete appends its completion
    /// after the caret, so a rewrite delete lands on that text (an address
    /// bar committed `oỏ` for `o` then `r`). On, keys go straight to the app
    /// while the completion is visible. On by default, with the `raw` style.
    pub dodge_inline_autocomplete: bool,
    /// Which of the two address-bar fixes runs while that switch is on.
    pub autocomplete_fix: AutocompleteFix,
    /// Experimental: the suggestion strip's display while the strip is up —
    /// `floating` (default) only in the box (the client's field stays clean
    /// until the word commits), `mirror` in both places (the box's input line
    /// and the client's inline preedit, synced per keystroke), `inline` only
    /// the classic preedit beside the table.
    /// Experimental: the preferred injection backend — `auto` keeps the
    /// environment matrix; a named backend leads the selection walk and the
    /// matrix falls back when it cannot build. Off (`auto`) is exactly the
    /// old selection.
    pub preferred_backend: PreferredBackendConfig,
    /// How Backspace treats a tone-marked word — default: the tone goes
    /// first. Never applies to the uinput modes.
    pub backspace_tone: BackspaceToneConfig,
    /// A tone key typed last is deleted by `backspace_tone`'s own rule
    /// (`tiếng` + Backspace -> `tiến`) instead of coming back first
    /// (`tiêng`). Off: the key always comes back, whatever the rule says.
    pub backspace_tone_follow_style: bool,
    /// Keep raw typing inside a real URL (`://` scheme or `www.` — the
    /// whole address until a sentence boundary) — no Vietnamese marks, no
    /// macros. No built-in character starts a bypass: prose punctuation
    /// never blocks marks.
    pub bypass_url: bool,
    /// When a plain `w` turns into `ư` (`disabled` / `nonstart` / `everywhere`).
    pub w2u: W2uConfig,
    /// When `[` `]` `{` `}` type `ơ` `ư` (`disabled` / `nonstart` / `everywhere`).
    pub bracket: BracketConfig,
    /// `--` becomes `—`.
    pub em_dash: bool,
    /// Capitalize the first letter after `.`, `!`, `?` and Enter.
    pub auto_capitalize: bool,
    /// Two spaces insert `. ` (experimental).
    pub double_space_period: bool,
    /// Expand macros on word end.
    pub macro_enabled: bool,
    /// Whether a shorthand expands on its last key as a preview, lands and
    /// stays, or waits for the word end.
    #[serde(default)]
    pub macro_timing: MacroTimingConfig,
    /// Match macro keys case-insensitively and capitalize the expansion.
    pub capitalize_macro: bool,
    /// Expand macros even when Vietnamese processing is off.
    pub macro_in_off_mode: bool,
    /// Let a macro win even when its key forms a valid Vietnamese word
    /// (`cam` as a shorthand). Off by default: a real word stays a word,
    /// and a colliding shorthand makes that word reachable only by
    /// backspacing one key out.
    pub macro_expand_valid_words: bool,
    /// `$TIME` expansion format (chrono strftime).
    pub time_format: String,
    /// `$DATE` expansion format (chrono strftime).
    pub date_format: String,
    /// Settings-window language ("vi" | "en"); the engine ignores it.
    pub language: String,
    /// Vietnamese abbreviations keep their đ: bamboo's auto_correct reverts
    /// non-syllable compositions (`ddc`) to the raw keys; with this on the
    /// wrapper re-applies the dd→đ transform (`đc`, `đk`, `đt`, `đg`).
    pub abbreviations: bool,
    /// Hotkey cycling the display mode, e.g. `Control+Alt+v`. Empty = unassigned.
    pub cycle_mode_hotkey: String,
    /// Hotkey toggling Vietnamese on/off, e.g. `Control+Alt+space`.
    /// Empty = unassigned.
    pub enabled_hotkey: String,
    /// Hotkey opening the per-app rule picker. Reserved — the picker
    /// window is a later round; empty = unassigned.
    pub app_rule_hotkey: String,
    /// Hotkey opening the focused app's tuning window. Empty = unassigned.
    pub app_tuning_hotkey: String,
    /// Hotkey opening the emoji picker. Reserved the same way; empty =
    /// unassigned.
    pub emoji_hotkey: String,
    /// Typing `:name:` rewrites the shortcode to its emoji — the word
    /// after `:` composes like any word, and the closing ':' looks the raw
    /// keys up (a miss keeps the text as typed).
    pub emoji_enabled: bool,
    /// Send preedit without the underline attribute (app support permitting).
    pub hide_underline: bool,
    /// Uinput pacing: gap between injected Backspace keys (ms).
    pub backspace_interval_ms: u64,
    /// Uinput pacing: idle time after a rewrite before more typing (ms).
    pub post_delay_ms: u64,
    /// How the Vietnamese word reaches the app in the uinput modes. Only
    /// `commit` (IBus CommitText) exists now; the clipboard paste channel
    /// was removed, and its old `clipboard` value parses as `commit` so old
    /// files keep loading.
    pub unicode_channel: UnicodeChannel,
    /// Custom lost-echo stale window (ms) for the uinput modes — the
    /// built-in default applies while the switch is off. Too small risks
    /// lost characters; too large makes words appear late.
    pub echo_stale_enabled: bool,
    /// Experimental: add a little wait when an injected key's echo comes back
    /// late, so a busy machine stops losing characters.
    #[serde(default)]
    pub adaptive_wait_enabled: bool,
    pub echo_stale_ms: u64,
    /// Commit a paused preedit word after `idle_commit_ms` of no keys.
    /// Off by default: the underline then holds until a terminator, which
    /// is the behavior users know.
    pub idle_commit_enabled: bool,
    pub idle_commit_ms: u64,
    /// How long the per-key Flow display parks each keystroke's commit
    /// before it lands (ms). Per-key pacing only: the two server-side
    /// rewrite parks stay on the engine's built-in grace constant, so a
    /// mistuned value here cannot reintroduce the relay ordering bug.
    pub flow_per_key_delay_ms: u64,
    /// How long the Flow Backspace correction waits after the user's
    /// Backspace before rewriting the screen (ms) — a deleted mark comes
    /// back, a shortened word stays editable. Injected Backspaces sent while
    /// that key is handled never reach the application, so 0 only means "as
    /// soon as the main loop wakes", not "during the key".
    pub flow_backspace_restore_delay_ms: u64,
    /// Park of a rewrite commit after the last echo of its batch (ms), for
    /// every transport that deletes with real keys or through the protocol
    /// on a matched report. Measured on a mutter relay: the app applies the
    /// forwarded Backspaces a beat behind the commit channel, and a shorter
    /// park lets the word land before its deletes (`titiến`).
    pub echo_apply_grace_ms: u64,
    /// The same park for a client whose reports never described our word, so
    /// it deletes with real keys every time (Docs in Chrome). Every mark key
    /// pays it, so it is shorter than the general park.
    pub key_delete_grace_ms: u64,
    /// Send the repeated presses of a held Backspace as the engine's own key
    /// event for a client behind the compositor relay: the session's
    /// pass-through drops those presses there (measured in a terminal and in
    /// Firefox), so holding Backspace deleted one character and then nothing.
    pub forward_repeat_delete: bool,
    /// How long a FocusOut during a burst waits for the context to come
    /// back before the deferred reset runs as a real switch (ms). Quick
    /// unfocus/refocus of one window lands well inside this window (the logs
    /// show the pair 1 ms apart); a user switching apps takes longer.
    pub focus_bounce_ms: u64,
    /// Pause between the trial `.` marker and the Backspaces behind it (ms).
    pub marker_wait_ms: u64,
    /// Master gate for every experimental feature: off hides their rows in
    /// the settings window and forces them all off in the engine, while
    /// each switch and value stays saved in this file and comes back when
    /// the gate reopens.
    pub experimental_features: bool,
    /// GUI-only: show the settings window's toast notifications. Off
    /// silences every toast (including the delete-undo ones); errors keep
    /// their dialogs either way. The engine never reads this.
    pub show_toasts: bool,
    /// Append engine decisions (focus, capabilities, surrounding text,
    /// deletes) to `~/.cache/ibus-mangrs/debug.log` for live diagnosis.
    pub debug_log: bool,
    /// Second log tier: record the surrounding-text content and verify diffs
    /// — the typed text itself. Only read while `debug_log` is on, so a
    /// default log stays free of typed text and can be attached to a bug
    /// report as-is. Turn both on only when reproducing a lost/wrong
    /// character bug.
    pub debug_log_text: bool,
    /// GUI-only: the debug tab's copy switch, remembered so the window opens
    /// the way it was left. On by default — a report pasted into an issue
    /// should not carry the text the user typed unless they asked for it.
    pub debug_hide_text: bool,
    /// The debug tab's pause button: keeps every log tier switched on in
    /// this file while the engine writes nothing, so a user who is hunting a
    /// bug keeps their tiers but stops the file growing (or can capture a
    /// snapshot of the current run before clearing it). Only read while
    /// `debug_log` is on.
    pub debug_log_paused: bool,
    /// Third log tier: record one line per key event (keyval/state). Only
    /// read while `debug_log` is on — the default log stays free of the
    /// per-keystroke spam that once filled it; turn on only when debugging
    /// the input path itself (keymaps, modifiers, hotkey routing).
    pub debug_log_keys: bool,
    /// Allow the protocol delete for a DIRECT client (never through a mutter
    /// relay) that advertises surrounding-text support but never reported its
    /// text: X11 clients such as Sublime Text apply the delete inside their
    /// own process, where the mutter crash this engine guards against cannot
    /// happen. ibus-bamboo deletes this way for every client. Off by default:
    /// without a report the delete count is unclamped, so a caret the engine
    /// did not see move can lose real text.
    pub x11_delete_without_report: bool,
    /// Keep Preedit for XIM clients (the fixed `xim` id: Java apps such as
    /// JetBrains) instead of falling back to commit-as-you-type. They report
    /// no preedit capability because the XIM server draws the preedit itself,
    /// so the fallback turned accents into raw keystrokes (`tungf`). Off by
    /// default: an app that negotiated `XIMPreeditNothing` shows nothing
    /// while the word is being typed.
    pub preedit_for_xim: bool,
    /// What the first navigation key does while a preedit commit is pending
    /// on a mutter-relayed context: `forward` sends the commit and the key
    /// in one reply (ibus-bamboo's sequence, the shipped default), `swallow`
    /// consumes it (the commit lands first, the caret moves on the next
    /// press), `replay` consumes the key and re-emits it as ForwardKeyEvent
    /// after the commit. Unknown values behave as `forward`.
    pub nav_key_while_preedit: String,
    /// Per-application display mode overrides (phase 9).
    pub app_rules: Vec<AppRule>,
    /// Per-app timing overrides, keyed by the pattern of the matching rule
    /// (`app_tuning`). Only the keys that differ from the global values are
    /// written, so an untuned config keeps this table empty.
    #[serde(
        default,
        skip_serializing_if = "crate::app_tuning::AppTuning::is_empty"
    )]
    pub app_tuning: crate::app_tuning::AppTuning,
    /// Shortcuts the user assigned beyond the five built-in hotkeys (those
    /// are the defaults). Unknown actions or unusable specs are skipped
    /// when the engine builds its shortcut registry.
    pub custom_hotkeys: Vec<CustomHotkey>,
    /// Which toggles the panel popup shows, in order — the keys of
    /// `ibus_prop::QUICK_TOGGLES`. Unknown keys are skipped when building the
    /// menu, so a hand edit or an older file cannot break the panel.
    pub quick_menu: Vec<String>,
    /// Which display modes the panel popup's "Chế độ gõ" radio group shows,
    /// in order — keys of `ibus_prop::MODES`. Same skip-unknown contract as
    /// `quick_menu`.
    pub menu_modes: Vec<String>,
    /// The user-designed panel menu. `None` (or an empty list) means the
    /// menu is synthesized from `default_menu()` — the shape the engine
    /// shipped before the menu became editable — so an upgrade and a broken
    /// hand edit both fall back to the familiar menu.
    pub menu: Option<Vec<MenuNode>>,
}

/// One node of the user-designed panel menu. Folders hold ONE level of
/// items: a folder inside a folder is skipped when the menu is built, so a
/// hand edit cannot push the popup into unusable nesting.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum MenuNode {
    /// A quick toggle — a `ibus_prop::QUICK_TOGGLES` key, or "enabled".
    Toggle {
        key: String,
    },
    /// A radio group: "charset", "method" or "display". Its children are the
    /// entry keys it shows (`ibus_prop::CHARSETS` / `METHODS` / `MODES`
    /// keys), in order — the group is an editable folder menu. Unknown keys
    /// are skipped when the menu is built, and an emptied group disappears.
    Radios {
        group: String,
        #[serde(default)]
        children: Vec<String>,
    },
    /// A fixed action: "macro_editor", "settings" or "about".
    Action {
        key: String,
    },
    Separator,
    /// A submenu.
    Folder {
        label: String,
        #[serde(default)]
        children: Vec<MenuNode>,
    },
}

impl Config {
    /// The panel menu shape the engine shipped before `menu` existed,
    /// expressed as a node tree: everything in `properties()` used to be
    /// fixed, with the quick folder built from `quick_menu` and the radio
    /// groups showing every entry (display: the `menu_modes` selection).
    pub fn default_menu(&self) -> Vec<MenuNode> {
        let mut quick = vec![MenuNode::Action {
            key: "macro_editor".into(),
        }];
        quick.extend(
            self.quick_menu
                .iter()
                .map(|key| MenuNode::Toggle { key: key.clone() }),
        );
        let all_keys = |entries: &[(&str, &str, &str)]| {
            entries
                .iter()
                .map(|(key, ..)| key.to_string())
                .collect::<Vec<_>>()
        };
        vec![
            MenuNode::Action {
                key: "about".into(),
            },
            MenuNode::Separator,
            MenuNode::Toggle {
                key: "enabled".into(),
            },
            MenuNode::Radios {
                group: "charset".into(),
                children: all_keys(crate::ibus_prop::CHARSETS),
            },
            MenuNode::Radios {
                group: "method".into(),
                children: all_keys(crate::ibus_prop::METHODS),
            },
            MenuNode::Radios {
                group: "display".into(),
                children: self.menu_modes.clone(),
            },
            MenuNode::Folder {
                label: "Cấu hình nhanh".into(),
                children: quick,
            },
            MenuNode::Action {
                key: "settings".into(),
            },
        ]
    }
}

/// One per-application rule: if the client prgname contains `pattern`
/// (case-insensitive substring), the engine uses `mode` for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppRule {
    pub pattern: String,
    pub mode: ModeConfig,
}

/// One user-assigned shortcut: a `parse_hotkey` spec and the action key it
/// fires (`CUSTOM_HOTKEY_ACTIONS`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomHotkey {
    pub spec: String,
    pub action: String,
}

/// The functions a custom shortcut can be assigned to, by action key. The
/// engine maps the key onto its registry actions; the GUI builds the
/// picker dropdown from it (labels come from gui-content.toml). The quick
/// toggles reuse the panel registry's own keys (`ibus_prop::QUICK_TOGGLES`).
/// Keys the GUI does not offer ("enabled", "rule"...) keep matching in the
/// engine, so old configs keep working.
pub const CUSTOM_HOTKEY_ACTIONS: &[&str] = &[
    "mode",
    "emoji",
    "charset",
    "method",
    "auto_capitalize",
    "abbreviations",
    "auto_correct",
    "bypass_url",
    "double_space",
    "em_dash",
    "free_tone",
    "modern_tone",
    "hide_underline",
    "suggest_words",
    "macro",
    "macro_expand_valid_words",
    "macro_editor",
    "settings",
];

/// The experimental switches a custom shortcut can flip, by action key.
/// Separate from the panel registry: these never join the popup menu, the
/// GUI offers only the ones currently on, and the engine ignores them while
/// the experimental gate is closed.
pub const EXPERIMENTAL_HOTKEY_ACTIONS: &[&str] = &["echo_stale_enabled", "idle_commit_enabled"];

/// The name without the source prefix a focus source adds (`wayland:`,
/// `x11:`). Rules are written and matched bare, so every place that writes
/// or compares a rule pattern goes through here.
pub fn strip_transport_prefix(name: &str) -> &str {
    name.strip_prefix("wayland:")
        .or_else(|| name.strip_prefix("x11:"))
        .unwrap_or(name)
}

pub const UNNAMED_PATTERN: &str = "none";

/// The comparable form of an app name. Each focus source names the same app
/// differently (`wayland:org.gnome.TextEditor`, `x11:Sublime_text`,
/// `gtk3-im:sublime_text`), so a rule written while one source answered has
/// to keep firing when another one does.
pub fn canonical_app_name(name: &str) -> String {
    let name = strip_transport_prefix(name);
    let name = name.rsplit('/').next().unwrap_or(name).to_lowercase();
    // A reverse-domain window class (`org.telegram.desktop`, `com.discordapp
    // .Discord`) names the same app as the bare executable name; the leading
    // top-level segment only gets in the way of matching it.
    let mut segments: Vec<&str> = name.split('.').collect();
    const TLDS: [&str; 8] = ["org", "com", "io", "net", "dev", "app", "co", "me"];
    while segments.len() > 1 && TLDS.contains(&segments[0]) {
        segments.remove(0);
    }
    segments
        .concat()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

pub fn app_rule_matches(pattern: &str, target: Option<&str>) -> bool {
    // The special pattern is a keyword, never a name: it matches a client no
    // source could name, which is the only way to target one.
    if strip_transport_prefix(pattern).eq_ignore_ascii_case(UNNAMED_PATTERN) {
        return target.is_none();
    }
    let Some(name) = target else {
        return false;
    };
    let pattern = canonical_app_name(pattern);
    let name = canonical_app_name(name);
    if pattern.is_empty() {
        return false;
    }
    if name.contains(&pattern) {
        return true;
    }
    // A rule saved with the readable name (`Files`, `ONLYOFFICE`) still fires:
    // the desktop entry it came from also reports the class.
    crate::appname::keys_for(&pattern)
        .iter()
        .any(|key| canonical_app_name(key).contains(&name))
}

/// First `AppRule` matching the target, in config order.
pub fn app_rule_mode(rules: &[AppRule], target: Option<&str>) -> Option<ModeConfig> {
    rules
        .iter()
        .find(|rule| app_rule_matches(&rule.pattern, target))
        .map(|rule| rule.mode)
}

impl Config {
    /// Apply a picker choice: the highest-priority rule matching `target`
    /// (same predicate the engine uses) gets `mode` in place — an app may
    /// match several patterns (`chrome` and `chromium`), and the pick must
    /// change the rule it currently rides on, not pile a new one on top.
    /// Only an app no rule covers gets a fresh rule, at the top.
    pub fn set_rule_mode_for_target(&mut self, target: &str, mode: ModeConfig) {
        // The unnamed pattern targets clients without a name at all, so it has
        // to be matched as `None` or every pick adds another copy of it.
        let probe = (target != UNNAMED_PATTERN).then_some(target);
        if let Some(rule) = self
            .app_rules
            .iter_mut()
            .find(|r| app_rule_matches(&r.pattern, probe))
        {
            rule.mode = mode;
            return;
        }
        // The pattern is what matching compares against, so it keeps the
        // reported name; the readable one is a display concern only.
        self.app_rules.insert(
            0,
            AppRule {
                pattern: target.to_string(),
                mode,
            },
        );
    }

    /// Drop every rule matching `pattern` (case-insensitive).
    pub fn remove_app_rule(&mut self, pattern: &str) {
        let lower = pattern.to_lowercase();
        self.app_rules.retain(|r| r.pattern.to_lowercase() != lower);
    }
}

/// Channel for Vietnamese text in the uinput modes (`unicode_channel`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum UnicodeChannel {
    /// IBus `CommitText` — the only channel: text always travels over IBus
    /// and never touches the clipboard. The alias keeps the removed
    /// clipboard channel's value loading from old files.
    #[default]
    #[serde(alias = "clipboard")]
    Commit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum CharsetConfig {
    #[default]
    Unicode,
    /// Unicode decomposed (NFD).
    #[serde(rename = "nfd")]
    Nfd,
    Tcvn3,
    #[serde(rename = "vni")]
    Vni,
    Viqr,
    Viscii,
    Vps,
    /// Windows 1258 codepage.
    #[serde(rename = "cp1258")]
    Cp1258,
    /// BKHCM (1).
    #[serde(rename = "bkhcm")]
    Bkhcm,
    VietwareX,
    VietwareFull,
}

impl From<CharsetConfig> for Charset {
    fn from(c: CharsetConfig) -> Self {
        match c {
            CharsetConfig::Unicode => Charset::Unicode,
            CharsetConfig::Nfd => Charset::Nfd,
            CharsetConfig::Tcvn3 => Charset::Tcvn3,
            CharsetConfig::Vni => Charset::Vni,
            CharsetConfig::Viqr => Charset::Viqr,
            CharsetConfig::Viscii => Charset::Viscii,
            CharsetConfig::Vps => Charset::Vps,
            CharsetConfig::Cp1258 => Charset::Cp1258,
            CharsetConfig::Bkhcm => Charset::Bkhcm,
            CharsetConfig::VietwareX => Charset::VietwareX,
            CharsetConfig::VietwareFull => Charset::VietwareFull,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum MethodConfig {
    #[default]
    Telex,
    Vni,
    Viqr,
    /// Microsoft layout preset (`đ` on `d` twice, marks on 1..9).
    Microsoft,
    /// Telex with `[`/`]` typing the horn vowels (ơ/ư) like the Microsoft
    /// layout, so bracket keys reach bamboo-core even with brackets off.
    Telex2,
    /// Telex marks and VNI digits both type accents.
    TelexVni,
    /// Telex marks, VNI digits and VIQR punctuation all type accents.
    TelexVniViqr,
    /// VNI for AZERTY/French physical layouts.
    VniFrench,
    /// Telex with `w` as the mark key and `z` removing the tone.
    TelexW,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ModeConfig {
    /// Default: the composition renders in the application itself, so even
    /// restricted apps (Sublime, XWayland clients) show text. The removed
    /// Auto mode migrates here (the serde alias and `from_key` below, for
    /// old config files and app rules).
    #[default]
    #[serde(alias = "auto")]
    Preedit,
    /// Commit as you type, no underline, rewritten with the help of
    /// `SetSurroundingText`: the engine verifies the text before the cursor
    /// against what it believes it committed and repairs drift (dropped
    /// deletes, manual edits). The removed No-underline mode (NonPreedit)
    /// migrates here — it was this without the verification, which the
    /// engine's fallback walk already supplied everywhere.
    // The aliases carry the removed mode name's spellings, so an existing
    // config.toml or app rule keeps loading after the merge.
    #[serde(alias = "nonpreedit", alias = "non-preedit", alias = "non_preedit")]
    Surrounding,
    /// Flow (uinput): raw keys are forwarded while typing; at word end the
    /// latin tail is erased with real Backspace keys and the Vietnamese word
    /// is committed. Falls back to ForwardBackspace where injection is
    /// impossible.
    /// The removed Turbo mode (this without the app-autofill hold-back)
    /// migrates here — the hold-back stays, one rewrite behavior instead
    /// of two. The removed Select mode migrates here too: its Shift+Left
    /// select-and-erase contract is gone and the rewrite erases with the
    /// same Backspace keys. The removed SmoothForward mode (the same
    /// contract on the forward transport) also migrates here: with a
    /// backend it types exactly Flow, and without one the resolution walk's
    /// ForwardBackspace fallback keeps its no-`/dev/uinput` property.
    // The aliases carry the removed mode names' spellings, so an existing
    // config.toml or app rule keeps loading after the merge.
    #[serde(
        alias = "turbo",
        alias = "select",
        alias = "smoothforward",
        alias = "smooth-forward"
    )]
    Flow,
    /// Non-preedit whose tail rewrite deletes by forwarding Backspace key
    /// events through IBus instead of `DeleteSurroundingText` — works in
    /// clients that drop the protocol delete and where `/dev/uinput` cannot
    /// reach (mutter-relayed Wayland). ibus-bamboo's ForwardKeyEvent I.
    /// The removed ForwardSelect mode (ibus-bamboo's ForwardKeyEvent II —
    /// the tail selected with forwarded Shift+Left, the commit replacing
    /// the selection) migrates here: its apps move onto the forwarded
    /// Backspace transport (owner-approved).
    // The aliases carry the old mode names' spellings, so an existing
    // config.toml or app rule keeps loading after the rename and the merge.
    #[serde(
        alias = "forwardkeyevent",
        alias = "forwardkey",
        alias = "forward-key-event",
        alias = "forward_key_event",
        alias = "forwardselect",
        alias = "forwardkeyevent2",
        alias = "forwardkeyeventii",
        alias = "forward-key-event-2",
        alias = "forward_key_event_2"
    )]
    ForwardBackspace,
    /// Vietnamese processing off, but macros and auto-capitalize still run.
    /// The removed Default Typing mode ("engine inert") migrates here: an
    /// inert engine is what switching to another input method already does.
    #[serde(
        alias = "defaulttyping",
        alias = "default-typing",
        alias = "default_typing"
    )]
    Off,
}

/// The `retone_committed` switch: repair a committed word's mark from the
/// caret, and where the caret lands after the repair.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum RetoneMode {
    /// The shipped default: a tone key always starts a new word.
    #[default]
    Off,
    /// Repair the mark; the caret ends at the end of the repaired word.
    Mark,
    /// Repair the mark, then move the caret to the end of the line.
    MarkLineEnd,
    /// Repair the mark; the caret keeps its place inside the word.
    KeepPosition,
}

impl RetoneMode {
    pub fn is_on(self) -> bool {
        self != RetoneMode::Off
    }
}

/// TOML reads the switch as a name (`off`, `mark`, `mark_line_end`); a file
/// written while it was an on/off switch still holds `true`/`false`, which
/// must not reset the rest of the config.
fn retone_mode_from_toml<'de, D: serde::Deserializer<'de>>(d: D) -> Result<RetoneMode, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Repr {
        Switch(bool),
        Name(RetoneMode),
    }
    Ok(match Repr::deserialize(d)? {
        Repr::Switch(true) => RetoneMode::Mark,
        Repr::Switch(false) => RetoneMode::Off,
        Repr::Name(mode) => mode,
    })
}

/// How Backspace treats a word that carries a tone — the engine maps the
/// config onto this per keystroke (the uinput modes force `UnikeyWalk`:
/// their screen shows the raw keys, which a skipped tone would desync from
/// the wrapper).
/// When a shorthand turns into its replacement while typing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MacroTimingConfig {
    /// Show the replacement on the last key; a letter typed right after
    /// takes it back and continues the raw keys, a word end lands it.
    #[default]
    Preview,
    /// Show the replacement on the last key and keep it: the next key goes
    /// after it.
    Instant,
    /// Only expand at the word end: the keys stay raw while typing.
    WordEnd,
    /// Like `Preview`, and Backspace back to the shorthand's raw keys
    /// reopens the preview in every mode.
    PreviewAfterBackspace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum BackspaceToneConfig {
    /// The tone goes first, the letters stay (`hạ` -> `ha` -> `h`).
    #[default]
    ToneFirst,
    /// The marked character goes with its tone (`hạ` -> `h`); the screen
    /// loses exactly one character per Backspace on long words too
    /// (`việt` -> `việ` -> `vi` -> `v`).
    WholeChar,
    /// Unikey convention: Backspace undoes the last raw key — a cycled tone
    /// walks back through every tone it passed (`hạ` `hã` `hả` `hà` `há` `ha`).
    #[serde(alias = "off")]
    UnikeyWalk,
    /// WholeChar on the screen, except that a key which took the mark off
    /// (`chào` + `f` -> `chaof`) is popped first, so the mark returns:
    /// `chào`, then `chà`, then `ch`.
    #[serde(rename = "wholechar_restore")]
    WholeCharRestore,
}

/// How the address-bar fix in `dodge_inline_autocomplete` works, when it is
/// on: `raw` keeps what shipped (the rewrite takes the protocol delete while
/// the completion stands), `marker` types a `·` first so the browser drops
/// its completion and the deletes land on real text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum AutocompleteFix {
    #[default]
    Raw,
    Marker,
}

/// The "âm đầu mở rộng" row: which rare onsets count as Vietnamese.
/// `Off` is the shipped behaviour (no z or p word composes, f, j, w never
/// start a syllable), `Zp` lets z and p start one, `Fjw` lets f, j and w
/// through bamboo-core's extended onsets, and `All` turns both on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ExtendedOnsetsConfig {
    #[default]
    Off,
    Zp,
    Fjw,
    All,
}

impl ExtendedOnsetsConfig {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Zp => "zp",
            Self::Fjw => "fjw",
            Self::All => "all",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "off" => Some(Self::Off),
            "zp" => Some(Self::Zp),
            "fjw" => Some(Self::Fjw),
            "all" => Some(Self::All),
            _ => None,
        }
    }

    /// bamboo-core only knows f, j and w, and only as a bool.
    pub fn bamboo_onsets(self) -> bool {
        self.keeps_fjw()
    }

    /// Whether a z or p word keeps its syllable past the dead-end rule.
    pub fn keeps_zp(self) -> bool {
        matches!(self, Self::Zp | Self::All)
    }

    /// Whether an f, j or w word keeps its syllable past the dead-end rule.
    pub fn keeps_fjw(self) -> bool {
        matches!(self, Self::Fjw | Self::All)
    }
}

impl Serialize for ExtendedOnsetsConfig {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

/// Accepts the string spellings and the old `true`/`false` switch, so a
/// file saved before the row became a dropdown keeps its meaning.
impl<'de> Deserialize<'de> for ExtendedOnsetsConfig {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Vis;
        impl serde::de::Visitor<'_> for Vis {
            type Value = ExtendedOnsetsConfig;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("off, zp, all or a boolean")
            }
            fn visit_bool<E>(self, on: bool) -> Result<Self::Value, E> {
                Ok(if on {
                    ExtendedOnsetsConfig::Fjw
                } else {
                    ExtendedOnsetsConfig::Off
                })
            }
            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Self::Value, E> {
                ExtendedOnsetsConfig::parse(v.to_ascii_lowercase().as_str())
                    .ok_or_else(|| E::custom(format!("unknown extended_onsets {v:?}")))
            }
        }
        deserializer.deserialize_any(Vis)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum W2uConfig {
    #[default]
    Disabled,
    NonStart,
    Everywhere,
}

/// Which languages the suggestion strip may draw on. `both` is the shipped
/// behaviour: the model's Vietnamese syllables and compounds first, its
/// English words after them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SuggestLanguageConfig {
    #[default]
    #[serde(rename = "both")]
    Both,
    #[serde(rename = "vi")]
    Vietnamese,
    #[serde(rename = "en")]
    English,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum BracketConfig {
    #[default]
    Disabled,
    NonStart,
    Everywhere,
}

impl From<W2uConfig> for W2u {
    fn from(w: W2uConfig) -> Self {
        match w {
            W2uConfig::Disabled => W2u::Disabled,
            W2uConfig::NonStart => W2u::NonStart,
            W2uConfig::Everywhere => W2u::Everywhere,
        }
    }
}

impl From<BracketConfig> for Bracket {
    fn from(b: BracketConfig) -> Self {
        match b {
            BracketConfig::Disabled => Bracket::Disabled,
            BracketConfig::NonStart => Bracket::NonStart,
            BracketConfig::Everywhere => Bracket::Everywhere,
        }
    }
}

impl From<MethodConfig> for Method {
    fn from(m: MethodConfig) -> Self {
        match m {
            MethodConfig::Telex => Method::Telex,
            MethodConfig::Vni => Method::Vni,
            MethodConfig::Viqr => Method::Viqr,
            MethodConfig::Microsoft => Method::MsLayout,
            MethodConfig::Telex2 => Method::Telex2,
            MethodConfig::TelexVni => Method::TelexVni,
            MethodConfig::TelexVniViqr => Method::TelexVniViqr,
            MethodConfig::VniFrench => Method::VniFrench,
            MethodConfig::TelexW => Method::TelexW,
        }
    }
}

impl From<ModeConfig> for Mode {
    fn from(m: ModeConfig) -> Self {
        match m {
            ModeConfig::Preedit => Mode::Preedit,
            ModeConfig::Surrounding => Mode::Surrounding,
            ModeConfig::Flow => Mode::Flow,
            ModeConfig::ForwardBackspace => Mode::ForwardBackspace,
            ModeConfig::Off => Mode::Off,
        }
    }
}

impl From<Mode> for ModeConfig {
    fn from(m: Mode) -> Self {
        match m {
            Mode::Preedit => ModeConfig::Preedit,
            Mode::Surrounding => ModeConfig::Surrounding,
            Mode::Flow => ModeConfig::Flow,
            Mode::ForwardBackspace => ModeConfig::ForwardBackspace,
            Mode::Off => ModeConfig::Off,
        }
    }
}

/// Experimental: which injection backend the selection walk leads with.
/// `Auto` — the default — keeps the environment matrix verbatim; a named
/// backend leads the walk and the matrix follows as fallback when its
/// constructor cannot build. The serde names match the transport's
/// `Kind::label` values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum PreferredBackendConfig {
    #[default]
    Auto,
    Uinput,
    // kebab-case would split this into "x-test"; the config value and the
    // debug-log label are both "xtest".
    #[serde(rename = "xtest")]
    XTest,
    WlrVirtualKeyboard,
    Libei,
}

impl PreferredBackendConfig {
    /// The key the panel menu and `config.toml` both spell it with.
    pub fn key(self) -> &'static str {
        match self {
            PreferredBackendConfig::Auto => "auto",
            PreferredBackendConfig::Uinput => "uinput",
            PreferredBackendConfig::XTest => "xtest",
            PreferredBackendConfig::WlrVirtualKeyboard => "wlr-virtual-keyboard",
            PreferredBackendConfig::Libei => "libei",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Some(match key {
            "auto" => PreferredBackendConfig::Auto,
            "uinput" => PreferredBackendConfig::Uinput,
            "xtest" => PreferredBackendConfig::XTest,
            "wlr-virtual-keyboard" | "wlr_virtual_keyboard" => {
                PreferredBackendConfig::WlrVirtualKeyboard
            }
            "libei" => PreferredBackendConfig::Libei,
            _ => return None,
        })
    }
}

impl RetoneMode {
    pub fn key(self) -> &'static str {
        match self {
            RetoneMode::Off => "off",
            RetoneMode::Mark => "mark",
            RetoneMode::MarkLineEnd => "mark_line_end",
            RetoneMode::KeepPosition => "keep_position",
        }
    }
}

/// Names used in the property-menu keys (`charset:vni`, `method:microsoft`,
/// `display:preedit`) — they match the serde names above.
impl CharsetConfig {
    pub fn key(self) -> &'static str {
        match self {
            CharsetConfig::Unicode => "unicode",
            CharsetConfig::Nfd => "nfd",
            CharsetConfig::Tcvn3 => "tcvn3",
            CharsetConfig::Vni => "vni",
            CharsetConfig::Viqr => "viqr",
            CharsetConfig::Viscii => "viscii",
            CharsetConfig::Vps => "vps",
            CharsetConfig::Cp1258 => "cp1258",
            CharsetConfig::Bkhcm => "bkhcm",
            CharsetConfig::VietwareX => "vietwarex",
            CharsetConfig::VietwareFull => "vietwarefull",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Some(match key {
            "unicode" => CharsetConfig::Unicode,
            "nfd" => CharsetConfig::Nfd,
            "tcvn3" => CharsetConfig::Tcvn3,
            "vni" => CharsetConfig::Vni,
            "viqr" => CharsetConfig::Viqr,
            "viscii" => CharsetConfig::Viscii,
            "vps" => CharsetConfig::Vps,
            "cp1258" => CharsetConfig::Cp1258,
            "bkhcm" => CharsetConfig::Bkhcm,
            "vietwarex" => CharsetConfig::VietwareX,
            "vietwarefull" => CharsetConfig::VietwareFull,
            _ => return None,
        })
    }
}

impl MethodConfig {
    pub fn key(self) -> &'static str {
        match self {
            MethodConfig::Telex => "telex",
            MethodConfig::Vni => "vni",
            MethodConfig::Viqr => "viqr",
            MethodConfig::Microsoft => "microsoft",
            MethodConfig::Telex2 => "telex2",
            MethodConfig::TelexVni => "telexvni",
            MethodConfig::TelexVniViqr => "telexvniviqr",
            MethodConfig::VniFrench => "vnifrench",
            MethodConfig::TelexW => "telexw",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        // Aliases mirror bamboo-core's `InputMethodPreset::from_str` so a
        // hand-edited or migrated file using its spellings still loads.
        Some(match key {
            "telex" => MethodConfig::Telex,
            "vni" => MethodConfig::Vni,
            "viqr" => MethodConfig::Viqr,
            "microsoft" | "microsoft layout" | "microsoft_layout" => MethodConfig::Microsoft,
            "telex2" | "telex 2" | "telex_2" => MethodConfig::Telex2,
            "telexvni" | "telex+vni" | "telex + vni" | "telex_vni" => MethodConfig::TelexVni,
            "telexvniviqr" | "telex+vni+viqr" | "telex + vni + viqr" | "telex_vni_viqr" => {
                MethodConfig::TelexVniViqr
            }
            "vnifrench" | "vni french" | "vni_french" | "vni ban phim tieng phap" => {
                MethodConfig::VniFrench
            }
            "telexw" | "telex w" | "telex_w" => MethodConfig::TelexW,
            _ => return None,
        })
    }
}

impl ModeConfig {
    /// Every display mode, in the order the pickers, the panel menu and the
    /// cycle hotkey offer them.
    pub const ALL: [ModeConfig; 5] = [
        ModeConfig::Preedit,
        ModeConfig::Surrounding,
        ModeConfig::Flow,
        ModeConfig::ForwardBackspace,
        ModeConfig::Off,
    ];

    pub fn key(self) -> &'static str {
        match self {
            ModeConfig::Preedit => "preedit",
            ModeConfig::Surrounding => "surrounding",
            ModeConfig::Flow => "flow",
            ModeConfig::ForwardBackspace => "forwardbackspace",
            ModeConfig::Off => "off",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Some(match key {
            // The removed NonPreedit mode migrates to Surrounding (both here
            // and through the serde aliases on the enum, for old config
            // files and app rules).
            "nonpreedit" | "non-preedit" | "non_preedit" => ModeConfig::Surrounding,
            "preedit" => ModeConfig::Preedit,
            "surrounding" => ModeConfig::Surrounding,
            "flow" => ModeConfig::Flow,
            // The removed Turbo, Select and SmoothForward modes migrate to
            // Flow (both here and through the serde aliases on the enum,
            // for old config files and app rules).
            "turbo" | "select" | "smoothforward" | "smooth-forward" => ModeConfig::Flow,
            // The removed ForwardSelect mode migrates to ForwardBackspace
            // (both here and through the serde aliases on the enum, for old
            // config files and app rules).
            "forwardbackspace"
            | "forwardkeyevent"
            | "forwardkey"
            | "forward-key-event"
            | "forward_key_event"
            | "forwardselect"
            | "forwardkeyevent2"
            | "forwardkeyeventii"
            | "forward-key-event-2"
            | "forward_key_event_2" => ModeConfig::ForwardBackspace,
            "off" => ModeConfig::Off,
            // The removed Default Typing mode migrates to Off (both here and
            // through the serde aliases on the enum, for old config files).
            "defaulttyping" | "default-typing" | "default_typing" => ModeConfig::Off,
            // The removed Auto mode migrates to the factory default.
            "auto" => ModeConfig::Preedit,
            _ => return None,
        })
    }
}

/// Client prgnames the engine has seen (the server records them in
/// `~/.cache/ibus-mangrs/clients`), newest first — offered by the GUI as App
/// Rules targets.
pub fn recent_clients() -> Vec<String> {
    crate::user_dirs::cache_dir()
        .map(|d| d.join("ibus-mangrs").join("clients"))
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|t| {
            t.lines()
                .map(str::to_string)
                .filter(|l| !l.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// Keys of the quick toggles the panel popup shows by default — the menu the
/// engine shipped before the list became user-editable.
fn default_quick_menu() -> Vec<String> {
    ["macro", "auto_capitalize", "abbreviations"]
        .into_iter()
        .map(str::to_string)
        .collect()
}

/// Display modes the panel popup shows on a fresh install: every mode, in
/// the picker and cycle order, so the panel never hides one.
fn default_menu_modes() -> Vec<String> {
    ["preedit", "surrounding", "flow", "forwardbackspace", "off"]
        .into_iter()
        .map(str::to_string)
        .collect()
}

/// Modes the GUI offers on a fresh install, in dropdown/cycle order — every
/// display mode; nothing ships hidden. Canonical keys only: the list is the
/// shipped spelling every picker walks, so the old `forwardkeyevent` name
/// must not leak back into saved files through a fresh install's save.
impl Default for Config {
    fn default() -> Self {
        Self {
            enabled: true,
            method: MethodConfig::Telex,
            mode: ModeConfig::Preedit,
            charset: CharsetConfig::Unicode,
            modern_tone_style: true,
            free_tone_marking: true,
            auto_correct: true,
            extended_finals: false,
            extended_onsets: ExtendedOnsetsConfig::Off,
            keep_repeats_raw: false,
            flow_atomic_rewrite: true,
            flow_report_wait: false,
            forward_report_delete: false,
            reopen_last_committed: true,
            retone_committed: RetoneMode::Off,
            suggest_words: false,
            suggest_language: SuggestLanguageConfig::Both,
            dodge_inline_autocomplete: true,
            autocomplete_fix: AutocompleteFix::Raw,
            preferred_backend: PreferredBackendConfig::Auto,
            backspace_tone: BackspaceToneConfig::WholeCharRestore,
            backspace_tone_follow_style: true,
            bypass_url: true,
            w2u: W2uConfig::Disabled,
            bracket: BracketConfig::Disabled,
            em_dash: false,
            auto_capitalize: false,
            double_space_period: false,
            macro_enabled: true,
            macro_timing: MacroTimingConfig::Preview,
            capitalize_macro: true,
            macro_in_off_mode: false,
            macro_expand_valid_words: false,
            time_format: "%H:%M".into(),
            date_format: "%d/%m/%Y".into(),
            language: "vi".into(),
            abbreviations: true,
            cycle_mode_hotkey: String::new(),
            enabled_hotkey: String::new(),
            app_rule_hotkey: "Shift+~".into(),
            app_tuning_hotkey: String::new(),
            emoji_hotkey: "Ctrl+`".into(),
            emoji_enabled: false,
            hide_underline: true,
            backspace_interval_ms: 1,
            post_delay_ms: 1,
            unicode_channel: UnicodeChannel::Commit,
            echo_stale_enabled: false,
            adaptive_wait_enabled: true,
            echo_stale_ms: 5,
            idle_commit_enabled: false,
            idle_commit_ms: 0,
            flow_per_key_delay_ms: 5,
            flow_backspace_restore_delay_ms: 1,
            echo_apply_grace_ms: 20,
            key_delete_grace_ms: 10,
            focus_bounce_ms: 100,
            forward_repeat_delete: true,
            marker_wait_ms: 5,
            experimental_features: false,
            show_toasts: true,
            debug_log: false,
            debug_log_paused: false,
            debug_hide_text: true,
            debug_log_text: false,
            debug_log_keys: false,
            x11_delete_without_report: true,
            preedit_for_xim: true,
            nav_key_while_preedit: "forward".into(),
            app_rules: Vec::new(),
            app_tuning: Default::default(),
            custom_hotkeys: Vec::new(),
            quick_menu: default_quick_menu(),
            menu_modes: default_menu_modes(),
            menu: None,
        }
    }
}

impl Config {
    pub fn path() -> Option<PathBuf> {
        crate::user_dirs::config_dir().map(|d| d.join("ibus-mangrs").join("config.toml"))
    }

    /// Copy a pre-rename `unikey`/`r-unikey` config.toml next to the new
    /// file, once. The old file is left alone so a downgrade still finds
    /// its settings.
    fn migrate_old_config() {
        let Some(dir) = crate::user_dirs::config_dir() else {
            return;
        };
        let new = dir.join("ibus-mangrs").join("config.toml");
        if new.exists() {
            return;
        }
        let old = ["unikey", "r-unikey"]
            .iter()
            .map(|name| dir.join(name).join("config.toml"))
            .find(|path| path.exists());
        let Some(old) = old else { return };
        if let Some(parent) = new.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::copy(old, new);
    }

    /// Load the config, falling back to defaults on any error. A broken config
    /// must never stop the engine from starting.
    pub fn load() -> Self {
        Self::migrate_old_config();
        let Some(path) = Self::path() else {
            return Self::default();
        };
        let Ok(text) = std::fs::read_to_string(&path) else {
            return Self::default();
        };
        let mut config = Self::from_toml(&text);
        config.upgrade_menu_modes();
        config.upgrade_emoji_hotkey();
        config
    }

    /// The panel used to ship four display modes; a file still carrying
    /// exactly that list (never edited by the user) gains `forwardbackspace`
    /// so an upgrade shows every mode. Any other list is the user's own and
    /// stays untouched.
    fn upgrade_menu_modes(&mut self) {
        const OLD: [&str; 4] = ["preedit", "surrounding", "flow", "off"];
        if self.menu_modes.len() == OLD.len()
            && OLD.iter().zip(&self.menu_modes).all(|(a, b)| a == b)
        {
            self.menu_modes = default_menu_modes();
        }
    }

    /// The emoji picker shipped bound to `Ctrl+~`; the grave key beside it is
    /// what people actually press, so a file still carrying the shipped value
    /// moves over. Any other binding is the user's own and stays untouched.
    fn upgrade_emoji_hotkey(&mut self) {
        if self.emoji_hotkey == "Ctrl+~" {
            self.emoji_hotkey = "Ctrl+`".to_string();
        }
    }

    /// Parse the file. One bad value (a typo in `w2u`, say) must not discard
    /// every other setting — the GUI reads through here and would write the
    /// defaults back over the user's file.
    pub(crate) fn from_toml(text: &str) -> Self {
        if let Ok(mut config) = toml::from_str::<Self>(text) {
            config.normalize_legacy_backspace_tone();
            return config;
        }
        // Slow path, only for a broken file: keep the keys that parse.
        let Ok(table) = text.parse::<toml::Table>() else {
            crate::debug_log::log("cfg ok=0 why=unparsable using=defaults");
            return Self::default();
        };
        let mut kept = toml::Table::new();
        for (key, value) in table {
            let one = toml::Value::Table([(key.clone(), value.clone())].into_iter().collect());
            match one.try_into::<Config>() {
                Ok(_) => {
                    kept.insert(key, value);
                }
                Err(e) => crate::debug_log::log(&format!("cfg ignore={key} err={e:?}")),
            }
        }
        let mut config: Self = toml::Value::Table(kept).try_into().unwrap_or_default();
        config.normalize_legacy_backspace_tone();
        config
    }

    /// The removed "Xóa & nhả phím" choice wrote wholechar with follow_style
    /// off; the visible row now means Per character, so old files load as
    /// follow_style on.
    fn normalize_legacy_backspace_tone(&mut self) {
        if matches!(self.backspace_tone, BackspaceToneConfig::WholeChar) {
            self.backspace_tone_follow_style = true;
        }
    }

    /// Whether the engine writes the debug log: the pause switch keeps the
    /// tiers saved and stops the file, so both fields together decide. One
    /// place on purpose — the three apply sites (startup, engine start, hot
    /// reload) each used to write the expression out, and the reload path
    /// dropped the pause term, so the switch only took effect after a restart.
    pub fn log_enabled(&self) -> bool {
        self.debug_log && !self.debug_log_paused
    }

    pub fn save(&self) -> std::io::Result<()> {
        let Some(path) = Self::path() else {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "no config dir",
            ));
        };
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        // Keep keys this build does not know about (an older/newer version or a
        // hand edit) instead of silently dropping them on the next save.
        let existing = std::fs::read_to_string(&path).unwrap_or_default();
        let text = merge(&existing, self).map_err(std::io::Error::other)?;
        // Unchanged content: skip the write. The settings save round runs on
        // every toggle and rewrites all four files — an identical rewrite
        // would only churn the disk and the window's own mtime watch.
        if existing == text {
            return Ok(());
        }
        atomic_write(&path, text.as_bytes())
    }

    /// Overwrite the file with this config verbatim — no merge. The
    /// restore-defaults button needs it: `save` merges, so an old `menu`
    /// design and keys this version no longer knows would survive a reset.
    pub fn save_fresh(&self) -> std::io::Result<()> {
        let Some(path) = Self::path() else {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "no config dir",
            ));
        };
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        atomic_write(&path, text.as_bytes())
    }

    /// Translate to the subset of bamboo-core options this engine exposes.
    pub fn bamboo_config(&self) -> bamboo_core::Config {
        bamboo_core::Config::builder()
            .free_tone_marking(self.free_tone_marking)
            .tone_style(if self.modern_tone_style {
                bamboo_core::ToneStyle::Modern
            } else {
                bamboo_core::ToneStyle::Traditional
            })
            .auto_correct(self.auto_correct)
            .extended_finals(self.extended_finals)
            .extended_onsets(self.extended_onsets.bamboo_onsets())
            .w2u_mode(match self.w2u {
                W2uConfig::Disabled => bamboo_core::W2uMode::Disabled,
                W2uConfig::NonStart => bamboo_core::W2uMode::NonStart,
                W2uConfig::Everywhere => bamboo_core::W2uMode::Everywhere,
            })
            .bracket_mode(match self.bracket {
                BracketConfig::Disabled => bamboo_core::BracketMode::Disabled,
                BracketConfig::NonStart => bamboo_core::BracketMode::NonStart,
                BracketConfig::Everywhere => bamboo_core::BracketMode::Everywhere,
            })
            .build()
    }

    /// Method and display mode in the form the engine wants.
    pub fn engine_settings(&self) -> (Method, Mode) {
        (self.method.into(), self.mode.into())
    }
}

/// Write `bytes` to `path` atomically: a unique temp file in the same
/// directory (mode 0600, created refusing to follow anything planted at
/// its name) renamed over the target. Readers therefore see the old file
/// or the whole new one, never a truncated middle: `fs::write` cuts to
/// zero first, and a reader or a crash in that window used to leave an
/// empty config behind for the next save to cement as defaults.
pub(crate) fn atomic_write(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let Some(parent) = path.parent() else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "path has no parent directory",
        ));
    };
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "tmp".to_string());
    for _ in 0..16 {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default();
        let tmp = parent.join(format!("{file_name}.tmp-{stamp}"));
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut file = match opts.open(&tmp) {
            Ok(file) => file,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        };
        let written = file.write_all(bytes).and_then(|()| file.flush());
        drop(file);
        if let Err(e) = written {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
        match std::fs::rename(&tmp, path) {
            Ok(()) => return Ok(()),
            Err(e) => {
                let _ = std::fs::remove_file(&tmp);
                return Err(e);
            }
        }
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::AlreadyExists,
        "could not create a unique temp file",
    ))
}

/// Where the engine leaves "open this app's timing window" for the settings
/// window: the picker's tune row writes it, the window's poller consumes it.
/// A file, not a CLI argument, because the settings window is single-instance
/// and a second launch would drop its arguments on the floor.
fn tuning_request_path() -> Option<std::path::PathBuf> {
    Config::path().and_then(|p| p.parent().map(|dir| dir.join("tuning-request")))
}

/// Ask the settings window to open the per-app timing window for `pattern`.
pub fn request_app_tuning(pattern: &str) -> std::io::Result<()> {
    let path = tuning_request_path()
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "no config dir"))?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    atomic_write(&path, format!("{stamp} {pattern}").as_bytes())
}

/// Second launch of the settings window: GApplication drops its arguments,
/// so the new process leaves this marker for the already-running one.
fn main_window_request_path() -> Option<std::path::PathBuf> {
    Config::path().and_then(|p| p.parent().map(|dir| dir.join("main-window-request")))
}

pub fn request_main_window() {
    if let Some(path) = main_window_request_path() {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(path, b"1");
    }
}

pub fn take_main_window_request() -> bool {
    main_window_request_path().is_some_and(|path| std::fs::remove_file(path).is_ok())
}

/// Take a pending request, if it is fresh. An old one is dropped: a window
/// opened long after the hotkey must not pop a dialog.
pub fn take_app_tuning_request() -> Option<String> {
    /// Seconds a request stays worth acting on.
    const TTL: u64 = 10;
    let path = tuning_request_path()?;
    let text = std::fs::read_to_string(&path).ok()?;
    let _ = std::fs::remove_file(&path);
    let (stamp, pattern) = text.trim().split_once(' ')?;
    let stamp: u64 = stamp.parse().ok()?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    (now.saturating_sub(stamp) <= TTL && !pattern.is_empty()).then(|| pattern.to_string())
}

/// Serialize `config` over `existing`, leaving unknown keys in place.
fn merge(existing: &str, config: &Config) -> Result<String, toml::ser::Error> {
    let mut table: toml::Table = toml::from_str(existing).unwrap_or_default();
    if let toml::Value::Table(new) = toml::Value::try_from(config)? {
        for (key, value) in new {
            table.insert(key, value);
        }
    }
    // An empty app_tuning serializes to nothing at all, and a key missing from
    // the new table means "keep the file's copy" — the only way to clear the
    // last per-app override is to drop the table here, or the block the user
    // just switched off survives every later save.
    if config.app_tuning.is_empty() {
        table.remove("app_tuning");
    }
    toml::to_string_pretty(&table)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_removed_experimental_keys_still_load() {
        // Both per-word trigger lists are gone (the switches defaulted to
        // off): a config.toml still carrying them must load, not fail.
        let c: Config = toml::from_str(
            "extra_url_chars = \"`\"\nextra_url_chars_enabled = true\n\
             auto_capitalize_after = \":\"\nauto_capitalize_after_enabled = true",
        )
        .unwrap();
        assert_eq!(c.bypass_url, Config::default().bypass_url);
    }

    #[test]
    fn the_removed_display_choice_still_loads() {
        // The strip's display picker is gone — the word always shows inline —
        // so a config.toml still carrying its key must load, not fail.
        let c: Config = toml::from_str("suggest_display = \"mirror\"").unwrap();
        assert_eq!(c.suggest_words, Config::default().suggest_words);
    }

    #[test]
    fn defaults_are_preedit_telex() {
        let c = Config::default();
        assert!(c.enabled);
        assert_eq!(c.method, MethodConfig::Telex);
        // Preedit renders in the application itself — the most compatible
        // default (requested for install defaults).
        assert_eq!(c.mode, ModeConfig::Preedit);
        assert_eq!(c.charset, CharsetConfig::Unicode);
        assert!(c.auto_correct);
        assert!(c.macro_enabled);
        assert!(!c.em_dash);
        assert!(c.cycle_mode_hotkey.is_empty());
        assert!(c.enabled_hotkey.is_empty());
        assert!(c.app_tuning_hotkey.is_empty());
    }

    #[test]
    fn backspace_tone_reads_every_choice() {
        // The settings window writes these names; each must read back.
        for (name, want) in [
            ("tonefirst", BackspaceToneConfig::ToneFirst),
            ("wholechar", BackspaceToneConfig::WholeChar),
            ("unikeywalk", BackspaceToneConfig::UnikeyWalk),
            ("wholechar_restore", BackspaceToneConfig::WholeCharRestore),
        ] {
            let c = Config::from_toml(&format!("backspace_tone = \"{name}\"\n"));
            assert_eq!(c.backspace_tone, want, "{name}");
        }
    }

    #[test]
    fn retone_mode_reads_names_and_the_old_switch() {
        // The switch era wrote a bool; the enum era writes a name. Both must
        // load, and a file written by either must not reset the rest.
        let c = Config::from_toml("retone_committed = true\nmode = \"flow\"\n");
        assert_eq!(c.retone_committed, RetoneMode::Mark);
        assert_eq!(c.mode, ModeConfig::Flow, "the rest of the file still loads");
        let c = Config::from_toml("retone_committed = false\n");
        assert_eq!(c.retone_committed, RetoneMode::Off);
        let c = Config::from_toml("retone_committed = \"mark\"\n");
        assert_eq!(c.retone_committed, RetoneMode::Mark);
        let c = Config::from_toml("retone_committed = \"mark_line_end\"\n");
        assert_eq!(c.retone_committed, RetoneMode::MarkLineEnd);
        let c = Config::from_toml("retone_committed = \"keep_position\"\n");
        assert_eq!(c.retone_committed, RetoneMode::KeepPosition);
        // An old file carrying the removed scope key still loads, and the
        // scope no longer restricts the repair.
        let c = Config::from_toml("retone_scope = \"word_end\"\n");
        assert_eq!(c.retone_committed, RetoneMode::Off);
        // Round trip: what the settings window saves reads back the same.
        for mode in [
            RetoneMode::Off,
            RetoneMode::Mark,
            RetoneMode::MarkLineEnd,
            RetoneMode::KeepPosition,
        ] {
            let text = toml::to_string(&Config {
                retone_committed: mode,
                ..Config::default()
            })
            .expect("serialize");
            assert_eq!(Config::from_toml(&text).retone_committed, mode);
        }
    }

    #[test]
    fn charset_is_read_from_toml() {
        let c: Config = toml::from_str("charset = \"vni\"").unwrap();
        assert_eq!(c.charset, CharsetConfig::Vni);
        let c: Config = toml::from_str("charset = \"nfd\"").unwrap();
        assert_eq!(c.charset, CharsetConfig::Nfd);
        let c: Config = toml::from_str("charset = \"cp1258\"").unwrap();
        assert_eq!(c.charset, CharsetConfig::Cp1258);
    }

    #[test]
    fn forwardkeyevent_key_and_aliases_parse_as_forwardbackspace() {
        for key in [
            "forwardbackspace",
            "forwardkeyevent",
            "forwardkey",
            "forward-key-event",
            "forward_key_event",
        ] {
            assert_eq!(
                ModeConfig::from_key(key),
                Some(ModeConfig::ForwardBackspace)
            );
        }
        let c: Config = toml::from_str("mode = \"forwardkeyevent\"\n").unwrap();
        assert_eq!(c.mode, ModeConfig::ForwardBackspace);
        assert_eq!(c.mode.key(), "forwardbackspace");
    }

    #[test]
    fn nonpreedit_keys_migrate_to_surrounding() {
        // NonPreedit merged into Surrounding: every old spelling keeps
        // loading, in the global mode, an app rule and the visible list.
        // `key()` stays "surrounding" — one mode must not gain a second
        // canonical name.
        for key in ["nonpreedit", "non-preedit", "non_preedit"] {
            assert_eq!(ModeConfig::from_key(key), Some(ModeConfig::Surrounding));
            // The serde aliases carry the same spellings for config.toml.
            let c: Config = toml::from_str(&format!("mode = \"{key}\"\n")).unwrap();
            assert_eq!(c.mode, ModeConfig::Surrounding);
        }
        assert_eq!(ModeConfig::Surrounding.key(), "surrounding");
        let c: Config =
            toml::from_str("[[app_rules]]\npattern = \"gedit\"\nmode = \"nonpreedit\"\n").unwrap();
        assert_eq!(c.app_rules[0].mode, ModeConfig::Surrounding);
    }

    #[test]
    fn turbo_key_migrates_to_flow() {
        // Turbo merged into Flow: the old key keeps loading, in the global
        // mode, an app rule and the visible list. `key()` stays "flow" —
        // one mode must not gain a second canonical name.
        assert_eq!(ModeConfig::from_key("turbo"), Some(ModeConfig::Flow));
        // The serde alias carries the same spelling for config.toml.
        let c: Config = toml::from_str("mode = \"turbo\"\n").unwrap();
        assert_eq!(c.mode, ModeConfig::Flow);
        assert_eq!(ModeConfig::Flow.key(), "flow");
        let c: Config =
            toml::from_str("[[app_rules]]\npattern = \"gedit\"\nmode = \"turbo\"\n").unwrap();
        assert_eq!(c.app_rules[0].mode, ModeConfig::Flow);
    }

    #[test]
    fn select_key_migrates_to_flow() {
        // Select merged into Flow: the old key keeps loading, in the global
        // mode, an app rule and the visible list. `key()` stays "flow" —
        // one mode must not gain a second canonical name.
        assert_eq!(ModeConfig::from_key("select"), Some(ModeConfig::Flow));
        // The serde alias carries the same spelling for config.toml.
        let c: Config = toml::from_str("mode = \"select\"\n").unwrap();
        assert_eq!(c.mode, ModeConfig::Flow);
        assert_eq!(ModeConfig::Flow.key(), "flow");
        let c: Config =
            toml::from_str("[[app_rules]]\npattern = \"gedit\"\nmode = \"select\"\n").unwrap();
        assert_eq!(c.app_rules[0].mode, ModeConfig::Flow);
    }

    #[test]
    fn clipboard_channel_value_migrates_to_commit() {
        // The clipboard paste channel died (owner decision 15/11): an old
        // file's `unicode_channel = "clipboard"` must parse as Commit, and
        // a save must persist the current spelling so the value converges.
        let c: Config = toml::from_str("unicode_channel = \"clipboard\"\n").unwrap();
        assert_eq!(c.unicode_channel, UnicodeChannel::Commit);
        let text = toml::to_string_pretty(&c).unwrap();
        assert!(
            text.contains("unicode_channel = \"commit\""),
            "the round-trip must persist the current spelling: {text}"
        );
        let back: Config = toml::from_str(&text).unwrap();
        assert_eq!(back.unicode_channel, UnicodeChannel::Commit);
    }

    #[test]
    fn forward_key_event_mode_key_round_trips() {
        let c: Config = toml::from_str("mode = \"forwardkeyevent\"").unwrap();
        assert_eq!(c.mode, ModeConfig::ForwardBackspace);
        assert_eq!(c.mode.key(), "forwardbackspace");
        assert_eq!(
            ModeConfig::from_key("forwardkey"),
            Some(ModeConfig::ForwardBackspace),
            "the short alias must keep working"
        );
        // Both compatibility switches ship on: a fresh install gets the
        // behaviour that keeps X11 and XIM clients working out of the box.
        let c = Config::default();
        assert!(c.x11_delete_without_report);
        assert!(c.preedit_for_xim);
        let c: Config =
            toml::from_str("x11_delete_without_report = true\npreedit_for_xim = true\n").unwrap();
        assert!(c.x11_delete_without_report);
        assert!(c.preedit_for_xim);
        let c = Config::from_toml("mode = \"preedit\"\n");
        assert!(c.x11_delete_without_report && c.preedit_for_xim);
    }

    #[test]
    fn forwardselect_keys_migrate_to_forwardbackspace() {
        // ForwardSelect merged into ForwardBackspace: every old spelling
        // keeps loading, in the global mode, an app rule and the visible
        // list. `key()` stays "forwardbackspace" — one mode must not gain a
        // second canonical name.
        for key in [
            "forwardselect",
            "forwardkeyevent2",
            "forwardkeyeventii",
            "forward-key-event-2",
            "forward_key_event_2",
        ] {
            assert_eq!(
                ModeConfig::from_key(key),
                Some(ModeConfig::ForwardBackspace)
            );
            // The serde aliases carry the same spellings for config.toml.
            let c: Config = toml::from_str(&format!("mode = \"{key}\"\n")).unwrap();
            assert_eq!(c.mode, ModeConfig::ForwardBackspace);
        }
        assert_eq!(ModeConfig::ForwardBackspace.key(), "forwardbackspace");
        // A per-app rule can pin the mode by an old spelling, and the value
        // maps onto the engine mode the walk dispatches on.
        let c: Config =
            toml::from_str("[[app_rules]]\npattern = \"game\"\nmode = \"forwardselect\"\n")
                .unwrap();
        assert_eq!(c.app_rules[0].mode, ModeConfig::ForwardBackspace);
        assert_eq!(
            Mode::from(c.app_rules[0].mode),
            crate::engine::Mode::ForwardBackspace
        );
    }

    #[test]
    fn smoothforward_keys_migrate_to_flow() {
        // SmoothForward merged into Flow: every old spelling keeps loading,
        // in the global mode, an app rule and the visible list. `key()` stays
        // "flow" — one mode must not gain a second canonical name.
        for key in ["smoothforward", "smooth-forward"] {
            assert_eq!(ModeConfig::from_key(key), Some(ModeConfig::Flow));
            // The serde aliases carry the same spellings for config.toml.
            let c: Config = toml::from_str(&format!("mode = \"{key}\"\n")).unwrap();
            assert_eq!(c.mode, ModeConfig::Flow);
        }
        assert_eq!(ModeConfig::Flow.key(), "flow");
        // A per-app rule can pin the mode by either spelling, and the value
        // maps onto the engine mode Flow dispatches on.
        let c: Config =
            toml::from_str("[[app_rules]]\npattern = \"chrome\"\nmode = \"smoothforward\"\n")
                .unwrap();
        assert_eq!(c.app_rules[0].mode, ModeConfig::Flow);
        assert_eq!(Mode::from(c.app_rules[0].mode), crate::engine::Mode::Flow);
    }

    #[test]
    fn removed_mode_keys_in_every_config_position_map_to_the_five() {
        // One old file carrying a removed spelling in every position a mode
        // key can occupy: the global mode, two app rules and the panel menu
        // list. The whole file must parse, and every position must land on
        // the five canonical modes.
        let toml_text = r#"
mode = "smoothforward"
menu_modes = ["preedit", "turbo"]

[[app_rules]]
pattern = "chrome"
mode = "turbo"

[[app_rules]]
pattern = "game"
mode = "forwardselect"
"#;
        let c: Config = toml::from_str(toml_text).unwrap();
        assert_eq!(c.mode, ModeConfig::Flow);
        assert_eq!(c.app_rules[0].mode, ModeConfig::Flow);
        assert_eq!(c.app_rules[1].mode, ModeConfig::ForwardBackspace);
        // The panel list parses as-is (raw strings); the submenu maps its
        // spellings through from_key — pinned by ibus_prop's display tests.
        assert_eq!(
            c.menu_modes,
            vec!["preedit".to_string(), "turbo".to_string()]
        );
    }

    #[test]
    fn nav_key_while_preedit_key_round_trips() {
        // The caret moves on the first navigation key: an old config without
        // the key keeps the shipped default.
        assert_eq!(Config::default().nav_key_while_preedit, "forward");
        let c: Config = toml::from_str("nav_key_while_preedit = \"swallow\"").unwrap();
        assert_eq!(c.nav_key_while_preedit, "swallow");
        let c = Config::from_toml("mode = \"preedit\"\n");
        assert_eq!(c.nav_key_while_preedit, "forward");
        // The raw string is stored as-is; the engine normalizes unknown
        // values to forward (same tolerance as the GUI language value).
        let c: Config = toml::from_str("nav_key_while_preedit = \"weird\"").unwrap();
        assert_eq!(c.nav_key_while_preedit, "weird");
    }

    #[test]
    fn quick_menu_round_trips_and_defaults_to_the_old_menu() {
        // The default is the menu the engine shipped before the list became
        // editable, so an upgrade changes nothing on the panel.
        assert_eq!(
            Config::default().quick_menu,
            vec![
                "macro".to_string(),
                "auto_capitalize".to_string(),
                "abbreviations".to_string(),
            ]
        );
        let c: Config = toml::from_str("quick_menu = [\"bypass_url\", \"em_dash\"]").unwrap();
        assert_eq!(
            c.quick_menu,
            vec!["bypass_url".to_string(), "em_dash".to_string()]
        );
        // A file without the key still parses (the engine must not drop
        // settings it does not recognise on the next save).
        let c: Config = toml::from_str("mode = \"preedit\"\n").unwrap();
        assert_eq!(c.quick_menu.len(), 3);
    }

    #[test]
    fn menu_modes_round_trip_and_default_to_every_mode() {
        assert_eq!(
            Config::default().menu_modes,
            vec![
                "preedit".to_string(),
                "surrounding".to_string(),
                "flow".to_string(),
                "forwardbackspace".to_string(),
                "off".to_string(),
            ]
        );
        let c: Config = toml::from_str("menu_modes = [\"flow\", \"off\", \"preedit\"]").unwrap();
        assert_eq!(
            c.menu_modes,
            vec!["flow".to_string(), "off".to_string(), "preedit".to_string()]
        );
        let c: Config = toml::from_str("mode = \"preedit\"\n").unwrap();
        assert_eq!(c.menu_modes.len(), 5);

        // An upgraded file keeps its old four-mode list only after the load
        // migration (from_toml is the raw parse; `load` upgrades).
        let mut old = Config {
            menu_modes: ["preedit", "surrounding", "flow", "off"]
                .map(str::to_string)
                .to_vec(),
            ..Config::default()
        };
        old.upgrade_menu_modes();
        assert_eq!(old.menu_modes.len(), 5);
        // A list the user trimmed by hand stays as it is.
        let mut trimmed = Config {
            menu_modes: vec!["off".into(), "preedit".into()],
            ..Config::default()
        };
        trimmed.upgrade_menu_modes();
        assert_eq!(
            trimmed.menu_modes,
            vec!["off".to_string(), "preedit".into()]
        );
    }

    #[test]
    fn the_emoji_hotkey_defaults_to_the_grave_key() {
        assert_eq!(Config::default().emoji_hotkey, "Ctrl+`");
        // The shipped `Ctrl+~` (Shift needed on a US layout) moves over; a
        // binding the user chose stays.
        let mut old = Config {
            emoji_hotkey: "Ctrl+~".into(),
            ..Config::default()
        };
        old.upgrade_emoji_hotkey();
        assert_eq!(old.emoji_hotkey, "Ctrl+`");
        let mut own = Config {
            emoji_hotkey: "Control+Alt+e".into(),
            ..Config::default()
        };
        own.upgrade_emoji_hotkey();
        assert_eq!(own.emoji_hotkey, "Control+Alt+e");
    }

    #[test]
    fn every_display_mode_is_offered_in_one_order() {
        assert_eq!(
            ModeConfig::ALL,
            [
                ModeConfig::Preedit,
                ModeConfig::Surrounding,
                ModeConfig::Flow,
                ModeConfig::ForwardBackspace,
                ModeConfig::Off,
            ]
        );
        // Every entry has a unique canonical key, so the pickers, the panel
        // menu and the cycle hotkey agree on one list.
        let keys: Vec<&str> = ModeConfig::ALL.iter().map(|m| m.key()).collect();
        let mut unique = keys.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), keys.len());
    }

    #[test]
    fn the_removed_visibility_list_still_loads() {
        // The mode-visibility switches are gone (all five modes always
        // show), so a file still carrying their list must load, not fail.
        let c: Config = toml::from_str("visible_modes = [\"preedit\", \"off\"]\n").unwrap();
        assert_eq!(c.mode, Config::default().mode);
    }

    #[test]
    fn menu_tree_round_trips_through_toml() {
        // Absent key: None — the engine synthesizes the shipped menu shape.
        let c: Config = toml::from_str("mode = \"preedit\"\n").unwrap();
        assert_eq!(c.menu, None);
        assert!(!Config::default().default_menu().is_empty());
        // The synthesized default: full charset/method groups, the display
        // group from `menu_modes` (every mode on a fresh install).
        let d = Config::default().default_menu();
        let radios = |g: &str| {
            d.iter().find_map(|n| match n {
                MenuNode::Radios { group, children } if group == g => Some(children.clone()),
                _ => None,
            })
        };
        assert_eq!(
            radios("charset"),
            Some(
                crate::ibus_prop::CHARSETS
                    .iter()
                    .map(|(k, ..)| k.to_string())
                    .collect::<Vec<_>>()
            )
        );
        assert_eq!(radios("display"), Some(Config::default().menu_modes));

        let toml_text = r#"
[[menu]]
type = "folder"
label = "Cá nhân"
children = [ { type = "toggle", key = "em_dash" }, { type = "separator" } ]

[[menu]]
type = "radios"
group = "display"
children = ["preedit", "flow"]
"#;
        let c: Config = toml::from_str(toml_text).unwrap();
        let menu = c.menu.expect("menu key present");
        assert_eq!(
            menu,
            vec![
                MenuNode::Folder {
                    label: "Cá nhân".into(),
                    children: vec![
                        MenuNode::Toggle {
                            key: "em_dash".into()
                        },
                        MenuNode::Separator,
                    ],
                },
                MenuNode::Radios {
                    group: "display".into(),
                    children: vec!["preedit".into(), "flow".into()],
                },
            ]
        );
        // A broken menu node is dropped key-wise by from_toml's salvage path
        // (bad TOML value → default for that key), never fatal.
        let c = Config::from_toml("menu = 42\n");
        assert_eq!(c.menu, None);
    }

    #[test]
    fn save_keeps_keys_this_build_does_not_know() {
        let config = Config {
            method: MethodConfig::Vni,
            ..Config::default()
        };
        let text = merge("method = \"telex\"\nw2u_mode = \"disabled\"\n", &config).unwrap();
        let back: toml::Table = toml::from_str(&text).unwrap();
        assert_eq!(back["method"], toml::Value::String("vni".into()));
        assert_eq!(back["w2u_mode"], toml::Value::String("disabled".into()));
    }

    #[test]
    fn atomic_write_replaces_in_full_and_leaves_no_temp() {
        let dir = crate::test_support::TempDir::new("atomic-write");
        let path = dir.path().join("config.toml");
        std::fs::write(&path, b"old-content").unwrap();
        atomic_write(&path, b"new-content").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"new-content");
        let names: Vec<String> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            names,
            vec!["config.toml".to_string()],
            "no temp file is left behind: {names:?}"
        );
        let other = dir.path().join("fresh.toml");
        atomic_write(&other, b"x").unwrap();
        assert_eq!(std::fs::read(&other).unwrap(), b"x");
    }

    #[test]
    fn one_bad_value_does_not_discard_the_rest() {
        let c = Config::from_toml("w2u = \"everywhre\"\nmode = \"preedit\"\nbypass_url = false\n");
        assert_eq!(c.mode, ModeConfig::Preedit, "the good keys must survive");
        assert!(!c.bypass_url);
        assert_eq!(c.w2u, W2uConfig::Disabled, "the bad key falls back");
        assert!(c.enabled, "missing keys take defaults");
    }

    #[test]
    fn preferred_backend_defaults_to_auto() {
        let c = Config::from_toml("");
        assert_eq!(c.preferred_backend, PreferredBackendConfig::Auto);
    }

    #[test]
    fn preferred_backend_parses_the_four_kinds() {
        for (text, want) in [
            ("uinput", PreferredBackendConfig::Uinput),
            ("xtest", PreferredBackendConfig::XTest),
            (
                "wlr-virtual-keyboard",
                PreferredBackendConfig::WlrVirtualKeyboard,
            ),
            ("libei", PreferredBackendConfig::Libei),
        ] {
            let c = Config::from_toml(&format!("preferred_backend = \"{text}\"\n"));
            assert_eq!(c.preferred_backend, want, "value `{text}`");
        }
    }

    #[test]
    fn unknown_preferred_backend_value_is_dropped_and_the_rest_kept() {
        let c = Config::from_toml(
            "preferred_backend = \"typo\"\nmode = \"preedit\"\nbypass_url = false\n",
        );
        assert_eq!(
            c.preferred_backend,
            PreferredBackendConfig::Auto,
            "the bad key falls back"
        );
        assert_eq!(c.mode, ModeConfig::Preedit, "the good keys must survive");
        assert!(!c.bypass_url);
    }

    #[test]
    fn the_copy_switch_defaults_on_and_is_remembered() {
        // On by default: a pasted report should not carry typed text unless the
        // user turned masking off on purpose.
        assert!(Config::from_toml("").debug_hide_text);
        assert!(!Config::from_toml("debug_hide_text = false\n").debug_hide_text);
    }

    #[test]
    fn the_pause_wins_over_the_master_log_switch() {
        let mut c = Config::from_toml("debug_log = true\n");
        assert!(c.log_enabled(), "tiers on, not paused: the file is written");
        c.debug_log_paused = true;
        assert!(
            !c.log_enabled(),
            "a paused log writes nothing while its tiers stay saved"
        );
        c.debug_log = false;
        c.debug_log_paused = false;
        assert!(!c.log_enabled(), "the master switch still turns it off");
    }

    #[test]
    fn debug_log_pause_defaults_off_and_parses() {
        // The pause button keeps the log tiers as the user set them and only
        // stops the writer, so it has to survive a save/load round trip.
        let c = Config::from_toml("");
        assert!(!c.debug_log_paused);
        let c = Config::from_toml("debug_log = true\ndebug_log_paused = true\n");
        assert!(c.debug_log && c.debug_log_paused);
    }

    #[test]
    fn debug_log_keys_defaults_off_and_parses() {
        let c = Config::from_toml("");
        assert!(!c.debug_log_keys);
        let c = Config::from_toml("debug_log_keys = true\n");
        assert!(c.debug_log_keys);
    }

    #[test]
    fn a_readable_rule_still_fires_on_the_raw_class() {
        // Rules saved while the picker wrote the readable name (`Files`,
        // `Text Editor`) must keep firing after the picker went back to the
        // class, which is what matching compares against.
        let readable = vec![AppRule {
            pattern: "Text Editor".into(),
            mode: ModeConfig::Flow,
        }];
        assert_eq!(
            app_rule_mode(&readable, Some("wayland:org.gnome.TextEditor")),
            Some(ModeConfig::Flow)
        );
        assert_eq!(
            app_rule_mode(&readable, Some("gtk4-im:gnome-text-editor")),
            Some(ModeConfig::Flow)
        );
        assert_eq!(app_rule_mode(&readable, Some("wayland:Alacritty")), None);
    }

    #[test]
    fn a_shell_rule_fires_on_the_compositor_client_string() {
        // The shell's own search field reports the bare client name, so a rule
        // written from the picker's display name has to match it.
        assert!(app_rule_matches("GNOME Shell", Some("gnome-shell")));
        assert!(app_rule_matches("gnome-shell", Some("gnome-shell")));
        assert!(!app_rule_matches("GNOME Shell", Some("wayland:Alacritty")));
    }

    #[test]
    fn a_rule_fires_whatever_source_named_the_app() {
        let fire = |pattern: &str, target: &str| app_rule_matches(pattern, Some(target));
        // The same app seen through the extension, xprop and a toolkit name.
        assert!(fire(
            "wayland:org.gnome.TextEditor",
            "x11:gnome-text-editor"
        ));
        assert!(fire(
            "x11:gnome-text-editor",
            "wayland:org.gnome.TextEditor"
        ));
        assert!(fire("x11:Sublime_text", "gtk3-im:sublime_text"));
        assert!(fire("wayland:Discord", "gtk4-im:discord"));
        // Different apps stay apart.
        assert!(!fire("Discord", "gtk3-im:slack"));
        assert!(!fire("firefox", "gtk4-im:chromium"));
    }

    #[test]
    fn the_unnamed_rule_is_written_once_and_only_matches_unnamed_clients() {
        let mut c = Config::from_toml("");
        c.set_rule_mode_for_target(UNNAMED_PATTERN, ModeConfig::Flow);
        c.set_rule_mode_for_target(UNNAMED_PATTERN, ModeConfig::Preedit);
        assert_eq!(c.app_rules.len(), 1, "a second pick must update, not add");
        assert_eq!(app_rule_mode(&c.app_rules, None), Some(ModeConfig::Preedit));
        assert_eq!(app_rule_mode(&c.app_rules, Some("firefox")), None);
    }

    #[test]
    fn app_rule_matches_substring_case_insensitive_first_win() {
        let rules = vec![
            AppRule {
                pattern: "fire".into(),
                mode: ModeConfig::Preedit,
            },
            AppRule {
                pattern: "fox".into(),
                mode: ModeConfig::Off,
            },
            AppRule {
                pattern: String::new(),
                mode: ModeConfig::Surrounding,
            },
        ];
        // The transport prefix is stripped before matching.
        assert_eq!(
            app_rule_mode(&rules, Some("wayland:Firefox")),
            Some(ModeConfig::Preedit)
        );
        // The first rule misses `nightfox`, the second hits; the empty
        // pattern must not catch everything after them.
        assert_eq!(
            app_rule_mode(&rules, Some("gtk3-im:nightfox")),
            Some(ModeConfig::Off)
        );
        assert_eq!(app_rule_mode(&rules, Some("Chromium")), None);
        assert_eq!(app_rule_mode(&rules, None), None);

        // A rule may carry the prefix the focus extension names apps with;
        // the target is matched bare, so the pattern has to be stripped too.
        let named = vec![AppRule {
            pattern: "wayland:gnome-text-editor".into(),
            mode: ModeConfig::Flow,
        }];
        assert_eq!(
            app_rule_mode(&named, Some("wayland:gnome-text-editor")),
            Some(ModeConfig::Flow)
        );
    }

    #[test]
    fn app_rule_none_matches_only_unnamed_clients() {
        let rules = vec![AppRule {
            pattern: "none".into(),
            mode: ModeConfig::Surrounding,
        }];
        assert_eq!(app_rule_mode(&rules, None), Some(ModeConfig::Surrounding));
        assert_eq!(app_rule_mode(&rules, Some("xim")), None);
        assert_eq!(app_rule_mode(&rules, Some("wayland:Firefox")), None);
    }

    #[test]
    fn roundtrips_through_toml() {
        let c = Config {
            method: MethodConfig::Vni,
            mode: ModeConfig::Preedit,
            modern_tone_style: false,
            app_rules: vec![AppRule {
                pattern: "kate".into(),
                mode: ModeConfig::Preedit,
            }],
            ..Config::default()
        };
        let text = toml::to_string_pretty(&c).unwrap();
        let back: Config = toml::from_str(&text).unwrap();
        assert_eq!(back.method, MethodConfig::Vni);
        assert_eq!(back.mode, ModeConfig::Preedit);
        assert!(!back.modern_tone_style);
        assert_eq!(back.app_rules, c.app_rules);
    }

    #[test]
    fn partial_file_uses_defaults_for_missing_keys() {
        let c: Config = toml::from_str("mode = \"preedit\"").unwrap();
        assert_eq!(c.mode, ModeConfig::Preedit);
        assert!(c.enabled, "missing keys take defaults");
        // Missing app_rules stay empty — nothing ships pre-added.
        assert!(c.app_rules.is_empty());
    }

    #[test]
    fn mode_surrounding_roundtrips() {
        let c: Config = toml::from_str("mode = \"surrounding\"").unwrap();
        assert_eq!(c.mode, ModeConfig::Surrounding);
    }

    #[test]
    fn method_microsoft_roundtrips() {
        let c: Config = toml::from_str("method = \"microsoft\"").unwrap();
        assert_eq!(c.method, MethodConfig::Microsoft);
        let (method, _) = c.engine_settings();
        assert_eq!(method, Method::MsLayout);
    }

    #[test]
    fn w2u_and_bracket_map_to_bamboo() {
        let c: Config = toml::from_str("w2u = \"everywhere\"\nbracket = \"nonstart\"").unwrap();
        let b = c.bamboo_config();
        assert_eq!(b.w2u_mode, bamboo_core::W2uMode::Everywhere);
        assert_eq!(b.bracket_mode, bamboo_core::BracketMode::NonStart);
    }

    #[test]
    fn extended_finals_defaults_off_and_maps_to_bamboo() {
        // New key (bamboo-core 0.6.0): an old file without it stays off,
        // the switch maps onto the core flag.
        let c: Config = toml::from_str("").unwrap();
        assert!(!c.extended_finals);
        assert!(!c.bamboo_config().extended_finals);
        let c: Config = toml::from_str("extended_finals = true").unwrap();
        assert!(c.bamboo_config().extended_finals);
    }

    #[test]
    fn extended_onsets_defaults_off_and_maps_to_bamboo() {
        // Ships off so no rare onset composes until the row says so.
        let c: Config = toml::from_str("").unwrap();
        assert_eq!(c.extended_onsets, ExtendedOnsetsConfig::Off);
        assert!(!c.bamboo_config().extended_onsets);
        // z and p are ours alone: bamboo-core keeps f, j, w off.
        let c: Config = toml::from_str("extended_onsets = \"zp\"").unwrap();
        assert_eq!(c.extended_onsets, ExtendedOnsetsConfig::Zp);
        assert!(!c.bamboo_config().extended_onsets);
        assert!(c.extended_onsets.keeps_zp());
        assert!(!c.extended_onsets.keeps_fjw());
        let c: Config = toml::from_str("extended_onsets = \"all\"").unwrap();
        assert!(c.bamboo_config().extended_onsets);
        assert!(c.extended_onsets.keeps_zp() && c.extended_onsets.keeps_fjw());
        // The f, j, w entry on its own: bamboo composes them, z and p stay out.
        let c: Config = toml::from_str("extended_onsets = \"fjw\"").unwrap();
        assert_eq!(c.extended_onsets, ExtendedOnsetsConfig::Fjw);
        assert!(c.bamboo_config().extended_onsets);
        assert!(!c.extended_onsets.keeps_zp());
        assert!(c.extended_onsets.keeps_fjw());
        // A file saved while the row was a switch keeps its meaning: true
        // meant the f, j, w side, which is now its own entry.
        let c: Config = toml::from_str("extended_onsets = true").unwrap();
        assert_eq!(c.extended_onsets, ExtendedOnsetsConfig::Fjw);
        assert!(c.bamboo_config().extended_onsets);
        let c: Config = toml::from_str("extended_onsets = false").unwrap();
        assert_eq!(c.extended_onsets, ExtendedOnsetsConfig::Off);
        assert!(!c.bamboo_config().extended_onsets);
        // And the file writes the word, not the old switch.
        let text = toml::to_string(&Config::default()).unwrap();
        assert!(text.contains("extended_onsets = \"off\""), "{text}");
    }

    #[test]
    fn flow_atomic_rewrite_defaults_on_and_round_trips() {
        assert!(Config::default().flow_atomic_rewrite);
        let c: Config = toml::from_str("flow_atomic_rewrite = false").unwrap();
        assert!(!c.flow_atomic_rewrite);
    }

    #[test]
    fn flow_report_wait_defaults_off_and_round_trips() {
        assert!(!Config::default().flow_report_wait);
        let c: Config = toml::from_str("flow_report_wait = true").unwrap();
        assert!(c.flow_report_wait);
    }

    #[test]
    fn forward_report_delete_defaults_off_and_round_trips() {
        assert!(!Config::default().forward_report_delete);
        let c: Config = toml::from_str("forward_report_delete = true").unwrap();
        assert!(c.forward_report_delete);
    }

    #[test]
    fn reopen_last_committed_defaults_on_and_round_trips() {
        assert!(Config::default().reopen_last_committed);
        let c: Config = toml::from_str("reopen_last_committed = false").unwrap();
        assert!(!c.reopen_last_committed);
    }

    #[test]
    fn backspace_tone_follow_style_defaults_on_and_round_trips() {
        // Ships on: the dropdown beside it rules a tone key typed last.
        assert!(Config::default().backspace_tone_follow_style);
        let c: Config = toml::from_str("backspace_tone_follow_style = false").unwrap();
        assert!(!c.backspace_tone_follow_style);
    }

    #[test]
    fn keep_repeats_raw_defaults_off_and_round_trips() {
        // Wrapper-level switch: no bamboo_config mapping to check — the
        // guard sits in the wrapper, ahead of composition.
        let c: Config = toml::from_str("").unwrap();
        assert!(!c.keep_repeats_raw);
        let c: Config = toml::from_str("keep_repeats_raw = true").unwrap();
        assert!(c.keep_repeats_raw);
    }

    #[test]
    fn suggest_words_defaults_off_and_round_trips() {
        // Wrapper-level switch: no bamboo_config mapping to check — the
        // strip lives in the engine, ahead of the word commit.
        let c: Config = toml::from_str("").unwrap();
        assert!(!c.suggest_words);
        let c: Config = toml::from_str("suggest_words = true").unwrap();
        assert!(c.suggest_words);
    }

    #[test]
    fn suggest_language_defaults_to_both_and_reads_its_three_spellings() {
        // A config written before the key existed keeps the shipped
        // behaviour, which is both languages.
        let c: Config = toml::from_str("").unwrap();
        assert_eq!(c.suggest_language, SuggestLanguageConfig::Both);
        for (text, want) in [
            ("suggest_language = \"both\"", SuggestLanguageConfig::Both),
            (
                "suggest_language = \"vi\"",
                SuggestLanguageConfig::Vietnamese,
            ),
            ("suggest_language = \"en\"", SuggestLanguageConfig::English),
        ] {
            let c: Config = toml::from_str(text).unwrap();
            assert_eq!(c.suggest_language, want, "{text}");
        }
    }

    #[test]
    fn retired_predict_key_parses_and_drops() {
        // The predict switch merged into `suggest_words`: a config still
        // carrying the retired key parses (serde ignores unknown keys) and
        // the surviving switch keeps its own value.
        let c: Config = toml::from_str("suggest_predict = true").unwrap();
        assert!(!c.suggest_words);
        let c: Config = toml::from_str("suggest_predict = true\nsuggest_words = true").unwrap();
        assert!(c.suggest_words);
    }

    #[test]
    fn a_config_that_still_carries_keep_composed_words_loads() {
        // The switch is gone (it put stray letters into English words); a file
        // written by an older build still has the key and must load, with the
        // key simply saying nothing.
        let c: Config = toml::from_str("keep_composed_words = true").unwrap();
        assert!(
            !c.keep_repeats_raw,
            "the retired key leaves the default alone"
        );
        let c: Config =
            toml::from_str("keep_composed_words = true\nkeep_repeats_raw = true").unwrap();
        assert!(c.keep_repeats_raw);
    }

    #[test]
    fn the_retired_auto_restore_key_is_ignored() {
        // The two restore switches are one key now: a file still carrying
        // `auto_restore` loads (serde ignores unknown keys) and does not
        // override the surviving switch.
        let c: Config = toml::from_str("auto_restore = false").unwrap();
        assert!(c.auto_correct, "the retired key says nothing");
        let c: Config = toml::from_str("auto_restore = false\nauto_correct = false").unwrap();
        assert!(!c.auto_correct);
    }

    #[test]
    fn the_retired_learn_switch_is_ignored_not_fatal() {
        // Learning now follows the word-suggestion switch; an old config
        // still carrying the key must load instead of erroring out.
        let c: Config = toml::from_str("suggest_learn = true").unwrap();
        assert!(!c.suggest_words);
    }

    #[test]
    fn extended_onsets_change_how_f_j_w_words_take_marks() {
        // Through the engine: off keeps the keys as typed, on lets f/j/w
        // act as onset consonants so a tone key marks them.
        let mut off = crate::bamboo_wrapper::BambooWrapper::new(
            Method::Telex,
            bamboo_core::Config::builder()
                .extended_onsets(false)
                .build(),
        );
        for c in "fos".chars() {
            off.process_char(c);
        }
        assert_eq!(off.output(), "fos");
        let mut on = crate::bamboo_wrapper::BambooWrapper::new(
            Method::Telex,
            bamboo_core::Config::builder().extended_onsets(true).build(),
        );
        for c in "fos".chars() {
            on.process_char(c);
        }
        assert_eq!(on.output(), "fó");
    }

    #[test]
    fn extended_finals_changes_how_finals_take_tones() {
        // Through the engine: off keeps the keys as typed, on lets g/k/h/nk
        // stand for ng/c/nh so the tone lands after the final too.
        let mut off = crate::bamboo_wrapper::BambooWrapper::new(
            Method::Telex,
            bamboo_core::Config::default(),
        );
        for c in "nhuwgx".chars() {
            off.process_char(c);
        }
        assert_eq!(off.output(), "nhuwgx");
        let mut on = crate::bamboo_wrapper::BambooWrapper::new(
            Method::Telex,
            bamboo_core::Config::builder().extended_finals(true).build(),
        );
        for c in "nhuwgx".chars() {
            on.process_char(c);
        }
        assert_eq!(on.output(), "nhữg");
    }

    #[test]
    fn flow_per_key_is_gone_but_old_files_still_load() {
        // The word-end-only switch died: the per-key display is the only
        // Flow path. The default no longer carries the key, and an old file
        // that still lists it parses with the key ignored — the live
        // setting beside it survives.
        let default = toml::Value::try_from(Config::default()).unwrap();
        assert!(
            default.get("flow_per_key").is_none(),
            "the removed toggle must not come back through the default"
        );
        let c: Config = toml::from_str("flow_per_key = false\nflow_per_key_delay_ms = 45").unwrap();
        assert_eq!(c.flow_per_key_delay_ms, 45);
        // Both spellings of the removed key take the same ignored-key path.
        let c: Config = toml::from_str("flow_per_key = true").unwrap();
        assert_eq!(c.flow_per_key_delay_ms, 5);
    }

    #[test]
    fn flow_per_key_delay_round_trips_and_defaults_to_5() {
        let c: Config = toml::from_str("flow_per_key_delay_ms = 120").unwrap();
        assert_eq!(c.flow_per_key_delay_ms, 120);
        assert_eq!(Config::default().flow_per_key_delay_ms, 5);
    }

    #[test]
    fn flow_backspace_retrack_is_gone_but_old_files_still_load() {
        // The experimental switch died: the Backspace retrack is standard
        // Flow behavior. The default no longer carries the key, and an old
        // file that still lists it parses with the key ignored (either
        // value) — the live delay beside it survives.
        let default = toml::Value::try_from(Config::default()).unwrap();
        assert!(
            default.get("flow_backspace_retrack").is_none(),
            "the removed switch must not come back through the default"
        );
        let c: Config =
            toml::from_str("flow_backspace_retrack = true\nflow_backspace_restore_delay_ms = 45")
                .unwrap();
        assert_eq!(c.flow_backspace_restore_delay_ms, 45);
        let c: Config = toml::from_str("flow_backspace_retrack = false").unwrap();
        assert_eq!(c.flow_backspace_restore_delay_ms, 1);
    }

    #[test]
    fn flow_backspace_restore_is_gone_but_old_files_still_load() {
        // Same removal for the restore switch: both values take the same
        // ignored-key path, the pacing value stays live.
        let default = toml::Value::try_from(Config::default()).unwrap();
        assert!(
            default.get("flow_backspace_restore").is_none(),
            "the removed switch must not come back through the default"
        );
        let c: Config =
            toml::from_str("flow_backspace_restore = true\nflow_backspace_restore_delay_ms = 0")
                .unwrap();
        assert_eq!(c.flow_backspace_restore_delay_ms, 0);
        let c: Config = toml::from_str("flow_backspace_restore = false").unwrap();
        assert_eq!(c.flow_backspace_restore_delay_ms, 1);
    }

    /// The old mode names are gone for good: an old file resets the mode to
    /// the default instead of failing to load — the fresh-start contract.
    #[test]
    fn old_mode_value_falls_back_to_default() {
        // Assembled at runtime so no rename sweep rewrites the old literal.
        let old = format!("smo{}oth", "o");
        let c = Config::from_toml(&format!("mode = \"{old}\"\nbypass_url = false\n"));
        assert_eq!(c.mode, ModeConfig::Preedit);
        assert!(!c.bypass_url);
    }

    #[test]
    fn new_method_keys_round_trip_with_aliases() {
        for (key, m) in [
            ("telex2", MethodConfig::Telex2),
            ("telexvni", MethodConfig::TelexVni),
            ("telexvniviqr", MethodConfig::TelexVniViqr),
            ("vnifrench", MethodConfig::VniFrench),
            ("telexw", MethodConfig::TelexW),
        ] {
            let c: Config = toml::from_str(&format!("method = \"{key}\"")).unwrap();
            assert_eq!(c.method, m, "{key}");
            assert_eq!(m.key(), key);
            assert_eq!(MethodConfig::from_key(key), Some(m));
        }
        // bamboo-core preset spellings load too, so a hand-edited file
        // using them still works.
        assert_eq!(
            MethodConfig::from_key("telex+vni+viqr"),
            Some(MethodConfig::TelexVniViqr)
        );
        assert_eq!(
            MethodConfig::from_key("vni french"),
            Some(MethodConfig::VniFrench)
        );
        assert_eq!(
            MethodConfig::from_key("telex w"),
            Some(MethodConfig::TelexW)
        );
        // The four shipped keys keep their exact spelling.
        assert_eq!(MethodConfig::from_key("telex"), Some(MethodConfig::Telex));
        assert_eq!(
            MethodConfig::from_key("microsoft"),
            Some(MethodConfig::Microsoft)
        );
        assert_eq!(MethodConfig::from_key("nope"), None);
    }

    #[test]
    fn picker_choice_updates_the_winning_rule() {
        let mut c = Config {
            app_rules: vec![
                AppRule {
                    pattern: "chrome".into(),
                    mode: ModeConfig::Preedit,
                },
                AppRule {
                    pattern: "chromium".into(),
                    mode: ModeConfig::Preedit,
                },
            ],
            ..Config::default()
        };
        // chrome is covered by an existing rule; a pick for a chrome target
        // must flip THAT rule in place.
        assert_eq!(
            crate::config::app_rule_mode(&c.app_rules, Some("wayland:chrome")),
            Some(ModeConfig::Preedit)
        );
        c.set_rule_mode_for_target("chrome", ModeConfig::Off);
        assert_eq!(
            crate::config::app_rule_mode(&c.app_rules, Some("wayland:chrome")),
            Some(ModeConfig::Off)
        );
        // Substring overlap: "chromium" matches the "chromium" rule first —
        // the pick must update the winning one, not the "chrome" prefix rule.
        c.set_rule_mode_for_target("chromium", ModeConfig::Flow);
        let chromium = c
            .app_rules
            .iter()
            .find(|r| r.pattern == "chromium")
            .expect("net rule");
        assert_eq!(chromium.mode, ModeConfig::Flow);
        let chrome = c
            .app_rules
            .iter()
            .find(|r| r.pattern == "chrome")
            .expect("net rule");
        assert_eq!(
            chrome.mode,
            ModeConfig::Off,
            "the chrome rule stays untouched"
        );
        // An app no rule covers gets a fresh rule at the top.
        let before = c.app_rules.len();
        c.set_rule_mode_for_target("e2epick", ModeConfig::Surrounding);
        assert_eq!(c.app_rules.len(), before + 1);
        // The pattern stays the reported name; the readable one is display only.
        assert_eq!(c.app_rules[0].pattern, "e2epick");
        assert_eq!(
            crate::config::app_rule_mode(&c.app_rules, Some("e2epick")),
            Some(ModeConfig::Surrounding)
        );
        // Re-picking updates in place instead of stacking.
        c.set_rule_mode_for_target("e2epick", ModeConfig::Off);
        assert_eq!(c.app_rules.len(), before + 1);
        assert_eq!(
            crate::config::app_rule_mode(&c.app_rules, Some("e2epick")),
            Some(ModeConfig::Off)
        );
    }

    #[test]
    fn rule_patterns_tolerate_transport_prefixes() {
        // The app-rule picker once saved patterns with the focus
        // extension's transport prefix; those rules must still fire.
        assert!(app_rule_matches("wayland:chrome", Some("wayland:chrome")));
        assert!(app_rule_matches("x11:chrome", Some("x11:chrome")));
        assert!(app_rule_matches("chrome", Some("wayland:chrome")));
    }

    #[test]
    fn the_compact_app_tuning_table_round_trips() {
        // Only the keys an app actually changes may reach the file: a global
        // default written ten times per app would bury config.toml.
        let c: Config = toml::from_str("[app_tuning.\"chrome\"]\npost_delay_ms = 90\n").unwrap();
        let t = &c.app_tuning["chrome"];
        assert_eq!(t.post_delay_ms, Some(90));
        assert_eq!(t.backspace_interval_ms, None);
        assert_eq!(t.idle_commit_ms, None);
        let text = toml::to_string(&c).unwrap();
        // The block is the whole table: no defaults, nothing else added.
        let at = text
            .find("[app_tuning.chrome]")
            .unwrap_or_else(|| panic!("{text}"));
        assert_eq!(&text[at..], "[app_tuning.chrome]\npost_delay_ms = 90\n");
    }

    #[test]
    fn clearing_every_override_drops_the_table_from_the_file() {
        // `save` merges, and a table absent from the new config is kept as an
        // unknown key — which resurrected a block the user had switched off.
        let existing = "enabled = true\n\n[app_tuning.\"chrome\"]\npost_delay_ms = 5000\n";
        let text = merge(existing, &Config::default()).unwrap();
        assert!(!text.contains("[app_tuning"), "{text}");
        // A block that still has keys overwrites the old one as before.
        let mut c = Config::default();
        c.app_tuning.insert(
            "chrome".into(),
            crate::app_tuning::Tuning {
                post_delay_ms: Some(90),
                ..Default::default()
            },
        );
        let text = merge(existing, &c).unwrap();
        assert!(text.contains("post_delay_ms = 90"), "{text}");
        assert!(!text.contains("5000"), "{text}");
    }

    #[test]
    fn an_untuned_config_writes_no_app_tuning_table() {
        let text = toml::to_string(&Config::default()).unwrap();
        assert!(!text.contains("[app_tuning"), "{text}");
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! GTK4 + libadwaita settings window, opened from the popup ("Cấu hình") or
//! with `-gui`.
//!
//! Every control writes straight to `config.toml` (and `macros.toml`); the
//! engine watches the config file mtime, so changes
//! apply within a second without restarting ibus-daemon.
//!
//! Layout: GNOME Settings style — a navigation sidebar on the left, one
//! preferences page per section on the right. Eight pages: Chung /
//! Dấu & tự động / Gõ tắt / Từ điển / Luật / Menu panel / Tinh chỉnh /
//! Giới thiệu.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;

use crate::config::{
    AutocompleteFix, BackspaceToneConfig, BracketConfig, CharsetConfig, Config,
    ExtendedOnsetsConfig, MenuNode, MethodConfig, ModeConfig, PreferredBackendConfig, RetoneMode,
    W2uConfig,
};
use crate::macros::Macros;
use gtk4::prelude::*;
// The crate ships as `libadwaita`; every GNOME project calls it `adw`.
use adw::prelude::*;
use gtk4::{Entry, Orientation, StringList, TextView};
use libadwaita as adw;

mod content;
mod debug_report;
mod engine_probe;
mod hotkey;
mod latency;
mod log_decode;
mod log_tail;
mod machine;
mod pages;
mod pick;
mod text;
mod update_check;
mod update_install;
mod widgets;

use text::{is_english, set_language, t};

use content::*;
use hotkey::*;
use widgets::*;
mod build;
mod menu_editor;
mod rules_editor;

#[cfg(test)]
mod tests;

use self::build::*;
use self::menu_editor::*;

/// SHA-256 hex digest of a file via the system's `sha256sum`, shared by the
/// update installer and the model download. `None` when the tool or the
/// read fails; callers treat that as a failed verification.
pub(crate) fn sha256_of(path: &std::path::Path) -> Option<String> {
    let out = std::process::Command::new("sha256sum")
        .arg(path)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    text.split_whitespace().next().map(str::to_ascii_lowercase)
}

/// The first executable named `name` on the given PATH, shared by every
/// downloader/package-manager lookup in the window (they each grew their
/// own copy). Empty PATH segments are skipped: they mean the current
/// directory, and a tool picked up from there is not the system tool.
pub(crate) fn tool_on_path_in(path_env: &str, name: &str) -> Option<PathBuf> {
    path_env
        .split(':')
        .filter(|dir| !dir.is_empty())
        .map(|dir| std::path::Path::new(dir).join(name))
        .find(|path| is_executable_file(path))
}

/// `tool_on_path_in` over this process's PATH.
pub(crate) fn tool_on_path(name: &str) -> Option<PathBuf> {
    tool_on_path_in(&std::env::var("PATH").unwrap_or_default(), name)
}

fn is_executable_file(path: &std::path::Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        path.is_file()
            && path
                .metadata()
                .map(|m| m.permissions().mode() & 0o111 != 0)
                .unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        path.is_file()
    }
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    // Before anything resolves a translated string: t() reads the process
    // language and gettext reads the environment, both from this call.
    set_language(&Config::load().language);
    // Adwaita styles (StyleManager, dark mode, accent color) must be
    // initialized before any Adw widget exists.
    libadwaita::init().map_err(|e| format!("libadwaita init failed: {e}"))?;
    // The engine spawns us with `--page=<stack name>` to open a specific
    // page (menu "Mở bảng gõ tắt…"); GTK parses argv itself and rejects
    // these arguments, so read them here and hand GTK an empty argv.
    let page = std::env::args().find_map(|a| a.strip_prefix("--page=").map(str::to_string));
    // The app-rule menu opens one app's timing window: the settings window
    // itself must stay closed (the owner asked for the popup only), so this
    // launch builds the widgets for `read()` but presents just the dialog.
    let dialog_only = std::env::args().any(|a| a == "--tuning-window");
    let app = adw::Application::builder()
        .application_id("org.freedesktop.IBus.mangrs")
        .build();
    // GApplication is single-instance: a second launch activates the first
    // one, which must present its existing window instead of building
    // another (one control panel at a time).
    app.connect_activate(move |app| {
        if let Some(window) = app.windows().first() {
            window.present();
            return;
        }
        // A popup-only process can still be asked for the settings window: a
        // second launch activates this one instead of starting another, so
        // build the window and keep the popup on top of it.
        if dialog_only && content::popup_is_open() {
            build(app, page.as_deref());
            return;
        }
        if dialog_only {
            match content::build_dialog_only(app) {
                // Nothing may outlive the dialog in this mode: no settings
                // window was shown, so closing the popup ends the process.
                Some(dialog) => {
                    let app = app.clone();
                    dialog.connect_close_request(move |_| {
                        app.quit();
                        gtk4::glib::Propagation::Proceed
                    });
                }
                None => app.quit(),
            }
            return;
        }
        build(app, page.as_deref());
    });
    app.run_with_args::<&str>(&[]);
    Ok(())
}

/// (Vietnamese, English) display labels for the combo item lists. POSITION
/// is the index contract between the item list and refresh/read — pairs are
/// never reordered, only rendered in the window's language via `labels`.
/// The config value behind each item, in the table's order: the per-app
/// window renders the same list, so an item cannot differ between the two.
pub(crate) const METHOD_VALUES: &[&str] = &[
    "telex",
    "telex2",
    "telexw",
    "telexvni",
    "telexvniviqr",
    "vni",
    "vnifrench",
    "viqr",
    "microsoft",
];
pub(crate) const METHODS: &[(&str, &str)] = &[
    ("Telex", "Telex"),
    ("Telex 2", "Telex 2"),
    ("Telex W", "Telex W"),
    ("Telex + VNI", "Telex + VNI"),
    ("Telex + VNI + VIQR", "Telex + VNI + VIQR"),
    ("VNI", "VNI"),
    ("VNI bàn phím Pháp", "VNI (French keyboard)"),
    ("VIQR", "VIQR"),
    ("Microsoft layout", "Microsoft layout"),
];
/// (mode, Vietnamese label, English label) for every display mode, in the
/// panel's fixed order. Labels are looked up by VALUE now: a hidden mode
/// leaves holes in the visible list, so position is no longer a mapping
/// contract.
const MODE_LABELS: &[(ModeConfig, &str, &str)] = &[
    (ModeConfig::Preedit, "Gạch chân", "Underline"),
    (
        ModeConfig::Surrounding,
        "Surrounding text",
        "Surrounding text",
    ),
    (ModeConfig::Flow, "Flow", "Flow"),
    (
        ModeConfig::ForwardBackspace,
        "Forward Backspace",
        "Forward Backspace",
    ),
    (ModeConfig::Off, "OFF", "OFF"),
];
pub(crate) const CHARSET_VALUES: &[&str] = &[
    "unicode",
    "nfd",
    "tcvn3",
    "vni",
    "viqr",
    "viscii",
    "vps",
    "cp1258",
    "bkhcm",
    "vietwarex",
    "vietwarefull",
];
pub(crate) const CHARSETS: &[(&str, &str)] = &[
    ("Unicode", "Unicode"),
    ("Unicode tổ hợp", "Unicode (combining)"),
    ("TCVN3", "TCVN3"),
    ("VNI", "VNI"),
    ("VIQR", "VIQR"),
    ("VISCII", "VISCII"),
    ("VPS", "VPS"),
    ("Windows 1258", "Windows 1258"),
    ("BKHCM", "BKHCM"),
    ("Vietware X", "Vietware X"),
    ("Vietware Full", "Vietware Full"),
];
/// `bracket`: off, not at word start, everywhere.
pub(crate) const ON_OFF_VALUES: &[&str] = &["disabled", "nonstart", "everywhere"];
/// The address-bar fix as one three-way row: off, then the two fix styles.
pub(crate) const DODGE_CHOICES: &[(&str, &str)] = &[
    ("Tắt", "Off"),
    ("Xoá thẳng", "Rewrite while typing"),
    ("Chèn ký tự ·", "Type a · first"),
];
/// The (dodge, fix) config spellings behind each entry of `DODGE_CHOICES`.
pub(crate) const DODGE_VALUES: &[(&str, &str)] =
    &[("false", "raw"), ("true", "raw"), ("true", "marker")];
pub(crate) const ON_OFF_MODES: &[(&str, &str)] = &[
    ("Tắt", "Off"),
    ("Trừ đầu từ", "Not at word start"),
    ("Mọi vị trí", "Everywhere"),
];
/// The "âm đầu mở rộng" row: which rare onsets count as Vietnamese. Off is
/// the shipped behaviour, z and p are the loanword onsets, and all four adds
/// f, j and w through bamboo-core.
pub(crate) const ONSET_CHOICES: &[(&str, &str)] = &[
    ("Tắt", "Off"),
    ("Chỉ z & p", "z & p only"),
    ("Chỉ f, j & w", "f, j & w only"),
    ("Cả z, p, f, j & w", "z, p, f, j & w"),
];
/// The config spellings behind each entry of `ONSET_CHOICES`.
pub(crate) const ONSET_VALUES: &[&str] = &["off", "zp", "fjw", "all"];
/// The Backspace tone models as the user meets them: one entry per behaviour
/// instead of a model plus a second switch. The tone-key flag only moves the
/// two whole-character models (the mark-first ones ignore it), so those two
/// carry two entries each and the list has six, not eight.
pub(crate) const BACKSPACE_TONE_CHOICES: &[(&str, &str)] = &[
    ("Gỡ dấu trước", "Remove the mark"),
    ("Lùi từng phím", "Walk back a key"),
    ("Xóa từng ký tự", "Delete one character"),
    ("Xóa & nhả phím", "Delete & release the key"),
    ("Xóa & hoàn dấu", "Delete & restore the mark"),
    ("Xóa đầy đủ", "Delete fully"),
];
/// The `(backspace_tone, backspace_tone_follow_style)` pair behind each entry
/// of `BACKSPACE_TONE_CHOICES`, in the same order.
pub(crate) const BACKSPACE_TONE_CHOICE_VALUES: &[(&str, bool)] = &[
    ("tonefirst", true),
    ("unikeywalk", true),
    ("wholechar", true),
    ("wholechar", false),
    ("wholechar_restore", true),
    ("wholechar_restore", false),
];
/// The same table as `(model, flag)` strings, for the per-app dialog's
/// two-key row: its values travel as the spelling `config.toml` uses.
pub(crate) const BACKSPACE_TONE_CHOICE_PAIRS: &[(&str, &str)] = &[
    ("tonefirst", "true"),
    ("unikeywalk", "true"),
    ("wholechar", "true"),
    ("wholechar", "false"),
    ("wholechar_restore", "true"),
    ("wholechar_restore", "false"),
];
/// The stored pair maps back to its one visible entry. The flag is dead for
/// the mark-first models, so their entry is the same whichever way it is set.
pub(crate) fn backspace_tone_choice(model: BackspaceToneConfig, follow: bool) -> u32 {
    let model = backspace_tone_name(model);
    let follow = match model {
        "tonefirst" | "unikeywalk" => true,
        _ => follow,
    };
    BACKSPACE_TONE_CHOICE_VALUES
        .iter()
        .position(|pair| *pair == (model, follow))
        .unwrap_or(0) as u32
}

fn backspace_tone_name(model: BackspaceToneConfig) -> &'static str {
    match model {
        BackspaceToneConfig::ToneFirst => "tonefirst",
        BackspaceToneConfig::UnikeyWalk => "unikeywalk",
        BackspaceToneConfig::WholeChar => "wholechar",
        BackspaceToneConfig::WholeCharRestore => "wholechar_restore",
    }
}

/// The pair an entry of `BACKSPACE_TONE_CHOICES` stores.
pub(crate) fn backspace_tone_value(choice: u32) -> (BackspaceToneConfig, bool) {
    let (name, follow) = BACKSPACE_TONE_CHOICE_VALUES
        .get(choice as usize)
        .copied()
        .unwrap_or(("tonefirst", true));
    let model = match name {
        "unikeywalk" => BackspaceToneConfig::UnikeyWalk,
        "wholechar" => BackspaceToneConfig::WholeChar,
        "wholechar_restore" => BackspaceToneConfig::WholeCharRestore,
        _ => BackspaceToneConfig::ToneFirst,
    };
    (model, follow)
}
/// The merged retone row's choices: a fix mode and its scope read as one
/// answer, so one dropdown carries both. The scope means nothing while the
/// fix is off, which is why "Tắt" has none.
pub(crate) const RETONE_CHOICES: &[(&str, &str)] = &[
    ("Tắt", "Off"),
    ("Cuối từ, giữ chỗ", "Word end, in place"),
    ("Trong từ, giữ chỗ", "Inside too, in place"),
    ("Cuối từ, về cuối", "Word end, line end"),
    ("Trong từ, về cuối", "Inside, line end"),
];
/// One heading of a picker list: the entries that belong together, under a
/// title and a rule — the shape both the panel menu's add list and the
/// shortcut picker draw.
pub(crate) struct PickSection {
    pub title: String,
    pub items: Vec<(String, String)>,
}

/// Which languages the suggestion strip may offer, in the order the combo
/// shows them (`suggest_language` config value order: both, vi, en).
pub(crate) const SUGGEST_LANGUAGE_CHOICES: &[(&str, &str)] = &[
    ("Cả tiếng Anh và tiếng Việt", "English and Vietnamese"),
    ("Chỉ tiếng Việt", "Vietnamese only"),
    ("Chỉ tiếng Anh", "English only"),
];
/// The config value behind each entry of `SUGGEST_LANGUAGE_CHOICES`.
pub(crate) const SUGGEST_LANGUAGE_VALUES: &[&str] = &["both", "vi", "en"];
/// The combo index for a stored choice; an unknown value reads as the
/// shipped both-languages list.
pub(crate) fn suggest_language_index(language: crate::config::SuggestLanguageConfig) -> u32 {
    let value = match language {
        crate::config::SuggestLanguageConfig::Both => "both",
        crate::config::SuggestLanguageConfig::Vietnamese => "vi",
        crate::config::SuggestLanguageConfig::English => "en",
    };
    SUGGEST_LANGUAGE_VALUES
        .iter()
        .position(|known| *known == value)
        .unwrap_or(0) as u32
}
/// The choice a combo index stores.
pub(crate) fn suggest_language_at(index: u32) -> crate::config::SuggestLanguageConfig {
    match SUGGEST_LANGUAGE_VALUES.get(index as usize) {
        Some(&"vi") => crate::config::SuggestLanguageConfig::Vietnamese,
        Some(&"en") => crate::config::SuggestLanguageConfig::English,
        _ => crate::config::SuggestLanguageConfig::Both,
    }
}

/// The two config values behind each entry of `RETONE_CHOICES`.
pub(crate) const RETONE_CHOICE_VALUES: &[(&str, &str)] = &[
    ("off", "word_end"),
    ("mark", "word_end"),
    ("mark", "anywhere"),
    ("mark_line_end", "word_end"),
    ("mark_line_end", "anywhere"),
];
/// Two config keys, one dropdown: the stored pair maps back to its choice.
pub(crate) fn retone_choice_index(
    mode: crate::config::RetoneMode,
    scope: crate::config::RetoneScope,
) -> u32 {
    let mode = match mode {
        crate::config::RetoneMode::Off => "off",
        crate::config::RetoneMode::Mark => "mark",
        crate::config::RetoneMode::MarkLineEnd => "mark_line_end",
    };
    let scope = match scope {
        crate::config::RetoneScope::WordEnd => "word_end",
        crate::config::RetoneScope::Anywhere => "anywhere",
    };
    RETONE_CHOICE_VALUES
        .iter()
        .position(|pair| *pair == (mode, scope))
        .unwrap_or(0) as u32
}
/// The nav-key behaviors while a preedit commit is pending, in
/// `nav_key_while_preedit` config-value order (forward/swallow/replay); the
/// combo index is the mapping contract for `refresh`/`read`. The default
/// leads, like every combo in the window.
pub(crate) const NAV_KEY_VALUES: &[&str] = &["forward", "swallow", "replay"];
pub(crate) const NAV_KEY_MODES: &[(&str, &str)] = &[
    ("Chuyển ngay", "Move at once"),
    ("Nuốt phím đầu", "Swallow the first press"),
    ("Phát lại phím", "Replay the key"),
];

/// The combo item labels for `pairs` in the window's language.
pub(crate) fn labels<'a>(pairs: &'a [(&'a str, &'a str)]) -> Vec<&'a str> {
    let en = is_english();
    pairs.iter().map(|p| if en { p.1 } else { p.0 }).collect()
}

/// One mode's label in the window's language.
pub(crate) fn mode_label(mode: ModeConfig) -> &'static str {
    let en = is_english();
    MODE_LABELS
        .iter()
        .find(|(m, ..)| *m == mode)
        .map(|(_, vi, en_label)| if en { *en_label } else { *vi })
        .unwrap_or("")
}

/// The labels of an ordered mode list, for a combo/dropdown model.
/// Whether `model` already lists exactly `labels`, which is the case on every
/// reload that does not touch the visible-mode setting.
fn holds_labels(model: Option<StringList>, labels: &[&str]) -> bool {
    let Some(list) = model else {
        return false;
    };
    list.n_items() as usize == labels.len()
        && (0..list.n_items()).all(|at| {
            list.item(at)
                .and_downcast::<gtk4::StringObject>()
                .is_some_and(|text| text.string().as_str() == labels[at as usize])
        })
}

pub(crate) fn mode_labels(choices: &[ModeConfig]) -> Vec<&'static str> {
    choices.iter().map(|m| mode_label(*m)).collect()
}

/// The index of `mode` in a visible list; a mode outside it falls back to
/// the first entry (the engine and the GUI both coerce hidden modes).
pub(crate) fn mode_index(choices: &[ModeConfig], mode: ModeConfig) -> u32 {
    choices
        .iter()
        .position(|m| *m == mode)
        .unwrap_or(0)
        .try_into()
        .unwrap_or(0)
}

/// The mode at `i` in a visible list (out of range: the first entry).
pub(crate) fn mode_at(choices: &[ModeConfig], i: u32) -> ModeConfig {
    choices
        .get(i as usize)
        .copied()
        .unwrap_or_else(|| choices.first().copied().unwrap_or(ModeConfig::Preedit))
}
/// The $TIME/$DATE strftime presets, the shipped defaults first; a format
/// the old free-text rows saved that matches none of these is appended as
/// its own item by `select_format` instead of being rewritten.
const TIME_FORMATS: &[&str] = &["%H:%M", "%H:%M:%S", "%Hh%M", "%I:%M %p"];
const DATE_FORMATS: &[&str] = &["%d/%m/%Y", "%d-%m-%Y", "%d.%m.%Y", "%Y-%m-%d", "%d/%m/%y"];
/// What the two dropdowns show: each preset rendered at the moment the list
/// is built, so the menu reads today's date and the current time instead of
/// strftime codes. The saved value stays the pattern — the index is the only
/// link between the two, so both lists keep the same order.
pub(crate) fn format_labels(presets: &[&str]) -> Vec<String> {
    let now = chrono::Local::now();
    presets
        .iter()
        .map(|pattern| now.format(pattern).to_string())
        .collect()
}
/// The interface languages, in combo order. The labels are proper names —
/// they stay the same in every language.
const LANGUAGES: &[&str] = &["Tiếng Việt", "English"];

/// The custom-shortcut functions, in `config::CUSTOM_HOTKEY_ACTIONS` order:
/// (action key, gui-content key) plus the code fallback labels — the
/// add-row dropdown and the row subtitles read these. "enabled" and "rule"
/// have their own default rows on this page; the small toggles the owner
/// trimmed stay assignable only from old configs.
const CUSTOM_ACTION_KEYS: &[(&str, &str)] = &[
    ("mode", "actions.hotkey_mode"),
    ("emoji", "actions.hotkey_emoji"),
    ("charset", "actions.hotkey_charset"),
    ("method", "actions.hotkey_method"),
    ("auto_capitalize", "actions.hotkey_auto_capitalize"),
    ("abbreviations", "actions.hotkey_abbrev"),
    ("auto_correct", "actions.hotkey_auto_correct"),
    ("bypass_url", "actions.hotkey_bypass_url"),
    ("double_space", "actions.hotkey_double_space"),
    ("em_dash", "actions.hotkey_em_dash"),
    ("free_tone", "actions.hotkey_free_tone"),
    ("modern_tone", "actions.hotkey_modern_tone"),
    ("hide_underline", "actions.hotkey_hide_underline"),
    ("macro", "actions.hotkey_macro"),
    ("macro_editor", "actions.hotkey_macro_editor"),
    ("settings", "actions.hotkey_settings"),
];
/// One label per `CUSTOM_ACTION_KEYS` entry, in the same order: the two
/// tables are zipped, so a name left behind shifts every label after it.
const CUSTOM_ACTION_DEFAULTS: &[&str] = &[
    "Đổi chế độ gõ",
    "Mở bảng emoji",
    "Xoay bảng mã",
    "Xoay kiểu gõ",
    "Tự viết hoa",
    "Viết tắt",
    "Từ không phải tiếng Việt giữ nguyên ký tự đã gõ",
    "Không dấu sau URL",
    "2 dấu cách = chấm",
    "Gạch ngang dài",
    "Dấu tự do",
    "Kiểu dấu mới",
    "Ẩn gạch chân",
    "Gõ tắt",
    "Mở trang Gõ tắt",
    "Mở Cài đặt",
];

struct Ui {
    enabled: adw::SwitchRow,
    method: adw::ComboRow,
    mode: adw::ComboRow,
    /// The modes every picker renders, in `ModeConfig::ALL` order; `read`
    /// maps dropdown positions through it.
    mode_choices: Rc<RefCell<Vec<ModeConfig>>>,
    charset: adw::ComboRow,
    /// Built-in shortcut rows: the value is the stored spec, the display
    /// renders it as keycaps (see `ShortcutDisplay`).
    hotkey_display: ShortcutDisplay,
    hotkey_value: Rc<RefCell<String>>,
    enabled_hotkey_display: ShortcutDisplay,
    enabled_hotkey_value: Rc<RefCell<String>>,
    app_rule_hotkey_display: ShortcutDisplay,
    app_rule_hotkey_value: Rc<RefCell<String>>,
    modern: adw::SwitchRow,
    free: adw::SwitchRow,
    auto_correct: adw::SwitchRow,
    extended_finals: adw::SwitchRow,
    extended_onsets: adw::ComboRow,
    abbrev: adw::SwitchRow,
    bypass_url: adw::SwitchRow,
    w2u: adw::ComboRow,
    /// The Backspace row: one choice out of six behaviours.
    backspace_tone_row: adw::ComboRow,
    backspace_tone: adw::ComboRow,
    /// What the first navigation key does while a preedit commit is
    /// pending (the "Dấu & Chính tả" tab).
    nav_key_while_preedit: adw::ComboRow,
    bracket: adw::ComboRow,
    em_dash: adw::SwitchRow,
    auto_capitalize: adw::SwitchRow,
    double_space: adw::SwitchRow,
    macro_enabled: adw::SwitchRow,
    capitalize_macro: adw::SwitchRow,
    macro_in_off_mode: adw::SwitchRow,
    macro_valid_words: adw::SwitchRow,
    keep_repeats_raw: adw::SwitchRow,
    /// Experimental "Đổi dấu không nháy (Flow)": a rewrite goes out as one
    /// protocol delete plus one commit.
    flow_atomic_rewrite: adw::SwitchRow,
    /// Experimental "Chờ ứng dụng xoá xong (Flow)": the per-key commit waits
    /// for the screen report/grace before going out.
    flow_report_wait: adw::SwitchRow,
    /// Experimental "Forward xoá bằng lệnh": ForwardBackspace takes the
    /// protocol delete when the app reports our own word.
    forward_report_delete: adw::SwitchRow,
    /// Experimental "Sửa dấu từ đã gõ": one combo row whose entries pair the
    /// fix with its scope, chosen together (see `engine::retone`).
    retone_choice: adw::ComboRow,
    /// The suggestion strip switch ("Thử nghiệm"): the one strip switch —
    /// the model's compounds, single words and next-word lists serve under
    /// it. Bound to the master gate like the keeps — locked,
    /// default-displayed and restored with them; needs the prediction
    /// model file to do anything.
    suggest_words: adw::SwitchRow,
    /// Which languages that strip may offer, under the switch and hidden while
    /// it is off: the two answer one question.
    suggest_language: adw::ComboRow,
    forward_repeat: adw::SwitchRow,
    dodge_fix: adw::ComboRow,
    preferred_backend: adw::ComboRow,
    time_format: gtk4::DropDown,
    date_format: gtk4::DropDown,
    /// The merged row the two format dropdowns live in.
    formats_row: adw::ActionRow,
    /// The interface language; picking it rebuilds the window (content.rs).
    language: adw::ComboRow,
    /// Emoji shortcodes ("Emoji" tab): the on/off switch, the picker
    /// hotkey (the row itself lives on "Phím tắt", one row per shortcut)
    /// and the raw user table `name=glyph` lines of `emoji.toml`.
    emoji_enabled: adw::SwitchRow,
    emoji_hotkey_display: ShortcutDisplay,
    emoji_hotkey_value: Rc<RefCell<String>>,
    emoji_text: TextView,
    /// Custom shortcuts ("Phím tắt" page): the design vector is the source
    /// of truth (spec, action key), the boxed list is its view, rebuilt on
    /// every edit — the menu editor's shape. The add row opens the shared
    /// capture dialog.
    custom: Rc<RefCell<Vec<(String, String)>>>,
    custom_box: gtk4::ListBox,
    /// The page's toast host: the delete confirmation with its undo button.
    hotkey_overlay: adw::ToastOverlay,
    /// Macro editor: one boxed-list row per entry (key, value); GObject
    /// clones share the widgets, so reading them reads what the user sees.
    /// The rows live in a plain ListBox — a PreferencesGroup's first_child
    /// is its internal header, so a remove-everything loop would never end.
    /// The macro table as raw `khóa=nội dung` lines — the only editor for
    /// it (a row list would duplicate it).
    macros_text: TextView,
    /// App Rules editor: one boxed-list row per rule. The rows hold the
    /// live values — GObject clones share the object — so reading them
    /// reads what the user sees. A plain ListBox, not a PreferencesGroup:
    /// the group's first_child is its internal header, so a
    /// remove-everything loop would never end.
    rules_box: gtk4::ListBox,
    /// Per-row visible choice lists for the rule dropdowns, parallel to the
    /// rows `fill_rules` builds (a rule whose stored mode is hidden gets one
    /// extra entry so the value still displays).
    rule_choices: Rc<RefCell<Vec<Vec<ModeConfig>>>>,
    /// The pattern each row was built from: the row title shows the app's own
    /// name, so the stored, matched value cannot be read back off it.
    rule_patterns: Rc<RefCell<Vec<String>>>,
    /// The add-rule form's mode picker; its model follows the visible list.
    rule_add_mode_pick: gtk4::DropDown,
    /// The page's toast host: add/copy confirmations and delete-undo. It is
    /// the wrapper the rules page returns, so toasts are actually visible.
    rules_overlay: adw::ToastOverlay,
    /// Blocks row save handlers while `fill_rules` rebuilds the rows: the
    /// mode dropdown fires `selected_notify` on a programmatic set too.
    rules_loading: Rc<RefCell<bool>>,
    /// Experimental: the adaptive wait's one switch.
    adaptive_wait: adw::SwitchRow,
    /// Per-app timing overrides as edited in the rules tab's dialog. Kept
    /// here because no widget shows them: `read` writes this cell out, so a
    /// save of any other setting cannot drop the table.
    app_tuning: RefCell<crate::app_tuning::AppTuning>,
    /// The save funnel, wired in `build` once the window exists; rows are
    /// created in `refresh`, so they fire edits through this instead of a
    /// closure captured at build time. `None` in headless tests.
    save_cb: SharedSave,
    /// The entries last written to macros.toml and emoji.toml. A settings
    /// change usually touches one of them; rewriting a list on every knob
    /// step is what made the window feel sticky.
    // The raw editor text at the last write: parsing a list only to find it
    // unchanged cost real time on every debounced save, and a switch or a
    // knob must not pay for the lists it never touched.
    saved_macros: RefCell<Option<String>>,
    saved_emoji: RefCell<Option<String>>,
    /// The config.toml mtime this window itself wrote (the last `save_all`):
    /// the live-reload poll skips it — reloading our own save would churn
    /// every row for nothing. External writers still reload.
    self_saved_mtime: Cell<Option<std::time::SystemTime>>,
    /// The config the widgets were last refreshed from, plus the file
    /// stamp it carried: `read()` compares against both so a save landing
    /// before the 500 ms live-reload poll does not write stale widget
    /// values over an external change.
    loaded_snapshot: RefCell<Config>,
    loaded_stamp: Cell<Option<std::time::SystemTime>>,
    /// Blocks the save funnel while `external_reload` pushes fresh file
    /// contents into the widgets: the programmatic updates fire the same
    /// change handlers a user edit does, and saving them would write the
    /// half-updated state back over the change being picked up.
    suppress_save: Cell<bool>,
    /// Programmatic page jump: select_row drives the same row_selected
    /// handler the clicks use. `None` headless.
    sidebar_select: RefCell<Option<PageJump>>,
    /// Shows/removes the "Gỡ lỗi" sidebar row; wired by the window, called
    /// from the debug switch.
    debug_tab: RefCell<Option<TabHook>>,
    /// The merged add-rule form ("Thêm luật"): the pill (fill + tooltip),
    /// the frameless name entry whose placeholder mirrors the focused app,
    /// the copy/apply pair shown only while an app is detected, and Thêm.
    rule_pill: gtk4::Box,
    rule_name_entry: gtk4::Entry,
    rule_copy_btn: gtk4::Button,
    rule_apply_btn: gtk4::Button,
    rule_add_btn: gtk4::Button,
    /// The last good focused-app id: the hint Thêm falls back to when the
    /// field is empty. The pill tooltip carries the window title or the
    /// detection error.
    rule_focus_value: Rc<RefCell<String>>,
    hide_underline: adw::SwitchRow,
    debug_log: adw::SwitchRow,
    /// The two optional log tiers (text, keys) the debug dialog picked. They
    /// have no rows; they stay saved while the switch is off, so the dialog
    /// reopens with the last choice.
    debug_tiers: Rc<RefCell<(bool, bool)>>,
    /// Guards the programmatic switch update in `refresh`.
    debug_log_loading: Rc<Cell<bool>>,
    /// App-grid icon visibility ("Cài đặt nâng cao"). Filesystem state, not a
    /// config key: the override file under ~/.local/share/applications.
    desktop_icon: adw::SwitchRow,
    /// Guards the programmatic `desktop_icon` state set in `refresh`.
    desktop_icon_loading: Rc<RefCell<bool>>,
    x11_delete: adw::SwitchRow,
    preedit_xim: adw::SwitchRow,
    backspace_interval: gtk4::SpinButton,
    post_delay: gtk4::SpinButton,
    echo_apply_grace_spin: gtk4::SpinButton,
    key_delete_grace_spin: gtk4::SpinButton,
    focus_bounce_spin: gtk4::SpinButton,
    marker_wait_spin: gtk4::SpinButton,
    /// The "Nhịp gõ" rows that sit behind the experimental gate, filled by
    /// `pages::nhip::build` so the gate can lock them.
    echo_stale_switch: gtk4::Switch,
    echo_stale_spin: gtk4::SpinButton,
    idle_commit_switch: gtk4::Switch,
    idle_commit_spin: gtk4::SpinButton,
    flow_per_key_spin: gtk4::SpinButton,
    flow_backspace_restore_spin: gtk4::SpinButton,
    experimental_features: adw::SwitchRow,
    show_toasts: adw::SwitchRow,
    /// The panel-menu editor: the design vector is the source of truth
    /// (`read` clones it, so the round-trip holds without walking rows);
    /// the boxed list is its view, rebuilt on every edit. Folders nest one
    /// level at most, matching `config::MenuNode`.
    menu: Rc<RefCell<Vec<MenuNode>>>,
    menu_box: gtk4::ListBox,
    /// Which folder/radio rows are expanded, by design path — the list is
    /// rebuilt after every edit, so the state must outlive the widgets.
    menu_open: Rc<RefCell<HashSet<Vec<usize>>>>,
    /// The page's toast host: delete and add confirmations.
    menu_overlay: adw::ToastOverlay,
    /// The design-path key of the row just added — the next rebuild focuses
    /// its row menu, so keyboard users land on the new item.
    menu_focus_target: Rc<RefCell<Option<String>>>,
}

/// The save funnel handle shared between `Ui` and the rule-row closures.
type SharedSave = Rc<RefCell<Option<Rc<dyn Fn()>>>>;
/// A programmatic jump to a settings page by its stack name — the closure
/// lives in `content` where the sidebar rows do; the gate uses it to land
/// the user somewhere sane after closing the tab they stood on.
type PageJump = Rc<dyn Fn(&str)>;
/// Shows or removes the debug row from the sidebar.
type TabHook = Rc<dyn Fn(bool)>;

fn nav_key_selected(v: &str) -> u32 {
    match v {
        "swallow" => 1,
        "replay" => 2,
        _ => 0,
    }
}

fn method_index(m: MethodConfig) -> u32 {
    match m {
        MethodConfig::Telex => 0,
        MethodConfig::Telex2 => 1,
        MethodConfig::TelexW => 2,
        MethodConfig::TelexVni => 3,
        MethodConfig::TelexVniViqr => 4,
        MethodConfig::Vni => 5,
        MethodConfig::VniFrench => 6,
        MethodConfig::Viqr => 7,
        MethodConfig::Microsoft => 8,
    }
}

/// Dropdown order for the address-bar row, matching its items: off first,
/// then the two fix styles.
fn dodge_index(dodge: bool, fix: AutocompleteFix) -> u32 {
    if !dodge {
        return 0;
    }
    match fix {
        AutocompleteFix::Raw => 1,
        AutocompleteFix::Marker => 2,
    }
}

/// The dropdown's pick as the two config keys it stands for. Off leaves the
/// fix style alone, so turning the feature back on keeps the last choice.
fn dodge_from_index(index: u32) -> (bool, Option<AutocompleteFix>) {
    match index {
        1 => (true, Some(AutocompleteFix::Raw)),
        2 => (true, Some(AutocompleteFix::Marker)),
        _ => (false, None),
    }
}

/// Combo item order on the experimental page: auto, uinput, xtest,
/// wlr-virtual-keyboard, libei.
fn preferred_backend_index(c: PreferredBackendConfig) -> u32 {
    match c {
        PreferredBackendConfig::Auto => 0,
        PreferredBackendConfig::Uinput => 1,
        PreferredBackendConfig::XTest => 2,
        PreferredBackendConfig::WlrVirtualKeyboard => 3,
        PreferredBackendConfig::Libei => 4,
    }
}

fn charset_index(c: CharsetConfig) -> u32 {
    match c {
        CharsetConfig::Unicode => 0,
        CharsetConfig::Nfd => 1,
        CharsetConfig::Tcvn3 => 2,
        CharsetConfig::Vni => 3,
        CharsetConfig::Viqr => 4,
        CharsetConfig::Viscii => 5,
        CharsetConfig::Vps => 6,
        CharsetConfig::Cp1258 => 7,
        CharsetConfig::Bkhcm => 8,
        CharsetConfig::VietwareX => 9,
        CharsetConfig::VietwareFull => 10,
    }
}

fn on_off_index<T: PartialEq>(value: &T, disabled: T, nonstart: T) -> u32 {
    if *value == disabled {
        0
    } else if *value == nonstart {
        1
    } else {
        2
    }
}

/// Select `value` in a format combo: the matching preset's index, or — for
/// a format stored by the old free-text rows — a temporary extra item
/// appended to the end, so no stored format is rewritten on save.
fn select_format(row: &gtk4::DropDown, presets: &[&str], value: &str) {
    let labels = format_labels(presets);
    let list = StringList::new(&labels.iter().map(String::as_str).collect::<Vec<_>>());
    let index = match presets.iter().position(|p| *p == value) {
        Some(i) => i as u32,
        None => {
            // An old hand-written format has no example: it shows itself.
            list.append(value);
            list.n_items() - 1
        }
    };
    row.set_model(Some(&list));
    row.set_selected(index);
}

/// The pattern the dropdown currently shows: presets and appended values read
/// back the same way, the model being the single source of truth.
pub(crate) fn format_selected(row: &gtk4::DropDown, presets: &[&str]) -> String {
    // The model holds labels, the presets hold the patterns: the index is the
    // link. Beyond the presets sits an appended value, which is its own label.
    match presets.get(row.selected() as usize) {
        Some(pattern) => (*pattern).to_string(),
        None => row
            .selected_item()
            .and_downcast::<gtk4::StringObject>()
            .map(|o| o.string().into())
            .unwrap_or_default(),
    }
}

impl Ui {
    /// The debug row's subtitle: the log path, and what it records while on.
    pub(super) fn update_debug_subtitle(&self) {
        let subtitle = if !self.debug_log.is_active() {
            t(
                "rows.debug_log.subtitle_markup",
                "Ghi quyết định của engine vào <tt>~/.cache/ibus-mangrs/debug.log</tt>",
            )
        } else {
            let (text, keys) = *self.debug_tiers.borrow();
            let tiers = match (text, keys) {
                (true, true) => t("rows.debug_log.tiers_both", ": chữ bạn đang gõ + từng phím"),
                (true, false) => t("rows.debug_log.tiers_text", ": chữ bạn đang gõ"),
                (false, true) => t("rows.debug_log.tiers_keys", ": từng phím"),
                (false, false) => String::new(),
            };
            t(
                "rows.debug_log.subtitle_on_markup",
                "Đang bật{tiers} → <tt>~/.cache/ibus-mangrs/debug.log</tt>",
            )
            .replace("{tiers}", &tiers)
        };
        self.debug_log.set_subtitle(&subtitle);
    }

    /// Rebuild every mode dropdown's model from `mode_choices`, keeping the
    /// selected mode when it is still visible. The mode row and the add-rule
    /// picker share the list, so hiding a mode updates both at once.
    pub(super) fn rebuild_mode_choices(&self, selected: Option<ModeConfig>) {
        let choices = self.mode_choices.borrow().clone();
        let labels = mode_labels(&choices);
        let selected = selected.unwrap_or_else(|| mode_at(&choices, self.mode.selected()));
        let add_selected = mode_at(&choices, self.rule_add_mode_pick.selected());
        // Leave the model alone when the row already lists these labels:
        // reinstalling a model under a realised row crashes inside GTK 4.24's
        // list view (an item it no longer owns gets unparented), and the
        // live-reload path runs this on every external config edit with the
        // same list.
        if !holds_labels(self.mode.model().and_downcast::<StringList>(), &labels) {
            self.mode.set_model(Some(&StringList::new(&labels)));
        }
        self.mode.set_selected(mode_index(&choices, selected));
        if !holds_labels(
            self.rule_add_mode_pick.model().and_downcast::<StringList>(),
            &labels,
        ) {
            self.rule_add_mode_pick
                .set_model(Some(&StringList::new(&labels)));
        }
        self.rule_add_mode_pick
            .set_selected(mode_index(&choices, add_selected));
    }

    /// Push a config (plus the two text lists) into every widget. This is the
    /// only config → widget mapping: the initial build and the import both go
    /// through it, so an import cannot leave a stale widget that the next
    /// save would write back over the imported file. Takes `&Rc<Self>`
    /// because the rule rows it rebuilds capture the handle in their
    /// reorder/delete handlers.
    fn refresh(self: &Rc<Self>, config: &Config, macros: &Macros) {
        // Normalize the menu design first: an absent or empty design edits
        // the shipped shape. The round-trip assert at the end compares
        // `read()` — which always produces a design — against this copy.
        let mut config = config.clone();
        if config.menu.as_ref().is_none_or(|m| m.is_empty()) {
            config.menu = Some(config.default_menu());
        }
        // Same for the language: read() always produces "vi"/"en", so a
        // hand-edited value must normalize here or the round-trip assert
        // below fails.
        if config.language != "en" {
            config.language = "vi".into();
        }
        // Same for the nav-key choice: read() always produces a known
        // value, so a hand-edited one normalizes to the shipped forward.
        if !matches!(
            config.nav_key_while_preedit.as_str(),
            "swallow" | "forward" | "replay"
        ) {
            config.nav_key_while_preedit = "forward".into();
        }
        // Same for the visible-mode list: read() always pins an explicit
        // list and the engine coerces a hidden current mode to the first
        // visible entry, so the copy being displayed must match both.
        *self.loaded_snapshot.borrow_mut() = config.clone();
        self.loaded_stamp.set(
            Config::path()
                .and_then(|p| std::fs::metadata(p).ok())
                .and_then(|m| m.modified().ok()),
        );
        *self.app_tuning.borrow_mut() = config.app_tuning.clone();
        *self.mode_choices.borrow_mut() = ModeConfig::ALL.to_vec();
        self.enabled.set_active(config.enabled);
        self.method.set_selected(method_index(config.method));
        self.rebuild_mode_choices(Some(config.mode));
        self.charset.set_selected(charset_index(config.charset));
        *self.hotkey_value.borrow_mut() = config.cycle_mode_hotkey.clone();
        self.hotkey_display.render(&config.cycle_mode_hotkey);
        *self.enabled_hotkey_value.borrow_mut() = config.enabled_hotkey.clone();
        self.enabled_hotkey_display.render(&config.enabled_hotkey);
        *self.app_rule_hotkey_value.borrow_mut() = config.app_rule_hotkey.clone();
        self.app_rule_hotkey_display.render(&config.app_rule_hotkey);
        self.modern.set_active(config.modern_tone_style);
        self.free.set_active(config.free_tone_marking);
        self.auto_correct.set_active(config.auto_correct);
        self.extended_finals.set_active(config.extended_finals);
        self.extended_onsets
            .set_selected(match config.extended_onsets {
                ExtendedOnsetsConfig::Off => 0,
                ExtendedOnsetsConfig::Zp => 1,
                ExtendedOnsetsConfig::Fjw => 2,
                ExtendedOnsetsConfig::All => 3,
            });
        self.abbrev.set_active(config.abbreviations);
        self.bypass_url.set_active(config.bypass_url);
        self.w2u.set_selected(on_off_index(
            &config.w2u,
            W2uConfig::Disabled,
            W2uConfig::NonStart,
        ));
        self.bracket.set_selected(on_off_index(
            &config.bracket,
            BracketConfig::Disabled,
            BracketConfig::NonStart,
        ));
        let choice =
            backspace_tone_choice(config.backspace_tone, config.backspace_tone_follow_style);
        self.backspace_tone.set_selected(choice);
        self.backspace_tone
            .set_subtitle(&crate::gui::pages::typing::backspace_tone_line(choice));
        self.nav_key_while_preedit
            .set_selected(nav_key_selected(&config.nav_key_while_preedit));
        self.em_dash.set_active(config.em_dash);
        self.auto_capitalize.set_active(config.auto_capitalize);
        self.double_space.set_active(config.double_space_period);
        self.macro_enabled.set_active(config.macro_enabled);
        self.capitalize_macro.set_active(config.capitalize_macro);
        self.macro_in_off_mode.set_active(config.macro_in_off_mode);
        self.macro_valid_words
            .set_active(config.macro_expand_valid_words);
        self.keep_repeats_raw.set_active(config.keep_repeats_raw);
        self.flow_atomic_rewrite
            .set_active(config.flow_atomic_rewrite);
        self.flow_report_wait.set_active(config.flow_report_wait);
        self.forward_report_delete
            .set_active(config.forward_report_delete);
        let retone_choice = retone_choice_index(config.retone_committed, config.retone_scope);
        self.retone_choice.set_selected(retone_choice);
        self.retone_choice
            .set_subtitle(&crate::gui::pages::experimental::retone_line(retone_choice));
        self.suggest_words.set_active(config.suggest_words);
        self.suggest_language
            .set_selected(suggest_language_index(config.suggest_language));
        self.forward_repeat.set_active(config.forward_repeat_delete);
        self.dodge_fix.set_selected(dodge_index(
            config.dodge_inline_autocomplete,
            config.autocomplete_fix,
        ));
        self.preferred_backend
            .set_selected(preferred_backend_index(config.preferred_backend));
        select_format(&self.time_format, TIME_FORMATS, &config.time_format);
        select_format(&self.date_format, DATE_FORMATS, &config.date_format);
        self.language
            .set_selected(u32::from(config.language == "en"));
        self.emoji_enabled.set_active(config.emoji_enabled);
        *self.emoji_hotkey_value.borrow_mut() = config.emoji_hotkey.clone();
        self.emoji_hotkey_display.render(&config.emoji_hotkey);
        self.debug_log_loading.set(true);
        self.debug_log.set_active(config.debug_log);
        self.debug_log_loading.set(false);
        *self.debug_tiers.borrow_mut() = (config.debug_log_text, config.debug_log_keys);
        self.update_debug_subtitle();
        // Not a config key: the app-grid override file on disk decides.
        *self.desktop_icon_loading.borrow_mut() = true;
        self.desktop_icon.set_active(!desktop_icon_hidden());
        *self.desktop_icon_loading.borrow_mut() = false;
        self.desktop_icon
            .set_sensitive(system_desktop_entry_exists());
        self.x11_delete.set_active(config.x11_delete_without_report);
        self.preedit_xim.set_active(config.preedit_for_xim);
        self.backspace_interval
            .set_value(config.backspace_interval_ms as f64);
        self.post_delay.set_value(config.post_delay_ms as f64);
        self.adaptive_wait.set_active(config.adaptive_wait_enabled);
        self.echo_stale_switch.set_active(config.echo_stale_enabled);
        self.echo_stale_spin
            .set_sensitive(config.echo_stale_enabled);
        self.echo_stale_spin.set_value(config.echo_stale_ms as f64);
        self.idle_commit_switch
            .set_active(config.idle_commit_enabled);
        self.idle_commit_spin
            .set_sensitive(config.idle_commit_enabled);
        self.idle_commit_spin
            .set_value(config.idle_commit_ms as f64);
        self.flow_per_key_spin
            .set_value(config.flow_per_key_delay_ms as f64);
        self.flow_backspace_restore_spin
            .set_value(config.flow_backspace_restore_delay_ms as f64);
        self.echo_apply_grace_spin
            .set_value(config.echo_apply_grace_ms as f64);
        self.key_delete_grace_spin
            .set_value(config.key_delete_grace_ms as f64);
        self.focus_bounce_spin
            .set_value(config.focus_bounce_ms as f64);
        self.marker_wait_spin
            .set_value(config.marker_wait_ms as f64);
        self.experimental_features
            .set_active(config.experimental_features);
        self.show_toasts.set_active(config.show_toasts);
        // The master gate: off locks every experimental row and displays
        // the shipped defaults — config.toml keeps the user's values (the
        // save funnel skips the experimental fields) and the engine bakes
        // the defaults in, so what is on screen is what typing does.
        self.set_experimental_sensitive(config.experimental_features);
        if !config.experimental_features {
            self.show_experimental_defaults();
        }
        let menu = config.menu.clone().unwrap_or_else(|| config.default_menu());
        *self.menu.borrow_mut() = normalize_menu(&menu);
        self.fill_menu_list();
        set_text(
            &self.macros_text,
            &macros
                .entries()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join("\n"),
        );
        set_text(
            &self.emoji_text,
            &crate::emoji::UserEmoji::load()
                .entries()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join("\n"),
        );
        self.fill_rules(&config.app_rules);
        *self.custom.borrow_mut() = config
            .custom_hotkeys
            .iter()
            .map(|c| (c.spec.clone(), c.action.clone()))
            .collect();
        self.fill_custom();
        self.hide_underline.set_active(config.hide_underline);
        // A field added to Config and Ui but forgotten here would leave a
        // stale widget that the next save writes back (the import bug).
        #[cfg(debug_assertions)]
        debug_assert_eq!(&self.read(), &config, "refresh missed a widget");
    }

    fn read(&self) -> Config {
        // Start from the snapshot the widgets were refreshed from, not the
        // file: the merge at the end of this fn takes the file's current
        // values for every field the user did not move, which is what
        // keeps an external change (engine hotkey) alive when this save
        // beats the live-reload poll to it.
        let mut config = self.loaded_snapshot.borrow().clone();
        // The gate is off: the experimental widgets display the shipped
        // defaults, and the user's saved values must survive any save — the
        // file's own values win over the widgets for those fields.
        let gate_on = self.experimental_features.is_active();
        let saved_experimental = config.clone();
        config.enabled = self.enabled.is_active();
        config.method = match self.method.selected() {
            0 => MethodConfig::Telex,
            1 => MethodConfig::Telex2,
            2 => MethodConfig::TelexW,
            3 => MethodConfig::TelexVni,
            4 => MethodConfig::TelexVniViqr,
            5 => MethodConfig::Vni,
            6 => MethodConfig::VniFrench,
            7 => MethodConfig::Viqr,
            _ => MethodConfig::Microsoft,
        };
        config.mode = mode_at(&self.mode_choices.borrow()[..], self.mode.selected());
        config.charset = match self.charset.selected() {
            1 => CharsetConfig::Nfd,
            2 => CharsetConfig::Tcvn3,
            3 => CharsetConfig::Vni,
            4 => CharsetConfig::Viqr,
            5 => CharsetConfig::Viscii,
            6 => CharsetConfig::Vps,
            7 => CharsetConfig::Cp1258,
            8 => CharsetConfig::Bkhcm,
            9 => CharsetConfig::VietwareX,
            10 => CharsetConfig::VietwareFull,
            _ => CharsetConfig::Unicode,
        };
        config.cycle_mode_hotkey = self.hotkey_value.borrow().clone();
        config.enabled_hotkey = self.enabled_hotkey_value.borrow().clone();
        config.app_rule_hotkey = self.app_rule_hotkey_value.borrow().clone();
        config.debug_log = self.debug_log.is_active();
        let (debug_text, debug_keys) = *self.debug_tiers.borrow();
        config.debug_log_text = debug_text;
        config.debug_log_keys = debug_keys;
        config.x11_delete_without_report = self.x11_delete.is_active();
        config.preedit_for_xim = self.preedit_xim.is_active();
        config.modern_tone_style = self.modern.is_active();
        config.free_tone_marking = self.free.is_active();
        config.auto_correct = self.auto_correct.is_active();
        config.extended_finals = self.extended_finals.is_active();
        config.extended_onsets = match self.extended_onsets.selected() {
            1 => ExtendedOnsetsConfig::Zp,
            2 => ExtendedOnsetsConfig::Fjw,
            3 => ExtendedOnsetsConfig::All,
            _ => ExtendedOnsetsConfig::Off,
        };
        config.abbreviations = self.abbrev.is_active();
        config.hide_underline = self.hide_underline.is_active();
        config.bypass_url = self.bypass_url.is_active();
        config.w2u = match self.w2u.selected() {
            1 => W2uConfig::NonStart,
            2 => W2uConfig::Everywhere,
            _ => W2uConfig::Disabled,
        };
        let (model, follow) = backspace_tone_value(self.backspace_tone.selected());
        config.backspace_tone = model;
        // The flag is dead for the two mark-first models: their entry shows
        // either value, so a save keeps what the file holds instead of
        // rewriting a setting that changes nothing.
        if !matches!(
            model,
            BackspaceToneConfig::ToneFirst | BackspaceToneConfig::UnikeyWalk
        ) {
            config.backspace_tone_follow_style = follow;
        }
        config.nav_key_while_preedit = match self.nav_key_while_preedit.selected() {
            1 => "swallow".into(),
            2 => "replay".into(),
            _ => "forward".into(),
        };
        config.bracket = match self.bracket.selected() {
            1 => BracketConfig::NonStart,
            2 => BracketConfig::Everywhere,
            _ => BracketConfig::Disabled,
        };
        config.em_dash = self.em_dash.is_active();
        config.auto_capitalize = self.auto_capitalize.is_active();
        config.double_space_period = self.double_space.is_active();
        config.macro_enabled = self.macro_enabled.is_active();
        config.capitalize_macro = self.capitalize_macro.is_active();
        config.macro_in_off_mode = self.macro_in_off_mode.is_active();
        config.macro_expand_valid_words = self.macro_valid_words.is_active();
        config.keep_repeats_raw = self.keep_repeats_raw.is_active();
        config.flow_atomic_rewrite = self.flow_atomic_rewrite.is_active();
        config.flow_report_wait = self.flow_report_wait.is_active();
        config.forward_report_delete = self.forward_report_delete.is_active();
        let (mode, scope) = RETONE_CHOICE_VALUES
            [self.retone_choice.selected() as usize % RETONE_CHOICE_VALUES.len()];
        config.retone_committed = match mode {
            "mark" => RetoneMode::Mark,
            "mark_line_end" => RetoneMode::MarkLineEnd,
            _ => RetoneMode::Off,
        };
        config.retone_scope = if scope == "anywhere" {
            crate::config::RetoneScope::Anywhere
        } else {
            crate::config::RetoneScope::WordEnd
        };
        config.suggest_words = self.suggest_words.is_active();
        config.suggest_language = suggest_language_at(self.suggest_language.selected());
        config.forward_repeat_delete = self.forward_repeat.is_active();
        let (dodge, fix) = dodge_from_index(self.dodge_fix.selected());
        config.dodge_inline_autocomplete = dodge;
        if let Some(fix) = fix {
            config.autocomplete_fix = fix;
        }
        config.preferred_backend = match self.preferred_backend.selected() {
            1 => PreferredBackendConfig::Uinput,
            2 => PreferredBackendConfig::XTest,
            3 => PreferredBackendConfig::WlrVirtualKeyboard,
            4 => PreferredBackendConfig::Libei,
            _ => PreferredBackendConfig::Auto,
        };
        config.time_format = format_selected(&self.time_format, TIME_FORMATS);
        config.date_format = format_selected(&self.date_format, DATE_FORMATS);
        config.language = if self.language.selected() == 1 {
            "en"
        } else {
            "vi"
        }
        .into();
        config.emoji_enabled = self.emoji_enabled.is_active();
        config.emoji_hotkey = self.emoji_hotkey_value.borrow().clone();
        config.backspace_interval_ms = self.backspace_interval.value() as u64;
        config.post_delay_ms = self.post_delay.value() as u64;
        config.adaptive_wait_enabled = self.adaptive_wait.is_active();
        config.echo_stale_enabled = self.echo_stale_switch.is_active();
        config.echo_stale_ms = self.echo_stale_spin.value() as u64;
        config.idle_commit_enabled = self.idle_commit_switch.is_active();
        config.idle_commit_ms = self.idle_commit_spin.value() as u64;
        config.flow_per_key_delay_ms = self.flow_per_key_spin.value() as u64;
        config.flow_backspace_restore_delay_ms = self.flow_backspace_restore_spin.value() as u64;
        config.echo_apply_grace_ms = self.echo_apply_grace_spin.value() as u64;
        config.key_delete_grace_ms = self.key_delete_grace_spin.value() as u64;
        config.focus_bounce_ms = self.focus_bounce_spin.value() as u64;
        config.marker_wait_ms = self.marker_wait_spin.value() as u64;
        config.experimental_features = self.experimental_features.is_active();
        config.show_toasts = self.show_toasts.is_active();
        // The designed menu tree; never empty (the editor refuses to remove
        // the last entry), so a save always pins the design down.
        config.menu = Some(self.read_menu());
        // Read here, not in `save_all`: `refresh` asserts that `read` returns
        // everything it just pushed into the widgets, and the rule rows are
        // among those widgets.
        config.app_rules = self.rules_from_rows();
        config.app_tuning = self.app_tuning.borrow().clone();
        config.custom_hotkeys = self
            .custom
            .borrow()
            .iter()
            .map(|(spec, action)| crate::config::CustomHotkey {
                spec: spec.clone(),
                action: action.clone(),
            })
            .collect();
        if !gate_on {
            config.macro_expand_valid_words = saved_experimental.macro_expand_valid_words;
            config.keep_repeats_raw = saved_experimental.keep_repeats_raw;
            config.flow_atomic_rewrite = saved_experimental.flow_atomic_rewrite;
            config.flow_report_wait = saved_experimental.flow_report_wait;
            config.forward_report_delete = saved_experimental.forward_report_delete;
            config.retone_committed = saved_experimental.retone_committed;
            config.retone_scope = saved_experimental.retone_scope;
            config.suggest_words = saved_experimental.suggest_words;
            config.preferred_backend = saved_experimental.preferred_backend;
        }
        // External change since the refresh? Fields whose widget still
        // shows the snapshot value keep the file's current value; only
        // fields the user actually moved win. An unchanged file returns
        // the plain widget read above, which is what the refresh
        // round-trip asserts on.
        let fresh_stamp = Config::path()
            .and_then(|p| std::fs::metadata(p).ok())
            .and_then(|m| m.modified().ok());
        if fresh_stamp != self.loaded_stamp.get() {
            let fresh = Config::load();
            let snapshot = self.loaded_snapshot.borrow().clone();
            if let (Ok(snap), Ok(want), Ok(fresh_value)) = (
                toml::Value::try_from(&snapshot),
                toml::Value::try_from(&config),
                toml::Value::try_from(&fresh),
            ) {
                if let (
                    toml::Value::Table(snap_t),
                    toml::Value::Table(want_t),
                    toml::Value::Table(mut merged_t),
                ) = (snap, want, fresh_value)
                {
                    for (key, value) in want_t {
                        if snap_t.get(&key) != Some(&value) {
                            merged_t.insert(key, value);
                        }
                    }
                    let merged_config: Config = match toml::Value::Table(merged_t).try_into() {
                        Ok(merged_config) => merged_config,
                        Err(_) => return config,
                    };
                    return merged_config;
                }
            }
        }
        config
    }

    // --- panel-menu editor (the design vector is the source of truth) ---

    /// The design as the user sees it: `read()` clones this, so the
    /// round-trip holds without walking the widgets.
    fn read_menu(&self) -> Vec<MenuNode> {
        self.menu.borrow().clone()
    }

    /// Lock or unlock every experimental row for the master gate — the tab
    /// itself always stays visible now. Locking is display only: the saved
    /// switch states and values stay in config.toml and come back verbatim
    /// when the gate reopens; the engine forces the features off while the
    /// gate is closed.
    pub(crate) fn set_experimental_sensitive(&self, on: bool) {
        // One entry per feature: the merged rows carry switch and value
        // together, and locking the row greys both suffixes.
        let rows: [&gtk4::Widget; 9] = [
            self.macro_valid_words.upcast_ref(),
            self.keep_repeats_raw.upcast_ref(),
            self.flow_atomic_rewrite.upcast_ref(),
            self.flow_report_wait.upcast_ref(),
            self.forward_report_delete.upcast_ref(),
            self.retone_choice.upcast_ref(),
            self.suggest_words.upcast_ref(),
            self.suggest_language.upcast_ref(),
            self.preferred_backend.upcast_ref(),
        ];
        for row in rows {
            row.set_sensitive(on);
        }
    }

    /// Display the shipped defaults on the experimental rows while the gate
    /// is off — what the user sees is what typing does (the engine bakes the
    /// defaults in too). The swap runs under suppress_save: these are display
    /// values, and config.toml keeps the user's saved ones (read() reverts
    /// the experimental fields to the file while the gate is off).
    pub(crate) fn show_experimental_defaults(&self) {
        let d = crate::config::Config::default();
        self.suppress_save.set(true);
        self.macro_valid_words
            .set_active(d.macro_expand_valid_words);
        self.keep_repeats_raw.set_active(d.keep_repeats_raw);
        self.flow_atomic_rewrite.set_active(d.flow_atomic_rewrite);
        self.flow_report_wait.set_active(d.flow_report_wait);
        self.forward_report_delete
            .set_active(d.forward_report_delete);
        let retone_choice = retone_choice_index(d.retone_committed, d.retone_scope);
        self.retone_choice.set_selected(retone_choice);
        self.retone_choice
            .set_subtitle(&crate::gui::pages::experimental::retone_line(retone_choice));
        self.suggest_words.set_active(d.suggest_words);
        self.suggest_language
            .set_selected(suggest_language_index(d.suggest_language));
        self.forward_repeat.set_active(d.forward_repeat_delete);
        self.preferred_backend.set_selected(0);
        self.idle_commit_switch.set_active(d.idle_commit_enabled);
        self.idle_commit_spin.set_value(d.idle_commit_ms as f64);
        self.suppress_save.set(false);
    }

    /// Put the user's saved values back on the experimental rows when the
    /// gate reopens — from the file, which read() never let the displayed
    /// defaults overwrite. Same suppress_save discipline as the swap out.
    pub(crate) fn restore_experimental_saved(&self) {
        let c = crate::config::Config::load();
        self.suppress_save.set(true);
        self.macro_valid_words
            .set_active(c.macro_expand_valid_words);
        self.keep_repeats_raw.set_active(c.keep_repeats_raw);
        self.flow_atomic_rewrite.set_active(c.flow_atomic_rewrite);
        self.flow_report_wait.set_active(c.flow_report_wait);
        self.forward_report_delete
            .set_active(c.forward_report_delete);
        let retone_choice = retone_choice_index(c.retone_committed, c.retone_scope);
        self.retone_choice.set_selected(retone_choice);
        self.retone_choice
            .set_subtitle(&crate::gui::pages::experimental::retone_line(retone_choice));
        self.suggest_words.set_active(c.suggest_words);
        self.forward_repeat.set_active(c.forward_repeat_delete);
        self.preferred_backend
            .set_selected(preferred_backend_index(c.preferred_backend));
        self.idle_commit_switch.set_active(c.idle_commit_enabled);
        self.idle_commit_spin.set_value(c.idle_commit_ms as f64);
        self.suppress_save.set(false);
    }

    /// True while the "Thông báo nhanh" switch is on — the single gate
    /// every toast goes through. Off silences the settings window
    /// completely, the delete-undo toasts included; error dialogs are not
    /// toasts and always show.
    fn toasts_on(&self) -> bool {
        self.show_toasts.is_active()
    }

    /// The one funnel for plain toast notifications: shows `text` unless
    /// the user silenced toasts.
    fn fire_toast(&self, overlay: &adw::ToastOverlay, text: &str) {
        if self.toasts_on() {
            overlay.add_toast(adw::Toast::new(text));
        }
    }

    /// Run the save funnel if the window wired it (headless tests skip it).
    fn fire_save(&self) {
        if self.suppress_save.get() {
            return;
        }
        let save = self.save_cb.borrow().clone();
        if let Some(save) = save {
            save();
        }
    }

    fn save_all(&self) -> Result<(), Box<dyn std::error::Error>> {
        let config = self.read();
        config.save()?;
        // Record the stamp of this self-write for the live-reload poll (see
        // `self_saved_mtime`): the file's mtime, read after the write.
        self.self_saved_mtime.set(
            Config::path()
                .and_then(|p| std::fs::metadata(p).ok())
                .and_then(|m| m.modified().ok()),
        );
        // This save is the new baseline `read()` merges against.
        *self.loaded_snapshot.borrow_mut() = config.clone();
        self.loaded_stamp.set(self.self_saved_mtime.get());

        // Each list is compared with what was last written: a knob on the
        // typing page must not rewrite the macro table.
        let macros_raw = text_of(&self.macros_text);
        if self.saved_macros.borrow().as_deref() != Some(macros_raw.as_str()) {
            let mut macros = Macros::load();
            macros.set_entries(parse_macros(&macros_raw).into_iter());
            macros.save()?;
            *self.saved_macros.borrow_mut() = Some(macros_raw);
        }

        let emoji_raw = text_of(&self.emoji_text);
        if self.saved_emoji.borrow().as_deref() != Some(emoji_raw.as_str()) {
            let mut emoji = crate::emoji::UserEmoji::load();
            emoji.set_entries(parse_macros(&emoji_raw).into_iter());
            emoji.save()?;
            *self.saved_emoji.borrow_mut() = Some(emoji_raw);
        }
        Ok(())
    }

    /// Re-read every settings file and push its contents into the widgets
    /// without saving. Called when the files changed under the window —
    /// the engine's hotkey toggles write config.toml directly. Without
    /// this the stale widget values would be saved back over the change
    /// on the next user edit.
    pub(super) fn external_reload(self: &Rc<Self>) {
        self.suppress_save.set(true);
        let config = Config::load();
        let macros = Macros::load();
        self.refresh(&config, &macros);
        self.suppress_save.set(false);
    }
}

/// Whether the widgets' parsed list differs from what was last written to
/// its file: a settings change usually touches one list, and rewriting a
/// list on every knob step is what made the window sticky.
/// The macros as the raw table shows them: one `khóa=nội dung` line per pair;
/// an empty key or value drops the pair (the old text list skipped such lines
/// too). The emoji table reads with the same rule.
fn parse_macros(raw: &str) -> Vec<(String, String)> {
    raw.lines()
        .filter_map(|line| line.split_once('='))
        .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        .filter(|(k, v)| !k.is_empty() && !v.is_empty())
        .collect()
}

/// The shipped focus extension, embedded so the install button works on a
/// dev run and needs no separate data file next to the binary.
const FOCUS_EXTENSION_JS: &str =
    include_str!("../../data/extension/mangrs-focus@fundokukiri/extension.js");
const FOCUS_EXTENSION_META: &str =
    include_str!("../../data/extension/mangrs-focus@fundokukiri/metadata.json");
const FOCUS_EXT_UUID: &str = "mangrs-focus@fundokukiri";

/// What the settings row can say about the shipped focus extension.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) enum ExtensionState {
    /// Nothing on disk: never installed.
    #[default]
    Missing,
    /// Installed, but not the copy this binary carries (an older install).
    Stale,
    /// Installed and current, switched off in GNOME.
    Disabled,
    /// Installed, enabled, and the shell has not loaded it this session.
    NeedsLogout,
    /// Installed, enabled and answering.
    Running,
}

/// A confirmed action on the extension: one dialog each.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum ExtensionRequest {
    /// Nothing installed yet.
    InstallNew,
    /// An older copy is on disk.
    Update,
    Enable,
    Logout,
}

/// What the row shows for a state: the subtitle names the situation, the
/// button offers the one action that fixes it. A working extension offers
/// nothing at all — switching it off or removing it is left to GNOME's own
/// Extensions app, so the row never carries a way to break per-app rules. Keys plus their code
/// fallbacks, so the mapping is unit-testable.
pub(super) struct ExtensionRowText {
    pub subtitle: (&'static str, &'static str),
    /// The row's one button; `None` when there is nothing left to do and the
    /// row only reports ("Đang chạy").
    pub button: Option<((&'static str, &'static str), ExtensionRequest)>,
}

pub(super) fn extension_row_for(state: ExtensionState) -> ExtensionRowText {
    match state {
        ExtensionState::Missing => ExtensionRowText {
            subtitle: ("rows.focus_extension.subtitle_missing", "Chưa cài"),
            button: Some((
                ("misc.extension_button", "Cài đặt"),
                ExtensionRequest::InstallNew,
            )),
        },
        ExtensionState::Stale => ExtensionRowText {
            subtitle: (
                "rows.focus_extension.subtitle_stale",
                "Bản trên máy cũ hơn bản trong MăngRS",
            ),
            button: Some((
                ("misc.extension_update_button", "Cập nhật"),
                ExtensionRequest::Update,
            )),
        },
        ExtensionState::Disabled => ExtensionRowText {
            subtitle: (
                "rows.focus_extension.subtitle_disabled",
                "Đã cài nhưng chưa bật",
            ),
            button: Some((
                ("misc.extension_enable_button", "Bật"),
                ExtensionRequest::Enable,
            )),
        },
        ExtensionState::NeedsLogout => ExtensionRowText {
            subtitle: (
                "rows.focus_extension.subtitle_needs_logout",
                "Đã bật. Hãy đăng xuất để GNOME nạp extension.",
            ),
            button: Some((
                ("misc.logout_button", "Đăng xuất"),
                ExtensionRequest::Logout,
            )),
        },
        // Nothing left to do: a reinstall repairs nothing the user can see.
        ExtensionState::Running => ExtensionRowText {
            subtitle: ("rows.focus_extension.subtitle_running", "Đang chạy"),
            button: None,
        },
    }
}

/// Is the extension installed at all (whatever its enabled state)?
pub(super) fn focus_extension_installed() -> bool {
    crate::server::focus_extension_path().is_some()
}

/// Which of the five situations the extension is in right now. Three cheap
/// facts, read only when the page is built or an action finishes.
pub(super) fn extension_state() -> ExtensionState {
    let Some(path) = crate::server::focus_extension_path() else {
        return ExtensionState::Missing;
    };
    if !std::fs::read_to_string(&path).is_ok_and(|text| text == FOCUS_EXTENSION_JS) {
        return ExtensionState::Stale;
    }
    // The bus answer is decisive: an extension that answers is running,
    // whatever GNOME's settings say.
    if crate::server::focus_extension_answers() {
        return ExtensionState::Running;
    }
    if extension_enabled() {
        ExtensionState::NeedsLogout
    } else {
        ExtensionState::Disabled
    }
}

/// Is the extension in GNOME's enabled list? The GVariant text from
/// `gsettings` is machine-readable; `gnome-extensions info` prints
/// translated prose, and a Vietnamese locale made every extension look
/// enabled. An unreadable answer counts as off, which only offers "Bật".
fn extension_enabled() -> bool {
    let Some(out) = crate::run_command::output_with_timeout(
        std::process::Command::new("gsettings").args([
            "get",
            "org.gnome.shell",
            "enabled-extensions",
        ]),
        std::time::Duration::from_secs(2),
    ) else {
        return false;
    };
    String::from_utf8_lossy(&out.stdout).contains(FOCUS_EXT_UUID)
}

/// One `gnome-extensions <verb>` call, with the command's own error text.
fn gnome_extensions(args: &[&str]) -> Result<(), String> {
    let out = std::process::Command::new("gnome-extensions")
        .args(args)
        .output()
        .map_err(|e| format!("Không chạy được gnome-extensions: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!(
            "gnome-extensions {} thất bại: {}",
            args.first().copied().unwrap_or_default(),
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

/// Switch an already-installed extension on: one CLI call, no reinstall.
pub(super) fn enable_focus_extension() -> Result<(), String> {
    gnome_extensions(&["enable", FOCUS_EXT_UUID])?;
    // GNOME loads a switched-off extension at once, so no logout is needed —
    // but the module needs a moment to answer. Reading the state straight
    // away reported "needs a logout" for something that never does.
    // A busy shell can take a second or two to evaluate the module, and a
    // probe that lands too early reads as "enabled but silent", which the
    // row reports as a logout. Three seconds total, deadlines rather than
    // iterations because a probe can itself block for 300 ms.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while std::time::Instant::now() < deadline {
        if crate::server::focus_extension_answers() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    Ok(())
}

/// The focus extension only makes sense inside GNOME: hide the installer
/// group on other desktops.
pub(super) fn session_is_gnome() -> bool {
    std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.to_ascii_uppercase().contains("GNOME"))
}

/// A minimal STORED (uncompressed) zip wrapping the extension files: the
/// official channel, `gnome-extensions install FILE.zip`, only takes zips,
/// and hand-rolling the container keeps the install copy-free (GNOME unpacks
/// it itself) without a zip crate for two small files.
fn extension_zip(entries: &[(&str, &str)]) -> Result<Vec<u8>, String> {
    fn crc32(data: &[u8]) -> u32 {
        let mut crc = !0u32;
        for &b in data {
            crc ^= u32::from(b);
            for _ in 0..8 {
                let mask = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
            }
        }
        !crc
    }
    fn put16(out: &mut Vec<u8>, v: u16) {
        out.extend_from_slice(&v.to_le_bytes());
    }
    fn put32(out: &mut Vec<u8>, v: u32) {
        out.extend_from_slice(&v.to_le_bytes());
    }
    // A fixed DOS stamp (2026-11-08 12:00): the format demands one, the
    // content is what matters, and a constant keeps the zip deterministic.
    const TIME: u16 = 12 << 11;
    const DATE: u16 = (46 << 9) | (11 << 5) | 8;

    let mut out = Vec::new();
    let mut central: Vec<u8> = Vec::new();
    let mut offset = 0u32;
    for (name, body) in entries {
        let crc = crc32(body.as_bytes());
        let size = body.len() as u32;
        let name = name.as_bytes();
        let header_at = offset;
        put32(&mut out, 0x0403_4b50);
        put16(&mut out, 20);
        put16(&mut out, 0);
        put16(&mut out, 0); // stored, no compression
        put16(&mut out, TIME);
        put16(&mut out, DATE);
        put32(&mut out, crc);
        put32(&mut out, size);
        put32(&mut out, size);
        put16(&mut out, name.len() as u16);
        put16(&mut out, 0);
        out.extend_from_slice(name);
        out.extend_from_slice(body.as_bytes());

        put32(&mut central, 0x0201_4b50);
        put16(&mut central, 20);
        put16(&mut central, 20);
        put16(&mut central, 0);
        put16(&mut central, 0);
        put16(&mut central, TIME);
        put16(&mut central, DATE);
        put32(&mut central, crc);
        put32(&mut central, size);
        put32(&mut central, size);
        put16(&mut central, name.len() as u16);
        put16(&mut central, 0);
        put16(&mut central, 0);
        put16(&mut central, 0);
        put16(&mut central, 0);
        put32(&mut central, 0);
        put32(&mut central, header_at);
        central.extend_from_slice(name);
        offset += 30 + name.len() as u32 + size;
    }
    let central_at = out.len() as u32;
    out.extend_from_slice(&central);
    put32(&mut out, 0x0605_4b50);
    put16(&mut out, 0);
    put16(&mut out, 0);
    put16(&mut out, entries.len() as u16);
    put16(&mut out, entries.len() as u16);
    put32(&mut out, central.len() as u32);
    put32(&mut out, central_at);
    put16(&mut out, 0);
    Ok(out)
}

/// Install the embedded focus extension through the official channel —
/// `gnome-extensions install FILE.zip`, the same tool the Extensions apps
/// call underneath — never a manual copy into the extension directory.
/// GNOME 45+ caches extension ES modules, so a fresh install only loads
/// after logout/login; the caller surfaces the logout button on first
/// install.
pub(super) fn install_focus_extension() -> Result<String, String> {
    use std::fmt::Write as _;
    let zip = extension_zip(&[
        ("extension.js", FOCUS_EXTENSION_JS),
        ("metadata.json", FOCUS_EXTENSION_META),
    ])?;
    let tmp = std::env::temp_dir().join(format!("mangrs-focus-{}.zip", std::process::id()));
    std::fs::write(&tmp, zip).map_err(|e| format!("Không ghi được {}: {e}", tmp.display()))?;
    let installed = std::process::Command::new("gnome-extensions")
        .args(["install", "--force"])
        .arg(&tmp)
        .output();
    let _ = std::fs::remove_file(&tmp);
    match installed {
        Ok(s) if s.status.success() => {}
        Ok(s) => {
            return Err(format!(
                "gnome-extensions install thất bại: {}",
                String::from_utf8_lossy(&s.stderr).trim()
            ))
        }
        Err(e) => return Err(format!("Không chạy được gnome-extensions: {e}")),
    }
    let mut note = String::from("Đã cài qua gnome-extensions (kênh chính thức của GNOME). ");
    match std::process::Command::new("gnome-extensions")
        .args(["enable", FOCUS_EXT_UUID])
        .status()
    {
        Ok(s) if s.success() => {
            let _ = writeln!(
                note,
                "Đã bật. Đăng xuất rồi đăng nhập lại để nó chạy (GNOME giữ module cũ trong bộ nhớ)."
            );
        }
        _ => {
            let _ = writeln!(
                note,
                "Chưa bật được từ đây. Mở ứng dụng Extensions và bật, hoặc chạy: gnome-extensions enable mangrs-focus@fundokukiri"
            );
        }
    }
    Ok(note)
}

const DESKTOP_ENTRY: &str = include_str!("../../data/system/org.freedesktop.IBus.mangrs.desktop");

/// The user-level override that hides the settings app from the grid.
fn desktop_override_path() -> Option<PathBuf> {
    crate::user_dirs::data_dir().map(|d| d.join("applications/org.freedesktop.IBus.mangrs.desktop"))
}

fn desktop_icon_hidden() -> bool {
    desktop_override_path().is_some_and(|p| p.exists())
}

/// Is the desktop entry installed system-wide? A dev run without
/// `install.sh` has nothing to override, so the row goes insensitive.
fn system_desktop_entry_exists() -> bool {
    ["/usr/share/applications", "/usr/local/share/applications"]
        .iter()
        .any(|d| {
            std::path::Path::new(d)
                .join("org.freedesktop.IBus.mangrs.desktop")
                .exists()
        })
}

/// Hide/show "MăngRS" in the application grid by writing or
/// removing a user-level override of the installed desktop entry. The
/// override is a full copy plus `Hidden=true` — the highest-priority entry
/// file replaces the system one, the spec does not merge keys.
fn set_desktop_icon_hidden(hide: bool) -> Result<(), String> {
    let Some(path) = desktop_override_path() else {
        return Err("Không tìm thấy thư mục ~/.local/share/applications".into());
    };
    let outcome = if hide {
        let mut text = DESKTOP_ENTRY.to_string();
        if !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str("Hidden=true\n");
        std::fs::write(&path, text).map_err(|e| e.to_string())
    } else {
        match std::fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.to_string()),
        }
    };
    outcome.map_err(|e| format!("Không ghi được file override: {e}"))?;
    // Best effort: gio keeps a per-directory desktop-file cache.
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
        let _ = std::process::Command::new("update-desktop-database")
            .arg(parent)
            .spawn();
    }
    Ok(())
}

fn text_of(view: &TextView) -> String {
    view.buffer()
        .text(
            &view.buffer().start_iter(),
            &view.buffer().end_iter(),
            false,
        )
        .to_string()
}

fn set_text(view: &TextView, text: &str) {
    view.buffer().set_text(text);
}

// --- backup / restore (Giai đoạn 11) ---

fn export_json(path: Option<PathBuf>) -> Result<(), String> {
    let Some(path) = path else {
        return Err("no file chosen".into());
    };
    let text = crate::backup::to_json(
        Config::load(),
        Macros::load()
            .entries()
            .map(|(k, v)| (k.into(), v.into()))
            .collect(),
        crate::emoji::UserEmoji::load()
            .entries()
            .map(|(k, v)| (k.into(), v.into()))
            .collect(),
    )?;
    std::fs::write(path, text).map_err(|e| e.to_string())
}

fn import_json(path: Option<PathBuf>, ui: &Rc<Ui>) -> Result<(), String> {
    let Some(path) = path else {
        return Err("no file chosen".into());
    };
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let backup = crate::backup::from_json(&text)?;
    // Nothing is written before this line: a corrupt file changes nothing.
    backup.config.save().map_err(|e| e.to_string())?;
    let mut macros = Macros::load();
    macros.set_entries(backup.macros.into_iter());
    macros.save().map_err(|e| e.to_string())?;
    // Version 1 files carry no emoji section: restoring one must leave the
    // user's `emoji.toml` alone instead of wiping it with an empty table.
    if backup.version >= 2 {
        let mut emoji = crate::emoji::UserEmoji::load();
        emoji.set_entries(backup.emoji.into_iter());
        emoji.save().map_err(|e| e.to_string())?;
    }
    // Every widget, not just the visible ones: a stale switch is written
    // back over the imported file by the next save. Suppressed like
    // `external_reload` — programmatic updates fire the row handlers, and
    // an unsuppressed save mid-refresh would write back the pre-import
    // values still held by the not-yet-refreshed widgets.
    let config = Config::load();
    ui.suppress_save.set(true);
    ui.refresh(&config, &macros);
    ui.suppress_save.set(false);
    Ok(())
}

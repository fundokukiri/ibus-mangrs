// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! `IBusProperty` encoding for the input-source menu that GNOME Shell and
//! other panels show for the active engine.
//!
//! The wire shapes were captured from ibus 1.5.34 (`dbus-monitor` on an
//! ibus-bamboo session):
//!
//! ```text
//! IBusPropList ('IBusPropList', a{sv} {}, av [ property... ])
//! IBusProperty ('IBusProperty', a{sv} {}, key, type, label: v, icon, tooltip: v,
//!               sensitive, visible, state, sub_props: v, symbol: v)
//! ```
//!
//! `RegisterProperties` and `UpdateProperty` are signals `(v)` emitted by the
//! engine; the panel receives them through ibus-daemon. Clicks come back as
//! the `PropertyActivate(s name, u state)` method.

use dbus::arg::{RefArg, Variant};

use crate::config::{Config, MenuNode, ModeConfig};
use crate::ibus_text::Props;

pub const TYPE_NORMAL: u32 = 0;
pub const TYPE_TOGGLE: u32 = 1;
pub const TYPE_RADIO: u32 = 2;
pub const TYPE_MENU: u32 = 3;
pub const TYPE_SEPARATOR: u32 = 4;

pub const STATE_UNCHECKED: u32 = 0;
pub const STATE_CHECKED: u32 = 1;

/// Project homepage — must match `data/system/mangrs.xml`.
pub const HOMEPAGE: &str = "https://github.com/fundokukiri/ibus-mangrs";

pub const KEY_ABOUT: &str = "about";
pub const KEY_SHORTCUTS: &str = "shortcuts";
pub const KEY_ABBREV: &str = "abbreviations";
pub const KEY_ENABLED: &str = "enabled";
pub const KEY_CHARSET: &str = "charset";
pub const KEY_METHOD: &str = "method";
pub const KEY_DISPLAY: &str = "display";
pub const KEY_RETONE: &str = "retone";
pub const KEY_BACKEND: &str = "backend";

// Quick-settings group keys (toggles). The popup shows the user's own
// selection from `QUICK_TOGGLES` (`config.quick_menu`); the panel is
// deliberately short, everything else is in the GUI.
pub const KEY_MACROS: &str = "macro";
pub const KEY_MACRO_EDITOR: &str = "macro_editor";
pub const KEY_AUTO_CAPITALIZE: &str = "auto_capitalize";
pub const KEY_AUTO_CORRECT: &str = "auto_correct";
pub const KEY_BYPASS_URL: &str = "bypass_url";
pub const KEY_DOUBLE_SPACE: &str = "double_space";
pub const KEY_EM_DASH: &str = "em_dash";
pub const KEY_FREE_TONE: &str = "free_tone";
pub const KEY_MODERN_TONE: &str = "modern_tone";
pub const KEY_HIDE_UNDERLINE: &str = "hide_underline";
pub const KEY_EMOJI_SHORTCODE: &str = "emoji_enabled";

/// The panel's "fix a typed mark" group: one radio sets both stored fields, so
/// each key carries the pair (`<mode>_<scope>`, `off` alone).
pub const RETONE_ENTRIES: &[(&str, &str, &str)] = &[
    ("off", "Tắt", "Off"),
    ("mark_word_end", "Cuối từ, giữ chỗ", "Word end, in place"),
    ("mark_anywhere", "Trong từ, giữ chỗ", "Inside too, in place"),
    (
        "mark_line_end_word_end",
        "Cuối từ, về cuối",
        "Word end, line end",
    ),
    (
        "mark_line_end_anywhere",
        "Trong từ, về cuối",
        "Inside, line end",
    ),
];

/// The panel's injection-backend group (trial).
pub const BACKEND_ENTRIES: &[(&str, &str, &str)] = &[
    ("auto", "Tự động", "Auto"),
    ("uinput", "uinput", "uinput"),
    ("xtest", "XTest", "XTest"),
    ("wlr-virtual-keyboard", "Bàn phím ảo", "Virtual keyboard"),
    ("libei", "libei", "libei"),
];

/// The radio key for a stored retone pair, and back again: the panel writes
/// one key, the config keeps two fields.
pub fn retone_menu_key(
    mode: crate::config::RetoneMode,
    scope: crate::config::RetoneScope,
) -> &'static str {
    use crate::config::{RetoneMode, RetoneScope};
    match (mode, scope) {
        (RetoneMode::Off, _) => "off",
        (RetoneMode::Mark, RetoneScope::WordEnd) => "mark_word_end",
        (RetoneMode::Mark, RetoneScope::Anywhere) => "mark_anywhere",
        (RetoneMode::MarkLineEnd, RetoneScope::WordEnd) => "mark_line_end_word_end",
        (RetoneMode::MarkLineEnd, RetoneScope::Anywhere) => "mark_line_end_anywhere",
    }
}

pub fn retone_from_menu_key(
    key: &str,
) -> Option<(crate::config::RetoneMode, crate::config::RetoneScope)> {
    use crate::config::{RetoneMode, RetoneScope};
    Some(match key {
        "off" => (RetoneMode::Off, RetoneScope::WordEnd),
        "mark_word_end" => (RetoneMode::Mark, RetoneScope::WordEnd),
        "mark_anywhere" => (RetoneMode::Mark, RetoneScope::Anywhere),
        "mark_line_end_word_end" => (RetoneMode::MarkLineEnd, RetoneScope::WordEnd),
        "mark_line_end_anywhere" => (RetoneMode::MarkLineEnd, RetoneScope::Anywhere),
        _ => return None,
    })
}

/// (menu key, Vietnamese label, English label) for every output charset.
pub const CHARSETS: &[(&str, &str, &str)] = &[
    ("unicode", "Unicode", "Unicode"),
    ("nfd", "Unicode tổ hợp", "Unicode (combining)"),
    ("tcvn3", "TCVN3", "TCVN3"),
    ("vni", "VNI", "VNI"),
    ("viqr", "VIQR", "VIQR"),
    ("viscii", "VISCII", "VISCII"),
    ("vps", "VPS", "VPS"),
    ("cp1258", "Windows 1258", "Windows 1258"),
    ("bkhcm", "BKHCM", "BKHCM"),
    ("vietwarex", "Vietware X", "Vietware X"),
    ("vietwarefull", "Vietware Full", "Vietware Full"),
];

/// (menu key, Vietnamese label, English label) for every input method.
pub const METHODS: &[(&str, &str, &str)] = &[
    ("telex", "Telex", "Telex"),
    ("telex2", "Telex 2", "Telex 2"),
    ("telexw", "Telex W", "Telex W"),
    ("telexvni", "Telex + VNI", "Telex + VNI"),
    ("telexvniviqr", "Telex + VNI + VIQR", "Telex + VNI + VIQR"),
    ("vni", "VNI", "VNI"),
    ("vnifrench", "VNI bàn phím Pháp", "VNI (French keyboard)"),
    ("viqr", "VIQR", "VIQR"),
    ("microsoft", "Microsoft layout", "Microsoft layout"),
];

/// (menu key, Vietnamese label, English label) for every display mode. The
/// menu popup shows the user's `config.menu_modes` selection (default: the
/// four main entries); the rest are reachable through the GUI — duplicated
/// near-identical choices only widen the popup. Canonical keys only: the
/// keys land in saved menu designs, and `ModeConfig::key()` is the one
/// canonical spelling.
pub const MODES: &[(&str, &str, &str)] = &[
    ("preedit", "Gạch chân", "Underline"),
    ("surrounding", "Surrounding text", "Surrounding text"),
    ("flow", "Flow", "Flow"),
    ("forwardbackspace", "Forward Backspace", "Forward Backspace"),
    ("off", "OFF", "OFF"),
];

/// The localized label of one display mode; an unknown mode yields an empty
/// string (only callers that already hold a key use this).
pub fn mode_label(mode: crate::config::ModeConfig, en: bool) -> &'static str {
    MODES
        .iter()
        .find(|(key, ..)| crate::config::ModeConfig::from_key(key) == Some(mode))
        .map(|(_, vi, en_label)| if en { *en_label } else { *vi })
        .unwrap_or("")
}

/// One item in the engine's property list. `Eq`-by-value is what lets the
/// reload push only the items a config change actually touched.
#[derive(PartialEq)]
pub struct Prop {
    pub key: String,
    pub kind: u32,
    pub label: String,
    pub tooltip: String,
    pub state: u32,
    /// Clickable in the popup; a trial switch whose gate is shut is not.
    pub sensitive: bool,
    pub sub: Vec<Prop>,
}

impl Prop {
    fn new(key: impl Into<String>, kind: u32, label: impl Into<String>, state: u32) -> Self {
        let label = label.into();
        Self {
            key: key.into(),
            kind,
            label: label.clone(),
            tooltip: label,
            state,
            sensitive: true,
            sub: Vec::new(),
        }
    }

    pub fn normal(key: &str, label: impl Into<String>) -> Self {
        Self::new(key, TYPE_NORMAL, label, STATE_UNCHECKED)
    }

    /// A greyed-out item: still listed, cannot be clicked. The panel shows a
    /// trial switch this way while the trial gate is closed, so the menu says
    /// what exists without pretending it works.
    pub fn insensitive(mut self) -> Self {
        self.sensitive = false;
        self
    }

    pub fn separator() -> Self {
        Self::new("-", TYPE_SEPARATOR, "", STATE_UNCHECKED)
    }

    pub fn toggle(key: &str, label: &str, on: bool) -> Self {
        let state = if on { STATE_CHECKED } else { STATE_UNCHECKED };
        Self::new(key, TYPE_TOGGLE, label, state)
    }

    pub fn radio(key: &str, label: &str, checked: bool) -> Self {
        let state = if checked {
            STATE_CHECKED
        } else {
            STATE_UNCHECKED
        };
        Self::new(key, TYPE_RADIO, label, state)
    }

    pub fn menu(key: &str, label: &str, sub: Vec<Prop>) -> Self {
        let mut p = Self::new(key, TYPE_MENU, label, STATE_UNCHECKED);
        p.sub = sub;
        p
    }

    /// The serialized `IBusProperty`, ready for a `v` slot.
    pub fn variant(&self) -> Variant<Box<dyn RefArg>> {
        Variant(Box::new((
            "IBusProperty".to_string(),
            Props::new(),
            self.key.clone(),
            self.kind,
            crate::ibus_text::plain_text(&self.label),
            String::new(), // icon: unused
            crate::ibus_text::plain_text(&self.tooltip),
            self.sensitive, // sensitive
            true,           // visible
            self.state,
            prop_list_variant(&self.sub),
            crate::ibus_text::plain_text(""), // symbol
        )) as Box<dyn RefArg>)
    }
}

/// The serialized `IBusPropList`, ready for a `v` slot.
pub fn prop_list_variant(props: &[Prop]) -> Variant<Box<dyn RefArg>> {
    Variant(Box::new((
        "IBusPropList".to_string(),
        Props::new(),
        props.iter().map(Prop::variant).collect::<Vec<_>>(),
    )) as Box<dyn RefArg>)
}

/// One toggle the panel popup can show. The user picks the set (`config
/// .quick_menu`); every entry here is wired to exactly one config field, so
/// the panel and the GUI always edit the same value.
pub struct QuickToggle {
    pub key: &'static str,
    /// (Vietnamese, English) labels: GNOME sizes the popup to the widest
    /// one.
    pub label: (&'static str, &'static str),
    pub tooltip: (&'static str, &'static str),
    pub get: fn(&Config) -> bool,
    pub set: fn(&mut Config, bool),
}

/// Every toggle the popup CAN show, in GUI presentation order. Adding a
/// candidate means one entry here plus the field it edits — the panel menu,
/// its click handling and the GUI section all read this table.
pub const QUICK_TOGGLES: &[QuickToggle] = &[
    QuickToggle {
        key: KEY_MACROS,
        label: ("Gõ tắt", "Shorthand"),
        tooltip: (
            "Khóa gõ tắt mở rộng thành cụm khi hết từ",
            "A key expands into its phrase at word end",
        ),
        get: |c| c.macro_enabled,
        set: |c, on| c.macro_enabled = on,
    },
    QuickToggle {
        key: KEY_AUTO_CAPITALIZE,
        label: ("Tự viết hoa", "Auto-capitalize"),
        tooltip: (
            "Viết hoa chữ đầu sau . ! ? và Enter",
            "Capitalize the first letter after . ! ? and Enter",
        ),
        get: |c| c.auto_capitalize,
        set: |c, on| c.auto_capitalize = on,
    },
    QuickToggle {
        key: KEY_ABBREV,
        label: ("Viết tắt", "Abbreviations"),
        tooltip: (
            "Giữ đ trong từ viết tắt: ddc → đc, đk, đt",
            "Keep đ in abbreviations: ddc → đc, đk, đt",
        ),
        get: |c| c.abbreviations,
        set: |c, on| c.abbreviations = on,
    },
    QuickToggle {
        key: KEY_AUTO_CORRECT,
        label: ("Từ sai trả phím gốc", "Invalid words return raw keys"),
        tooltip: (
            "Âm tiết không hợp lệ trả về đúng phím đã bấm",
            "Invalid syllables return the exact keys typed",
        ),
        get: |c| c.auto_correct,
        set: |c, on| c.auto_correct = on,
    },
    QuickToggle {
        key: KEY_BYPASS_URL,
        label: ("Không dấu sau URL", "No tones after URLs"),
        tooltip: (
            "Từ gõ ngay sau / : @ . _ ~ = # & % ? giữ nguyên",
            "A word right after / : @ . _ ~ = # & % ? stays raw",
        ),
        get: |c| c.bypass_url,
        set: |c, on| c.bypass_url = on,
    },
    QuickToggle {
        key: KEY_DOUBLE_SPACE,
        label: ("2 dấu cách = chấm", "2 spaces = period"),
        tooltip: (
            "(Thử nghiệm) Hai dấu cách chèn '. '",
            "(Experimental) Two spaces insert '. '",
        ),
        get: |c| c.double_space_period,
        set: |c, on| c.double_space_period = on,
    },
    QuickToggle {
        key: KEY_EM_DASH,
        label: ("Gạch ngang dài", "Em dash"),
        tooltip: (
            "Gõ hai dấu trừ -- thành —",
            "Two hyphens -- become an em dash —",
        ),
        get: |c| c.em_dash,
        set: |c, on| c.em_dash = on,
    },
    QuickToggle {
        key: KEY_FREE_TONE,
        label: ("Dấu tự do", "Free tone placement"),
        tooltip: (
            "Dấu gõ sai vị trí vẫn nhận: hoangf → hoàng",
            "A misplaced tone still lands: hoangf → hoàng",
        ),
        get: |c| c.free_tone_marking,
        set: |c, on| c.free_tone_marking = on,
    },
    QuickToggle {
        key: KEY_MODERN_TONE,
        label: ("Kiểu dấu mới", "New tone style"),
        tooltip: (
            "hòa (chuẩn mới) thay vì hoà (cũ)",
            "hòa (new standard) instead of hoà (old)",
        ),
        get: |c| c.modern_tone_style,
        set: |c, on| c.modern_tone_style = on,
    },
    QuickToggle {
        key: KEY_HIDE_UNDERLINE,
        label: ("Ẩn gạch chân", "Hide underline"),
        tooltip: (
            "Chữ đang gõ không có gạch chân (tùy app)",
            "The in-flight text has no underline (app-dependent)",
        ),
        get: |c| c.hide_underline,
        set: |c, on| c.hide_underline = on,
    },
    QuickToggle {
        key: KEY_EMOJI_SHORTCODE,
        label: ("Emoji :tên:", "Emoji :name:"),
        tooltip: (
            "Gõ :tên: ở cuối từ thì đổi thành emoji (bảng emoji mở bằng phím tắt)",
            "A word-ending :name: becomes its emoji (the picker has its own shortcut)",
        ),
        get: |c| c.emoji_enabled,
        set: |c, on| c.emoji_enabled = on,
    },
];

/// Shipped default folder labels (stored Vietnamese, English display). The
/// menu design stores the Vietnamese text; the language switches only the
/// rendered label, never the saved design.
const FOLDER_LABELS: &[(&str, &str)] = &[
    ("Cấu hình nhanh", "Quick settings"),
    ("Cá nhân", "Personal"),
];

/// The display label for a folder: the English rendering of a known shipped
/// default, or the stored label unchanged (a user-renamed folder).
pub fn folder_display_label(label: &str, en: bool) -> &str {
    if en {
        FOLDER_LABELS
            .iter()
            .find(|(vi, _)| *vi == label)
            .map(|(_, en_label)| *en_label)
            .unwrap_or(label)
    } else {
        label
    }
}

/// Experimental switches a hotkey may flip. Kept out of `QUICK_TOGGLES` on
/// purpose: the popup menu must not grow with them, and the engine ignores
/// these keys while the experimental gate is closed.
pub const EXPERIMENTAL_TOGGLES: &[QuickToggle] = &[
    QuickToggle {
        key: "suggest_words",
        label: ("Gợi ý từ khi gõ", "Suggest while typing"),
        tooltip: ("Hiện dải gợi ý cạnh con trỏ", "Show the suggestion strip"),
        get: |c| c.suggest_words,
        set: |c, on| c.suggest_words = on,
    },
    QuickToggle {
        key: "keep_repeats_raw",
        label: ("Giữ phím lặp như bàn phím", "Keep raw key repeats"),
        tooltip: ("Phím lặp lại như bàn phím thường", "Repeats stay raw"),
        get: |c| c.keep_repeats_raw,
        set: |c, on| c.keep_repeats_raw = on,
    },
    QuickToggle {
        key: "macro_expand_valid_words",
        label: ("Gõ tắt chỉ cho từ hợp lệ", "Shorthand for valid words only"),
        tooltip: (
            "Chỉ mở rộng khi từ gõ đúng chính tả",
            "Expand only when the word is spelled right",
        ),
        get: |c| c.macro_expand_valid_words,
        set: |c, on| c.macro_expand_valid_words = on,
    },
    QuickToggle {
        key: "echo_stale_enabled",
        label: ("Chờ phím ảo quay về", "Wait for the fake key"),
        tooltip: (
            "Chờ phím ảo quay về trước khi gõ tiếp",
            "Wait for the injected key before typing on",
        ),
        get: |c| c.echo_stale_enabled,
        set: |c, on| c.echo_stale_enabled = on,
    },
    QuickToggle {
        key: "idle_commit_enabled",
        label: ("Tự chốt từ khi ngừng gõ", "Commit when typing stops"),
        tooltip: (
            "Tự chốt từ sau khi ngừng gõ",
            "Commit the word once typing pauses",
        ),
        get: |c| c.idle_commit_enabled,
        set: |c, on| c.idle_commit_enabled = on,
    },
    QuickToggle {
        key: "flow_atomic_rewrite",
        label: ("Flow vẽ lại một lần", "Flow redraws in one go"),
        tooltip: (
            "Ở Flow, mỗi lần đổi dấu chỉ vẽ lại một lần",
            "In Flow one dispatch redraws the whole word",
        ),
        get: |c| c.flow_atomic_rewrite,
        set: |c, on| c.flow_atomic_rewrite = on,
    },
];

#[cfg(test)]
mod hotkey_action_tests {
    use super::*;

    /// Every action the shortcut picker offers must reach a handler: one of
    /// the fixed names the dispatcher matches, or a registered toggle. A key
    /// with neither registers a shortcut that silently does nothing.
    #[test]
    fn every_custom_hotkey_action_reaches_a_handler() {
        const FIXED: [&str; 9] = [
            "enabled",
            "mode",
            "charset",
            "method",
            "rule",
            "emoji",
            "macro_editor",
            "settings",
            "about",
        ];
        let dead: Vec<&str> = crate::config::CUSTOM_HOTKEY_ACTIONS
            .iter()
            .chain(crate::config::EXPERIMENTAL_HOTKEY_ACTIONS)
            .copied()
            .filter(|key| {
                !FIXED.contains(key)
                    && quick_toggle(key).is_none()
                    && experimental_toggle(key).is_none()
            })
            .collect();
        assert!(dead.is_empty(), "{dead:?} would register a dead shortcut");
    }
}

#[cfg(test)]
mod experimental_toggle_tests {
    use super::*;

    /// The GUI offers these keys and the engine answers them, so the two
    /// tables must name the same toggles in the same order.
    #[test]
    fn the_action_list_and_the_toggle_table_agree() {
        let keys: Vec<&str> = EXPERIMENTAL_TOGGLES.iter().map(|t| t.key).collect();
        assert_eq!(keys, crate::config::EXPERIMENTAL_HOTKEY_ACTIONS);
        // They stay out of the stable registry, but the popup can still draw
        // one — greyed while the gate is shut.
        for key in keys {
            assert!(quick_toggle(key).is_none(), "{key} joins the stable set");
            assert!(any_toggle(key).is_some(), "{key} cannot reach the popup");
        }
    }

    /// The two trial radio groups: each entry's key round-trips, the checked
    /// entry follows the stored pair, and the gate greys the group out.
    #[test]
    fn the_trial_radio_groups_follow_the_config_and_the_gate() {
        use crate::config::{Config, RetoneMode, RetoneScope};
        for (key, ..) in RETONE_ENTRIES {
            let (mode, scope) = retone_from_menu_key(key).expect("a known key");
            assert_eq!(retone_menu_key(mode, scope), *key, "{key} round-trips");
        }
        assert!(retone_from_menu_key("nonsense").is_none());
        let rendered = |config: &Config, group: &str| {
            let nodes = vec![MenuNode::Radios {
                group: group.to_string(),
                children: Vec::new(),
            }];
            build_menu(config, &nodes, 0).into_iter().next()
        };
        let group =
            |config: &Config, group: &str| rendered(config, group).expect("the group renders");
        let on = Config {
            experimental_features: true,
            retone_committed: RetoneMode::Mark,
            retone_scope: RetoneScope::Anywhere,
            ..Config::default()
        };
        let retone = group(&on, "retone");
        assert!(retone.sensitive, "gate open: the group is clickable");
        let checked: Vec<&str> = retone
            .sub
            .iter()
            .filter(|p| p.state == STATE_CHECKED)
            .map(|p| p.key.as_str())
            .collect();
        assert_eq!(
            checked,
            ["retone:mark_anywhere"],
            "the stored pair is ticked"
        );

        let off = Config {
            experimental_features: false,
            ..on.clone()
        };
        assert!(
            rendered(&off, "retone").is_none(),
            "gate shut: the group is gone, not greyed"
        );
        let backend = group(&on, "backend");
        assert!(backend.sensitive);
        assert!(
            backend
                .sub
                .iter()
                .any(|p| p.key.ends_with(on.preferred_backend.key()) && p.state == STATE_CHECKED),
            "the active backend is ticked"
        );
    }

    /// A trial switch placed in the popup disappears while the gate is shut
    /// and comes back once it opens: a row nobody can click earns no space.
    #[test]
    fn a_trial_toggle_is_hidden_while_the_gate_is_shut() {
        let place = |gate: bool| {
            let config = Config {
                experimental_features: gate,
                quick_menu: vec!["suggest_words".to_string()],
                ..Config::default()
            };
            let props = properties(&config);
            let quick = props
                .iter()
                .find(|p| p.key == "quick")
                .or_else(|| props.get(6))
                .expect("the quick menu prop");
            quick.sub.iter().any(|p| p.key == "suggest_words")
        };
        assert!(!place(false), "gate shut: the switch is not in the menu");
        assert!(place(true), "gate open: back on the menu");
    }
}

/// The registered toggle with this menu key, if any.
pub fn quick_toggle(key: &str) -> Option<&'static QuickToggle> {
    QUICK_TOGGLES.iter().find(|t| t.key == key)
}

/// Any toggle the panel can draw, trial ones included: the popup lists a
/// trial switch while the gate is closed and greys it out rather than hiding
/// a feature the settings window still shows.
pub fn any_toggle(key: &str) -> Option<&'static QuickToggle> {
    quick_toggle(key).or_else(|| experimental_toggle(key))
}

/// Is this toggle one of the trial ones (`experimental_toggle`'s table)?
pub fn is_trial(key: &str) -> bool {
    experimental_toggle(key).is_some()
}

/// The experimental toggle with this action key, if any.
pub fn experimental_toggle(key: &str) -> Option<&'static QuickToggle> {
    EXPERIMENTAL_TOGGLES.iter().find(|t| t.key == key)
}

/// The whole menu for the current settings. Called on `Enable` and on every
/// `FocusIn`, so the check marks always match the saved config.
pub fn properties(config: &Config) -> Vec<Prop> {
    // Bound outside the match: the synthesized default must outlive the call.
    let fallback;
    let nodes = match &config.menu {
        // An absent or empty design falls back to the shipped menu shape —
        // an upgrade and a bad hand edit both stay familiar.
        Some(nodes) if !nodes.is_empty() => nodes,
        _ => {
            fallback = config.default_menu();
            &fallback
        }
    };
    build_menu(config, nodes, 0)
}

/// Turn one level of menu nodes into properties. Depth 0 is the popup root,
/// depth 1 the inside of a folder; a folder deeper than that is skipped, so
/// a hand-edited nesting can never render an unusable popup.
fn build_menu(config: &Config, nodes: &[MenuNode], depth: usize) -> Vec<Prop> {
    let en = config.language == "en";
    nodes
        .iter()
        .filter_map(|node| {
            Some(match node {
                MenuNode::Toggle { key } => {
                    // "enabled" predates the registry — it is the one toggle
                    // outside QUICK_TOGGLES.
                    if key == KEY_ENABLED {
                        Prop::toggle(
                            KEY_ENABLED,
                            if en {
                                "Vietnamese typing"
                            } else {
                                "Bật tiếng Việt"
                            },
                            config.enabled,
                        )
                    } else {
                        let t = any_toggle(key)?;
                        let mut p = Prop::toggle(
                            t.key,
                            if en { t.label.1 } else { t.label.0 },
                            (t.get)(config),
                        );
                        p.tooltip = if en { t.tooltip.1 } else { t.tooltip.0 }.into();
                        // A trial switch placed in the popup while the gate is
                        // shut is dropped, not greyed: a row that cannot be
                        // clicked is a row the menu should not spend on.
                        if is_trial(t.key) && !config.experimental_features {
                            return None;
                        }
                        p
                    }
                }
                MenuNode::Radios {
                    group,
                    children: keys,
                } => {
                    // The group is an editable folder menu: its children are
                    // the entry keys it shows. A design saved before children
                    // existed (or a hand edit) shows what the group showed
                    // before the tree: every entry, or the menu_modes
                    // selection for display.
                    // Every display mode is always offered; a `menu_modes`
                    // entry naming an unknown mode is skipped by
                    // `radio_items` below.
                    let display_entries: Vec<(&str, &str, &str)> = MODES.to_vec();
                    let (group_key, label, entries, active): (
                        &str,
                        &str,
                        &[(&str, &str, &str)],
                        &str,
                    ) = match group.as_str() {
                        "charset" => (
                            KEY_CHARSET,
                            if en { "Charset" } else { "Bảng mã" },
                            CHARSETS,
                            config.charset.key(),
                        ),
                        "method" => (
                            KEY_METHOD,
                            if en { "Typing method" } else { "Kiểu gõ" },
                            METHODS,
                            config.method.key(),
                        ),
                        "display" => (
                            KEY_DISPLAY,
                            if en {
                                "Display mode"
                            } else {
                                "Chế độ gõ"
                            },
                            &display_entries,
                            config.mode.key(),
                        ),
                        "retone" => (
                            KEY_RETONE,
                            if en {
                                "Fix a typed mark"
                            } else {
                                "Sửa dấu từ đã gõ"
                            },
                            RETONE_ENTRIES,
                            retone_menu_key(config.retone_committed, config.retone_scope),
                        ),
                        "backend" => (
                            KEY_BACKEND,
                            if en {
                                "Key injection"
                            } else {
                                "Cách chèn phím"
                            },
                            BACKEND_ENTRIES,
                            config.preferred_backend.key(),
                        ),
                        _ => return None,
                    };
                    let fallback: Vec<String> = if keys.is_empty() {
                        match group.as_str() {
                            "display" => config.menu_modes.clone(),
                            _ => entries.iter().map(|(k, ..)| k.to_string()).collect(),
                        }
                    } else {
                        keys.clone()
                    };
                    // A saved design or menu_modes list may still carry a
                    // removed mode's spelling (`nonpreedit`, `turbo`): the
                    // migration map resolves it onto the canonical key so the
                    // entry that spelling names shows instead of vanishing,
                    // and a mapping that lands on an already-listed entry
                    // dedups. Unknown keys pass through and are skipped by
                    // radio_items below.
                    let fallback = if group.as_str() == "display" {
                        let mut mapped: Vec<String> = Vec::new();
                        for key in fallback {
                            let key = ModeConfig::from_key(&key)
                                .map(|mode| mode.key().to_string())
                                .unwrap_or(key);
                            if !mapped.contains(&key) {
                                mapped.push(key);
                            }
                        }
                        mapped
                    } else {
                        fallback
                    };
                    // Nothing to show (e.g. display with an empty
                    // menu_modes, or every listed mode hidden): skip rather
                    // than render an empty submenu.
                    let items = radio_items(entries, &fallback, active, group_key, en);
                    if items.is_empty() {
                        return None;
                    }
                    // The two trial groups disappear with the trial switches
                    // while the gate is shut.
                    if (group_key == KEY_RETONE || group_key == KEY_BACKEND)
                        && !config.experimental_features
                    {
                        return None;
                    }
                    Prop::menu(group_key, label, items)
                }
                MenuNode::Action { key } => match key.as_str() {
                    "macro_editor" => Prop::normal(
                        KEY_MACRO_EDITOR,
                        if en {
                            "Open the shorthand table…"
                        } else {
                            "Mở bảng gõ tắt…"
                        },
                    ),
                    "settings" => {
                        let mut p =
                            Prop::normal(KEY_SHORTCUTS, if en { "Settings" } else { "Cài đặt" });
                        p.tooltip = if en {
                            "Open the MăngRS settings window".into()
                        } else {
                            "Mở cửa sổ cấu hình MăngRS".into()
                        };
                        p
                    }
                    "about" => {
                        let mut p = Prop::normal(
                            KEY_ABOUT,
                            format!("MăngRS {}", env!("CARGO_PKG_VERSION")),
                        );
                        p.tooltip = if en {
                            "Open the MăngRS GitHub page".into()
                        } else {
                            "Mở trang GitHub của MăngRS".into()
                        };
                        p
                    }
                    _ => return None,
                },
                MenuNode::Separator => Prop::separator(),
                MenuNode::Folder { label, children } => {
                    if depth > 0 {
                        return None;
                    }
                    // A folder's label is the user's own saved design — the
                    // stored text is never rewritten; only a SHIPPED default
                    // label renders in the config's language. A folder the
                    // user renamed is unknown here and shows its own text.
                    Prop::menu(
                        label,
                        folder_display_label(label, en),
                        build_menu(config, children, depth + 1),
                    )
                }
            })
        })
        .collect()
}

/// One radio item per listed key, in list order; unknown keys are skipped
/// and the check mark follows the group's active value.
fn radio_items(
    entries: &[(&str, &str, &str)],
    keys: &[String],
    active: &str,
    group_key: &str,
    en: bool,
) -> Vec<Prop> {
    keys.iter()
        .filter_map(|key| {
            let (_, vi, en_label) = entries.iter().find(|(k, ..)| k == key)?;
            let label = if en { *en_label } else { *vi };
            Some(Prop::radio(
                &format!("{group_key}:{key}"),
                label,
                key == active,
            ))
        })
        .collect()
}

/// The serialized `IBusLookupTable` both table helpers share. Signature
/// `(sa{sv}uubbiavav)` — type tag, properties, page size, cursor, cursor
/// visible, round, orientation, candidates (IBusText), labels — captured
/// from libibus 1.5.34's own serialization (`IBus.LookupTable` via GI).
fn lookup_table_shape(
    page_size: u32,
    cursor: u32,
    round: bool,
    orientation: i32,
    candidates: &[String],
    labels: &[String],
) -> Variant<Box<dyn RefArg>> {
    Variant(Box::new((
        "IBusLookupTable".to_string(),
        crate::ibus_text::Props::new(),
        page_size,
        cursor,
        true, // cursor visible
        round,
        orientation,
        candidates
            .iter()
            .map(|c| crate::ibus_text::plain_text(c))
            .collect::<Vec<_>>(),
        labels
            .iter()
            .map(|l| crate::ibus_text::plain_text(l))
            .collect::<Vec<_>>(),
    )) as Box<dyn RefArg>)
}

/// The serialized `IBusLookupTable` for the per-app rule picker, ready for
/// a `v` slot. The engine shows it at the caret the way ibus-bamboo's
/// Shift+` menu does: one page of entries the panel lays out as it likes.
/// The labels are blank on purpose: an empty label list makes the panel
/// number the rows 1..n, and this menu is picked with the mouse or the
/// arrows, never with a digit.
pub fn lookup_table_variant(
    page_size: u32,
    cursor: u32,
    candidates: &[String],
    labels: &[String],
) -> Variant<Box<dyn RefArg>> {
    lookup_table_shape(page_size, cursor, true, 2, candidates, labels)
}

/// The labels for the picker: one digit per row, the tune row included — it
/// takes its digit like any other row.
pub fn picker_labels(rows: usize) -> Vec<String> {
    (1..=rows).map(|i| format!("{i}.")).collect()
}

/// The serialized `IBusLookupTable` for the whole suggestion strip: the
/// full candidate list travels at once with the cursor marking the page
/// head, so the panel's page count renders the ◀▶ buttons (mouse paging,
/// ibus intelligent pinyin's shape) and the `-`/`=` keys plus the panel's
/// PageUp/PageDown methods re-emit at the moved cursor. Horizontal with
/// the `1.`-`n.` labels naming the digit that picks each slot; round is
/// false because the server clamps the pager — the buttons hide at the
/// ends instead of wrapping.
pub fn lookup_table_strip(
    page_size: u32,
    cursor: u32,
    candidates: &[String],
) -> Variant<Box<dyn RefArg>> {
    let labels: Vec<String> = (1..=page_size).map(|i| format!("{i}.")).collect();
    // Orientation 0 = horizontal: one row, a digit label beside each entry.
    lookup_table_shape(page_size, cursor, false, 0, candidates, &labels)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::MenuNode;
    use dbus::arg::RefArg;

    /// Collect every (key, label) in the tree, folders included.
    fn flat(props: &[Prop]) -> Vec<(String, String)> {
        props
            .iter()
            .flat_map(|p| {
                let mut out = vec![(p.key.clone(), p.label.clone())];
                out.extend(flat(&p.sub));
                out
            })
            .collect()
    }

    #[test]
    fn properties_follow_the_language() {
        let mut config = Config {
            menu: Some(vec![
                MenuNode::Toggle {
                    key: "enabled".into(),
                },
                MenuNode::Radios {
                    group: "display".into(),
                    children: vec!["preedit".into()],
                },
            ]),
            ..Config::default()
        };
        config.menu = Some(vec![
            MenuNode::Toggle {
                key: "enabled".into(),
            },
            MenuNode::Radios {
                group: "display".into(),
                children: vec!["preedit".into()],
            },
            MenuNode::Folder {
                // A shipped default folder label: rendered in the config's
                // language while the stored design stays untouched.
                label: "Cấu hình nhanh".into(),
                children: vec![],
            },
        ]);
        config.language = "vi".into();
        let vi = flat(&properties(&config));
        assert!(vi.contains(&("enabled".into(), "Bật tiếng Việt".into())));
        assert!(
            vi.contains(&("display:preedit".into(), "Gạch chân".into())),
            "vi radio label: {vi:?}"
        );
        assert!(
            vi.contains(&("Cấu hình nhanh".into(), "Cấu hình nhanh".into())),
            "vi folder keeps its stored label: {vi:?}"
        );
        config.language = "en".into();
        let en = flat(&properties(&config));
        assert!(en.contains(&("enabled".into(), "Vietnamese typing".into())));
        assert!(
            en.contains(&("display:preedit".into(), "Underline".into())),
            "en radio label: {en:?}"
        );
        assert!(
            en.contains(&("Cấu hình nhanh".into(), "Quick settings".into())),
            "en folder renders the translated default: {en:?}"
        );
    }

    #[test]
    fn menu_has_the_expected_shape() {
        let props = properties(&Config::default());
        assert_eq!(props[0].kind, TYPE_NORMAL);
        assert_eq!(
            props[0].label,
            format!("MăngRS {}", env!("CARGO_PKG_VERSION"))
        );
        assert_eq!(props[1].kind, TYPE_SEPARATOR);
        assert_eq!(props[2].key, KEY_ENABLED);
        assert_eq!(props[2].kind, TYPE_TOGGLE);
        assert_eq!(props[3].key, KEY_CHARSET);
        assert_eq!(props[3].sub.len(), CHARSETS.len());
        assert_eq!(props[4].key, KEY_METHOD);
        assert_eq!(props[4].sub.len(), METHODS.len());
        assert_eq!(props[5].key, KEY_DISPLAY);
        // The default selection is the four main modes; the rest are one
        // checkbox away in the GUI.
        assert_eq!(props[5].sub.len(), Config::default().menu_modes.len());
        // The synthesized default folder is keyed by its label now.
        assert_eq!(props[6].key, "Cấu hình nhanh");
        assert_eq!(props[6].sub.len(), 4);
        assert_eq!(props[7].key, KEY_SHORTCUTS);
        assert_eq!(props[7].kind, TYPE_NORMAL);
    }

    #[test]
    fn display_group_offers_every_mode() {
        // No visibility filter anymore: the display group shows all five
        // modes whatever the saved design names.
        let config = Config {
            menu_modes: vec!["preedit".into(), "off".into()],
            ..Config::default()
        };
        let props = properties(&config);
        let display = props
            .iter()
            .find(|p| p.key == KEY_DISPLAY)
            .expect("display group");
        assert_eq!(
            display
                .sub
                .iter()
                .map(|p| p.key.as_str())
                .collect::<Vec<_>>(),
            vec!["display:preedit", "display:off"]
        );
        // A design naming a mode key this build does not know still renders
        // nothing rather than an empty group.
        let config = Config {
            menu_modes: vec!["nonsense".into()],
            ..Config::default()
        };
        assert!(
            !properties(&config).iter().any(|p| p.key == KEY_DISPLAY),
            "an empty display group is skipped"
        );
    }

    #[test]
    fn menu_tree_drives_the_popup() {
        let config = Config {
            menu: Some(vec![
                MenuNode::Toggle {
                    key: "enabled".into(),
                },
                MenuNode::Folder {
                    label: "Cá nhân".into(),
                    children: vec![
                        MenuNode::Toggle {
                            key: "em_dash".into(),
                        },
                        MenuNode::Toggle {
                            key: "not_a_toggle".into(),
                        },
                        MenuNode::Folder {
                            label: "Lồng".into(),
                            children: vec![],
                        },
                        MenuNode::Action {
                            key: "settings".into(),
                        },
                    ],
                },
                // Legacy shape (no children): the method group falls back to
                // showing every entry.
                MenuNode::Radios {
                    group: "method".into(),
                    children: Vec::new(),
                },
                MenuNode::Radios {
                    group: "not_a_group".into(),
                    children: Vec::new(),
                },
                // A trimmed display group: only the listed entries, and an
                // entry key that names no mode vanishes.
                MenuNode::Radios {
                    group: "display".into(),
                    children: vec!["preedit".into(), "not_a_mode".into()],
                },
            ]),
            ..Config::default()
        };
        let props = properties(&config);
        // Unknown toggles and radio groups vanish; a folder inside a folder
        // (one level max) is skipped; the rest renders in list order.
        assert_eq!(props.len(), 4);
        assert_eq!(props[0].key, KEY_ENABLED);
        assert_eq!(props[1].kind, TYPE_MENU);
        assert_eq!(
            props[1]
                .sub
                .iter()
                .map(|p| p.key.as_str())
                .collect::<Vec<_>>(),
            vec!["em_dash", KEY_SHORTCUTS],
            "unknown toggle and nested folder skipped"
        );
        assert_eq!(props[2].key, KEY_METHOD);
        assert_eq!(props[2].sub.len(), METHODS.len());
        assert_eq!(props[3].key, KEY_DISPLAY);
        assert_eq!(props[3].sub.len(), 1);
        assert_eq!(props[3].sub[0].key, "display:preedit");
    }

    #[test]
    fn empty_menu_design_falls_back_to_the_default() {
        let config = Config {
            menu: Some(Vec::new()),
            ..Config::default()
        };
        let props = properties(&config);
        assert_eq!(props.len(), properties(&Config::default()).len());
    }

    #[test]
    fn checked_states_follow_the_config() {
        let config = Config {
            charset: crate::config::CharsetConfig::Vni,
            method: crate::config::MethodConfig::Viqr,
            mode: crate::config::ModeConfig::Preedit,
            auto_correct: false,
            ..Config::default()
        };
        let props = properties(&config);
        fn checked(p: &[Prop]) -> Vec<&str> {
            p.iter()
                .filter(|c| c.state == STATE_CHECKED)
                .map(|c| c.key.as_str())
                .collect()
        }
        assert_eq!(checked(&props[3].sub), vec!["charset:vni"]);
        assert_eq!(checked(&props[4].sub), vec!["method:viqr"]);
        assert_eq!(checked(&props[5].sub), vec!["display:preedit"]);
        assert_eq!(props[2].state, STATE_CHECKED);
        // Quick group: macros and abbreviations on (defaults).
        assert_eq!(checked(&props[6].sub), vec!["macro", "abbreviations"]);
    }

    #[test]
    fn quick_menu_is_user_defined() {
        let config = Config {
            quick_menu: vec![
                "bypass_url".into(),
                "macro".into(),
                "not_a_toggle".into(),
                "em_dash".into(),
            ],
            bypass_url: false,
            em_dash: true,
            ..Config::default()
        };
        let props = properties(&config);
        let quick = &props[6];
        // Unknown keys vanish; the listed order is the menu order; the fixed
        // editor action stays first.
        assert_eq!(
            quick.sub.iter().map(|p| p.key.as_str()).collect::<Vec<_>>(),
            vec!["macro_editor", "bypass_url", "macro", "em_dash"]
        );
        // Check marks come from the config through the registry.
        let on: Vec<&str> = quick
            .sub
            .iter()
            .filter(|p| p.state == STATE_CHECKED)
            .map(|p| p.key.as_str())
            .collect();
        assert_eq!(on, vec!["macro", "em_dash"]);
    }

    /// The registry is the only definition of a quick toggle, so a
    /// copy-paste slip there shows up for the user as one switch that edits
    /// another setting. Every entry must move its own field and leave the
    /// rest alone.
    #[test]
    fn every_quick_toggle_edits_only_its_own_setting() {
        let mut seen = std::collections::HashSet::new();
        for t in QUICK_TOGGLES {
            assert!(seen.insert(t.key), "duplicate quick toggle key {}", t.key);
            assert!(!t.key.is_empty(), "a quick toggle has no key");
            assert!(
                !t.label.0.is_empty() && !t.label.1.is_empty(),
                "{} has no label in both languages",
                t.key
            );
            assert!(
                !t.tooltip.0.is_empty() && !t.tooltip.1.is_empty(),
                "{} has no tooltip in both languages",
                t.key
            );
        }
        let base = Config::default();
        for t in QUICK_TOGGLES {
            let mut on = base.clone();
            (t.set)(&mut on, true);
            assert!((t.get)(&on), "{} does not turn on", t.key);
            let mut off = base.clone();
            (t.set)(&mut off, false);
            assert!(!(t.get)(&off), "{} does not turn off", t.key);
            for other in QUICK_TOGGLES.iter().filter(|o| o.key != t.key) {
                assert_eq!(
                    (other.get)(&on),
                    (other.get)(&base),
                    "turning on {} also flips {}",
                    t.key,
                    other.key
                );
            }
        }
    }

    /// A key ticked in the panel must reach the popup: the menu builder skips
    /// unknown keys, so a typo here would drop the toggle without a word.
    #[test]
    fn every_quick_toggle_key_is_known_to_the_menu() {
        for t in QUICK_TOGGLES {
            assert!(
                quick_toggle(t.key).is_some(),
                "{} is not in the registry",
                t.key
            );
            let config = Config {
                quick_menu: vec![t.key.to_string()],
                ..Config::default()
            };
            let props = properties(&config);
            let quick = props
                .iter()
                .find(|p| p.key == "quick")
                .or_else(|| props.get(6))
                .expect("the quick menu prop");
            assert!(
                quick.sub.iter().any(|p| p.key == t.key),
                "{} never reaches the popup",
                t.key
            );
        }
    }

    #[test]
    fn empty_quick_menu_leaves_only_the_fixed_action() {
        let config = Config {
            quick_menu: Vec::new(),
            ..Config::default()
        };
        let props = properties(&config);
        let quick = &props[6];
        assert_eq!(quick.sub.len(), 1);
        assert_eq!(quick.sub[0].key, KEY_MACRO_EDITOR);
    }

    #[test]
    fn display_group_is_user_defined() {
        let config = Config {
            menu_modes: vec![
                "off".into(),
                "flow".into(),
                "not_a_mode".into(),
                "preedit".into(),
            ],
            ..Config::default()
        };
        let props = properties(&config);
        let display = &props[5];
        // Unknown keys vanish; the listed order is the menu order — a mode
        // outside the default selection shows up once it is listed.
        assert_eq!(
            display
                .sub
                .iter()
                .map(|p| p.key.as_str())
                .collect::<Vec<_>>(),
            vec!["display:off", "display:flow", "display:preedit"]
        );
        // The check mark follows the active mode even when it is not listed.
        let config = Config {
            mode: crate::config::ModeConfig::Flow,
            menu_modes: vec!["preedit".into(), "off".into()],
            ..Config::default()
        };
        let props = properties(&config);
        assert!(
            props[5].sub.iter().all(|p| p.state == STATE_UNCHECKED),
            "the active mode absent from the list marks nothing"
        );
    }

    #[test]
    fn display_submenu_walks_the_five_modes() {
        // The full panel list: every canonical key in order, one radio each —
        // the GUI dropdown, the cycle hotkey and the rule picker walk the
        // same five.
        let config = Config {
            menu_modes: crate::config::ModeConfig::ALL
                .iter()
                .map(|m| m.key().to_string())
                .collect(),
            ..Config::default()
        };
        let props = properties(&config);
        let display = &props[5];
        assert_eq!(
            display
                .sub
                .iter()
                .map(|p| p.key.as_str())
                .collect::<Vec<_>>(),
            vec![
                "display:preedit",
                "display:surrounding",
                "display:flow",
                "display:forwardbackspace",
                "display:off",
            ]
        );
    }

    #[test]
    fn menu_modes_map_removed_spellings_onto_the_five() {
        // An old panel menu listing a removed spelling (`nonpreedit`,
        // `turbo`) gets the entry that spelling now names — the migration
        // map resolves it through from_key — instead of a dropped entry.
        let config = Config {
            menu_modes: vec!["preedit".into(), "nonpreedit".into(), "turbo".into()],
            ..Config::default()
        };
        let props = properties(&config);
        let display = &props[5];
        assert_eq!(
            display
                .sub
                .iter()
                .map(|p| p.key.as_str())
                .collect::<Vec<_>>(),
            vec!["display:preedit", "display:surrounding", "display:flow"],
            "the mapped spelling shows its mode's entry, not a dropped one"
        );
        // The check mark follows the mapped entry too: a file whose mode is
        // a removed spelling checks the radio that spelling maps onto.
        let config = Config {
            mode: crate::config::ModeConfig::Flow,
            menu_modes: vec!["preedit".into(), "turbo".into()],
            ..Config::default()
        };
        let props = properties(&config);
        let checked: Vec<&str> = props[5]
            .sub
            .iter()
            .filter(|p| p.state == STATE_CHECKED)
            .map(|p| p.key.as_str())
            .collect();
        assert_eq!(checked, vec!["display:flow"]);
    }

    #[test]
    fn strip_table_is_horizontal_with_digit_labels() {
        // The suggestion strip's table: the full list at the paged cursor,
        // horizontal, one digit label per slot so the picking key is visible
        // on the entry; round=false so the panel hides the pager at the ends.
        let table = lookup_table_strip(5, 5, &["một".into(), "hai".into()]);
        assert_eq!(table.0.signature().to_string(), "(sa{sv}uubbiavav)");
        let parts = table
            .0
            .as_any()
            .downcast_ref::<(
                String,
                crate::ibus_text::Props,
                u32,
                u32,
                bool,
                bool,
                i32,
                Vec<Variant<Box<dyn RefArg>>>,
                Vec<Variant<Box<dyn RefArg>>>,
            )>()
            .expect("IBusLookupTable fields");
        assert_eq!(
            (parts.2, parts.3, parts.4, parts.5, parts.6),
            (5, 5, true, false, 0)
        );
        let text = |list: &Vec<Variant<Box<dyn RefArg>>>| -> Vec<String> {
            list.iter()
                .map(|v| crate::ibus_text::text_from_variant(v).expect("IBusText"))
                .collect()
        };
        assert_eq!(text(&parts.7), vec!["một".to_string(), "hai".to_string()]);
        assert_eq!(text(&parts.8), ["1.", "2.", "3.", "4.", "5."]);
    }

    #[test]
    fn the_picker_labels_number_every_row() {
        assert_eq!(picker_labels(6), ["1.", "2.", "3.", "4.", "5.", "6."]);
        let labels = picker_labels(2);
        let table = lookup_table_variant(9, 0, &["a".into(), "b".into()], &labels);
        let parts = table
            .0
            .as_any()
            .downcast_ref::<(
                String,
                crate::ibus_text::Props,
                u32,
                u32,
                bool,
                bool,
                i32,
                Vec<Variant<Box<dyn RefArg>>>,
                Vec<Variant<Box<dyn RefArg>>>,
            )>()
            .expect("IBusLookupTable fields");
        let sent: Vec<String> = parts
            .8
            .iter()
            .map(|v| crate::ibus_text::text_from_variant(v).expect("IBusText"))
            .collect();
        assert_eq!(sent, labels);
    }

    #[test]
    fn the_component_and_icon_carry_the_package_name_only() {
        // The installed names lost their `ibus-` prefix: a leftover
        // `ibus-mangrs.xml` next to the new `mangrs.xml` would register the
        // engine twice, and a leftover PNG would keep the old icon in menus.
        // Pin the places that must agree — component file name, the XML icon,
        // the desktop icon, the settings window's theme name, and both scripts.
        let xml = std::fs::read_to_string("data/system/mangrs.xml").expect("component XML");
        assert!(xml.contains("<icon>mangrs</icon>"), "{xml}");
        assert!(!xml.contains("<icon>ibus-mangrs</icon>"), "{xml}");
        let desktop = std::fs::read_to_string("data/system/org.freedesktop.IBus.mangrs.desktop")
            .expect("desktop entry");
        assert!(desktop.contains("Icon=mangrs\n"), "{desktop}");
        let content = std::fs::read_to_string("src/gui/content.rs").expect("content.rs");
        assert!(
            content.contains(r#"set_icon_name(Some("mangrs"))"#),
            "the settings window still asks for the old icon"
        );
        let install = std::fs::read_to_string("scripts/install.sh").expect("install.sh");
        assert!(install.contains("$COMPONENT_DIR/mangrs.xml"));
        assert!(install.contains("apps/mangrs.png"));
        assert!(
            install.contains(r#"rm -f "$COMPONENT_DIR/ibus-mangrs.xml""#),
            "install.sh must sweep the old component name"
        );
        let uninstall = std::fs::read_to_string("scripts/uninstall.sh").expect("uninstall.sh");
        assert!(uninstall.contains("/component/mangrs.xml"));
        assert!(uninstall.contains("/component/ibus-mangrs.xml"));
        assert!(uninstall.contains("apps/mangrs.png"));
        assert!(uninstall.contains("apps/ibus-mangrs.png"));
    }

    #[test]
    fn serialized_types_match_ibus() {
        let props = properties(&Config::default());
        assert_eq!(
            props[0].variant().0.signature().to_string(),
            "(sa{sv}suvsvbbuvv)"
        );
        assert_eq!(
            prop_list_variant(&props).0.signature().to_string(),
            "(sa{sv}av)"
        );
    }
}

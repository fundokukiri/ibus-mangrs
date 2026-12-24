// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Hotkey parsing, matching and the shortcut registry.

use super::*;

#[test]
fn parse_hotkey_accepts_modifier_combinations() {
    let (mods, key) = parse_hotkey("Control+Alt+v").expect("hotkey");
    assert_eq!(key, 0x76); // 'v'
    assert_eq!(mods, keymap::CONTROL_MASK | keymap::MOD1_MASK);

    let (mods, key) = parse_hotkey("Ctrl+Shift+space").expect("hotkey");
    assert_eq!(key, 0x20);
    assert_eq!(mods, keymap::CONTROL_MASK | keymap::SHIFT_MASK);

    let (mods, key) = parse_hotkey("Super+F5").expect("hotkey");
    assert_eq!(key, 0xffbe + 4);
    assert_eq!(mods, keymap::MOD4_MASK);
}

#[test]
fn hotkey_registry_maps_the_new_custom_actions() {
    let config = Config {
        custom_hotkeys: vec![
            crate::config::CustomHotkey {
                spec: "Control+Alt+c".into(),
                action: "charset".into(),
            },
            crate::config::CustomHotkey {
                spec: "Control+Alt+t".into(),
                action: "method".into(),
            },
            crate::config::CustomHotkey {
                spec: "Control+Alt+m".into(),
                action: "macro".into(),
            },
            crate::config::CustomHotkey {
                spec: "Control+Alt+g".into(),
                action: "macro_editor".into(),
            },
            crate::config::CustomHotkey {
                spec: "Control+Alt+s".into(),
                action: "settings".into(),
            },
            crate::config::CustomHotkey {
                spec: "Control+Alt+a".into(),
                action: "about".into(),
            },
            // Unknown actions register nothing.
            crate::config::CustomHotkey {
                spec: "Control+Alt+q".into(),
                action: "nonsense".into(),
            },
        ],
        ..Config::default()
    };
    let registry = hotkey_registry(&config);
    assert!(registry
        .iter()
        .any(|(_, _, a)| matches!(a, HotkeyAction::CycleCharset)));
    assert!(registry
        .iter()
        .any(|(_, _, a)| matches!(a, HotkeyAction::CycleMethod)));
    assert!(registry
        .iter()
        .any(|(_, _, a)| matches!(a, HotkeyAction::QuickToggle("macro"))));
    assert!(registry
        .iter()
        .any(|(_, _, a)| matches!(a, HotkeyAction::OpenSettings("macros"))));
    assert!(registry
        .iter()
        .any(|(_, _, a)| matches!(a, HotkeyAction::OpenSettings("general"))));
    assert!(registry
        .iter()
        .any(|(_, _, a)| matches!(a, HotkeyAction::OpenSettings("about"))));
    // Six custom entries, the unknown one skipped.
    assert_eq!(
        registry
            .iter()
            .filter(|(_, _, a)| !matches!(
                a,
                HotkeyAction::ToggleEnabled
                    | HotkeyAction::CycleMode
                    | HotkeyAction::AppRulePicker
                    | HotkeyAction::OpenEmoji
            ))
            .count(),
        6
    );
}

#[test]
fn shift_punctuation_hotkeys_pass_the_key_through() {
    use crate::keymap::{CONTROL_MASK, MOD1_MASK, SHIFT_MASK};
    // The SECOND tap of "Shift+~" types ~ instead of re-firing.
    assert!(hotkey_passes_key(SHIFT_MASK, 0x7e));
    assert!(hotkey_passes_key(SHIFT_MASK, 0x2c));
    // Control and Alt block the character: regular combos consume.
    assert!(!hotkey_passes_key(CONTROL_MASK, 0x7e));
    assert!(!hotkey_passes_key(CONTROL_MASK | MOD1_MASK, 0x76));
    // Modifier-only combos have no key at all.
    assert!(!hotkey_passes_key(SHIFT_MASK | CONTROL_MASK, 0));
}

#[test]
fn cycle_next_wraps_around_the_list() {
    let list = &[("a", "A", "a'"), ("b", "B", "b'"), ("c", "C", "c'")];
    assert_eq!(cycle_next(list, "a"), Some("b"));
    assert_eq!(cycle_next(list, "c"), Some("a"));
    assert_eq!(cycle_next(list, "z"), None);
}

#[test]
fn mode_cycle_follows_the_five_in_order_and_wraps() {
    use super::hotkey::next_mode;
    let list = crate::config::ModeConfig::ALL;
    assert_eq!(
        next_mode(&list, ModeConfig::Preedit),
        ModeConfig::Surrounding
    );
    assert_eq!(
        next_mode(&list, ModeConfig::Off),
        ModeConfig::Preedit,
        "wraps to the first"
    );
}

#[test]
fn parse_hotkey_rejects_dangerous_or_bad_specs() {
    // A bare letter would swallow normal typing.
    assert_eq!(parse_hotkey("v"), None);
    // Shift-only too: capitals go through Shift.
    assert_eq!(parse_hotkey("Shift+v"), None);
    assert_eq!(parse_hotkey(""), None);
    assert_eq!(parse_hotkey("NotAModifier+q"), None);
    // A lone modifier would eat every press of that key.
    assert_eq!(parse_hotkey("Control"), None);
    assert_eq!(parse_hotkey("Shift"), None);
}

#[test]
fn parse_hotkey_accepts_modifier_only_combos() {
    use crate::keymap::{CONTROL_MASK, MOD1_MASK, SHIFT_MASK};
    let (mods, key) = parse_hotkey("Control+Shift").expect("hotkey");
    assert_eq!(mods, CONTROL_MASK | SHIFT_MASK);
    assert_eq!(
        key, 0,
        "no regular key: matching goes by the pressed modifier"
    );
    let (mods, key) = parse_hotkey("Control+Alt").expect("hotkey");
    assert_eq!(mods, CONTROL_MASK | MOD1_MASK);
    assert_eq!(key, 0);
}

#[test]
fn hotkey_matches_modifier_only_combos() {
    use crate::keymap::{CONTROL_MASK, MOD1_MASK, MOD4_MASK, SHIFT_MASK};
    // "Control+Shift": completed by pressing either Shift while Control
    // is held or Control while Shift is held — either side, either order.
    let (mods, key) = (CONTROL_MASK | SHIFT_MASK, 0);
    assert!(hotkey_matches(mods, key, 0xffe2, CONTROL_MASK)); // right Shift
    assert!(hotkey_matches(mods, key, 0xffe3, SHIFT_MASK)); // left Control
                                                            // The first modifier alone does not trigger.
    assert!(!hotkey_matches(mods, key, 0xffe1, 0));
    // A non-modifier key never matches a modifier-only combo.
    assert!(!hotkey_matches(mods, key, 0x76, CONTROL_MASK));
    // Regular combos keep matching by keyval + held modifiers.
    let (mods, key) = (CONTROL_MASK | MOD1_MASK | MOD4_MASK, 0x76);
    assert!(hotkey_matches(mods, key, 0x76, mods));
    assert!(!hotkey_matches(mods, key, 0x76, CONTROL_MASK));
}

#[test]
fn hotkey_matches_letters_case_insensitively() {
    use crate::keymap::{CONTROL_MASK, SHIFT_MASK};
    // "Shift+Control+Z": with Shift held the event carries the
    // uppercase keysym 0x5a while the config stores 'z'.
    let (mods, key) = (CONTROL_MASK | SHIFT_MASK, 0x7a);
    assert!(hotkey_matches(mods, key, 0x5a, mods));
    assert!(hotkey_matches(mods, key, 0x7a, mods));
    assert!(!hotkey_matches(mods, key, 0x78, mods));
}

#[test]
fn parse_hotkey_accepts_the_owner_requested_combos() {
    // Modifier-only combos used to die on a trailing '+' in the recorded
    // spec; punctuation keys died on their GDK names ("asciitilde"); the
    // Shift-only gate and the two-character F-key check rejected the rest.
    assert!(super::parse_hotkey("Control+Shift").is_some());
    assert!(super::parse_hotkey("Control+Alt").is_some());
    assert!(super::parse_hotkey("Control+Shift+Alt").is_some());
    assert!(super::parse_hotkey("Shift+~").is_some());
    assert!(super::parse_hotkey("Control+~").is_some());
    // A bare key and Shift+letter still eat normal typing.
    assert_eq!(super::parse_hotkey("~"), None);
    assert_eq!(super::parse_hotkey("Shift+a"), None);
    // f10..f12 used to fail the two-character length check (with a
    // modifier: a bare key is still rejected by design).
    assert!(super::parse_hotkey("Control+f1").is_some());
    assert!(super::parse_hotkey("Control+F10").is_some());
    assert!(super::parse_hotkey("Control+f12").is_some());
}

#[test]
fn registry_includes_custom_shortcuts() {
    let config = Config {
        // The two shipped shortcuts would land in this registry too.
        app_rule_hotkey: String::new(),
        emoji_hotkey: String::new(),
        custom_hotkeys: vec![
            crate::config::CustomHotkey {
                spec: "Control+Shift".into(),
                action: "mode".into(),
            },
            // A spec the parser cannot read and an action key it does not
            // know: both register nothing.
            crate::config::CustomHotkey {
                spec: "nonsense".into(),
                action: "emoji".into(),
            },
            crate::config::CustomHotkey {
                spec: "Control+Alt+j".into(),
                action: "volume".into(),
            },
            crate::config::CustomHotkey {
                spec: "Control+Alt+k".into(),
                action: "rule".into(),
            },
        ],
        ..Config::default()
    };
    let reg = hotkey_registry(&config);
    assert_eq!(reg.len(), 2, "bad spec and unknown action are skipped");
    assert_eq!(reg[0].2, HotkeyAction::CycleMode);
    assert_eq!(reg[1].2, HotkeyAction::AppRulePicker);
}

/// An experimental switch is a shortcut only while the gate is open: with
/// the gate closed the feature is off anyway, so the key must not consume a
/// press.
#[test]
fn experimental_shortcuts_need_the_gate() {
    let custom = vec![crate::config::CustomHotkey {
        spec: "Control+Alt+g".into(),
        action: "echo_stale_enabled".into(),
    }];
    let open = Config {
        experimental_features: true,
        custom_hotkeys: custom.clone(),
        ..Config::default()
    };
    assert_eq!(
        hotkey_registry(&open).last().map(|(.., action)| *action),
        Some(HotkeyAction::QuickToggle("echo_stale_enabled"))
    );
    let closed = Config {
        experimental_features: false,
        custom_hotkeys: custom,
        ..Config::default()
    };
    assert!(
        !hotkey_registry(&closed)
            .iter()
            .any(|(.., action)| *action == HotkeyAction::QuickToggle("echo_stale_enabled")),
        "the gate is closed, the shortcut must not register"
    );
}

#[test]
fn app_tuning_hotkey_registers_between_the_rule_picker_and_emoji() {
    let config = Config {
        enabled_hotkey: String::new(),
        cycle_mode_hotkey: String::new(),
        app_rule_hotkey: "Control+Alt+p".into(),
        app_tuning_hotkey: "Control+Alt+n".into(),
        emoji_hotkey: "Control+Alt+e".into(),
        ..Config::default()
    };
    let registry = hotkey_registry(&config);
    assert_eq!(registry.len(), 3);
    assert_eq!(registry[0].2, HotkeyAction::AppRulePicker);
    assert_eq!(registry[1].2, HotkeyAction::AppTuning);
    assert_eq!(registry[1].1, 0x6e);
    assert_eq!(registry[2].2, HotkeyAction::OpenEmoji);
    assert!(
        hotkey_registry(&Config::default())
            .iter()
            .all(|(_, _, action)| *action != HotkeyAction::AppTuning),
        "the new shortcut ships unassigned"
    );
}

#[test]
fn registry_uses_the_newest_file() {
    // Several registry files (display change, a stale one) must not send
    // the engine to a dead socket: the daemon rewrites its file on start.
    // Checked in both directions so directory order cannot make it pass.
    let dir = std::env::temp_dir().join(format!(
        "ibus-mangrs-registry-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let a = dir.join("a");
    let b = dir.join("b");
    std::fs::write(&a, "IBUS_ADDRESS=unix:path=a\n").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(&b, "IBUS_ADDRESS=unix:path=b\n").unwrap();
    // Newest, but it carries no address: must be skipped.
    std::fs::write(dir.join("junk"), "no address here\n").unwrap();
    assert_eq!(address_from_dir(&dir).as_deref(), Some("unix:path=b"));
    std::thread::sleep(std::time::Duration::from_millis(20));
    // Rewriting a makes it the newest, the other way round.
    std::fs::write(&a, "IBUS_ADDRESS=unix:path=a\n").unwrap();
    assert_eq!(address_from_dir(&dir).as_deref(), Some("unix:path=a"));
    let _ = std::fs::remove_dir_all(&dir);
}

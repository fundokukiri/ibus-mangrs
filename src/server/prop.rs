// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! The panel property menu: registration, PropertyActivate handling and
//! the settings/repository openers the menu actions spawn.

use super::*;

/// Send the full property list to ibus-daemon. `RegisterProperties` is a
/// signal `(v)`, not a method: the daemon's engine proxy relays it to the
/// panel (GNOME Shell's input-source popup).
pub(super) fn register_properties(config: &Config, out: &mut Vec<Message>) {
    let props = ibus_prop::properties(config);
    out.push(signal("RegisterProperties").append1(ibus_prop::prop_list_variant(&props)));
}

/// Handle a panel click. The daemon sends `PropertyActivate(s name, u state)`.
///
/// GNOME Shell sends one call per item of a clicked radio group: the picked
/// item with state CHECKED and every sibling with state UNCHECKED (in menu
/// order, `keyboard.js::_buildPropSubMenu`). The UNCHECKED calls must be
/// ignored — honoring them makes the last sibling of the group always win
/// (`VIQR` for the method menu, `preedit` for the display menu).
pub(super) fn activate_property(
    engine: &mut Engine,
    injection: &Injection,
    name: &str,
    state: u32,
    out: &mut Vec<Message>,
) {
    if name == ibus_prop::KEY_ABOUT {
        open_repo_page();
        return;
    }
    if name == ibus_prop::KEY_SHORTCUTS {
        // The panel item is labeled "Cài đặt": open the window on the
        // everyday page, not on a tab (it used to open the hotkeys page,
        // which read as "settings always starts on Phím tắt").
        open_settings("general");
        return;
    }

    // Radio items arrive as `group:value`; only the CHECKED call counts.
    if let Some((group, value)) = name.split_once(':') {
        if state != ibus_prop::STATE_CHECKED {
            return;
        }
        let mut config = Config::load();
        match group {
            "charset" => match CharsetConfig::from_key(value) {
                Some(c) => config.charset = c,
                None => return,
            },
            "method" => match MethodConfig::from_key(value) {
                Some(m) => config.method = m,
                None => return,
            },
            "display" => match ModeConfig::from_key(value) {
                Some(m) => config.mode = m,
                _ => return,
            },
            // Trial groups: the gate has the last word, so a design saved
            // while trials were on stays inert while they are off.
            "retone" if config.experimental_features => {
                match ibus_prop::retone_from_menu_key(value) {
                    Some((mode, scope)) => {
                        config.retone_committed = mode;
                        config.retone_scope = scope;
                    }
                    None => return,
                }
            }
            "backend" if config.experimental_features => {
                match crate::config::PreferredBackendConfig::from_key(value) {
                    Some(backend) => config.preferred_backend = backend,
                    None => return,
                }
            }
            _ => return,
        }
        // Do not move the check mark if the setting could not be persisted.
        if config.save().is_err() {
            return;
        }
        let actions = engine.apply_config(&config);
        engine.set_enabled(config.enabled);
        emit(engine, injection, &actions, out);
        // Radios need their whole group resent so the old one loses the check.
        update_group(&ibus_prop::properties(&config), group, out);
        return;
    }

    // Toggles carry their new state directly. The popup shows the user's
    // `quick_menu` selection, so every registered toggle must work here —
    // the registry is the single source of both (see `ibus_prop::QUICK_TOGGLES`).
    let checked = state == ibus_prop::STATE_CHECKED;
    let mut config = Config::load();
    match name {
        ibus_prop::KEY_ENABLED => config.enabled = checked,
        ibus_prop::KEY_MACRO_EDITOR => {
            open_settings("macros");
            return;
        }
        _ => match ibus_prop::quick_toggle(name) {
            Some(t) => (t.set)(&mut config, checked),
            None => return,
        },
    }
    if config.save().is_err() {
        return;
    }
    let actions = engine.apply_config(&config);
    engine.set_enabled(config.enabled);
    emit(engine, injection, &actions, out);
    update_group(&ibus_prop::properties(&config), name, out);
}

fn update_group(props: &[Prop], group: &str, out: &mut Vec<Message>) {
    for prop in props {
        if prop.key == group {
            if prop.sub.is_empty() {
                push_update(prop, out);
            } else {
                for child in &prop.sub {
                    push_update(child, out);
                }
            }
        }
        update_group(&prop.sub, group, out);
    }
}

/// Live panel refresh for a config change made outside the menu (the
/// hotkey path): `UpdateProperty` for every item of one group, the exact
/// shape a panel click produces. The click path refreshes GNOME's menu
/// this way; a mid-session full `RegisterProperties` does not — the
/// hotkey used to re-register and the menu kept its stale check mark
/// until the engine was re-focused.
pub(super) fn update_property_group(config: &Config, group: &str, out: &mut Vec<Message>) {
    update_group(&ibus_prop::properties(config), group, out);
}

/// Live panel refresh for a config change made outside both the panel and
/// the hotkeys (the settings GUI's save funnel): `UpdateProperty` for every
/// item of the new menu — the only shape GNOME applies mid-session (a full
/// `RegisterProperties` re-register does not refresh the displayed menu,
/// see the note above). Config changes arrive throttled (the reload gate),
/// so the bulk never runs per keystroke.
pub(super) fn update_all_properties(
    config: &Config,
    last: &mut Vec<ibus_prop::Prop>,
    out: &mut Vec<Message>,
) {
    // Every settings write reaches this path, and each signal makes the panel
    // walk its items: pushing all 38 of them for a knob the menu does not show
    // is what made the panel feel sticky between keystrokes.
    let props = ibus_prop::properties(config);
    for prop in &props {
        push_changed(prop, last, out);
    }
    *last = props;
}

fn push_changed(prop: &ibus_prop::Prop, last: &[ibus_prop::Prop], out: &mut Vec<Message>) {
    let before = last.iter().find(|p| p.key == prop.key);
    if before.is_some_and(|b| b == prop) {
        return;
    }
    push_update(prop, out);
    let children = before.map_or(&[][..], |b| b.sub.as_slice());
    for child in &prop.sub {
        push_changed(child, children, out);
    }
}

fn push_update(prop: &Prop, out: &mut Vec<Message>) {
    out.push(signal("UpdateProperty").append1(prop.variant()));
}

/// The "Phím tắt" item opens the GTK4 settings window, same as `-gui`.
pub(super) fn open_settings(page: &str) {
    let Some(exe) = std::env::current_exe().ok() else {
        return;
    };
    let page = format!("--page={page}");
    spawn_detached(&exe, &["-gui", &page]);
}

/// Spawn one of this binary's GUI front-ends detached from the engine. The
/// window must survive `ibus restart`: ibus-daemon runs as the systemd user
/// unit org.freedesktop.IBus.session.GNOME.service and the restart tears
/// that whole cgroup down (KillMode=control-group), so the child starts as a
/// transient user service in its own cgroup. Plain spawn for sessions
/// without a systemd user manager; its own process group is all that can be
/// done there.
pub(super) fn spawn_detached(exe: &std::path::Path, args: &[&str]) {
    use std::os::unix::process::CommandExt;
    let spawned = std::process::Command::new("systemd-run")
        .args(["--user", "--quiet"])
        .arg(exe)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
    if spawned.is_err() {
        let _ = std::process::Command::new(exe)
            .args(args)
            .process_group(0)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
    }
}

/// Open the project's GitHub repository in the default browser (the
/// "MăngRS <version>" entry at the top of the menu).
fn open_repo_page() {
    let _ = std::process::Command::new("xdg-open")
        .arg(ibus_prop::HOMEPAGE)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

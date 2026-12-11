// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! What this machine is: distribution, kernel, desktop and the IBus daemon's
//! version. The debug page lists them and the copied report carries them, so an
//! issue arrives with the environment it happened in instead of a round trip
//! asking for it.

use std::process::Command;

/// The answers, empty when they could not be read. The session type lives here
/// too, so the check list stays a pure function of its input instead of reading
/// the environment itself.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub(super) struct Machine {
    pub os: String,
    pub kernel: String,
    pub desktop: String,
    pub ibus: String,
    pub session: String,
}

/// Reads files, the environment and asks two programs: call it off the UI
/// thread, the same way the other diagnostics that need another process are.
pub(super) fn collect() -> Machine {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    Machine {
        os: std::fs::read_to_string("/etc/os-release")
            .ok()
            .as_deref()
            .and_then(os_from_release)
            .unwrap_or_else(|| "?".to_string()),
        kernel: std::fs::read_to_string("/proc/sys/kernel/osrelease")
            .map(|s| s.trim().to_string())
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "?".to_string()),
        desktop: desktop_label(&desktop, desktop_version(&desktop)),
        ibus: command_version(&["ibus", "version"])
            .map(|text| version_from_ibus(&text).unwrap_or(text))
            .unwrap_or_else(|| "?".to_string()),
        session: std::env::var("XDG_SESSION_TYPE").unwrap_or_default(),
    }
}

/// "Fedora Linux 41" from `/etc/os-release`: the pretty name when the
/// distribution ships one, otherwise the name and the version together.
fn os_from_release(text: &str) -> Option<String> {
    let value = |key: &str| {
        text.lines()
            .find_map(|line| line.strip_prefix(&format!("{key}=")))
            .map(|v| v.trim().trim_matches('"').to_string())
            .filter(|v| !v.is_empty())
    };
    if let Some(pretty) = value("PRETTY_NAME") {
        return Some(pretty);
    }
    match (value("NAME"), value("VERSION_ID")) {
        (Some(name), Some(version)) => Some(format!("{name} {version}")),
        (Some(name), None) => Some(name),
        _ => None,
    }
}

/// "GNOME 47.1", or "GNOME" when the desktop does not print a version. The
/// session type has its own row: repeating it here made two rows say "wayland".
fn desktop_label(current: &str, version: Option<String>) -> String {
    let name = current.split(':').next().unwrap_or("").trim().to_string();
    if name.is_empty() {
        return "?".to_string();
    }
    match version {
        Some(version) => format!("{name} {version}"),
        None => name,
    }
}

/// The desktop's own version, asked from the program that owns it. An unknown
/// desktop simply has none.
fn desktop_version(current: &str) -> Option<String> {
    let current = current.to_ascii_uppercase();
    if !current.contains("GNOME") {
        return None;
    }
    let text = command_version(&["gnome-shell", "--version"])?;
    // "GNOME Shell 47.1" ends in the number.
    let version = text.split_whitespace().last()?.trim();
    let looks_like_version =
        version.starts_with(|c: char| c.is_ascii_digit()) && version.chars().any(|c| c == '.');
    looks_like_version.then(|| version.to_string())
}

/// "IBus 1.5.35" -> "1.5.35": the row already says IBus.
fn version_from_ibus(text: &str) -> Option<String> {
    let version = text.split_whitespace().last()?.trim();
    let looks_like_version =
        version.starts_with(|c: char| c.is_ascii_digit()) && version.chars().any(|c| c == '.');
    looks_like_version.then(|| version.to_string())
}

fn command_version(args: &[&str]) -> Option<String> {
    let (program, rest) = args.split_first()?;
    // Bounded: this runs inside diagnostics; a hung helper must read as
    // "unknown", not stall whatever thread asked.
    let output = crate::run_command::output_with_timeout(
        Command::new(program).args(rest),
        std::time::Duration::from_secs(2),
    )?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    (!text.is_empty()).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_os_name_prefers_the_pretty_one() {
        let release = "NAME=\"Fedora Linux\"\nVERSION_ID=41\nPRETTY_NAME=\"Fedora Linux 41 (Workstation Edition)\"\n";
        assert_eq!(
            os_from_release(release).as_deref(),
            Some("Fedora Linux 41 (Workstation Edition)")
        );
    }

    #[test]
    fn the_os_name_falls_back_to_name_and_version() {
        let release = "NAME=\"Arch Linux\"\nVERSION_ID=20241101\n";
        assert_eq!(
            os_from_release(release).as_deref(),
            Some("Arch Linux 20241101")
        );
        let rolled = "NAME=\"Arch Linux\"\n";
        assert_eq!(os_from_release(rolled).as_deref(), Some("Arch Linux"));
        assert_eq!(os_from_release(""), None);
    }

    #[test]
    fn a_desktop_label_carries_its_version_and_nothing_else() {
        assert_eq!(desktop_label("GNOME", Some("47.1".into())), "GNOME 47.1");
        assert_eq!(desktop_label("KDE", None), "KDE");
        assert_eq!(desktop_label("", None), "?", "an unknown desktop says so");
        // A colon-separated list is common: take the first name only.
        assert_eq!(desktop_label("ubuntu:GNOME", None), "ubuntu");
    }

    #[test]
    fn only_a_number_counts_as_a_version() {
        assert_eq!(version_from_ibus("IBus 1.5.35").as_deref(), Some("1.5.35"));
        assert_eq!(version_from_ibus("IBus").as_deref(), None);
        assert_eq!(version_from_ibus("").as_deref(), None);
        assert_eq!(desktop_version("XFCE"), None);
    }

    #[test]
    fn collect_reports_every_field() {
        let machine = collect();
        assert!(!machine.os.is_empty(), "the distribution is named");
        assert!(!machine.kernel.is_empty(), "the kernel is named");
        assert!(!machine.desktop.is_empty(), "the desktop is named");
        assert!(!machine.ibus.is_empty(), "the IBus version is named");
    }
}

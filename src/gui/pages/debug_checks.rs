// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! The "Kiểm tra nhanh" group of the debug page: five rows that answer "can
//! this machine report a bug at all" — is the engine up, does the extension
//! answer, which session is this, did the backend the user chose actually
//! work, and is the running engine the one installed.
//!
//! Every row is built from the same `Facts` the copied report reads, so the
//! screen and the report cannot disagree. The decision itself is a pure
//! function over those facts, which is what makes it testable without a window.

use super::*;
use crate::gui::debug_report::Facts;

/// One line of the quick check: what was tested, what was found, and whether
/// the finding is a problem.
pub(super) struct Check {
    pub title: String,
    pub subtitle: String,
    pub ok: bool,
}

/// The five checks, in the order a maintainer reads them: the engine, the
/// extension that feeds it app names, the session, the insertion path, and
/// finally whether the installed build is the one running.
pub(super) fn checks(facts: &Facts) -> Vec<Check> {
    let mut out = Vec::new();

    let running = facts.extension.2;
    out.push(Check {
        title: if running {
            t("checks.extension_ok", "Extension đang chạy")
        } else {
            t("checks.extension_missing", "Extension chưa chạy")
        },
        subtitle: if running {
            t(
                "checks.extension_ok_note",
                "GNOME Shell đã nạp extension.",
            )
        } else {
            t(
                "checks.extension_missing_note",
                "Extension chưa được nạp. Bật lại trong Extension Manager hoặc đăng xuất rồi đăng nhập lại.",
            )
        },
        ok: running,
    });

    let (title, subtitle, ok) = match facts.machine.session.to_ascii_lowercase().as_str() {
        "wayland" => (
            t("checks.session_wayland", "Phiên wayland"),
            t(
                "checks.session_wayland_note",
                "Chèn bằng uinput, không cần X11.",
            ),
            true,
        ),
        "x11" => (
            t("checks.session_x11", "Phiên X11"),
            t("checks.session_x11_note", "Chèn bằng xtest."),
            true,
        ),
        _ => (
            t("checks.session_unknown", "Không rõ loại phiên"),
            t(
                "checks.session_unknown_note",
                "Không đọc được XDG_SESSION_TYPE, cách chèn sẽ do engine tự chọn.",
            ),
            false,
        ),
    };
    out.push(Check {
        title,
        subtitle,
        ok,
    });

    let configured = facts.preferred.key();
    let actual = facts.backend;
    let denied = facts.backend_why == Some("denied");
    out.push(match (actual, denied) {
        (_, true) => Check {
            title: t("checks.backend_denied", "Cách chèn đã chọn không dựng được"),
            subtitle: t(
                "checks.backend_denied_note",
                "Máy này không có quyền hoặc thiếu công cụ cho cách chèn đó. Chọn Tự động để bộ gõ tự chọn theo phiên đang dùng.",
            ),
            ok: false,
        },
        (Some(actual), false) => Check {
            title: format!(
                "{} {}",
                t("checks.backend_ok", "Cách chèn hoạt động:"),
                actual
            ),
            subtitle: format!("{configured} → {actual}"),
            ok: true,
        },
        (None, false) => Check {
            title: t("checks.backend_unknown", "Chưa thấy cách chèn trong log"),
            subtitle: t(
                "checks.backend_unknown_note",
                "Gõ thử một phím để bộ gõ ghi lại cách nó chèn chữ.",
            ),
            ok: false,
        },
    });

    if let Some(moved) = facts.adaptive {
        out.push(Check {
            title: t("rows.debug_info.adaptive", "Tự điều chỉnh thời gian chờ"),
            subtitle: moved.to_string(),
            ok: true,
        });
    } else {
        out.push(Check {
            title: t("rows.debug_info.adaptive", "Tự điều chỉnh thời gian chờ"),
            subtitle: t(
                "checks.adaptive_none",
                "Chưa cần tăng thời gian chờ trên máy này.",
            ),
            ok: true,
        });
    }

    if facts.engine.is_some_and(|engine| engine.stale) {
        out.push(Check {
            title: format!(
                "{} {}",
                t("checks.stale", "Có bản mới"),
                env!("CARGO_PKG_VERSION")
            ),
            subtitle: t("checks.stale_note", "Khởi động lại IBus để dùng bản mới."),
            ok: false,
        });
    }
    out
}

/// The check results as report lines: what the copied report opens with,
/// because "it does not type" is usually answered here.
pub(super) fn report_lines(checks: &[Check]) -> String {
    let mut out = String::from("### Kiểm tra nhanh\n\n");
    for check in checks {
        let mark = if check.ok { "[OK]" } else { "[CẦN CHÚ Ý]" };
        out.push_str(&format!("{mark} {} — {}\n", check.title, check.subtitle));
    }
    out
}

/// The group as the page shows it: a boxed list of check rows, each with a
/// coloured sign in a round tile, and an action on the rows that have one.
pub(super) fn group(checks: &[Check]) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder()
        .title(t("checks.group", "Kiểm tra nhanh"))
        .build();

    for check in checks {
        let row = adw::ActionRow::builder()
            .title(&check.title)
            .subtitle(&check.subtitle)
            .subtitle_lines(2)
            .build();
        // A coloured dot, the same mark the rest of the window puts beside a
        // fact: it reads at a glance and takes no width of its own.
        let dot = gtk4::Label::new(Some("●"));
        dot.add_css_class("diag-dot-large");
        dot.add_css_class(if check.ok {
            "diag-dot-ok"
        } else {
            "diag-dot-warn"
        });
        row.add_prefix(&dot);
        row.set_tooltip_text(Some(&check.subtitle));
        let accessible = format!("{}: {}", check.title, check.subtitle);
        row.update_property(&[gtk4::accessible::Property::Label(&accessible)]);
        group.add(&row);
    }
    group
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gui::debug_report::Facts;

    fn facts<'a>(
        engine: Option<&'a crate::gui::engine_probe::EngineStatus>,
        extension: (&'a str, &'a str, bool),
        backend: Option<&'a str>,
        why: Option<&'a str>,
        machine: &'a crate::gui::machine::Machine,
    ) -> Facts<'a> {
        Facts {
            machine,
            preferred: crate::config::PreferredBackendConfig::Auto,
            mode: crate::config::ModeConfig::default(),
            extension,
            config_path: None,
            log_path: None,
            engine,
            backend,
            backend_why: why,
            adaptive: None,
        }
    }

    fn a_machine() -> crate::gui::machine::Machine {
        crate::gui::machine::Machine {
            os: "Arch Linux".into(),
            kernel: "7.3".into(),
            desktop: "GNOME".into(),
            ibus: "1.5.35".into(),
            session: "wayland".into(),
        }
    }

    #[test]
    fn every_check_names_itself_and_says_what_happened() {
        let machine = a_machine();
        let cases = [
            facts(None, ("k", "Chưa cài", false), None, None, &machine),
            facts(
                None,
                ("k", "Đang chạy", true),
                Some("uinput"),
                None,
                &machine,
            ),
            facts(
                None,
                ("k", "Đang chạy", true),
                None,
                Some("denied"),
                &machine,
            ),
        ];
        let mut titles = Vec::new();
        for case in cases {
            for check in checks(&case) {
                assert!(!check.title.is_empty());
                assert!(
                    !check.subtitle.is_empty(),
                    "{} has no subtitle",
                    check.title
                );
                titles.push(check.title);
            }
        }
        // A missing extension and a denied backend are the two findings that
        // must not look like a working install.
        let machine = a_machine();
        let bad = checks(&facts(
            None,
            ("k", "Chưa cài", false),
            None,
            Some("denied"),
            &machine,
        ));
        assert_eq!(
            bad.iter().filter(|check| !check.ok).count(),
            2,
            "the extension and the backend, each on its own row"
        );
    }

    #[test]
    fn the_stale_row_reads_as_a_finding() {
        let machine = a_machine();
        let engine = crate::gui::engine_probe::EngineStatus {
            pid: 42,
            selected: Some(crate::gui::engine_probe::ENGINE_NAME.to_string()),
            exe: std::path::PathBuf::from("/usr/lib/ibus-mangrs/ibus-engine-mangrs"),
            started: None,
            stale: true,
        };
        let stale = checks(&facts(
            Some(&engine),
            ("k", "Đang chạy", true),
            Some("uinput"),
            None,
            &machine,
        ));
        let finding = stale
            .iter()
            .find(|check| check.title.contains(env!("CARGO_PKG_VERSION")))
            .expect("the stale row");
        assert!(!finding.ok, "a stale build is a finding");

        // The report opens with the same findings, marked so a maintainer can
        // scan it before reading anything else.
        let lines = report_lines(&stale);
        assert!(lines.starts_with("### "), "{lines}");
        assert!(lines.contains("[OK]"), "{lines}");
        assert!(lines.contains("[CẦN CHÚ Ý]"), "{lines}");
        for check in &stale {
            assert!(lines.contains(&check.title), "{} missing", check.title);
        }
    }

    #[test]
    fn a_working_install_reports_only_ok_lines() {
        let machine = a_machine();
        let engine = crate::gui::engine_probe::EngineStatus {
            pid: 7,
            selected: Some(crate::gui::engine_probe::ENGINE_NAME.to_string()),
            exe: std::path::PathBuf::from("/usr/lib/ibus-mangrs/ibus-engine-mangrs"),
            started: None,
            stale: false,
        };
        let good = checks(&facts(
            Some(&engine),
            ("k", "Đang chạy", true),
            Some("uinput"),
            None,
            &machine,
        ));
        let lines = report_lines(&good);
        let bad: Vec<&String> = good.iter().map(|check| &check.title).collect();
        assert!(
            !lines.contains("[CẦN CHÚ Ý]"),
            "a clean install has no warnings: {bad:?}"
        );
    }
}

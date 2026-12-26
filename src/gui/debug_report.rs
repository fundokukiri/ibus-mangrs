// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! What the page can say about this install, and the text it copies: one place
//! so the rows on screen and the pasted report cannot drift apart. Every value
//! here is read from outside the engine — its process, IBus, the file system —
//! so nothing is guessed and nothing costs the engine a microsecond.

use super::*;
use crate::gui::engine_probe::EngineStatus;

/// How a row reads at a glance: fine, worth a look, or plain information.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Status {
    Ok,
    Warn,
    Info,
}

/// One row of the tools column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Cell {
    /// Stable name for a row, so the page can place the fact it needs without
    /// matching on translated text.
    pub id: &'static str,
    pub label: String,
    pub value: String,
    pub status: Status,
    /// What to do about a warning, or the full value behind a clipped one.
    pub hint: Option<String>,
    /// Path rows: the folder the row's button opens.
    pub open_dir: Option<std::path::PathBuf>,
    /// Whether the copied report carries this row. A row that always says the
    /// same thing on a working install only pads the issue.
    pub report: bool,
    /// Whether the column shows it. The version is the one fact the report
    /// needs and the window already spells out in the status bar.
    pub screen: bool,
}

impl Cell {
    fn info(id: &'static str, label: &str, value: String) -> Cell {
        Cell {
            id,
            label: label.to_string(),
            value,
            status: Status::Info,
            hint: None,
            open_dir: None,
            report: true,
            screen: true,
        }
    }

    /// A file row shows the file's name only: the full path is long, and the
    /// row has a folder button for anyone who needs it.
    fn path(id: &'static str, label: &str, path: &std::path::Path) -> Cell {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| path.display().to_string());
        Cell {
            id,
            label: label.to_string(),
            value: name,
            status: Status::Info,
            hint: Some(path.display().to_string()),
            open_dir: path.parent().map(|p| p.to_path_buf()),
            report: true,
            screen: true,
        }
    }

    /// Carried in the report, not drawn in the column.
    fn report_only(mut self) -> Cell {
        self.screen = false;
        self
    }

    fn with_status(mut self, status: Status, hint: &str) -> Cell {
        self.status = status;
        if !hint.is_empty() {
            self.hint = Some(hint.to_string());
        }
        self
    }
}

/// One titled group of rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Section {
    pub title: String,
    pub rows: Vec<Cell>,
    /// See `Cell::report`.
    pub report: bool,
}

/// Everything the rows read, gathered once by the page. Keeping the window out
/// of here is what makes the rows testable.
pub(super) struct Facts<'a> {
    /// The machine the window runs on: the report is read on another one.
    pub machine: &'a crate::gui::machine::Machine,
    pub preferred: crate::config::PreferredBackendConfig,
    pub mode: crate::config::ModeConfig,
    pub extension: (&'a str, &'a str, bool),
    pub config_path: Option<&'a std::path::Path>,
    pub log_path: Option<&'a std::path::Path>,
    pub engine: Option<&'a EngineStatus>,
    /// The backend the log says was used for the last keystroke.
    pub backend: Option<&'a str>,
    /// Why the engine landed there: `matrix` is the automatic walk doing its
    /// job, `preferred` is the backend the user forced, and `denied` means
    /// their choice could not be built on this machine.
    pub backend_why: Option<&'a str>,
    /// The last adaptive-wait move the log recorded ("+20 ms, round trip
    /// 22 ms"), or `None` while the engine never moved it.
    pub adaptive: Option<&'a str>,
}

/// The rows, grouped the way the right-hand column stacks them. The version,
/// the PID and the latency numbers are not here: they ride in the status bar.
/// The toolkit-facing input-method variables, in report form.
pub(super) fn environment_variables() -> String {
    ["GTK_IM_MODULE", "QT_IM_MODULE", "XMODIFIERS"]
        .iter()
        .map(|key| {
            let value = std::env::var(key).unwrap_or_else(|_| "—".to_string());
            format!("{key}={value}")
        })
        .collect::<Vec<_>>()
        .join(" · ")
}

pub(super) fn sections(facts: &Facts) -> Vec<Section> {
    let status = facts.engine;
    let mut out = Vec::new();

    let mut system = Vec::new();
    // The column leaves these two to the status bar; the report keeps them,
    // because an issue read on another machine has neither.
    let selected = status
        .and_then(|s| s.selected.clone())
        .unwrap_or_else(|| "?".to_string());
    let selected_status = match status {
        None => Status::Warn,
        Some(_) if selected == crate::gui::engine_probe::ENGINE_NAME => Status::Ok,
        Some(_) => Status::Info,
    };
    system.push(
        Cell::info(
            "engine",
            &t("rows.debug_engine.selected", "Engine"),
            selected,
        )
        .with_status(
            selected_status,
            &t(
                "rows.debug_engine.selected_hint",
                "IBus đang chạy bộ gõ khác. Chọn MăngRS trong menu bộ gõ.",
            ),
        )
        .report_only(),
    );
    let version = format!("v{}", env!("CARGO_PKG_VERSION"));
    let install = match status {
        Some(s) if s.stale => Cell::info(
            "version",
            &t("rows.debug_engine.version", "Phiên bản MăngRS"),
            version,
        )
        .with_status(
            Status::Warn,
            &t(
                "rows.debug_engine.stale_hint",
                "Bản cài mới hơn tiến trình đang chạy. Khởi động lại IBus để dùng bản mới.",
            ),
        ),
        // The tooltip names the binary that is actually typing: the only way
        // to tell two installs apart without opening a terminal.
        Some(s) => Cell::info(
            "version",
            &t("rows.debug_engine.version", "Phiên bản MăngRS"),
            version,
        )
        .with_status(Status::Ok, &s.exe.display().to_string()),
        None => Cell::info(
            "version",
            &t("rows.debug_engine.version", "Phiên bản MăngRS"),
            version,
        ),
    };
    system.push(install);
    // The IBus daemon's own version belongs with the two rows about IBus.
    system.push(Cell::info(
        "ibus",
        &t("rows.debug_machine.ibus", "Phiên bản IBus"),
        facts.machine.ibus.clone(),
    ));
    let (ext_key, ext_fallback, ext_running) = facts.extension;
    let extension = Cell::info(
        "extension",
        &t("rows.debug_info.extension", "Extension"),
        t(ext_key, ext_fallback).to_string(),
    );
    system.push(if ext_running {
        extension.with_status(Status::Ok, "")
    } else {
        extension.with_status(
            Status::Warn,
            &t(
                "rows.debug_info.extension_hint",
                "Extension chưa chạy nên tên ứng dụng tự cho biết có thể sai. Bật nó ở trang Cài đặt nâng cao.",
            ),
        )
    });
    // From this install down to the machine it sits on: the OS and kernel
    // share one row, and the desktop and session share the next, so the facts
    // stay compact without losing anything the report needs.
    system.push(Cell::info(
        "os",
        &t("rows.debug_machine.os", "Hệ điều hành"),
        format!("{} · {}", facts.machine.os, facts.machine.kernel),
    ));
    system.push(Cell::info(
        "desktop",
        &t("rows.debug_machine.desktop", "Môi trường đồ họa"),
        facts.machine.desktop.clone(),
    ));
    system.push(
        Cell::info(
            "arch",
            &t("rows.debug_machine.arch", "Kiến trúc"),
            std::env::consts::ARCH.to_string(),
        )
        .report_only(),
    );
    system.push(
        Cell::info(
            "env",
            &t("rows.debug_info.env", "Biến môi trường"),
            environment_variables(),
        )
        .report_only(),
    );
    out.push(Section {
        title: t("misc.section_system", "Hệ thống"),
        rows: system,
        report: true,
    });

    let mut insert = Vec::new();
    insert.push(Cell::info(
        "mode",
        &t("rows.debug_info.mode", "Chế độ gõ toàn cục"),
        mode_label(facts.mode).to_string(),
    ));
    let configured = backend_name(facts.preferred);
    let shown = facts
        .backend
        .map(|s| s.to_string())
        .unwrap_or_else(|| t("rows.debug_transport.none", "chưa thấy trong log"));
    // Landing on a concrete backend is what `auto` is FOR: uinput on GNOME
    // Wayland, xtest on X11, the virtual keyboard or libei elsewhere. Only a
    // backend the user forced and this machine refused is worth a warning.
    let denied = facts.backend_why == Some("denied");
    // One row: the choice and the backend the log names, joined the way the
    // pill on the other tab reads (`auto → uinput`). Two rows said the same
    // thing twice and left the column ragged.
    let mut backend = Cell::info(
        "backend",
        &t("rows.debug_info.backend", "Cách chèn"),
        format!("{configured} → {shown}"),
    );
    if denied {
        backend = backend.with_status(
            Status::Warn,
            &format!(
                "{} {}. {}",
                t(
                    "rows.debug_transport.denied_note",
                    "Máy này không dựng được cách chèn đã chọn, đang dùng"
                ),
                facts.backend.unwrap_or("?"),
                t(
                    "rows.debug_transport.denied_hint",
                    "Chọn Tự động để bộ gõ tự chọn theo phiên đang dùng.",
                )
            ),
        );
    }
    insert.push(backend);
    // The mode is global and the backend has per-app rules, so a pasted copy of
    // these three rows tells a maintainer nothing they cannot infer.
    out.push(Section {
        title: t("misc.section_insert", "Cách chèn"),
        rows: insert,
        report: false,
    });

    let mut files = Vec::new();
    match facts.config_path {
        Some(path) => files.push(Cell::path(
            "config",
            &t("rows.debug_info.config", "Cấu hình"),
            path,
        )),
        None => files.push(Cell::info(
            "config",
            &t("rows.debug_info.config", "Cấu hình"),
            t("misc.debug_log_missing", "Không có đường dẫn"),
        )),
    }
    match facts.log_path {
        Some(path) => files.push(Cell::path(
            "log",
            &t("rows.debug_info.log", "Nhật ký"),
            path,
        )),
        None => files.push(Cell::info(
            "log",
            &t("rows.debug_info.log", "Nhật ký"),
            t("misc.debug_log_missing", "Không có đường dẫn nhật ký"),
        )),
    }
    out.push(Section {
        title: t("misc.section_files", "Tệp"),
        rows: files,
        report: false,
    });
    out
}

/// The backend the engine named in the log. `auto` is resolved at runtime
/// (uinput, xtest, libei), and that choice is written only there.
pub(super) fn backend_from_log(lines: &[String]) -> Option<String> {
    for line in lines.iter().rev() {
        let Some(rest) = line.split_once("injection backend:").map(|(_, r)| r.trim()) else {
            continue;
        };
        let name = rest.split([' ', '(']).next().unwrap_or("").trim();
        if !name.is_empty() && name != "none" {
            return Some(name.to_string());
        }
    }
    transport_from_log(lines)
}

/// The last adaptive-wait move: `adapt extra=N ... why=roundtrip|calm`. The
/// window cannot read the engine's memory, so the log line is the only source.
pub(super) fn adaptive_from_log(lines: &[String]) -> Option<String> {
    let line = lines.iter().rev().find(|l| l.contains(" adapt extra="))?;
    let extra = line
        .split("adapt extra=")
        .nth(1)?
        .split_whitespace()
        .next()?;
    let why = line
        .split("why=")
        .nth(1)
        .map(|w| w.split_whitespace().next().unwrap_or(""));
    let roundtrip = line
        .split(" ms=")
        .nth(1)
        .map(|m| m.split_whitespace().next().unwrap_or(""));
    Some(match (why, roundtrip) {
        (Some("calm"), _) => {
            t("debug_report.adaptive_calm", "+{extra} ms — máy đã êm lại").replace("{extra}", extra)
        }
        (_, Some(ms)) => t(
            "debug_report.adaptive_roundtrip",
            "+{extra} ms — phím ảo về sau {ms} ms",
        )
        .replace("{extra}", extra)
        .replace("{ms}", ms),
        _ => format!("+{extra} ms"),
    })
}

/// The reason on the engine's own `ctx backend=... why=...` line: `matrix`
/// means the automatic walk chose it, `denied` that the chosen backend could
/// not be built here.
pub(super) fn backend_why_from_log(lines: &[String]) -> Option<String> {
    lines.iter().rev().find_map(|line| {
        let rest = line.split_once("ctx backend=")?.1;
        let why = rest.split("why=").nth(1)?;
        Some(why.split_whitespace().next().unwrap_or("").to_string())
    })
}

/// Older logs and the transport's own lines name a backend without the
/// `injection backend:` prefix.
pub(super) fn transport_from_log(lines: &[String]) -> Option<String> {
    const NAMES: [&str; 4] = ["uinput", "xtest", "libei", "wlr"];
    lines.iter().rev().find_map(|line| {
        let lower = line.to_lowercase();
        NAMES
            .iter()
            .find(|name| lower.contains(*name))
            .map(|name| (*name).to_string())
    })
}

/// The copied report: the rows by group, the settings that were in force, then
/// the log tail. Same order as the page reads top to bottom.
pub(super) fn report(sections: &[Section], config: &[String], log: &[String]) -> String {
    // Markdown, because the report's destination is a GitHub issue. Only what a
    // maintainer cannot infer travels: the engine's own name, the insertion
    // rows (the mode is global and the backend has per-app rules) and the two
    // paths are left out on purpose. The blank "steps to reproduce" block the
    // report used to open with is gone: the issue form asks for those five
    // fields itself, in their own boxes.
    let mut out = String::new();
    for section in sections.iter().filter(|section| section.report) {
        let rows: Vec<&Cell> = section.rows.iter().filter(|cell| cell.report).collect();
        if rows.is_empty() {
            continue;
        }
        out.push_str(&format!("\n### {}\n\n", section.title));
        for cell in rows {
            // A file row carries its full path: the name alone cannot be
            // checked by whoever reads the issue.
            let value = match &cell.open_dir {
                Some(_) => cell.hint.as_deref().unwrap_or(&cell.value),
                None => cell.value.as_str(),
            };
            let look = if cell.status == Status::Warn {
                format!(" {}", t("debug_report.needs_a_look", "- cần xem"))
            } else {
                String::new()
            };
            out.push_str(&format!("- **{}**: `{value}`{look}\n", cell.label));
            if cell.status == Status::Warn {
                if let Some(hint) = &cell.hint {
                    out.push_str(&format!("  - _{hint}_\n"));
                }
            }
        }
    }
    if !config.is_empty() {
        out.push_str(&format!(
            "\n### {}\n\n```toml\n{}\n```\n",
            t(
                "debug_report.config_section",
                "config.toml (chỉ mục khác mặc định)"
            ),
            config.join("\n")
        ));
    }
    if !log.is_empty() {
        out.push_str(&format!(
            "\n### {}\n\n```text\n{}\n```\n",
            t("debug_report.log_section", "Dòng nhật ký cuối"),
            log.join("\n")
        ));
    }
    out
}

/// The saved backend as the config file spells it — machine names, not the
/// translated combo labels: a report is read next to `config.toml`.
fn backend_name(backend: crate::config::PreferredBackendConfig) -> &'static str {
    use crate::config::PreferredBackendConfig as B;
    match backend {
        B::Auto => "auto",
        B::Uinput => "uinput",
        B::XTest => "xtest",
        B::WlrVirtualKeyboard => "wlr-virtual-keyboard",
        B::Libei => "libei",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every row of every group, in reading order: the report leaves some out,
    /// so a test that asks about rows flattens them first.
    fn flat(sections: &[Section]) -> Vec<Cell> {
        sections
            .iter()
            .flat_map(|section| section.rows.iter().cloned())
            .collect()
    }

    fn lines(raw: &[&str]) -> Vec<String> {
        raw.iter().map(|s| s.to_string()).collect()
    }

    fn status(stale: bool) -> EngineStatus {
        EngineStatus {
            pid: 4242,
            exe: std::path::PathBuf::from("/usr/lib/ibus-mangrs/ibus-engine-mangrs"),
            stale,
            started: Some(std::time::SystemTime::now()),
            selected: Some("ibus-mangrs".to_string()),
        }
    }

    fn machine() -> &'static crate::gui::machine::Machine {
        static MACHINE: std::sync::OnceLock<crate::gui::machine::Machine> =
            std::sync::OnceLock::new();
        MACHINE.get_or_init(|| crate::gui::machine::Machine {
            os: "Arch Linux".to_string(),
            kernel: "6.12.1".to_string(),
            desktop: "GNOME 47.1".to_string(),
            ibus: "1.5.35".to_string(),
            session: "wayland".to_string(),
        })
    }

    fn facts<'a>(
        engine: Option<&'a EngineStatus>,
        backend: Option<&'a str>,
        preferred: crate::config::PreferredBackendConfig,
    ) -> Facts<'a> {
        facts_why(engine, backend, None, preferred)
    }

    fn facts_why<'a>(
        engine: Option<&'a EngineStatus>,
        backend: Option<&'a str>,
        backend_why: Option<&'a str>,
        preferred: crate::config::PreferredBackendConfig,
    ) -> Facts<'a> {
        Facts {
            machine: machine(),
            preferred,
            mode: crate::config::ModeConfig::default(),
            extension: ("rows.focus_extension.subtitle_running", "Đang chạy", true),
            config_path: Some(std::path::Path::new(
                "/home/u/.config/ibus-mangrs/config.toml",
            )),
            log_path: Some(std::path::Path::new("/home/u/.cache/ibus-mangrs/debug.log")),
            engine,
            backend,
            backend_why,
            adaptive: None,
        }
    }

    fn rows(engine: Option<&EngineStatus>, backend: Option<&str>) -> Vec<Cell> {
        flat(&sections(&facts(
            engine,
            backend,
            crate::config::PreferredBackendConfig::Auto,
        )))
    }

    #[test]
    fn the_rows_come_in_three_groups() {
        let groups = sections(&facts(
            None,
            None,
            crate::config::PreferredBackendConfig::Auto,
        ));
        let titles: Vec<&str> = groups.iter().map(|s| s.title.as_str()).collect();
        assert_eq!(titles, ["Hệ thống", "Cách chèn", "Tệp"]);
        assert_eq!(
            groups[0].rows.len(),
            8,
            "four install rows and four for the machine"
        );
        assert_eq!(
            groups[1].rows.len(),
            2,
            "the mode and the one joined backend row"
        );
        assert_eq!(groups[2].rows.len(), 2);
        assert!(!groups[1].report && !groups[2].report, "screen only");
    }

    #[test]
    fn the_backend_is_one_row_not_a_pair() {
        // Two rows ("Cách chèn" and "Cách chèn thực tế đang dùng") said the same thing twice
        // and left the column ragged; the pill on the other tab already read
        // "auto → uinput", so the list reads that way too.
        let rows = flat(&sections(&facts(
            Some(&status(false)),
            Some("uinput"),
            crate::config::PreferredBackendConfig::Auto,
        )));
        assert!(
            rows.iter()
                .all(|c| c.label != "Cách chèn thực tế đang dùng"),
            "the second backend row is back"
        );
        assert_eq!(
            rows.iter().filter(|c| c.label == "Cách chèn").count(),
            1,
            "exactly one backend row"
        );
    }

    #[test]
    fn a_stale_binary_asks_for_a_restart() {
        let missing = rows(None, None);
        let selected = missing
            .iter()
            .find(|c| c.label == "Bộ gõ")
            .expect("a selection row");
        assert_eq!(selected.status, Status::Warn, "no engine is a warning");

        let stale = rows(Some(&status(true)), None);
        let install = stale
            .iter()
            .find(|c| c.label == "Phiên bản MăngRS")
            .expect("an install row");
        assert_eq!(
            install.value,
            format!("v{}", env!("CARGO_PKG_VERSION")),
            "the row names the version"
        );
        assert_eq!(install.status, Status::Warn);
        assert!(install
            .hint
            .as_deref()
            .unwrap_or("")
            .contains("Khởi động lại IBus"));
        assert!(
            !stale.iter().any(|c| c.label == "Register"),
            "the registration row is gone: it says the same thing on every working install"
        );
    }

    #[test]
    fn the_adaptive_row_reads_the_last_move_from_the_log() {
        let lines = |text: &str| -> Vec<String> { text.lines().map(|l| l.to_string()).collect() };
        assert_eq!(adaptive_from_log(&lines("del mode=per_key")), None);
        assert_eq!(
            adaptive_from_log(&lines(
                "1 adapt extra=20 ms=22 why=roundtrip burst=3\n2 adapt extra=15 why=calm"
            ))
            .as_deref(),
            Some("+15 ms — máy đã êm lại"),
            "the newest line wins"
        );
        assert_eq!(
            adaptive_from_log(&lines("1 adapt extra=30 ms=40 why=roundtrip burst=2")).as_deref(),
            Some("+30 ms — phím ảo về sau 40 ms")
        );
    }

    #[test]
    fn only_a_refused_choice_warns_about_the_backend() {
        // `auto` landing on a concrete backend is the normal answer on every
        // session — uinput on GNOME Wayland, xtest on X11, the virtual
        // keyboard or libei elsewhere — and used to be painted amber anyway.
        let auto = flat(&sections(&facts_why(
            Some(&status(false)),
            Some("uinput"),
            Some("matrix"),
            crate::config::PreferredBackendConfig::Auto,
        )))
        .into_iter()
        .find(|c| c.label == "Cách chèn")
        .expect("a backend row");
        assert_eq!(auto.value, "auto → uinput");
        assert_eq!(auto.status, Status::Info, "{auto:?}");
        assert_eq!(auto.hint, None, "{auto:?}");

        // A backend the user picked and the machine built is not a warning.
        let explicit = flat(&sections(&facts_why(
            Some(&status(false)),
            Some("uinput"),
            Some("preferred"),
            crate::config::PreferredBackendConfig::Uinput,
        )))
        .into_iter()
        .find(|c| c.label == "Cách chèn")
        .expect("a backend row");
        assert_eq!(explicit.value, "uinput → uinput");
        assert_eq!(explicit.status, Status::Info, "{explicit:?}");

        // The choice that could not be built is.
        let denied = flat(&sections(&facts_why(
            Some(&status(false)),
            Some("uinput"),
            Some("denied"),
            crate::config::PreferredBackendConfig::Libei,
        )))
        .into_iter()
        .find(|c| c.label == "Cách chèn")
        .expect("a backend row");
        assert_eq!(denied.status, Status::Warn, "{denied:?}");
        assert!(
            denied.hint.as_deref().unwrap_or("").contains("Tự động"),
            "{denied:?}"
        );
    }

    #[test]
    fn the_reason_comes_from_the_engines_own_backend_line() {
        let log = lines(&[
            "1795789846882 ctx backend=uinput pref=none why=matrix",
            "1795789846890 ctx backend=xtest pref=xtest why=preferred",
            "1795789846899 ctx backend=uinput pref=libei why=denied",
        ]);
        assert_eq!(backend_why_from_log(&log), Some("denied".to_string()));
        assert_eq!(
            backend_why_from_log(&lines(&[
                "1795789846882 ctx backend=uinput pref=none why=matrix"
            ])),
            Some("matrix".to_string())
        );
        // A log with no backend line reports nothing rather than guessing.
        assert_eq!(
            backend_why_from_log(&lines(&["st cur=1 len=1 comp=true"])),
            None
        );
    }

    #[test]
    fn the_backend_comes_from_the_line_the_engine_names_it_in() {
        let log = lines(&[
            "injection backend: libei (matrix)",
            "transport: uinput ready",
            "injection backend: uinput (fallback — libei denied)",
        ]);
        assert_eq!(backend_from_log(&log), Some("uinput".to_string()));
        // A log without the named line falls back to the loose search.
        assert_eq!(
            backend_from_log(&lines(&["transport: xtest ready"])),
            Some("xtest".to_string())
        );
        // `none` means no backend was picked yet, not a name.
        assert_eq!(
            backend_from_log(&lines(&["injection backend: none (matrix)"])),
            None
        );
        assert_eq!(backend_from_log(&[]), None);
    }

    #[test]
    fn a_file_row_shows_its_name_and_keeps_the_path_in_the_report() {
        let files = flat(&sections(&facts(
            None,
            None,
            crate::config::PreferredBackendConfig::Auto,
        )));
        let config = files
            .iter()
            .find(|c| c.label == "Cấu hình" && c.open_dir.is_some())
            .expect("a config row");
        assert_eq!(config.value, "config.toml");
        assert_eq!(
            config.hint.as_deref(),
            Some("/home/u/.config/ibus-mangrs/config.toml")
        );
        let text = report(
            &sections(&facts(
                None,
                None,
                crate::config::PreferredBackendConfig::Auto,
            )),
            &[],
            &[],
        );
        assert!(
            !text.contains("config.toml"),
            "the paths stay on screen, not in the report: {text}"
        );
    }

    #[test]
    fn the_report_leaves_out_what_a_maintainer_can_infer() {
        let text = report(
            &sections(&facts(
                Some(&status(false)),
                Some("uinput"),
                crate::config::PreferredBackendConfig::Auto,
            )),
            &[],
            &[],
        );
        for absent in ["Cách chèn", "Tệp", "**Register**"] {
            assert!(!text.contains(absent), "{absent} is left out: {text}");
        }
        // Both rows the column hides still travel: an issue read on another
        // machine needs them.
        for present in [
            "**Bộ gõ**",
            "Phiên bản MăngRS",
            "Hệ điều hành",
            "Môi trường đồ họa",
            "Phiên bản IBus",
        ] {
            assert!(text.contains(present), "{present} travels: {text}");
        }
    }

    #[test]
    fn the_report_carries_every_row_the_settings_and_the_log_tail() {
        let groups = vec![Section {
            title: "Hệ thống".to_string(),
            report: true,
            rows: vec![
                Cell::info("engine", "Engine", "đang chạy".to_string()).with_status(Status::Ok, ""),
                Cell::info("register", "Đăng ký", "không thấy".to_string())
                    .with_status(Status::Warn, "cài lại"),
            ],
        }];
        let text = report(&groups, &lines(&["bỏ dấu = \"old\""]), &lines(&["a", "b"]));
        // The issue form carries the reproduction fields; the report opens with
        // facts instead of a blank questionnaire.
        assert!(
            !text.contains("Cách tái hiện"),
            "no blank reproduction block: {text}"
        );
        assert!(text.starts_with("\n### Hệ thống\n"), "{text}");
        assert!(text.contains("- **Engine**: `đang chạy`"), "{text}");
        assert!(
            text.contains("- **Đăng ký**: `không thấy` - cần xem\n  - _cài lại_"),
            "{text}"
        );
        assert!(
            text.contains("### config.toml đang nạp\n\n```toml\nbỏ dấu = \"old\"\n```"),
            "{text}"
        );
        assert!(
            text.ends_with("### Dòng nhật ký cuối\n\n```text\na\nb\n```\n"),
            "{text}"
        );
    }
}

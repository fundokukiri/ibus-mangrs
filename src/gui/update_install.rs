// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Installing a newer release from the window.
//!
//! The badge and the general tab only say a release exists; this module is what
//! "Cập nhật ngay" does. It downloads the package this machine can install,
//! verifies its SHA-256 against the release's own `SHA256SUMS`, and then hands
//! it to the system: a `.deb`/`.rpm` opens in the desktop's installer (which
//! asks for root through polkit), and on Arch the tarball's `install.sh` runs
//! under `pkexec`. Nothing here executes an unverified byte.

use super::*;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

const RELEASES: &str = "https://github.com/fundokukiri/ibus-mangrs/releases/download";

/// What this machine can install.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Format {
    Deb,
    /// Debian 12: glibc 2.36 and no GTK settings window in the package.
    DebBookworm,
    Rpm,
    /// A source tarball with a prebuilt engine; Arch and the untested distros.
    Tar,
}

pub(crate) fn asset_name(format: Format, version: &str) -> String {
    match format {
        Format::Deb => format!("ibus-mangrs_{version}_amd64.deb"),
        Format::DebBookworm => format!("ibus-mangrs_{version}.bookworm_amd64.deb"),
        Format::Rpm => format!("ibus-mangrs-{version}-1.x86_64.rpm"),
        Format::Tar => format!("ibus-mangrs-v{version}-x86_64-linux.tar.gz"),
    }
}

pub(crate) fn asset_url(version: &str, name: &str) -> String {
    format!("{}/v{version}/{name}", release_base())
}

/// `MANGRS_RELEASE_URL` points the downloader at a local mirror, so the whole
/// verify-then-hand-over path can be shown without publishing a release.
fn release_base() -> String {
    std::env::var("MANGRS_RELEASE_URL").unwrap_or_else(|_| RELEASES.to_string())
}

/// Which package to fetch, from `/etc/os-release` and the glibc the machine
/// runs. `None` means the distro is unknown: the window then opens the release
/// page instead of guessing a package that cannot install.
pub(crate) fn detect(os_release: &str, glibc: Option<(u32, u32)>) -> Option<Format> {
    let field = |key: &str| {
        os_release
            .lines()
            .find_map(|line| line.strip_prefix(key))
            .map(|value| value.trim().trim_matches('"').to_ascii_lowercase())
            .unwrap_or_default()
    };
    let id = field("ID=");
    let like = field("ID_LIKE=");
    let has = |needles: &[&str]| {
        needles
            .iter()
            .any(|needle| id == *needle || like.split_whitespace().any(|word| word == *needle))
    };
    if has(&[
        "debian",
        "ubuntu",
        "linuxmint",
        "pop",
        "elementary",
        "zorin",
        "kali",
        "raspbian",
        "neon",
    ]) {
        // Debian 12 keeps glibc 2.36, and the full package refuses to install
        // there; the engine-only build is the one that starts.
        return Some(match glibc {
            Some((major, minor)) if (major, minor) < (2, 39) => Format::DebBookworm,
            _ => Format::Deb,
        });
    }
    if has(&[
        "fedora",
        "rhel",
        "centos",
        "rocky",
        "almalinux",
        "opensuse",
        "opensuse-leap",
        "opensuse-tumbleweed",
        "mageia",
    ]) {
        return Some(Format::Rpm);
    }
    if has(&[
        "arch",
        "manjaro",
        "endeavouros",
        "cachyos",
        "garuda",
        "artix",
    ]) {
        return Some(Format::Tar);
    }
    None
}

/// The first line of `ldd --version` carries the glibc: `ldd (GNU libc) 2.39`.
pub(crate) fn glibc_version(text: &str) -> Option<(u32, u32)> {
    let version = text.lines().next()?.split_whitespace().last()?;
    let mut parts = version.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().unwrap_or(0);
    Some((major, minor))
}

/// The hash `SHA256SUMS` publishes for this file, read the way `sha256sum`
/// prints it: the digest first, two spaces, the file name.
pub(crate) fn checksum_for(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let mut fields = line.split_whitespace();
        let digest = fields.next()?;
        let file = fields.next()?.trim_start_matches('*');
        (file == name && digest.len() == 64).then(|| digest.to_ascii_lowercase())
    })
}

fn downloader() -> Option<PathBuf> {
    super::tool_on_path("curl").or_else(|| super::tool_on_path("wget"))
}

/// The package manager the pkexec fallback drives, the first one on PATH:
/// apt-get on the Debian family, dnf or zypper or yum on the RPM families.
/// The PATH lookup is split out so a test can pass its own PATH.
fn package_manager(tools: &[&str]) -> Option<PathBuf> {
    package_manager_in(&std::env::var("PATH").unwrap_or_default(), tools)
}

fn package_manager_in(path_env: &str, tools: &[&str]) -> Option<PathBuf> {
    tools
        .iter()
        .find_map(|tool| super::tool_on_path_in(path_env, tool))
}

/// The last percentage a downloader's meter line carries: curl's
/// `#### 43.5%` and wget's `43% [==> ]` both end the number at `%`.
fn percent_in(text: &str) -> Option<f64> {
    let at = text.rfind('%')?;
    let mut start = at;
    while start > 0 {
        let byte = text.as_bytes()[start - 1];
        if byte.is_ascii_digit() || byte == b'.' {
            start -= 1;
        } else {
            break;
        }
    }
    text[start..at].parse().ok()
}

/// Download, reporting the meter's percentage when the tool draws one. The
/// stderr pipe is read while the child runs: the meter keeps it busy, so the
/// blocking read returns as the downloader writes, and the EOF after the
/// child exits ends the loop before wait() reaps the status.
fn fetch(tool: &Path, url: &str, out: &Path, stopped: &AtomicBool, progress: &dyn Fn(f64)) -> bool {
    let mut command = std::process::Command::new(tool);
    if tool
        .file_name()
        .is_some_and(|name| name.to_string_lossy() == "curl")
    {
        // -s would silence the meter too; -# draws one the parser reads.
        // Timeouts: a stalled server must fail, not hold the dialog (and
        // the thread) forever; speed-limit catches the silent stall the
        // same way the model download's part timeouts do.
        command.args([
            "-fSL",
            "--retry",
            "2",
            "--connect-timeout",
            "15",
            "--max-time",
            "600",
            "--speed-limit",
            "1024",
            "--speed-time",
            "30",
            "-#",
            "-o",
        ]);
    } else {
        command.args([
            "--tries=3",
            "--connect-timeout=15",
            "--read-timeout=30",
            "-O",
        ]);
    }
    command
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped());
    let mut child = match command.arg(out).arg(url).spawn() {
        Ok(child) => child,
        Err(_) => return false,
    };
    let Some(mut meter) = child.stderr.take() else {
        return child.wait().is_ok_and(|status| status.success());
    };
    // Poll the meter instead of blocking on it: a cancelled download must
    // stop now, not when a stalled server next sends something (it never
    // does). `try_wait` in the loop also ends the read when the child is
    // gone but a pipe reader would still block on a grandchild's fd.
    #[cfg(unix)]
    {
        use std::os::unix::io::AsRawFd;
        let fd = meter.as_raw_fd();
        // SAFETY: fd is the live pipe read end owned by `meter`.
        unsafe { libc::fcntl(fd, libc::F_SETFL, libc::O_NONBLOCK) };
    }
    let mut seen = 0.0;
    let mut buf = [0u8; 512];
    loop {
        match meter.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                if let Some(p) = percent_in(&String::from_utf8_lossy(&buf[..n])) {
                    if p > seen {
                        seen = p;
                        progress(p);
                    }
                }
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                if stopped.load(Ordering::Relaxed) {
                    let _ = child.kill();
                    break;
                }
                match child.try_wait() {
                    Ok(Some(_)) => break,
                    Ok(None) => std::thread::sleep(std::time::Duration::from_millis(20)),
                    Err(_) => break,
                }
            }
            Err(_) => break,
        }
    }
    child.wait().is_ok_and(|status| status.success())
}

/// Where the package waits between one press of "Cập nhật ngay" and the next:
/// one fixed directory under `/tmp`, private to this account, deleted once the
/// install finishes. A reboot or a /tmp clean empties it, and the next press
/// simply downloads again.
fn workspace() -> Option<PathBuf> {
    let dir = std::env::temp_dir().join("mangrs-updater");
    match std::fs::DirBuilder::new().create(&dir) {
        Ok(()) => {}
        // The directory survives between presses, so it must be ours: `create`
        // refuses to adopt an existing path, and the checks below refuse one
        // another account planted (a real directory it owns, or a symlink into
        // its own tree) before a verified package is left where it could swap
        // it and pkexec read that instead.
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            let meta = std::fs::symlink_metadata(&dir).ok()?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::MetadataExt;
                // geteuid is the only way to our own id; it touches no memory.
                if !meta.is_dir() || meta.uid() != unsafe { libc::geteuid() } {
                    return None;
                }
            }
            #[cfg(not(unix))]
            if !meta.is_dir() {
                return None;
            }
        }
        Err(_) => return None,
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // A no-op on the directory just created; here for one left behind with
        // looser bits by an older build.
        let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
    }
    Some(dir)
}

/// The demo switch: walk the update dialogs without a release or a password.
fn demo() -> bool {
    std::env::var("MANGRS_UPDATE_DEMO").is_ok_and(|v| v != "0")
}

/// Stand-in for the download: a small file under the same name, with a meter
/// that moves at a watchable pace so the dialog shows the progress bar.
fn demo_package(work: &Path, name: &str, progress: &dyn Fn(f64)) -> Result<PathBuf, String> {
    let package = work.join(name);
    std::fs::write(&package, b"demo package").map_err(|e| e.to_string())?;
    for step in [12.0, 38.0, 64.0, 88.0, 100.0] {
        progress(step);
        std::thread::sleep(std::time::Duration::from_millis(180));
    }
    Ok(package)
}

/// Whether the package already on disk is the one this release publishes, so a
/// second press of "Cập nhật ngay" installs it instead of downloading it again.
fn cached_package(package: &Path, want: &str) -> bool {
    package.is_file() && crate::gui::sha256_of(package).is_some_and(|got| got == want)
}

enum Step {
    Progress(f64),
    Done(String),
    Failed(String),
}

/// Download, verify, install. The window shows a small dialog with a cancel
/// button while the thread works, then either a toast or the fallback link.
pub(crate) fn install(anchor: &impl IsA<gtk4::Widget>, release: &update_check::Release) {
    let Some(window) = anchor
        .root()
        .and_then(|root| root.downcast::<adw::ApplicationWindow>().ok())
    else {
        return;
    };
    let os_release = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
    let glibc = std::process::Command::new("ldd")
        .arg("--version")
        .output()
        .ok()
        .and_then(|out| glibc_version(&String::from_utf8_lossy(&out.stdout)));
    let Some(format) = detect(&os_release, glibc) else {
        // Nothing we can install without guessing: the page is the honest answer.
        update_check::open_page(&release.url);
        return;
    };
    let Some(work) = workspace() else {
        update_check::open_page(&release.url);
        return;
    };

    let content = gtk4::Box::new(Orientation::Vertical, 12);
    content.set_size_request(420, -1);
    let status = gtk4::Label::new(Some(&t("update.installing_step", "Đang tải gói cài…")));
    status.set_xalign(0.0);
    content.append(&status);
    let bar = gtk4::ProgressBar::new();
    content.append(&bar);
    let dialog = adw::AlertDialog::builder()
        .heading(t("update.installing_title", "Đang tải bản mới"))
        .extra_child(&content)
        .build();
    dialog.add_response("cancel", &t("misc.cancel", "Hủy"));
    dialog.set_close_response("cancel");
    dialog.set_default_response(Some("cancel"));
    let stopped = Arc::new(AtomicBool::new(false));
    {
        let stopped = stopped.clone();
        dialog.connect_response(Some("cancel"), move |_dialog, _| {
            stopped.store(true, Ordering::Relaxed);
        });
    }
    dialog.present(Some(&window));

    let version = release.version.clone();
    let url = release.url.clone();
    let (tx, rx) = std::sync::mpsc::channel::<Step>();
    let work_for_poll = work.clone();
    let version_for_poll = version.clone();
    std::thread::spawn(move || {
        let meter_tx = tx.clone();
        let meter = move |p: f64| {
            let _ = meter_tx.send(Step::Progress(p));
        };
        let result = prepare(format, &version, &work, &stopped, &meter);
        let _ = tx.send(match result {
            Ok(path) => Step::Done(path.display().to_string()),
            Err(why) => Step::Failed(why),
        });
    });

    let window_for_poll = window.clone();
    let dialog_for_poll = dialog.clone();
    let status_for_poll = status.clone();
    let bar_for_poll = bar.clone();
    gtk4::glib::timeout_add_local(std::time::Duration::from_millis(150), move || {
        // Drain the queue so a chatty meter cannot lag the dialog behind
        // the download; the terminal states end the poll.
        loop {
            match rx.try_recv() {
                Ok(Step::Progress(p)) => {
                    bar_for_poll.set_fraction(p / 100.0);
                    status_for_poll.set_text(&format!(
                        "{} {:.0}%",
                        t("update.installing_step", "Đang tải gói cài…"),
                        p
                    ));
                }
                Ok(Step::Done(path)) => {
                    dialog_for_poll.close();
                    let hand = if demo() {
                        Ok(HandOff::Installed)
                    } else {
                        hand_off(Path::new(&path))
                    };
                    match hand {
                        Ok(HandOff::Installed) => {
                            // Installed: the copy under /tmp has done its job.
                            let _ = std::fs::remove_dir_all(&work_for_poll);
                            installed(&window_for_poll, &version_for_poll);
                        }
                        Ok(HandOff::HandedToInstaller) => {
                            // The desktop installer owns the package now: keep
                            // the copy where it can still read it, and say
                            // what happened instead of claiming the install.
                            handed_to_installer(&window_for_poll, &path);
                        }
                        Err(why) => {
                            let _ = std::fs::remove_dir_all(&work_for_poll);
                            failed(&window_for_poll, &why, &url);
                        }
                    }
                    return gtk4::glib::ControlFlow::Break;
                }
                Ok(Step::Failed(why)) => {
                    dialog_for_poll.close();
                    let _ = std::fs::remove_dir_all(&work_for_poll);
                    failed(&window_for_poll, &why, &url);
                    return gtk4::glib::ControlFlow::Break;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    return gtk4::glib::ControlFlow::Continue;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    dialog_for_poll.close();
                    return gtk4::glib::ControlFlow::Break;
                }
            }
        }
    });
}

/// Download the package and its checksum list, verify, and leave the file in
/// the cache. Runs on the worker thread, so it returns the path and nothing
/// that touches a widget.
fn prepare(
    format: Format,
    version: &str,
    work: &Path,
    stopped: &AtomicBool,
    progress: &dyn Fn(f64),
) -> Result<PathBuf, String> {
    let tool = downloader().ok_or_else(|| {
        t(
            "update.no_tool",
            "Máy không có curl hoặc wget để tải bản mới.",
        )
    })?;
    let name = asset_name(format, version);
    let package = work.join(&name);
    // The owner's demo walks the whole update flow on a broadway display,
    // where there is neither a release to download nor a password prompt to
    // answer. With MANGRS_UPDATE_DEMO set the download is a stand-in file and
    // install() treats it as installed; without it nothing here changes.
    if demo() {
        return demo_package(work, &name, progress);
    }
    let sums_path = work.join("SHA256SUMS");
    let sums_url = asset_url(version, "SHA256SUMS");
    let noop = |_: f64| {};
    let sums_ok = fetch(&tool, &sums_url, &sums_path, stopped, &noop);
    if stopped.load(Ordering::Relaxed) {
        return Err(t("misc.cancel", "Hủy"));
    }
    if !sums_ok {
        return Err(t(
            "update.no_checksums",
            "Bản phát hành này chưa có danh sách mã đối chiếu, nên không cài tự động.",
        ));
    }
    let sums = std::fs::read_to_string(&sums_path).map_err(|e| e.to_string())?;
    let want = checksum_for(&sums, &name).ok_or_else(|| {
        t(
            "update.not_published",
            "Bản phát hành này không có gói cho máy của bạn.",
        )
    })?;
    // The checksum list is fetched every time (a few hundred bytes) so the
    // verdict below is always this release's; the package is the 2 to 3 MB the
    // user should not pay twice.
    let pkg_ok = if cached_package(&package, &want) {
        progress(100.0);
        true
    } else {
        let _ = std::fs::remove_file(&package);
        fetch(
            &tool,
            &asset_url(version, &name),
            &package,
            stopped,
            progress,
        )
    };
    if stopped.load(Ordering::Relaxed) {
        let _ = std::fs::remove_file(&package);
        return Err(t("misc.cancel", "Hủy"));
    }
    if !pkg_ok {
        return Err(t(
            "update.download_failed",
            "Tải gói cài thất bại — kiểm tra mạng rồi thử lại.",
        ));
    }
    let got = crate::gui::sha256_of(&package).ok_or_else(|| {
        t(
            "update.no_sha_tool",
            "Máy không có sha256sum để kiểm tra gói tải về.",
        )
    })?;
    if got != want {
        let _ = std::fs::remove_file(&package);
        return Err(t(
            "update.bad_checksum",
            "Gói tải về không khớp mã đối chiếu — đã xoá, không cài.",
        ));
    }
    Ok(package)
}

/// How a verified package was disposed of. `Installed` ran to completion
/// here (pkexec or the tarball script); `HandedToInstaller` only opened
/// the desktop installer, which has not installed anything yet — the two
/// must not share the after-install dialog or the temp cleanup.
enum HandOff {
    Installed,
    HandedToInstaller,
}

/// Hand the verified file to whatever installs it here, and say what happens
/// next. Two of the three paths end in a password prompt owned by the system.
fn hand_off(path: &Path) -> Result<HandOff, String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    if name.ends_with(".deb") || name.ends_with(".rpm") {
        // The desktop way first: a registered package installer keeps its
        // familiar window. Machines without one (a minimal desktop, or a GIO
        // cache with no .deb/.rpm handler) got a dead-end GIO error here, so
        // the package manager runs under pkexec instead, the same privilege
        // boundary the tarball path already uses.
        let uri = gtk4::gio::File::for_path(path).uri();
        if gtk4::gio::AppInfo::launch_default_for_uri(&uri, gtk4::gio::AppLaunchContext::NONE)
            .is_ok()
        {
            return Ok(HandOff::HandedToInstaller);
        }
        let tools: &[&str] = if name.ends_with(".deb") {
            &["apt-get"]
        } else {
            &["dnf", "zypper", "yum"]
        };
        let manager = package_manager(tools).ok_or_else(|| {
            t(
                "update.no_installer",
                "Máy không có công cụ nào cài được gói này.",
            )
        })?;
        // install -y reads the same on apt-get, dnf, yum and zypper.
        let status = std::process::Command::new("pkexec")
            .arg(&manager)
            .args(["install", "-y"])
            .arg(path)
            .status()
            .map_err(|e| e.to_string())?;
        if !status.success() {
            return Err(t(
                "update.install_failed",
                "Bộ cài không chạy xong — thử lại từ trang phát hành.",
            )
            .to_string());
        }
        return Ok(HandOff::Installed);
    }
    // Arch and friends: the tarball carries a prebuilt engine and install.sh.
    let dir = path
        .parent()
        .ok_or_else(|| "no parent".to_string())?
        .join("unpacked");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let status = std::process::Command::new("tar")
        .args(["-xzf"])
        .arg(path)
        .arg("-C")
        .arg(&dir)
        .status()
        .map_err(|e| e.to_string())?;
    if !status.success() {
        return Err(t("update.unpack_failed", "Không mở được gói tarball.").to_string());
    }
    let root = std::fs::read_dir(&dir)
        .ok()
        .and_then(|mut entries| entries.next())
        .map(|entry| entry.map(|e| e.path()))
        .transpose()
        .map_err(|e| e.to_string())?
        .ok_or_else(|| t("update.unpack_failed", "Không mở được gói tarball.").to_string())?;
    let status = std::process::Command::new("pkexec")
        .arg("sh")
        .arg("-c")
        .arg(format!("cd '{}' && ./scripts/install.sh", root.display()))
        .status()
        .map_err(|e| e.to_string())?;
    if !status.success() {
        return Err(t(
            "update.install_failed",
            "Bộ cài không chạy xong — thử lại từ trang phát hành.",
        )
        .to_string());
    }
    Ok(HandOff::Installed)
}

/// Installed, and the engine still runs the previous binary: IBus holds it in
/// memory, so the panel keeps answering on the old version until it respawns.
/// The dialog says so and offers the restart, which is the user's own command
/// (`ibus restart` needs no root) followed by a fresh settings window.
fn installed(window: &adw::ApplicationWindow, version: &str) {
    let dialog = adw::AlertDialog::new(
        Some(&t("update.installed_title", "Cập nhật thành công")),
        Some(
            &t(
                "update.installed_body",
                "Hoàn tất cập nhật phiên bản {v}, khởi động lại ibus để tiếp tục sử dụng.",
            )
            .replace("{v}", version),
        ),
    );
    dialog.add_response("later", &t("update.later", "Để sau"));
    dialog.add_response("restart", &t("update.restart", "Khởi động lại"));
    dialog.set_response_appearance("restart", adw::ResponseAppearance::Suggested);
    dialog.set_close_response("later");
    let window_for = window.clone();
    dialog.connect_response(None, move |_, response| {
        if response == "restart" {
            restart_mangrs(&window_for);
        }
    });
    dialog.present(Some(window));
    style_failed_button(
        window.upcast_ref(),
        &t("update.restart", "Khởi động lại"),
        true,
    );
    style_failed_button(window.upcast_ref(), &t("update.later", "Để sau"), false);
}

/// The desktop installer has the package; nothing here installed anything
/// yet. The copy stays in /tmp for the installer to read, and the dialog
/// says where it is instead of the after-install restart offer.
fn handed_to_installer(window: &adw::ApplicationWindow, path: &str) {
    let body = format!(
        "{} {}",
        t(
            "update.handed_to_installer_body",
            "MăngRS chưa cài đặt gì. Hãy xác nhận trong cửa sổ vừa mở. Nếu cửa sổ không hiện, đường dẫn gói cài đặt là:"
        ),
        path
    );
    let dialog = adw::AlertDialog::new(
        Some(&t("update.handed_to_installer", "Đã mở gói cài")),
        Some(&body),
    );
    dialog.add_response("close", &t("update.close", "Đóng"));
    dialog.set_close_response("close");
    dialog.present(Some(window));
}

/// `ibus restart` first, then a new settings window: the running one exits
/// with the old binary, and the relaunch must outlive this process — a
/// thread would die with main() the moment the GTK loop quits — so a shell
/// waits for this PID to disappear and then execs the window.
fn restart_mangrs(window: &adw::ApplicationWindow) {
    let _ = std::process::Command::new("ibus").arg("restart").spawn();
    if let Some(exe) = std::env::current_exe().ok() {
        let _ = std::process::Command::new("sh")
            .arg("-c")
            .arg(relaunch_script(std::process::id(), &exe))
            .spawn();
    }
    if let Some(app) = window.application() {
        app.quit();
    }
}

/// The shell command that reopens the window once this process is gone.
fn relaunch_script(pid: u32, exe: &Path) -> String {
    format!(
        "while kill -0 {pid} 2>/dev/null; do sleep 0.1; done; exec '{}' -gui",
        exe.display()
    )
}

/// The one way out of a failed update: the page that lists every file. The
/// dialog carries one sentence the owner asked for whatever went wrong, so the
/// reason the worker returned is not shown.
fn failed(window: &adw::ApplicationWindow, _why: &str, page: &str) {
    let dialog = adw::AlertDialog::builder()
        .heading(t("update.failed_title", "Không cập nhật được"))
        .body(t(
            "update.failed_body",
            "Không cập nhật được vì lỗi ngoài dự kiến. Hãy thử cài lại từ trang phát hành.",
        ))
        .build();
    dialog.add_response("close", &t("update.close", "Đóng"));
    dialog.add_response("page", &t("update.open_page", "Mở trang tải"));
    dialog.set_response_appearance("page", adw::ResponseAppearance::Suggested);
    dialog.set_close_response("close");
    let page = page.to_string();
    dialog.connect_response(None, move |_, response| {
        if response == "page" {
            update_check::open_page(&page);
        }
    });
    dialog.present(Some(window));
    style_failed_button(
        window.upcast_ref(),
        &t("update.open_page", "Mở trang tải"),
        true,
    );
    style_failed_button(window.upcast_ref(), &t("update.close", "Đóng"), false);
}

fn style_failed_button(root: &gtk4::Widget, label: &str, warning: bool) -> bool {
    if let Some(btn) = root.downcast_ref::<gtk4::Button>() {
        if btn.label().as_deref() == Some(label) {
            btn.add_css_class("compact-action");
            if warning {
                btn.remove_css_class("suggested-action");
                btn.add_css_class("warning");
            }
            return true;
        }
    }
    let mut child = root.first_child();
    while let Some(c) = child {
        if style_failed_button(&c, label, warning) {
            return true;
        }
        child = c.next_sibling();
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_package_name_follows_what_the_release_publishes() {
        assert_eq!(
            asset_name(Format::Deb, "1.3.5"),
            "ibus-mangrs_1.3.5_amd64.deb"
        );
        assert_eq!(
            asset_name(Format::DebBookworm, "1.3.5"),
            "ibus-mangrs_1.3.5.bookworm_amd64.deb"
        );
        assert_eq!(
            asset_name(Format::Rpm, "1.3.5"),
            "ibus-mangrs-1.3.5-1.x86_64.rpm"
        );
        assert_eq!(
            asset_name(Format::Tar, "1.3.5"),
            "ibus-mangrs-v1.3.5-x86_64-linux.tar.gz"
        );
        let url = asset_url("1.3.5", "SHA256SUMS");
        assert!(
            url.ends_with("/v1.3.5/SHA256SUMS"),
            "the checksum list rides beside the package: {url}"
        );
        assert!(
            url.starts_with("https://") || std::env::var("MANGRS_RELEASE_URL").is_ok(),
            "a plain-http update feed is a downgrade: {url}"
        );
    }

    #[test]
    fn each_family_gets_the_package_it_can_install() {
        let deb = "ID=ubuntu\nID_LIKE=debian\n";
        assert_eq!(detect(deb, Some((2, 39))), Some(Format::Deb));
        assert_eq!(
            detect(deb, Some((2, 36))),
            Some(Format::DebBookworm),
            "Debian 12 cannot install the full package"
        );
        assert_eq!(
            detect("ID=debian\nVERSION_ID=\"12\"\n", Some((2, 36))),
            Some(Format::DebBookworm)
        );
        assert_eq!(
            detect("ID=fedora\n", Some((2, 40))),
            Some(Format::Rpm),
            "Fedora"
        );
        assert_eq!(
            detect("ID=rocky\nID_LIKE=\"rhel centos fedora\"\n", Some((2, 34))),
            Some(Format::Rpm)
        );
        assert_eq!(
            detect("ID=arch\nNAME=\"Arch Linux\"\n", Some((2, 41))),
            Some(Format::Tar),
            "Arch installs from the tarball"
        );
        assert_eq!(
            detect("ID=manjaro\nID_LIKE=arch\n", Some((2, 39))),
            Some(Format::Tar)
        );
        // A distro we have never tested gets the page, not a package that may
        // not install.
        assert_eq!(detect("ID=gentoo\n", Some((2, 40))), None);
    }

    #[test]
    fn glibc_is_read_from_the_ldd_headline() {
        assert_eq!(
            glibc_version("ldd (GNU libc) 2.39\nCopyright (C) 2024 Free Software Foundation"),
            Some((2, 39))
        );
        assert_eq!(
            glibc_version("ldd (Ubuntu GLIBC 2.35-0ubuntu3) 2.35"),
            Some((2, 35))
        );
        assert_eq!(glibc_version(""), None);
    }

    #[test]
    fn the_checksum_is_taken_only_for_the_file_we_asked_for() {
        let deb = "a".repeat(64);
        let rpm = "b".repeat(64);
        let sums =
            format!("{deb}  ibus-mangrs_1.3.5_amd64.deb\n{rpm}  ibus-mangrs-1.3.5-1.x86_64.rpm\n");
        assert_eq!(
            checksum_for(&sums, "ibus-mangrs_1.3.5_amd64.deb").as_deref(),
            Some(deb.as_str())
        );
        assert_eq!(
            checksum_for(&sums, "ibus-mangrs-1.3.5-1.x86_64.rpm").as_deref(),
            Some(rpm.as_str())
        );
        assert_eq!(checksum_for(&sums, "ibus-mangrs_9.9.9_amd64.deb"), None);
        // A truncated digest is not a match: it would pass any file.
        let short = format!("abcd  ibus-mangrs_1.3.5_amd64.deb\n");
        assert_eq!(checksum_for(&short, "ibus-mangrs_1.3.5_amd64.deb"), None);
    }

    #[test]
    fn the_fallback_drives_the_first_package_manager_it_finds() {
        let bin = std::env::temp_dir().join(format!("mangrs-test-pm-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&bin);
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join("dnf"), "").unwrap();
        std::fs::write(bin.join("apt-get"), "").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            for tool in ["dnf", "apt-get"] {
                std::fs::set_permissions(bin.join(tool), std::fs::Permissions::from_mode(0o755))
                    .unwrap();
            }
        }
        let path_env = bin.display().to_string();
        assert_eq!(
            package_manager_in(&path_env, &["apt-get"]),
            Some(bin.join("apt-get")),
            "the Debian family drives apt-get"
        );
        assert_eq!(
            package_manager_in(&path_env, &["dnf", "zypper", "yum"]),
            Some(bin.join("dnf")),
            "the first tool on PATH wins"
        );
        assert_eq!(
            package_manager_in(&path_env, &["zypper"]),
            None,
            "a missing manager is no manager"
        );
        let _ = std::fs::remove_dir_all(&bin);
    }

    #[test]
    fn the_meter_parser_reads_both_downloaders() {
        assert_eq!(
            percent_in("######################################## 100.0%"),
            Some(100.0)
        );
        assert_eq!(percent_in(" 3450K .......... 43% 1.2M 3s"), Some(43.0));
        assert_eq!(
            percent_in("curl: (22) The requested URL returned error: 404"),
            None
        );
        assert_eq!(percent_in("no meter here"), None);
        assert_eq!(percent_in("%"), None);
    }

    #[test]
    fn the_relaunch_waits_for_this_process_to_disappear() {
        let script = relaunch_script(1234, Path::new("/usr/bin/ibus-engine-mangrs"));
        assert_eq!(
            script,
            "while kill -0 1234 2>/dev/null; do sleep 0.1; done; exec '/usr/bin/ibus-engine-mangrs' -gui",
            "the wait is on this pid and the window is exec'd, not kept as a child"
        );
    }

    #[test]
    fn workspace_is_one_private_directory_that_a_second_press_reuses() {
        let first = workspace().expect("workspace");
        let second = workspace().expect("workspace again");
        assert_eq!(first, second, "one fixed directory holds every download");
        assert_eq!(
            first.file_name().unwrap(),
            "mangrs-updater",
            "the name is the one the owner asks for"
        );
        let meta = std::fs::symlink_metadata(&first).unwrap();
        assert!(
            !meta.file_type().is_symlink(),
            "{} must be a real directory, not a planted link",
            first.display()
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                meta.permissions().mode() & 0o777,
                0o700,
                "{} must be private",
                first.display()
            );
        }
        let _ = std::fs::remove_dir_all(&first);
    }

    #[test]
    fn the_demo_stand_in_package_reports_a_full_meter() {
        let dir = std::env::temp_dir().join(format!("mangrs-demo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let seen = std::cell::RefCell::new(Vec::new());
        let meter = |p: f64| seen.borrow_mut().push(p);
        let path = demo_package(&dir, "ibus-mangrs_9.9.9_amd64.deb", &meter).expect("stand-in");
        assert!(
            path.starts_with(&dir),
            "the stand-in waits in the workspace"
        );
        assert_eq!(path.file_name().unwrap(), "ibus-mangrs_9.9.9_amd64.deb");
        assert!(
            path.is_file(),
            "the demo writes a real file to install from"
        );
        let steps = seen.borrow();
        assert_eq!(steps.last().copied(), Some(100.0), "the meter ends at 100");
        assert!(
            steps.windows(2).all(|w| w[0] < w[1]),
            "the meter only moves forward: {steps:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_verified_package_on_disk_is_not_downloaded_again() {
        let dir = std::env::temp_dir().join(format!("mangrs-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let package = dir.join("ibus-mangrs_1.3.8_amd64.deb");
        std::fs::write(&package, b"package bytes").unwrap();
        let want = crate::gui::sha256_of(&package).expect("sha256sum");
        assert!(
            cached_package(&package, &want),
            "the file matches its published hash, so the download is skipped"
        );
        assert!(
            !cached_package(&package, &"0".repeat(64)),
            "a file that does not match is downloaded again"
        );
        assert!(
            !cached_package(&dir.join("missing.deb"), &want),
            "nothing on disk means a download"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tool_lookup_skips_empty_segments_and_non_executables() {
        let bin = std::env::temp_dir().join(format!("mangrs-toolpath-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&bin);
        std::fs::create_dir_all(&bin).unwrap();
        let curl = bin.join("curl");
        std::fs::write(&curl, b"").unwrap();
        let path_env = bin.display().to_string();
        assert_eq!(
            crate::gui::tool_on_path_in(&path_env, "curl"),
            None,
            "a non-executable file is not a tool"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&curl, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        assert_eq!(
            crate::gui::tool_on_path_in(&path_env, "curl"),
            Some(curl.clone())
        );
        let with_empty = format!(":{path_env}");
        assert_eq!(
            crate::gui::tool_on_path_in(&with_empty, "curl"),
            Some(curl),
            "an empty segment must not become the current directory"
        );
        assert_eq!(crate::gui::tool_on_path_in("", "curl"), None);
        let _ = std::fs::remove_dir_all(&bin);
    }

    #[test]
    fn fetch_cancel_kills_a_stalled_download() {
        let Some(curl) = super::super::tool_on_path("curl") else {
            eprintln!("skip: no curl on PATH");
            return;
        };
        // A server that accepts and never answers: without the poll-and-kill
        // loop this fetch would sit in a blocking read until curl's own
        // max-time (600 s) ran out.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            let _ = listener.accept();
            std::thread::sleep(std::time::Duration::from_secs(60));
        });
        let stopped = std::sync::atomic::AtomicBool::new(true);
        let out = std::env::temp_dir().join(format!("mangrs-fetch-cancel-{}", std::process::id()));
        let t0 = std::time::Instant::now();
        let ok = fetch(
            &curl,
            &format!("http://{addr}/pkg"),
            &out,
            &stopped,
            &|_| {},
        );
        let elapsed = t0.elapsed();
        let _ = std::fs::remove_file(&out);
        assert!(!ok, "a cancelled download is not a success");
        assert!(
            elapsed < std::time::Duration::from_secs(10),
            "cancel must kill the child at once: {elapsed:?}"
        );
    }
}

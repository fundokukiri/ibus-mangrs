// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Downloading the prediction model from the settings window.
//!
//! The engine reads the model from the user's config directory only
//! (`predict::located_path`), so this needs no root: fetch the parts, join them,
//! verify the size, and move the result into place. Everything that decides —
//! part names, which downloader exists, joining — is a pure function with a
//! test; only `offer` and `run` touch widgets.

use super::*;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub(super) const FILE_NAME: &str = "mangrs-ngram-v1.1.bin";
pub(super) const PARTS: usize = 96;
const PART_BYTES: u64 = 1_048_576;
const LAST_PART_BYTES: u64 = 385_134;
/// What the parts add up to. A truncated or missing part is caught here and
/// never replaces a working model.
pub(super) const TOTAL_BYTES: u64 = PART_BYTES * (PARTS as u64 - 1) + LAST_PART_BYTES;
/// SHA-256 of the joined v1.1 file (all 96 parts in order). The size check
/// alone lets same-size swapped or damaged parts through; this pins the
/// exact bytes the parts must join to.
pub(super) const MODEL_SHA256: &str =
    "c1b5e099d4dc331bea3930a843f1aff29d70729270bb58997544a9cc0ba3df31";
const BASE_URL: &str = "https://raw.githubusercontent.com/fundokukiri/ibus-mangrs-model/main/model";
/// Parts fetched at once. One at a time cost 131 s for the whole file and six took
/// 18 s on the same connection; six is also far below anything the CDN answers
/// with a refusal, which twenty-four at once did not either.
pub(super) const CONCURRENCY: usize = 6;

/// Who downloads next: the lowest untouched part, and one retry for a part that
/// failed. Pure, so the ordering is testable without a network.
pub(super) struct Queue {
    next: usize,
    parts: usize,
    retries: Vec<usize>,
    spent: Vec<bool>,
}

impl Queue {
    pub(super) fn new(parts: usize) -> Self {
        Self {
            next: 0,
            parts,
            retries: Vec::new(),
            spent: vec![false; parts],
        }
    }

    /// The part to start now: a queued retry first, then the next untouched one.
    pub(super) fn take(&mut self) -> Option<usize> {
        if let Some(index) = self.retries.pop() {
            return Some(index);
        }
        if self.next < self.parts {
            let index = self.next;
            self.next += 1;
            return Some(index);
        }
        None
    }

    /// Queue the single retry a part is allowed; false when it is already spent.
    pub(super) fn failed(&mut self, index: usize) -> bool {
        if self.spent.get(index).copied().unwrap_or(true) {
            return false;
        }
        self.spent[index] = true;
        self.retries.push(index);
        true
    }

    pub(super) fn empty(&self) -> bool {
        self.next >= self.parts && self.retries.is_empty()
    }
}

/// Where the engine looks: the `model` folder beside `config.toml`. No root
/// needed, and `uninstall.sh` leaves a user's own model alone.
pub(super) fn target_path() -> Option<PathBuf> {
    crate::user_dirs::config_dir().map(|dir| dir.join("ibus-mangrs").join("model").join(FILE_NAME))
}

pub(super) fn part_name(index: usize) -> String {
    format!("{FILE_NAME}.part{index:03}")
}

pub(super) fn part_url(index: usize) -> String {
    format!("{BASE_URL}/{}", part_name(index))
}

/// curl when it is there, wget otherwise: `install-online.sh` already assumes
/// one of them, and an HTTP client crate is not worth adding for fourteen files
/// fetched once.
pub(super) fn downloader(path_env: &str) -> Option<PathBuf> {
    super::super::tool_on_path_in(path_env, "curl")
        .or_else(|| super::super::tool_on_path_in(path_env, "wget"))
}

/// The name the argument list is chosen by: the resolved path's last segment.
pub(super) fn tool_name(tool: &Path) -> String {
    tool.file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default()
}

pub(super) fn download_args(tool: &str, url: &str, out: &Path) -> Option<Vec<String>> {
    let out = out.display().to_string();
    match tool {
        "curl" => Some(vec![
            "-fsSL".to_string(),
            "--retry".to_string(),
            "3".to_string(),
            // A part that stalls (server accepts, sends nothing) must fail
            // into the one retry instead of hanging the dialog forever.
            "--connect-timeout".to_string(),
            "15".to_string(),
            "--max-time".to_string(),
            "600".to_string(),
            "--speed-limit".to_string(),
            "1024".to_string(),
            "--speed-time".to_string(),
            "30".to_string(),
            "-o".to_string(),
            out,
            url.to_string(),
        ]),
        "wget" => Some(vec![
            "-q".to_string(),
            "--connect-timeout=15".to_string(),
            "--read-timeout=30".to_string(),
            "--tries=3".to_string(),
            "-O".to_string(),
            out,
            url.to_string(),
        ]),
        _ => None,
    }
}

/// Joins the parts in order into `out`, returning how many bytes landed there.
pub(super) fn join(parts: &[PathBuf], out: &Path) -> std::io::Result<u64> {
    let mut file = std::fs::File::create(out)?;
    let mut total = 0u64;
    for part in parts {
        let bytes = std::fs::read(part)?;
        total += bytes.len() as u64;
        file.write_all(&bytes)?;
    }
    file.flush()?;
    Ok(total)
}

/// Asks first, then downloads. Called when the user turns suggestions on and no
/// model is installed. `anchor` only locates the window and its toast host.
pub(crate) fn offer(
    anchor: &impl IsA<gtk4::Widget>,
    overlay: &adw::ToastOverlay,
    revert: Rc<dyn Fn()>,
) {
    // `MANGRS_MODEL_MISSING=1` pretends the model is gone: a machine that has it
    // installed could otherwise never see this dialog to check it, and the tests
    // drive the same path.
    let pretend_missing = std::env::var("MANGRS_MODEL_MISSING").as_deref() == Ok("1");
    if !pretend_missing && crate::predict::located_path().is_some() {
        return;
    }
    let Some(parent) = window_of(anchor) else {
        return;
    };
    let dialog = adw::AlertDialog::builder()
        .heading(t("model.ask_title", "Chưa có mô hình gợi ý từ"))
        .body(t(
            "model.ask_body",
            "Gợi ý từ cần một tệp model khoảng 100 MB, tải một lần từ kho của MăngRS.",
        ))
        .build();
    dialog.add_response("later", &t("model.ask_later", "Để sau"));
    dialog.add_response("install", &t("model.ask_install", "Tải về"));
    dialog.set_response_appearance("install", adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some("later"));
    dialog.set_close_response("later");
    let parent_for_answer = parent.clone();
    let overlay_for_answer = overlay.clone();
    dialog.connect_response(None, move |_, response| {
        if response == "install" {
            run(&parent_for_answer, &overlay_for_answer, revert.clone());
        } else {
            // "Để sau" leaves no model behind, so the switch goes back.
            revert();
        }
    });
    dialog.present(Some(&parent));
}

/// The window the dialog presents over, found from any widget inside it.
fn window_of(anchor: &impl IsA<gtk4::Widget>) -> Option<adw::ApplicationWindow> {
    anchor
        .root()
        .and_then(|root| root.downcast::<adw::ApplicationWindow>().ok())
}

/// Downloads without asking: the Debug page's own button.
#[allow(dead_code)]
pub(crate) fn start(anchor: &impl IsA<gtk4::Widget>, overlay: &adw::ToastOverlay) {
    if let Some(parent) = window_of(anchor) {
        run(&parent, overlay, Rc::new(|| {}));
    }
}

/// What the worker sends back to the window: a part finished, or the result.
enum Msg {
    Part(usize),
    Done(Result<PathBuf, String>),
}

/// The download itself: a small dialog with a progress line and a cancel
/// button, and the work on a thread that reports through a channel — GTK
/// widgets are not `Send`, so the thread never touches one.
fn run(parent: &adw::ApplicationWindow, overlay: &adw::ToastOverlay, revert: Rc<dyn Fn()>) {
    let dialog = adw::Dialog::builder()
        .title(t("model.progress_title", "Đang tải mô hình gợi ý từ"))
        .content_width(420)
        .build();
    let content = gtk4::Box::new(Orientation::Vertical, 12);
    content.set_margin_top(24);
    content.set_margin_bottom(24);
    content.set_margin_start(24);
    content.set_margin_end(24);
    let status = gtk4::Label::new(Some(&t("model.progress_starting", "Đang chuẩn bị…")));
    status.set_xalign(0.0);
    let bar = gtk4::ProgressBar::new();
    bar.set_show_text(false);
    let cancel = gtk4::Button::with_label(&t("model.cancel", "Huỷ"));
    content.append(&status);
    content.append(&bar);
    content.append(&cancel);
    dialog.set_child(Some(&content));

    let stopped = Arc::new(AtomicBool::new(false));
    // Set once the download reported its own result: a dialog closed after that
    // is not a cancel and must not undo what the user just got.
    let settled = Arc::new(AtomicBool::new(false));
    {
        let stopped = stopped.clone();
        let dialog = dialog.clone();
        let revert = revert.clone();
        cancel.connect_clicked(move |_| {
            stopped.store(true, Ordering::Relaxed);
            revert();
            dialog.close();
        });
    }
    {
        // Closing the window is a cancel too: leaving the switch on would claim
        // suggestions that have no model behind them.
        let stopped = stopped.clone();
        let settled = settled.clone();
        let revert = revert.clone();
        dialog.connect_closed(move |_| {
            if !settled.load(Ordering::Relaxed) {
                stopped.store(true, Ordering::Relaxed);
                revert();
            }
        });
    }
    dialog.present(Some(parent));

    let (tx, rx) = std::sync::mpsc::channel::<Msg>();
    let target = match target_path() {
        Some(path) => path,
        None => {
            let toast = adw::Toast::new(&t(
                "model.error_no_config",
                "không xác định được thư mục cấu hình.",
            ));
            overlay.add_toast(toast);
            dialog.close();
            return;
        }
    };
    let path_env = std::env::var("PATH").unwrap_or_default();
    let stopped_for_work = stopped.clone();
    let progress_tx = tx.clone();
    std::thread::spawn(move || {
        let outcome = fetch(
            &stopped_for_work,
            &target,
            &path_env,
            MODEL_SHA256,
            |done, _total| {
                let _ = progress_tx.send(Msg::Part(done));
            },
        );
        let _ = tx.send(Msg::Done(outcome));
    });

    let dialog_for_poll = dialog.clone();
    let overlay_for_poll = overlay.clone();
    let settled_for_poll = settled.clone();
    let revert_for_poll = revert.clone();
    gtk4::glib::timeout_add_local(std::time::Duration::from_millis(80), move || {
        let tick = drain(&rx);
        if let Some(done) = tick.part {
            // A percentage reads at a glance; the part numbers only said how
            // far along the script was.
            let percent = done * 100 / PARTS;
            status.set_text(
                &t("model.progress_percent", "Đang tải model… {n}%")
                    .replace("{n}", &percent.to_string()),
            );
            bar.set_fraction(done as f64 / PARTS as f64);
        }
        let Some(outcome) = tick.outcome else {
            return gtk4::glib::ControlFlow::Continue;
        };
        settled_for_poll.store(true, Ordering::Relaxed);
        dialog_for_poll.close();
        let message = match outcome {
            Ok(path) => format!(
                "{} {}",
                t("model.done", "Đã cài mô hình gợi ý từ:"),
                path.display()
            ),
            Err(why) => {
                // Nothing was installed, so the switch must not stay on.
                revert_for_poll();
                format!("{} {}", t("model.failed", "Không tải được model:"), why)
            }
        };
        let toast = adw::Toast::new(&message);
        toast.set_timeout(6);
        overlay_for_poll.add_toast(toast);
        gtk4::glib::ControlFlow::Break
    });
}

/// What one poll tick learned: the part to show, and whether the download
/// reported its result. A tick that learned nothing is not an end — an early
/// poll that stopped on a quiet tick left the dialog open at "1/96" forever.
#[derive(Default)]
struct Tick {
    part: Option<usize>,
    outcome: Option<Result<PathBuf, String>>,
}

fn drain(rx: &std::sync::mpsc::Receiver<Msg>) -> Tick {
    let mut tick = Tick::default();
    while let Ok(message) = rx.try_recv() {
        match message {
            Msg::Part(done) => tick.part = Some(done),
            Msg::Done(outcome) => tick.outcome = Some(outcome),
        }
    }
    tick
}

/// Fetch every part, six at a time, and report the count finished. Returns the
/// sentence for the user when anything went wrong; the parts it did write are
/// removed by the caller.
fn download_parts(
    tool: &Path,
    name: &str,
    dir: &Path,
    stopped: &AtomicBool,
    progress: &mut impl FnMut(usize, usize),
) -> Option<String> {
    let mut queue = Queue::new(PARTS);
    let mut slots: Vec<Option<(usize, std::process::Child)>> =
        (0..CONCURRENCY).map(|_| None).collect();
    let mut finished = 0usize;
    let mut failure: Option<String> = None;
    let no_tool = || t("model.error_no_tool", "máy không có curl hoặc wget để tải.");
    let no_network = || t("model.error_network", "kết nối tới kho model thất bại.");

    while finished < PARTS && failure.is_none() {
        if stopped.load(Ordering::Relaxed) {
            failure = Some(t("model.error_cancelled", "đã huỷ."));
            break;
        }
        for slot in slots.iter_mut() {
            if slot.is_some() {
                continue;
            }
            let Some(index) = queue.take() else { break };
            let out = dir.join(part_name(index));
            let Some(args) = download_args(name, &part_url(index), &out) else {
                failure = Some(no_tool());
                break;
            };
            match std::process::Command::new(tool).args(&args).spawn() {
                Ok(child) => *slot = Some((index, child)),
                Err(error) => {
                    failure = Some(error.to_string());
                    break;
                }
            }
        }
        for slot in slots.iter_mut() {
            let Some((index, child)) = slot.as_mut() else {
                continue;
            };
            match child.try_wait() {
                Ok(Some(status)) if status.success() => {
                    finished += 1;
                    progress(finished, PARTS);
                    *slot = None;
                }
                Ok(Some(status)) => {
                    let index = *index;
                    *slot = None;
                    // A dead child leaves a short part behind; the retry overwrites
                    // it, and a second failure ends the download rather than
                    // installing a truncated model.
                    if !status.success() && !queue.failed(index) {
                        failure = Some(no_network());
                    }
                }
                Ok(None) => {}
                Err(error) => {
                    failure = Some(error.to_string());
                }
            }
        }
        // Nothing in flight and nothing left to start, yet parts are missing: the
        // worker would sleep forever, so end the download instead of hanging the
        // dialog.
        if failure.is_none()
            && finished < PARTS
            && queue.empty()
            && slots.iter().all(|slot| slot.is_none())
        {
            failure = Some(no_network());
        }
        if failure.is_none() {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }

    for slot in slots.iter_mut() {
        if let Some((_, mut child)) = slot.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
    failure
}

/// Download every part, join them, and move the result into place. Returns the
/// installed path or the sentence shown to the user.
fn fetch(
    stopped: &AtomicBool,
    target: &Path,
    path_env: &str,
    expected_sha256: &str,
    mut progress: impl FnMut(usize, usize),
) -> Result<PathBuf, String> {
    let tool = downloader(path_env)
        .ok_or_else(|| t("model.error_no_tool", "máy không có curl hoặc wget để tải."))?;
    // Unique per call: two downloads (or two tests) must not share a scratch
    // directory, or one removes the parts the other is joining.
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    let dir = std::env::temp_dir().join(format!("mangrs-model-{}-{}", std::process::id(), stamp));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    let parts: Vec<PathBuf> = (0..PARTS).map(|index| dir.join(part_name(index))).collect();
    progress(0, PARTS);
    if let Some(why) = download_parts(&tool, &tool_name(&tool), &dir, stopped, &mut progress) {
        let _ = std::fs::remove_dir_all(&dir);
        return Err(why);
    }

    let joined = dir.join(FILE_NAME);
    let bytes = join(&parts, &joined).map_err(|e| e.to_string())?;
    if bytes != TOTAL_BYTES {
        let _ = std::fs::remove_dir_all(&dir);
        return Err(t(
            "model.error_size",
            "tệp tải về nhỏ hơn dung lượng dự kiến, thử lại sau.",
        ));
    }
    // Same-size damage (swapped or flipped parts) passes the size check
    // above; the digest pins the exact bytes this version must join to. A
    // mismatch never reaches the target, so a working model survives.
    if crate::gui::sha256_of(&joined).as_deref() != Some(expected_sha256) {
        let _ = std::fs::remove_dir_all(&dir);
        return Err(t(
            "model.error_checksum",
            "tệp tải về không khớp mã đối chiếu, thử lại sau.",
        ));
    }

    if let Some(dir) = target.parent() {
        // A folder an older install left owned by root lands here: say so
        // instead of passing on a bare io error.
        std::fs::create_dir_all(dir).map_err(|_| {
            t(
                "model.error_cannot_write",
                "không ghi được vào thư mục model — kiểm tra quyền của ~/.config/ibus-mangrs",
            )
        })?;
    }
    // Stage beside the target, then rename over it: the rename is atomic
    // and leaves the old inode (which the engine may have mmap'ed)
    // untouched. Copying straight onto the target would truncate that
    // inode in place — the temp dir usually sits on another filesystem
    // (tmpfs vs the config dir), so a direct rename from there almost
    // always failed and fell back to exactly that copy.
    let staging = target.with_file_name(format!("{FILE_NAME}.tmp"));
    if let Err(e) = std::fs::copy(&joined, &staging) {
        let _ = std::fs::remove_file(&staging);
        return Err(e.to_string());
    }
    if let Err(e) = std::fs::rename(&staging, target) {
        let _ = std::fs::remove_file(&staging);
        return Err(e.to_string());
    }
    let _ = std::fs::remove_dir_all(&dir);
    Ok(target.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The download tests share nothing but /tmp; running them one at a time
    /// keeps a failing tool from one test out of another's readings.
    static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn a_tick_of_progress_alone_is_not_the_end() {
        // Reported from a real download: the poll used to stop on its first
        // quiet tick, so the dialog sat at "1/96" while the rest downloaded.
        let (tx, rx) = std::sync::mpsc::channel();
        tx.send(Msg::Part(0)).unwrap();
        let tick = drain(&rx);
        assert_eq!(tick.part, Some(0));
        assert!(
            tick.outcome.is_none(),
            "progress alone must keep the poll running"
        );
        let quiet = drain(&rx);
        assert_eq!(quiet.part, None);
        assert!(
            quiet.outcome.is_none(),
            "an empty tick must keep it running too"
        );
    }

    #[test]
    fn only_the_result_ends_the_poll() {
        let (tx, rx) = std::sync::mpsc::channel();
        tx.send(Msg::Part(94)).unwrap();
        tx.send(Msg::Done(Err("huỷ".to_string()))).unwrap();
        let tick = drain(&rx);
        assert_eq!(tick.part, Some(94));
        assert_eq!(tick.outcome.expect("the result").unwrap_err(), "huỷ");
    }

    #[test]
    fn the_size_added_up_matches_the_published_parts() {
        assert_eq!(TOTAL_BYTES, 99_999_854);
    }

    #[test]
    fn parts_are_zero_padded_so_they_sort_and_download_in_order() {
        assert_eq!(part_name(0), "mangrs-ngram-v1.1.bin.part000");
        assert_eq!(part_name(9), "mangrs-ngram-v1.1.bin.part009");
        assert_eq!(part_name(95), "mangrs-ngram-v1.1.bin.part095");
        assert!(part_url(95).ends_with("/model/mangrs-ngram-v1.1.bin.part095"));
    }

    #[test]
    fn curl_wins_over_wget_and_an_unknown_tool_is_refused() {
        let _serial = SERIAL.lock().unwrap_or_else(|p| p.into_inner());
        let dir = std::env::temp_dir().join(format!("mangrs-tools-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.display().to_string();
        assert_eq!(downloader(&path), None);
        let make_executable = |name: &str| {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(dir.join(name), std::fs::Permissions::from_mode(0o755))
                    .unwrap();
            }
        };
        std::fs::write(dir.join("wget"), b"").unwrap();
        make_executable("wget");
        assert_eq!(tool_name(&downloader(&path).unwrap()), "wget");
        std::fs::write(dir.join("curl"), b"").unwrap();
        make_executable("curl");
        assert_eq!(tool_name(&downloader(&path).unwrap()), "curl");
        assert_eq!(
            download_args("curl", "u", Path::new("/t")),
            Some(vec![
                "-fsSL".to_string(),
                "--retry".to_string(),
                "3".to_string(),
                "--connect-timeout".to_string(),
                "15".to_string(),
                "--max-time".to_string(),
                "600".to_string(),
                "--speed-limit".to_string(),
                "1024".to_string(),
                "--speed-time".to_string(),
                "30".to_string(),
                "-o".to_string(),
                "/t".to_string(),
                "u".to_string(),
            ])
        );
        assert!(download_args("wget", "u", Path::new("/t"))
            .unwrap()
            .contains(&"-O".to_string()));
        assert_eq!(download_args("cp", "u", Path::new("/t")), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn joining_keeps_the_parts_in_order_and_counts_them() {
        let _serial = SERIAL.lock().unwrap_or_else(|p| p.into_inner());
        let dir = std::env::temp_dir().join(format!("mangrs-join-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut parts = Vec::new();
        for (index, text) in ["aaa", "bb", "c"].iter().enumerate() {
            let part = dir.join(part_name(index));
            std::fs::write(&part, text).unwrap();
            parts.push(part);
        }
        let joined = dir.join("joined.bin");
        assert_eq!(join(&parts, &joined).unwrap(), 6);
        assert_eq!(std::fs::read_to_string(&joined).unwrap(), "aaabbc");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A fake `curl` that writes a sparse file of the size its `-o` path asks
    /// for: the parts carry the real sizes, so the size check is the real one
    /// without downloading a hundred megabytes in a test.
    fn fake_curl(dir: &Path) -> String {
        let tool = dir.join("curl");
        let script = r#"#!/bin/sh
out=""
prev=""
for a in "$@"; do
  if [ "$prev" = "-o" ]; then out="$a"; fi
  prev="$a"
done
case "$out" in
*part095*) size=385134 ;;
*) size=1048576 ;;
esac
head -c 0 /dev/zero > "$out"
truncate -s "$size" "$out"
"#;
        std::fs::write(&tool, script).unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o755)).unwrap();
        dir.display().to_string()
    }

    /// SHA-256 of the all-zero file the fake curl's parts join to, so the
    /// success path can pass a real expected digest instead of the pin.
    fn zeros_sha256(dir: &Path) -> String {
        let path = dir.join("zeros.bin");
        let file = std::fs::File::create(&path).unwrap();
        file.set_len(TOTAL_BYTES).unwrap();
        drop(file);
        crate::gui::sha256_of(&path).expect("sha256sum reads the zero file")
    }

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("mangrs-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_complete_download_lands_at_the_target() {
        let _serial = SERIAL.lock().unwrap_or_else(|p| p.into_inner());
        let dir = scratch("fetch-ok");
        let path_env = fake_curl(&dir);
        let target = dir.join("ibus-mangrs").join(FILE_NAME);
        let mut seen = Vec::new();
        let zeros = zeros_sha256(&dir);
        let outcome = fetch(
            &AtomicBool::new(false),
            &target,
            &path_env,
            &zeros,
            |part, all| {
                seen.push((part, all));
            },
        );
        let path = outcome.expect("the download succeeds");
        assert_eq!(path, target);
        assert_eq!(std::fs::metadata(&target).unwrap().len(), TOTAL_BYTES);
        // A pool has no "current part", so the reports are a finished count: one
        // leading zero for the dialog, then one per part.
        assert_eq!(
            seen.len(),
            PARTS + 1,
            "a leading zero, then one report per part"
        );
        assert_eq!(seen.first(), Some(&(0, PARTS)));
        assert_eq!(seen.last(), Some(&(PARTS, PARTS)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_short_part_is_refused_and_nothing_lands() {
        let _serial = SERIAL.lock().unwrap_or_else(|p| p.into_inner());
        let dir = scratch("fetch-short");
        let tool = dir.join("curl");
        // Half the bytes the last part should carry.
        std::fs::write(
            &tool,
            "#!/bin/sh\nwhile [ $# -gt 0 ]; do\nif [ \"$1\" = \"-o\" ]; then out=$2; shift 2; else shift; fi\ndone\nhead -c 0 /dev/zero > \"$out\"\ntruncate -s 1000 \"$out\"\n",
        )
        .unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o755)).unwrap();
        let target = dir.join("ibus-mangrs").join(FILE_NAME);
        let outcome = fetch(
            &AtomicBool::new(false),
            &target,
            &dir.display().to_string(),
            &"0".repeat(64),
            |_, _| {},
        );
        assert!(outcome.is_err());
        assert!(
            !target.exists(),
            "a short download never replaces the model"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_wrong_checksum_is_refused_and_the_old_model_survives() {
        let _serial = SERIAL.lock().unwrap_or_else(|p| p.into_inner());
        let dir = scratch("fetch-badhash");
        let path_env = fake_curl(&dir);
        let target = dir.join("ibus-mangrs").join(FILE_NAME);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::write(&target, b"old-model").unwrap();
        // Complete sizes, wrong bytes: the digest must refuse the join and
        // leave the working model exactly as it was.
        let outcome = fetch(
            &AtomicBool::new(false),
            &target,
            &path_env,
            &"0".repeat(64),
            |_, _| {},
        );
        assert!(outcome.is_err());
        assert_eq!(std::fs::read(&target).unwrap(), b"old-model");
        assert!(
            !target.with_file_name(format!("{FILE_NAME}.tmp")).exists(),
            "no staging file is left behind"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cancelling_stops_before_the_first_part() {
        let _serial = SERIAL.lock().unwrap_or_else(|p| p.into_inner());
        let dir = scratch("fetch-cancel");
        let path_env = fake_curl(&dir);
        let target = dir.join("ibus-mangrs").join(FILE_NAME);
        let outcome = fetch(
            &AtomicBool::new(true),
            &target,
            &path_env,
            &"0".repeat(64),
            |_, _| {},
        );
        assert!(outcome.is_err());
        assert!(!target.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_target_sits_where_the_engine_looks_first() {
        let path = target_path().expect("a config directory");
        assert!(path.ends_with(FILE_NAME));
        assert!(
            path.parent().unwrap().ends_with("ibus-mangrs/model"),
            "the engine reads ~/.config/ibus-mangrs/model, not the folder beside config.toml"
        );
        assert_eq!(
            Some(path.parent().unwrap().to_path_buf()),
            crate::predict::model_dir(),
            "the download must land in the one folder the engine reads"
        );
    }

    #[test]
    fn the_queue_hands_out_every_part_once() {
        let mut queue = Queue::new(3);
        assert_eq!(queue.take(), Some(0));
        assert_eq!(queue.take(), Some(1));
        assert_eq!(queue.take(), Some(2));
        assert_eq!(
            queue.take(),
            None,
            "a finished queue keeps handing out nothing"
        );
        assert!(queue.empty());
    }

    #[test]
    fn a_failed_part_gets_exactly_one_retry() {
        let mut queue = Queue::new(2);
        assert_eq!(queue.take(), Some(0));
        assert!(queue.failed(0), "the first failure queues a retry");
        assert_eq!(
            queue.take(),
            Some(0),
            "the retry comes before the next part"
        );
        assert!(!queue.failed(0), "a second failure is final");
        assert_eq!(queue.take(), Some(1));
        assert_eq!(queue.take(), None);
        assert!(queue.empty());
    }

    #[test]
    fn the_queue_never_starts_more_than_the_limit_at_once() {
        // The download loop tops up while it has a free slot; this is that check
        // without spawning anything.
        let limit = CONCURRENCY;
        let mut queue = Queue::new(PARTS);
        let mut running = 0usize;
        let mut started = 0usize;
        loop {
            while running < limit {
                match queue.take() {
                    Some(_) => {
                        running += 1;
                        started += 1;
                    }
                    None => break,
                }
            }
            assert!(running <= limit, "the pool outgrew its slots");
            if running == 0 {
                break;
            }
            running -= 1;
        }
        assert_eq!(started, PARTS, "every part is started exactly once");
        assert!(queue.empty());
    }
}

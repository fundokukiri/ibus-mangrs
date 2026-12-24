// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Is there a newer release than the build in this window?
//!
//! The website (`mangrs-site/version.json`, deployed by Cloudflare Pages) is the
//! source: one static file, no API limit, and the release notes can say what the
//! release says. The check runs on a thread when the window is built, at most
//! once a day, and quietly does nothing when the network, the file or the JSON
//! is not there — a missing answer must never turn into an error on screen.

use super::*;
use serde::{Deserialize, Serialize};

pub(crate) const SITE_URL: &str = "https://mangrs.fundoku.io.vn/version.json";
/// How long an answer stays good: a window opened twenty times in a day asks
/// the network once.
const FRESH_SECS: u64 = 60 * 60;
const TIMEOUT_SECS: &str = "5";

#[derive(Deserialize, Serialize, Clone, Debug)]
pub(crate) struct Release {
    pub(crate) version: String,
    #[serde(default)]
    pub(crate) url: String,
    #[serde(default)]
    pub(crate) notes: String,
}

/// What the last check learned, kept between windows.
#[derive(Deserialize, Serialize, Clone, Debug, Default)]
struct Cache {
    checked: u64,
    latest: String,
    url: String,
}

pub(crate) fn current_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// `1.3.5` → `(1, 3, 5)`. A missing part counts as zero, so `1.4` and `1.4.0`
/// are the same release.
pub(crate) fn parse_version(text: &str) -> Option<(u32, u32, u32)> {
    let text = text.trim().trim_start_matches('v');
    let mut parts = text.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().unwrap_or(0);
    let patch = parts.next().unwrap_or("0").parse().unwrap_or(0);
    Some((major, minor, patch))
}

/// Numbers, never strings: `1.3.10` is newer than `1.3.9`, which a text
/// comparison gets backwards.
pub(crate) fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(latest), Some(current)) => latest > current,
        _ => false,
    }
}

/// A day has passed since the last answer, or there is none. A stamp from the
/// future counts as stale: a clock that jumped backwards would otherwise pin
/// the answer until the clock caught up again.
pub(crate) fn due(last_checked: Option<u64>, now: u64) -> bool {
    match last_checked {
        None => true,
        Some(checked) => now < checked || now - checked >= FRESH_SECS,
    }
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default()
}

fn cache_path() -> Option<PathBuf> {
    Some(
        crate::user_dirs::cache_dir()?
            .join("ibus-mangrs")
            .join("updater.toml"),
    )
}

fn read_cache() -> Option<Cache> {
    let text = std::fs::read_to_string(cache_path()?).ok()?;
    toml::from_str(&text).ok()
}

fn write_cache(cache: &Cache) {
    let Some(path) = cache_path() else { return };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(text) = toml::to_string(cache) {
        let _ = std::fs::write(path, text);
    }
}

/// What one check found. The general tab's button says something either way —
/// silence is only for the automatic check.
pub(crate) enum Answer {
    Newer(Release),
    Current,
    Failed,
}

/// The automatic check: cache first, and `Some` only for a newer release.
pub(crate) fn check(now: u64) -> Option<Release> {
    match run(now, false) {
        Answer::Newer(release) => Some(release),
        Answer::Current | Answer::Failed => None,
    }
}

/// The button's check: the cache is ignored, so a release published an hour
/// after the last look is seen without waiting a day.
pub(crate) fn check_now() -> Answer {
    run(now(), true)
}

fn run(now: u64, force: bool) -> Answer {
    // The demo and the tests need to see the badge without a release: pretend
    // the site says this version.
    if let Ok(version) = std::env::var("MANGRS_UPDATE_VERSION") {
        return if is_newer(&version, &current_version()) {
            Answer::Newer(Release {
                version,
                url: std::env::var("MANGRS_UPDATE_URL")
                    .unwrap_or_else(|_| "https://mangrs.fundoku.io.vn/".to_string()),
                notes: String::new(),
            })
        } else {
            Answer::Current
        };
    }
    if !force {
        if let Some(cache) = read_cache() {
            if !due(Some(cache.checked), now) {
                return if is_newer(&cache.latest, &current_version()) {
                    Answer::Newer(Release {
                        version: cache.latest,
                        url: cache.url,
                        notes: String::new(),
                    })
                } else {
                    Answer::Current
                };
            }
        }
    }
    let site = std::env::var("MANGRS_UPDATE_URL").unwrap_or_else(|_| SITE_URL.to_string());
    let answer = fetch(&site).and_then(|text| serde_json::from_str::<Release>(&text).ok());
    match answer {
        Some(release) => {
            write_cache(&Cache {
                checked: now,
                latest: release.version.clone(),
                url: release.url.clone(),
            });
            if is_newer(&release.version, &current_version()) {
                Answer::Newer(release)
            } else {
                Answer::Current
            }
        }
        None => {
            // Remember the attempt, not an answer: without this a machine with
            // no network would retry on every window.
            write_cache(&Cache {
                checked: now,
                latest: String::new(),
                url: String::new(),
            });
            Answer::Failed
        }
    }
}

/// One small file, once a day: curl when it exists, wget otherwise — the same
/// pair the model download already relies on, so no HTTP crate is needed.
fn fetch(url: &str) -> Option<String> {
    let tool = tool_on_path("curl").or_else(|| tool_on_path("wget"))?;
    let name = tool.file_name()?.to_string_lossy().to_string();
    // The `?t=` buster keeps a Cloudflare edge copy from hiding a fresh release.
    let url = format!("{url}?t={}", now());
    let mut command = std::process::Command::new(&tool);
    if name == "curl" {
        command.args(["-fsS", "--max-time", TIMEOUT_SECS]);
    } else {
        command.args(["-q", "-O", "-", "--timeout", TIMEOUT_SECS]);
    }
    let out = command.arg(&url).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).to_string())
}

/// The sidebar's one hint that a release exists: a download icon on the About
/// row, cyan so it reads as an offer rather than the amber warnings.
pub(crate) fn badge() -> gtk4::Button {
    load_badge_css();
    // A filled cyan circle with a download arrow: the one shape in the sidebar
    // that is an action rather than a place.
    let icon = gtk4::Image::from_icon_name("software-update-available-symbolic");
    icon.set_pixel_size(13);
    let button = gtk4::Button::new();
    button.set_child(Some(&icon));
    button.add_css_class("flat");
    button.add_css_class("circular");
    button.add_css_class("update-badge");
    button.set_valign(gtk4::Align::Center);
    button.set_visible(false);
    button.set_tooltip_text(Some(&t(
        "update.tooltip",
        "Có bản mới {v} — bấm để mở trang tải",
    )));
    button.update_property(&[gtk4::accessible::Property::Label(&t(
        "update.tooltip",
        "Có bản mới {v} — bấm để mở trang tải",
    ))]);
    button
}

fn load_update_css() {
    static LOADED: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    if LOADED.get().is_some() {
        return;
    }
    let _ = LOADED.set(());
    const UPDATE_CSS: &str = ".update-current { color: @success_color; }";
    if let Some(display) = gtk4::gdk::Display::default() {
        let provider = gtk4::CssProvider::new();
        provider.load_from_data(UPDATE_CSS);
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

fn load_badge_css() {
    static LOADED: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    if LOADED.get().is_some() {
        return;
    }
    let _ = LOADED.set(());
    const BADGE_CSS: &str = "
/* Cyan, not the theme's amber: an update is an offer, not a problem. A round
   badge, because it sits inside a row and must not read as another row. */
.update-badge {
  background: #22c7d6;
  color: #05181d;
  border: none;
  border-radius: 50%;
  min-width: 20px;
  min-height: 20px;
  padding: 2px;
  margin: 4px;
}
.update-badge:hover { background: #4fdfec; color: #05181d; }
.update-badge:active { background: #16a9b6; }
";
    if let Some(display) = gtk4::gdk::Display::default() {
        let provider = gtk4::CssProvider::new();
        provider.load_from_data(BADGE_CSS);
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

/// The popup both entry points open: two answers, no third way out of it. The
/// badge only exists when a release was already found, so its click never has
/// to wait for the network.
pub(crate) fn offer(anchor: &impl IsA<gtk4::Widget>, release: &Release) {
    let Some(window) = window_of(anchor) else {
        return;
    };
    let body = if release.notes.is_empty() {
        t(
            "update.dialog_body",
            "Phiên bản hiện tại: {v}. Bấm Cập nhật ngay để cài đặt phiên bản mới.",
        )
        .replace("{v}", &current_version())
    } else {
        release.notes.clone()
    };
    let dialog = adw::AlertDialog::builder()
        .heading(t("update.dialog_title", "Phiên bản mới {v}").replace("{v}", &release.version))
        .body(body)
        .build();
    dialog.add_response("later", &t("update.later", "Để sau"));
    dialog.add_response("now", &t("update.now", "Cập nhật ngay"));
    dialog.set_response_appearance("now", adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some("now"));
    dialog.set_close_response("later");
    let release_for_answer = release.clone();
    let window_for_answer = window.clone();
    dialog.connect_response(None, move |_, response| {
        if response == "now" {
            // The package is fetched and verified first; the browser is only
            // the fallback for a machine whose distro we cannot serve.
            crate::gui::update_install::install(&window_for_answer, &release_for_answer);
        }
    });
    dialog.present(Some(&window));
    compact_button(window.upcast_ref(), &t("update.now", "Cập nhật ngay"));
    compact_button(window.upcast_ref(), &t("update.later", "Để sau"));
}

fn compact_button(root: &gtk4::Widget, label: &str) -> bool {
    if let Some(btn) = root.downcast_ref::<gtk4::Button>() {
        if btn.label().as_deref() == Some(label) {
            btn.add_css_class("compact-action");
            return true;
        }
    }
    let mut child = root.first_child();
    while let Some(c) = child {
        if compact_button(&c, label) {
            return true;
        }
        child = c.next_sibling();
    }
    false
}

/// The browser fallback, used when nothing can be installed automatically.
pub(crate) fn open_page(url: &str) {
    open(url);
}

fn open(url: &str) {
    if url.is_empty() {
        return;
    }
    // The 4.10 launcher: `show_uri` is deprecated and the project already
    // requires GTK 4.10 for the window's own widgets.
    let launcher = gtk4::UriLauncher::new(url);
    launcher.launch(gtk4::Window::NONE, gtk4::gio::Cancellable::NONE, |_| {});
}

fn window_of(anchor: &impl IsA<gtk4::Widget>) -> Option<adw::ApplicationWindow> {
    anchor
        .root()
        .and_then(|root| root.downcast::<adw::ApplicationWindow>().ok())
}

/// One line of news, in a dialog: a toast added to a page that is not the one
/// on screen is never drawn, and the answer to a button press has to land.
fn say(anchor: &impl IsA<gtk4::Widget>, heading: &str, body: &str) {
    let Some(window) = window_of(anchor) else {
        return;
    };
    let dialog = adw::AlertDialog::builder()
        .heading(heading)
        .body(body)
        .build();
    dialog.add_response("close", &t("update.close", "Đóng"));
    dialog.set_default_response(Some("close"));
    dialog.set_close_response("close");
    dialog.present(Some(&window));
}

/// The button at the foot of the general tab: check now, then either the release
/// popup or a dialog that says there is nothing to install.
pub(crate) fn check_row() -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .title(t("update.check_title", "Kiểm tra cập nhật"))
        .subtitle(format!(
            "● {}",
            t("update.check_subtitle", "Phiên bản hiện tại v{v}")
                .replace("{v}", &current_version())
        ))
        .build();
    if let Some(subtitle) = row_subtitle(&row) {
        subtitle.add_css_class("update-current");
    }
    load_update_css();
    row.set_subtitle_lines(2);
    let button = crate::gui::widgets::action_button(None, &t("update.check_button", "Kiểm tra"));
    button.set_size_request(150, -1);
    // The theme's own button background, the same grey as every other button in
    // the window: it sits at the foot of the page as the one action there, so it
    // must not be a flat label, but it is not an accent action either.
    button.set_tooltip_text(Some(&t(
        "update.check_tooltip",
        "Kiểm tra ngay, không chờ lần kiểm tra tự động trong ngày",
    )));
    row.add_suffix(&button);

    let anchor_row = row.clone();
    let idle = gtk4::Label::new(None);
    button.connect_clicked(move |button| {
        button.set_sensitive(false);
        button.set_label(&t("update.checking", "Đang kiểm tra…"));
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(check_now());
        });
        let row = anchor_row.clone();
        let button_for_poll = button.clone();
        gtk4::glib::timeout_add_local(std::time::Duration::from_millis(200), move || {
            let answer = match rx.try_recv() {
                Ok(answer) => answer,
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    return gtk4::glib::ControlFlow::Continue
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => Answer::Failed,
            };
            button_for_poll.set_sensitive(true);
            button_for_poll.set_label(&t("update.check_button", "Kiểm tra"));
            match answer {
                Answer::Newer(release) => offer(&row, &release),
                Answer::Current => say(
                    &row,
                    &t("update.up_to_date", "Không có cập nhật"),
                    &t(
                        "update.up_to_date_body",
                        "Phiên bản hiện tại đang là phiên bản mới nhất v{v}.",
                    )
                    .replace("{v}", &current_version()),
                ),
                Answer::Failed => say(
                    &row,
                    &t("update.failed_title", "Không kiểm tra được"),
                    &t(
                        "update.check_failed",
                        "Không kiểm tra được — thử lại khi có mạng.",
                    ),
                ),
            }
            gtk4::glib::ControlFlow::Break
        });
    });
    // The label is only here so the idle poll above can outlive its closure.
    let _ = idle;
    row
}

/// Fill the sidebar badge once the answer arrives. It stays hidden when there
/// is nothing to say.
pub(crate) fn watch(button: &gtk4::Button) {
    // The suite must not reach the network: the button's own state is asserted
    // in the GUI scenario, and the decision has pure tests.
    if cfg!(test) {
        return;
    }
    let button = button.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(check(now()));
    });
    let found: Rc<RefCell<Option<Release>>> = Rc::new(RefCell::new(None));
    {
        let found = Rc::clone(&found);
        let button_for_click = button.clone();
        button.connect_clicked(move |_| {
            let release = found.borrow().clone();
            if let Some(release) = release {
                offer(&button_for_click, &release);
            }
        });
    }
    gtk4::glib::timeout_add_local(std::time::Duration::from_millis(200), move || {
        let release = match rx.try_recv() {
            Ok(release) => release,
            Err(std::sync::mpsc::TryRecvError::Empty) => return gtk4::glib::ControlFlow::Continue,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => None,
        };
        if let Some(release) = release {
            // The badge is an icon, never a label: `set_label` would replace the
            // circle with the text and put a second, wider thing in the row.
            let tip = t("update.tooltip", "Có bản mới {v} — bấm để mở trang tải")
                .replace("{v}", &release.version);
            button.set_tooltip_text(Some(&tip));
            button.update_property(&[gtk4::accessible::Property::Label(&tip)]);
            *found.borrow_mut() = Some(release);
            button.set_visible(true);
        }
        gtk4::glib::ControlFlow::Break
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_as_numbers() {
        assert!(is_newer("1.3.10", "1.3.9"), "1.3.10 is newer than 1.3.9");
        assert!(is_newer("1.4.0", "1.3.9"));
        assert!(is_newer("2.0", "1.9.9"));
        assert!(!is_newer("1.3.5", "1.3.5"), "the same release is not news");
        assert!(!is_newer("1.3.4", "1.3.5"));
        assert!(!is_newer("", "1.3.5"), "an empty answer is not a release");
        assert!(!is_newer("not a version", "1.3.5"));
    }

    #[test]
    fn a_version_with_missing_parts_reads_as_zero() {
        assert_eq!(parse_version("1.4"), Some((1, 4, 0)));
        assert_eq!(parse_version("v1.3.5"), Some((1, 3, 5)));
        assert_eq!(parse_version("1"), Some((1, 0, 0)));
        assert_eq!(parse_version("x.y.z"), None);
    }

    #[test]
    fn an_hour_makes_the_answer_stale() {
        let minute = 60;
        assert!(due(None, 1_000_000), "no answer yet means ask");
        assert!(!due(Some(1_000_000), 1_000_000 + 59 * minute));
        assert!(due(Some(1_000_000), 1_000_000 + 60 * minute));
        // A clock that jumped backwards must not pin the answer forever.
        assert!(due(Some(2_000_000), 1_000_000));
    }

    #[test]
    fn the_site_file_is_the_one_the_app_asks_for() {
        assert!(
            SITE_URL.starts_with("https://"),
            "a plain-http check is a downgrade"
        );
        assert!(SITE_URL.ends_with("/version.json"));
        // The site source is private and never part of the public tree this
        // suite also runs in (CI caught exactly that), so the shipped file is
        // only inspected where it exists.
        let site =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("mangrs-site/version.json");
        if let Ok(text) = std::fs::read_to_string(&site) {
            let release: Release = serde_json::from_str(&text).expect("the site file parses");
            assert!(
                parse_version(&release.version).is_some(),
                "the site carries a version the app can compare: {release:?}"
            );
            assert!(
                release.url.starts_with("https://"),
                "the link behind the button: {release:?}"
            );
        }
    }

    #[test]
    fn the_check_stamp_survives_a_toml_round_trip() {
        let cache = Cache {
            checked: 1_700_000_000,
            latest: "1.3.6".to_string(),
            url: "https://mangrs.fundoku.io.vn/".to_string(),
        };
        let text = toml::to_string(&cache).expect("the stamp is plain data");
        let back: Cache = toml::from_str(&text).expect("and it reads back");
        assert_eq!(back.checked, cache.checked);
        assert_eq!(back.latest, cache.latest);
    }

    #[test]
    fn a_release_json_without_notes_still_parses() {
        let release: Release =
            serde_json::from_str(r#"{"version":"1.3.6","url":"https://example.com"}"#)
                .expect("notes are optional");
        assert_eq!(release.version, "1.3.6");
        assert!(release.notes.is_empty());
    }
}

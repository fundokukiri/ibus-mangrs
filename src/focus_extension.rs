// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! The companion GNOME Shell extension: where it lives, whether this session
//! has it loaded, and which of the five states it is in.

use std::path::PathBuf;

use dbus::ffidisp::{BusType, Connection};
use dbus::strings::{BusName, Interface, Member, Path as DbusPath};
use dbus::Message;

pub(crate) const EXTENSION_JS: &str =
    include_str!("../data/extension/mangrs-focus@fundokukiri/extension.js");
#[cfg(feature = "gui")]
pub(crate) const EXTENSION_META: &str =
    include_str!("../data/extension/mangrs-focus@fundokukiri/metadata.json");
pub(crate) const UUID: &str = "mangrs-focus@fundokukiri";

const EXT_NAME: &str = "io.github.fundokukiri.Mangrs";
const EXT_PATH: &str = "/io/github/fundokukiri/Mangrs";
const EXT_IFACE: &str = "io.github.fundokukiri.Mangrs";

/// What the extension actually is on this machine right now.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Status {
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

/// Where the extension file sits, when it is installed at all: GIO's
/// extension directories, the system one included.
pub fn path() -> Option<PathBuf> {
    const REL: &str = "gnome-shell/extensions/mangrs-focus@fundokukiri/extension.js";
    crate::user_dirs::data_dir()
        .map(|dir| dir.join(REL))
        .filter(|path| path.exists())
        .or_else(|| {
            let system = std::path::Path::new("/usr/share").join(REL);
            system.exists().then_some(system)
        })
}

/// Does the focus extension answer on the session bus right now?
pub fn answers() -> bool {
    let Ok(conn) = Connection::get_private(BusType::Session) else {
        return false;
    };
    // Test-only unwraps: this file's own constants.
    let msg = Message::method_call(
        &BusName::new(EXT_NAME).unwrap(),
        &DbusPath::new(EXT_PATH).unwrap(),
        &Interface::new(EXT_IFACE).unwrap(),
        &Member::new("GetFocusedWindow").unwrap(),
    );
    conn.send_with_reply_and_block(msg, 300).is_ok()
}

/// The state with the bus answer already known; the hotkey path retries the
/// extension itself, so it does not pay for a second probe.
pub fn state_after_answer(answered: bool) -> Status {
    let Some(path) = path() else {
        return Status::Missing;
    };
    if !std::fs::read_to_string(&path).is_ok_and(|text| text == EXTENSION_JS) {
        return Status::Stale;
    }
    // The bus answer is decisive: an extension that answers is running,
    // whatever GNOME's settings say.
    if answered {
        return Status::Running;
    }
    if enabled() {
        Status::NeedsLogout
    } else {
        Status::Disabled
    }
}

/// Which of the five situations the extension is in right now.
pub fn state() -> Status {
    state_after_answer(answers())
}

/// Is the extension in GNOME's enabled list? The GVariant text from
/// `gsettings` is machine-readable; `gnome-extensions info` prints
/// translated prose, and a Vietnamese locale made every extension look
/// enabled. An unreadable answer counts as off, which only offers "Bật".
fn enabled() -> bool {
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
    String::from_utf8_lossy(&out.stdout).contains(UUID)
}

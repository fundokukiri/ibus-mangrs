//! The directories MăngRS keeps the owner's own files in.
//!
//! Code that writes one of them resolves the path here, never through `dirs::`
//! directly: the suite runs on the owner's machine with their real home, so an
//! unfenced test that saves a config rewrites the file the running engine
//! hot-reloads within a second. A test build swaps a directory that still
//! resolves into the real home for one scratch home shared by every run
//! (nothing piles up in the temp dir); a test that points an XDG variable at a
//! sandbox of its own keeps that sandbox. Readers of files MăngRS never writes
//! — the prediction model, the IBus registry, `.desktop` entries — may keep
//! calling `dirs::`.

use std::path::PathBuf;

/// The owner's config directory: `ibus-mangrs/config.toml`, `macros.toml`,
/// `emoji.toml` and the learned picks live under it.
pub fn config_dir() -> Option<PathBuf> {
    fenced(dirs::config_dir(), "config")
}

/// The owner's cache directory: `ibus-mangrs/debug.log` and `clients`.
pub fn cache_dir() -> Option<PathBuf> {
    fenced(dirs::cache_dir(), "cache")
}

/// The owner's data directory: the app-grid override of the settings app.
#[cfg(feature = "gui")]
pub fn data_dir() -> Option<PathBuf> {
    fenced(dirs::data_dir(), "data")
}

#[cfg(not(test))]
fn fenced(dir: Option<PathBuf>, _: &str) -> Option<PathBuf> {
    dir
}

/// The test build's fence around the real home.
#[cfg(test)]
fn fenced(dir: Option<PathBuf>, kind: &str) -> Option<PathBuf> {
    let dir = dir?;
    let Some(home) = dirs::home_dir() else {
        return Some(dir);
    };
    if !dir.starts_with(&home) {
        return Some(dir);
    }
    let dir = std::env::temp_dir()
        .join("ibus-mangrs-test-home")
        .join(kind);
    // A caller that only reads must miss the file, not its parent: the real
    // home always has these directories.
    let _ = std::fs::create_dir_all(&dir);
    Some(dir)
}

#[cfg(test)]
mod tests {
    /// The fence, end to end: every file the code writes hangs off one of the
    /// path helpers, and in a test build none of them may resolve into the
    /// owner's real home.
    #[test]
    fn tests_never_resolve_to_the_users_real_files() {
        let home = dirs::home_dir().expect("the suite needs a home to fence");
        let paths = vec![
            ("config dir", super::config_dir()),
            ("cache dir", super::cache_dir()),
            // Only the settings window writes under the data dir.
            #[cfg(feature = "gui")]
            ("data dir", super::data_dir()),
            ("config.toml", crate::config::Config::path()),
            ("macros.toml", crate::macros::Macros::path()),
            ("emoji.toml", crate::emoji::UserEmoji::path()),
            ("emoji recents", crate::emoji::RecentEmoji::path()),
            ("debug log", crate::debug_log::log_path()),
        ];
        let inside: Vec<String> = paths
            .into_iter()
            .filter_map(|(what, path)| path.map(|path| (what, path)))
            .filter(|(_, path)| path.starts_with(&home))
            .map(|(what, path)| format!("{what}: {}", path.display()))
            .collect();
        assert!(
            inside.is_empty(),
            "a test build resolves into the owner's real home:\n{}",
            inside.join("\n")
        );
    }
}

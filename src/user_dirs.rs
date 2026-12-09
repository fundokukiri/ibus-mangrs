// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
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

    /// The call sites that may keep `dirs::` directly, one entry each: they
    /// only read files MăngRS never writes (`.desktop` entries, the
    /// prediction model, the IBus registry, the focus extension).
    const DIRECT_READERS: [(&str, &str); 4] = [
        ("appname.rs", "dirs::data_dir()"),
        ("appname.rs", "dirs::home_dir()"),
        ("server/mod.rs", "dirs::config_dir()"),
        ("server/picker.rs", "dirs::data_dir()"),
    ];

    /// The fence holds only while every writer resolves its path through this
    /// module: a `dirs::` call anywhere else, an import included, is a way
    /// around it that the path test above cannot see.
    #[test]
    fn only_the_listed_readers_call_dirs_directly() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut calls = Vec::new();
        let mut stack = vec![root.clone()];
        while let Some(dir) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                    continue;
                }
                if path.extension().is_none_or(|e| e != "rs")
                    || path.file_name().is_some_and(|n| n == "user_dirs.rs")
                {
                    continue;
                }
                let file = path.strip_prefix(&root).unwrap_or(&path);
                let Ok(source) = std::fs::read_to_string(&path) else {
                    continue;
                };
                for line in source.lines().map(str::trim) {
                    if line.starts_with("//") {
                        continue;
                    }
                    // `user_dirs::` ends with the same text, so `dirs::` counts
                    // only where no identifier character precedes it; a bare
                    // `use dirs;` hides every call behind a short name.
                    let direct = line.starts_with("use dirs")
                        || line.match_indices("dirs::").any(|(at, _)| {
                            !line[..at].ends_with(char::is_alphanumeric)
                                && !line[..at].ends_with('_')
                        });
                    if direct {
                        calls.push((file.display().to_string(), line.to_string()));
                    }
                }
            }
        }
        let mut listed = DIRECT_READERS.to_vec();
        let mut bypasses = Vec::new();
        for (file, line) in &calls {
            match listed
                .iter()
                .position(|&(site, call)| site == file && line.contains(call))
            {
                Some(i) => {
                    listed.swap_remove(i);
                }
                None => bypasses.push(format!("src/{file}: {line}")),
            }
        }
        assert!(
            bypasses.is_empty(),
            "dirs:: called outside src/user_dirs.rs, around the fence:\n{}\n\
             Resolve the path through user_dirs; a site that only reads a file \
             MăngRS never writes belongs in DIRECT_READERS.",
            bypasses.join("\n")
        );
        assert!(
            listed.is_empty(),
            "DIRECT_READERS names a call site that is gone: {listed:?}"
        );
    }
}

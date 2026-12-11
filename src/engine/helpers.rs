// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Free helper functions shared across the engine submodules.

use std::time::SystemTime;

use super::Mode;

/// Whether the mode's tail rewrite deletes with key events forwarded through
/// IBus (`ForwardKeyEvent` signals) instead of the protocol delete or
/// `/dev/uinput`. It needs neither a surrounding-text report nor the virtual
/// device, which makes it the only workable delete transport in XIM clients
/// (their input context reports no capabilities at all) and in mutter-relayed
/// Wayland contexts. Keep this the single place the forwarded-delete mode is
/// recognised, or it silently stops deleting.
pub(super) fn forwards_delete(mode: Mode) -> bool {
    matches!(mode, Mode::ForwardBackspace)
}

/// mtime of `path`, or None when it does not exist — the reload gate for
/// the auxiliary settings files.
pub(super) fn file_time(path: Option<&std::path::Path>) -> Option<SystemTime> {
    path.and_then(|p| std::fs::metadata(p).ok())
        .and_then(|m| m.modified().ok())
}

/// Uppercase the first character, leaving the rest untouched (Vietnamese
/// words may start with a transformed letter: `ă` → `Ă`).
pub(super) fn capitalize_first(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Carry the case pattern the typed word shows over to the candidate: all
/// caps (`CHAO` -> `CHÀO`) or the first letter only (`Chao` -> `Chào`).
/// Anything else — lowercase, mixed — leaves the candidate as the strip
/// offered it.
pub(super) fn case_following(typed: &str, candidate: &str) -> String {
    let letters: Vec<char> = typed.chars().filter(|c| c.is_alphabetic()).collect();
    let all_upper = !letters.is_empty() && letters.iter().all(|c| c.is_uppercase());
    let first_cap = letters.first().is_some_and(|c| c.is_uppercase())
        && letters.iter().skip(1).all(|c| c.is_lowercase());
    if all_upper {
        candidate.to_uppercase()
    } else if first_cap {
        capitalize_first(candidate)
    } else {
        candidate.to_string()
    }
}

/// Drop `delete` characters from the end of `tail` and append `insert`.
pub(super) fn replace_tail(tail: &str, delete: usize, insert: &str) -> String {
    let keep = tail.chars().count().saturating_sub(delete);
    let mut s: String = tail.chars().take(keep).collect();
    s.push_str(insert);
    s
}

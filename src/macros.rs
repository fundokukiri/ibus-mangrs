// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Macro table, stored in `macros.toml` next to `config.toml`: `key =
//! "expansion"` pairs. `$TIME` and `$DATE` inside an expansion are replaced
//! with the formatted current time/date.

use std::collections::BTreeMap;
use std::path::PathBuf;

use chrono::format::strftime::StrftimeItems;
use chrono::format::Item;
use chrono::Local;

/// A strftime pattern chrono cannot render returns `fmt::Error`, and
/// `to_string` panics on that; a config typo must not crash the key path.
fn valid_format(pattern: &str) -> bool {
    !StrftimeItems::new(pattern).any(|item| matches!(item, Item::Error))
}

pub struct Macros {
    map: BTreeMap<String, String>,
}

impl Macros {
    pub(crate) fn path() -> Option<PathBuf> {
        crate::user_dirs::config_dir().map(|d| d.join("ibus-mangrs").join("macros.toml"))
    }

    pub fn load() -> Self {
        let map = Self::path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|text| toml::from_str::<BTreeMap<String, String>>(&text).ok())
            .unwrap_or_default();
        Self { map }
    }

    pub fn entries(&self) -> impl Iterator<Item = (&str, &str)> {
        self.map.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }

    pub fn set_entries(&mut self, entries: impl Iterator<Item = (String, String)>) {
        self.map = entries.collect();
    }

    pub fn save(&self) -> std::io::Result<()> {
        let Some(path) = Self::path() else {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "no config dir",
            ));
        };
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = toml::to_string_pretty(&self.map).map_err(std::io::Error::other)?;
        // Unchanged content: skip the write (the settings save round runs on
        // every toggle and would churn files the edit did not touch).
        if std::fs::read_to_string(&path).unwrap_or_default() == text {
            return Ok(());
        }
        crate::config::atomic_write(&path, text.as_bytes())
    }

    /// Whether some key extends `candidate`: the immediate expansion waits
    /// while the typed keys can still become a longer shorthand.
    pub fn has_longer_key(&self, candidate: &str, capitalize: bool) -> bool {
        let count = candidate.chars().count();
        let lower = capitalize.then(|| candidate.to_lowercase());
        self.map.keys().any(|key| {
            key.chars().count() > count
                && (key.starts_with(candidate)
                    || lower
                        .as_deref()
                        .is_some_and(|l| key.to_lowercase().starts_with(l)))
        })
    }

    /// Expand `raw` if it is a macro key. With `capitalize` the key is matched
    /// case-insensitively and the expansion gets its first letter capitalized
    /// (`DD` -> `Đại đội`); an all-uppercase key uppercases the expansion.
    pub fn expand(
        &self,
        raw: &str,
        capitalize: bool,
        time_format: &str,
        date_format: &str,
    ) -> Option<String> {
        let (exp, cap_mode) = if let Some(exp) = self.map.get(raw) {
            (exp, CapMode::None)
        } else if capitalize {
            let lower = raw.to_lowercase();
            let exp = self.map.get(&lower)?;
            let cap_mode = if raw.chars().all(|c| c.is_uppercase() || !c.is_alphabetic()) {
                CapMode::All
            } else {
                CapMode::First
            };
            (exp, cap_mode)
        } else {
            return None;
        };

        let time_format = if valid_format(time_format) {
            time_format
        } else {
            "%H:%M"
        };
        let date_format = if valid_format(date_format) {
            date_format
        } else {
            "%d/%m/%Y"
        };
        let now = Local::now();
        let exp = exp
            .replace("$TIME", &now.format(time_format).to_string())
            .replace("$DATE", &now.format(date_format).to_string());

        Some(match cap_mode {
            CapMode::None => exp,
            CapMode::First => exp
                .char_indices()
                .next()
                .map(|(i, c)| {
                    let mut s = String::new();
                    s.extend(c.to_uppercase());
                    s + &exp[i + c.len_utf8()..]
                })
                .unwrap_or(exp),
            CapMode::All => exp.to_uppercase(),
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CapMode {
    None,
    First,
    All,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn macros(entries: &[(&str, &str)]) -> Macros {
        Macros {
            map: entries
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        }
    }

    #[test]
    fn plain_macro_expands() {
        let m = macros(&[("ddq", "đại đội trưởng")]);
        assert_eq!(
            m.expand("ddq", false, "%H:%M", "%d/%m/%Y").as_deref(),
            Some("đại đội trưởng")
        );
    }

    #[test]
    fn capitalize_macro_uppercases_first_letter() {
        let m = macros(&[("dđ", "đại đội")]);
        // Mixed-case key: first letter of the expansion is capitalized.
        assert_eq!(
            m.expand("Dđ", true, "%H:%M", "%d/%m/%Y").as_deref(),
            Some("Đại đội")
        );
    }

    #[test]
    fn all_caps_macro_uppercases_everything() {
        let m = macros(&[("vn", "việt nam")]);
        assert_eq!(
            m.expand("VN", true, "%H:%M", "%d/%m/%Y").as_deref(),
            Some("VIỆT NAM")
        );
    }

    #[test]
    fn capitalize_disabled_matches_exactly() {
        let m = macros(&[("dd", "đại đội")]);
        assert_eq!(m.expand("DD", false, "%H:%M", "%d/%m/%Y"), None);
    }

    #[test]
    fn a_key_that_extends_another_is_reported() {
        let m = macros(&[("tk", "thank"), ("tks", "thanks")]);
        assert!(m.has_longer_key("tk", false));
        assert!(!m.has_longer_key("tks", false));
        assert!(m.has_longer_key("t", false));
        assert!(!m.has_longer_key("tx", false));
        // Case-insensitive only when capitalization matching is on.
        assert!(!m.has_longer_key("TK", false));
        assert!(m.has_longer_key("TK", true));
        assert!(!m.has_longer_key("TKS", true));
    }

    #[test]
    fn time_and_date_expand() {
        let m = macros(&[("now", "t=$TIME d=$DATE")]);
        // The formats contain no literal `$`, so `$TIME`/`$DATE` must be gone.
        let exp = m.expand("now", false, "%H", "%d").unwrap();
        assert!(!exp.contains('$'), "{exp}");
        assert!(exp.starts_with("t="));
        assert!(exp.contains(" d="));
    }
}

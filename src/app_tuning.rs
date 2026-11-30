//! Per-application timing overrides, stored inside `config.toml` as
//! `[app_tuning."<rule pattern>"]` with only the values that differ from the
//! global ones. Resolution follows the rule list, so the app that wins the
//! mode also wins the timings.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::config::{app_rule_matches, AppRule};

/// One app's timing overrides. `None` means "use the global value": a cleared
/// switch drops the key, so an app's block only holds what it really changes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tuning {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backspace_interval_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub post_delay_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub echo_apply_grace_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_delete_grace_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flow_per_key_delay_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flow_backspace_restore_delay_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focus_bounce_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marker_wait_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub echo_stale_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idle_commit_ms: Option<u64>,
}

impl Tuning {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

impl Tuning {
    /// One field by its config key — the name the GUI catalogue carries, so
    /// the dialog and the file cannot disagree about a spelling.
    pub fn set(&mut self, key: &str, value: Option<u64>) -> bool {
        let slot = match key {
            "backspace_interval_ms" => &mut self.backspace_interval_ms,
            "post_delay_ms" => &mut self.post_delay_ms,
            "echo_apply_grace_ms" => &mut self.echo_apply_grace_ms,
            "key_delete_grace_ms" => &mut self.key_delete_grace_ms,
            "flow_per_key_delay_ms" => &mut self.flow_per_key_delay_ms,
            "flow_backspace_restore_delay_ms" => &mut self.flow_backspace_restore_delay_ms,
            "focus_bounce_ms" => &mut self.focus_bounce_ms,
            "marker_wait_ms" => &mut self.marker_wait_ms,
            "echo_stale_ms" => &mut self.echo_stale_ms,
            "idle_commit_ms" => &mut self.idle_commit_ms,
            _ => return false,
        };
        *slot = value;
        true
    }

    pub fn get(&self, key: &str) -> Option<u64> {
        match key {
            "backspace_interval_ms" => self.backspace_interval_ms,
            "post_delay_ms" => self.post_delay_ms,
            "echo_apply_grace_ms" => self.echo_apply_grace_ms,
            "key_delete_grace_ms" => self.key_delete_grace_ms,
            "flow_per_key_delay_ms" => self.flow_per_key_delay_ms,
            "flow_backspace_restore_delay_ms" => self.flow_backspace_restore_delay_ms,
            "focus_bounce_ms" => self.focus_bounce_ms,
            "marker_wait_ms" => self.marker_wait_ms,
            "echo_stale_ms" => self.echo_stale_ms,
            "idle_commit_ms" => self.idle_commit_ms,
            _ => None,
        }
    }
}

/// Keyed by a rule's pattern — the same string `app_rule_matches` compares.
pub type AppTuning = BTreeMap<String, Tuning>;

/// Values for the focused client: those of the first rule that matches it, in
/// config order — the same rule `app_rule_mode` picks for the mode — or none.
pub fn resolve(app_tuning: &AppTuning, rules: &[AppRule], target: Option<&str>) -> Tuning {
    matched_pattern(rules, target)
        .and_then(|pattern| app_tuning.get(pattern).cloned())
        .unwrap_or_default()
}

/// The pattern of the first rule matching `target`, in config order: what an
/// app is classified by, both for its timings and for its adaptive wait.
pub fn matched_pattern<'a>(rules: &'a [AppRule], target: Option<&str>) -> Option<&'a str> {
    rules
        .iter()
        .find(|rule| app_rule_matches(&rule.pattern, target))
        .map(|rule| rule.pattern.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{AppRule, ModeConfig};

    fn rule(pattern: &str) -> AppRule {
        AppRule {
            pattern: pattern.into(),
            mode: ModeConfig::Preedit,
        }
    }

    #[test]
    fn an_unset_key_stays_none() {
        let mut map = AppTuning::new();
        map.insert(
            "chrome".into(),
            Tuning {
                post_delay_ms: Some(90),
                ..Tuning::default()
            },
        );
        let t = resolve(&map, &[rule("chrome")], Some("chrome"));
        assert_eq!(t.post_delay_ms, Some(90));
        assert_eq!(t.backspace_interval_ms, None);
    }

    #[test]
    fn the_first_matching_rule_decides() {
        // `chrom` and `chrome` both match, and the rule order decides which
        // numbers the app gets — the same rule that decides its mode.
        let rules = [rule("chrom"), rule("chrome")];
        let mut map = AppTuning::new();
        map.insert(
            "chrom".into(),
            Tuning {
                backspace_interval_ms: Some(25),
                ..Tuning::default()
            },
        );
        map.insert(
            "chrome".into(),
            Tuning {
                backspace_interval_ms: Some(40),
                ..Tuning::default()
            },
        );
        assert_eq!(
            resolve(&map, &rules, Some("wayland:chrome")).backspace_interval_ms,
            Some(25)
        );
    }

    #[test]
    fn a_block_whose_pattern_has_no_rule_is_ignored() {
        // A rule deleted from the list must not leave its numbers applying to
        // another app; only live rules are looked up.
        let mut map = AppTuning::new();
        map.insert(
            "firefox".into(),
            Tuning {
                post_delay_ms: Some(1),
                ..Tuning::default()
            },
        );
        assert!(resolve(&map, &[rule("chrome")], Some("firefox")).is_empty());
    }
}

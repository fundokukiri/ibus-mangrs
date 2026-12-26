// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Per-application overrides, stored inside `config.toml` as
//! `[app_tuning."<rule pattern>"]` with only the values that differ from the
//! global ones. Resolution follows the rule list, so the app that wins the
//! mode also wins the settings. The table name and shape stay the same as the
//! timing-only version: the new keys are simply more of the same block.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::config::{app_rule_matches, AppRule};

/// One app's overrides. `None` means "use the global value": a cleared switch
/// drops the key, so an app's block only holds what it really changes.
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
    // --- the on/off switch beside some of those timings ---
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub echo_stale_enabled: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idle_commit_enabled: Option<bool>,
    // --- switches: typing behaviour for this app only ---
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modern_tone_style: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub free_tone_marking: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_correct: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extended_onsets: Option<crate::config::ExtendedOnsetsConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extended_finals: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bypass_url: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_repeats_raw: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dodge_inline_autocomplete: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_capitalize: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub double_space_period: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub em_dash: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub macro_enabled: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capitalize_macro: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub macro_in_off_mode: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub macro_expand_valid_words: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub macro_timing: Option<crate::config::MacroTimingConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emoji_enabled: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abbreviations: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hide_underline: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forward_repeat_delete: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preedit_for_xim: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggest_words: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggest_language: Option<crate::config::SuggestLanguageConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flow_atomic_rewrite: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flow_report_wait: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forward_report_delete: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retone_committed: Option<crate::config::RetoneMode>,
    // --- choices ---
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub method: Option<crate::config::MethodConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub charset: Option<crate::config::CharsetConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bracket: Option<crate::config::BracketConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backspace_tone: Option<crate::config::BackspaceToneConfig>,
    /// `forward` / `swallow` / `replay`, exactly as `config.toml` spells it.
    /// The whole-character models' tone-key flag, so an app can carry the
    /// same six Backspace behaviours the window lists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backspace_tone_follow_style: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nav_key_while_preedit: Option<String>,
    /// The address-bar fix's style beside `dodge_inline_autocomplete`: the
    /// pair is one three-way row in the window, so an app has to be able to
    /// pin the same three answers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub autocomplete_fix: Option<crate::config::AutocompleteFix>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub w2u: Option<crate::config::W2uConfig>,
}

impl Tuning {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Overlay these overrides onto a global config: only the keys this app
    /// sets are touched, so everything else keeps the shared value. The
    /// engine calls this once per rule change, never in the key path.
    pub fn apply_to(&self, c: &mut crate::config::Config) {
        macro_rules! flags {
            ($($f:ident),* $(,)?) => {$(if let Some(v) = self.$f { c.$f = v; })*};
        }
        if let Some(v) = self.extended_onsets {
            c.extended_onsets = v;
        }
        flags!(
            modern_tone_style,
            free_tone_marking,
            auto_correct,
            extended_finals,
            bypass_url,
            keep_repeats_raw,
            dodge_inline_autocomplete,
            auto_capitalize,
            double_space_period,
            em_dash,
            macro_enabled,
            capitalize_macro,
            macro_in_off_mode,
            macro_expand_valid_words,
            emoji_enabled,
            abbreviations,
            hide_underline,
            forward_repeat_delete,
            preedit_for_xim,
            suggest_words,
            flow_atomic_rewrite,
            flow_report_wait,
            forward_report_delete,
            echo_stale_enabled,
            idle_commit_enabled,
        );
        if let Some(v) = self.suggest_language {
            c.suggest_language = v;
        }
        if let Some(v) = self.retone_committed {
            c.retone_committed = v;
        }
        if let Some(v) = self.macro_timing {
            c.macro_timing = v;
        }
        if let Some(v) = self.method {
            c.method = v;
        }
        if let Some(v) = self.charset {
            c.charset = v;
        }
        if let Some(v) = self.bracket {
            c.bracket = v;
        }
        if let Some(v) = self.backspace_tone {
            c.backspace_tone = v;
        }
        if let Some(v) = self.backspace_tone_follow_style {
            c.backspace_tone_follow_style = v;
        }
        if let Some(v) = &self.nav_key_while_preedit {
            c.nav_key_while_preedit = v.clone();
        }
        if let Some(v) = self.autocomplete_fix {
            c.autocomplete_fix = v;
        }
        if let Some(v) = self.w2u {
            c.w2u = v;
        }
    }

    /// A switch by its config key — the name the GUI catalogue carries, so the
    /// dialog and the file cannot disagree about a spelling.
    pub fn set_bool(&mut self, key: &str, value: Option<bool>) -> bool {
        let slot = match key {
            "modern_tone_style" => &mut self.modern_tone_style,
            "free_tone_marking" => &mut self.free_tone_marking,
            "auto_correct" => &mut self.auto_correct,
            "extended_finals" => &mut self.extended_finals,
            "bypass_url" => &mut self.bypass_url,
            "keep_repeats_raw" => &mut self.keep_repeats_raw,
            "dodge_inline_autocomplete" => &mut self.dodge_inline_autocomplete,
            "auto_capitalize" => &mut self.auto_capitalize,
            "double_space_period" => &mut self.double_space_period,
            "em_dash" => &mut self.em_dash,
            "macro_enabled" => &mut self.macro_enabled,
            "capitalize_macro" => &mut self.capitalize_macro,
            "macro_in_off_mode" => &mut self.macro_in_off_mode,
            "macro_expand_valid_words" => &mut self.macro_expand_valid_words,
            "emoji_enabled" => &mut self.emoji_enabled,
            "abbreviations" => &mut self.abbreviations,
            "hide_underline" => &mut self.hide_underline,
            "forward_repeat_delete" => &mut self.forward_repeat_delete,
            "preedit_for_xim" => &mut self.preedit_for_xim,
            "suggest_words" => &mut self.suggest_words,
            "flow_atomic_rewrite" => &mut self.flow_atomic_rewrite,
            "flow_report_wait" => &mut self.flow_report_wait,
            "forward_report_delete" => &mut self.forward_report_delete,
            "echo_stale_enabled" => &mut self.echo_stale_enabled,
            "idle_commit_enabled" => &mut self.idle_commit_enabled,
            _ => return false,
        };
        *slot = value;
        true
    }

    /// Whether this app overrides `key` with `value` — the dropdowns'
    /// selected-item test, without a second table of enum names.
    pub fn choice_is(&self, key: &str, value: &str) -> bool {
        macro_rules! is {
            ($f:expr) => {
                match ($f, from_value(value)) {
                    (Some(have), Some(want)) => have == want,
                    _ => false,
                }
            };
        }
        match key {
            "method" => is!(self.method),
            "charset" => is!(self.charset),
            "bracket" => is!(self.bracket),
            "backspace_tone" => is!(self.backspace_tone),
            // A bool is spelled bare in `config.toml` (`false`), not as the
            // quoted string `from_value` parses, so it reads back directly.
            "backspace_tone_follow_style" => match self.backspace_tone_follow_style {
                Some(have) => value.parse::<bool>().is_ok_and(|want| have == want),
                None => false,
            },
            "suggest_language" => is!(self.suggest_language),
            "retone_committed" => is!(self.retone_committed),
            "macro_timing" => is!(self.macro_timing),
            "nav_key_while_preedit" => self.nav_key_while_preedit.as_deref() == Some(value),
            "autocomplete_fix" => is!(self.autocomplete_fix),
            "w2u" => is!(self.w2u),
            "extended_onsets" => is!(self.extended_onsets),
            // A pair row carries a plain switch beside its choice (the
            // address-bar row writes `dodge_inline_autocomplete` this way).
            other => match self.bool_of(other) {
                Some(have) => value.parse::<bool>().is_ok_and(|want| have == want),
                None => false,
            },
        }
    }

    /// The same overrides read out of a whole config — the dialog needs the
    /// global answer for every switch to know what a flip means.
    pub fn from_config(c: &crate::config::Config) -> Self {
        Self {
            modern_tone_style: Some(c.modern_tone_style),
            free_tone_marking: Some(c.free_tone_marking),
            auto_correct: Some(c.auto_correct),
            extended_onsets: Some(c.extended_onsets),
            extended_finals: Some(c.extended_finals),
            bypass_url: Some(c.bypass_url),
            keep_repeats_raw: Some(c.keep_repeats_raw),
            dodge_inline_autocomplete: Some(c.dodge_inline_autocomplete),
            auto_capitalize: Some(c.auto_capitalize),
            double_space_period: Some(c.double_space_period),
            em_dash: Some(c.em_dash),
            macro_enabled: Some(c.macro_enabled),
            capitalize_macro: Some(c.capitalize_macro),
            macro_in_off_mode: Some(c.macro_in_off_mode),
            macro_expand_valid_words: Some(c.macro_expand_valid_words),
            macro_timing: Some(c.macro_timing),
            emoji_enabled: Some(c.emoji_enabled),
            abbreviations: Some(c.abbreviations),
            hide_underline: Some(c.hide_underline),
            forward_repeat_delete: Some(c.forward_repeat_delete),
            preedit_for_xim: Some(c.preedit_for_xim),
            suggest_words: Some(c.suggest_words),
            suggest_language: Some(c.suggest_language),
            flow_atomic_rewrite: Some(c.flow_atomic_rewrite),
            flow_report_wait: Some(c.flow_report_wait),
            forward_report_delete: Some(c.forward_report_delete),
            echo_stale_enabled: Some(c.echo_stale_enabled),
            idle_commit_enabled: Some(c.idle_commit_enabled),
            retone_committed: Some(c.retone_committed),
            nav_key_while_preedit: Some(c.nav_key_while_preedit.clone()),
            autocomplete_fix: Some(c.autocomplete_fix),
            w2u: Some(c.w2u),
            method: Some(c.method),
            charset: Some(c.charset),
            bracket: Some(c.bracket),
            backspace_tone: Some(c.backspace_tone),
            backspace_tone_follow_style: Some(c.backspace_tone_follow_style),
            ..Self::default()
        }
    }

    /// A switch by its config key: `None` = follow the global value.
    pub fn bool_of(&self, key: &str) -> Option<bool> {
        macro_rules! get {
            ($($f:ident),* $(,)?) => {
                match key {
                    $(stringify!($f) => self.$f,)*
                    _ => return None,
                }
            };
        }
        get!(
            modern_tone_style,
            free_tone_marking,
            auto_correct,
            backspace_tone_follow_style,
            extended_finals,
            bypass_url,
            keep_repeats_raw,
            dodge_inline_autocomplete,
            auto_capitalize,
            double_space_period,
            em_dash,
            macro_enabled,
            capitalize_macro,
            macro_in_off_mode,
            macro_expand_valid_words,
            emoji_enabled,
            abbreviations,
            hide_underline,
            forward_repeat_delete,
            preedit_for_xim,
            suggest_words,
            flow_atomic_rewrite,
            flow_report_wait,
            forward_report_delete,
            backspace_tone_follow_style,
            echo_stale_enabled,
            idle_commit_enabled,
        )
    }

    /// Whether this block carries `key` at all, whatever its type — the
    /// dialog's one question before it shows a row's "modified" marker.
    pub fn carries(&self, key: &str) -> bool {
        match key {
            "method" => self.method.is_some(),
            "charset" => self.charset.is_some(),
            "bracket" => self.bracket.is_some(),
            "backspace_tone" => self.backspace_tone.is_some(),
            "backspace_tone_follow_style" => self.backspace_tone_follow_style.is_some(),
            "suggest_language" => self.suggest_language.is_some(),
            "retone_committed" => self.retone_committed.is_some(),
            "macro_timing" => self.macro_timing.is_some(),
            "nav_key_while_preedit" => self.nav_key_while_preedit.is_some(),
            "autocomplete_fix" => self.autocomplete_fix.is_some(),
            "w2u" => self.w2u.is_some(),
            other => self.bool_of(other).is_some() || self.get(other).is_some(),
        }
    }

    /// A choice by its config key. The value travels as the string
    /// `config.toml` uses, so the GUI and the file read the same spelling.
    pub fn set_choice(&mut self, key: &str, value: Option<&str>) -> bool {
        match key {
            "method" => self.method = value.and_then(from_value),
            "charset" => self.charset = value.and_then(from_value),
            "bracket" => self.bracket = value.and_then(from_value),
            "backspace_tone" => self.backspace_tone = value.and_then(from_value),
            "backspace_tone_follow_style" => {
                self.backspace_tone_follow_style = value.and_then(|v| v.parse::<bool>().ok());
            }
            "suggest_language" => self.suggest_language = value.and_then(from_value),
            "retone_committed" => self.retone_committed = value.and_then(from_value),
            "macro_timing" => self.macro_timing = value.and_then(from_value),
            "nav_key_while_preedit" => {
                self.nav_key_while_preedit = value.map(str::to_string);
            }
            "autocomplete_fix" => self.autocomplete_fix = value.and_then(from_value),
            "w2u" => self.w2u = value.and_then(from_value),
            "extended_onsets" => self.extended_onsets = value.and_then(from_value),
            // Same fallback as `choice_is`: a switch inside a pair row.
            other => return self.set_bool(other, value.and_then(|v| v.parse::<bool>().ok())),
        }
        true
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

/// Parse one choice from the spelling `config.toml` uses, so the GUI dropdown
/// and the file agree without a second table of names.
fn from_value<T: serde::de::DeserializeOwned>(value: &str) -> Option<T> {
    #[derive(serde::Deserialize)]
    struct One<T> {
        v: T,
    }
    toml::from_str::<One<T>>(&format!("v = {value:?}"))
        .ok()
        .map(|one| one.v)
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

    /// The retone fix and its scope are one answer for the user, so an app's
    /// block has to carry both keys and hand them back together.
    #[test]
    fn from_config_carries_every_per_app_key() {
        // A key missing here reads as "no override and no global answer", so
        // the dialog falls back to the first entry instead of the value in
        // force — the reported bug where a row showed the wrong default.
        let c = crate::config::Config::default();
        let all = Tuning::from_config(&c);
        for key in [
            "method",
            "charset",
            "bracket",
            "backspace_tone",
            "backspace_tone_follow_style",
            "retone_committed",
            "nav_key_while_preedit",
            "autocomplete_fix",
            "w2u",
            "echo_stale_enabled",
            "idle_commit_enabled",
            "modern_tone_style",
            "free_tone_marking",
            "auto_correct",
            "keep_repeats_raw",
            "dodge_inline_autocomplete",
            "macro_enabled",
            "capitalize_macro",
            "macro_in_off_mode",
            "emoji_enabled",
            "hide_underline",
            "forward_repeat_delete",
            "preedit_for_xim",
            "suggest_words",
            "suggest_language",
            "flow_atomic_rewrite",
            "flow_report_wait",
            "forward_report_delete",
        ] {
            assert!(
                all.carries(key),
                "{key} is missing from Tuning::from_config"
            );
        }
    }

    #[test]
    fn carries_answers_for_every_kind_of_key() {
        let mut t = Tuning::default();
        assert!(!t.carries("method"));
        t.method = Some(crate::config::MethodConfig::Vni);
        assert!(t.carries("method"));
        t.set("marker_wait_ms", Some(9));
        assert!(t.carries("marker_wait_ms"));
        t.set_bool("em_dash", Some(true));
        assert!(t.carries("em_dash"));
        t.set_choice("backspace_tone_follow_style", Some("false"));
        assert!(t.carries("backspace_tone_follow_style"));
        t.set_choice("suggest_language", Some("en"));
        assert!(t.carries("suggest_language"));
        assert!(t.choice_is("suggest_language", "en"));
    }

    /// One app can keep its strip English-only while every other window
    /// follows the shared answer.
    #[test]
    fn an_app_can_pin_the_suggestion_language() {
        let mut block = Tuning::default();
        assert!(block.set_choice("suggest_language", Some("en")));
        let mut c = crate::config::Config {
            suggest_language: crate::config::SuggestLanguageConfig::Vietnamese,
            ..crate::config::Config::default()
        };
        block.apply_to(&mut c);
        assert_eq!(
            c.suggest_language,
            crate::config::SuggestLanguageConfig::English
        );
        // A block that says nothing leaves the shared answer alone.
        Tuning::default().apply_to(&mut c);
        assert_eq!(
            c.suggest_language,
            crate::config::SuggestLanguageConfig::English
        );
    }

    #[test]
    fn the_retone_choice_travels_per_app() {
        let mut t = Tuning::default();
        assert!(t.set_choice("retone_committed", Some("mark_line_end")));
        let mut c = crate::config::Config::default();
        t.apply_to(&mut c);
        assert_eq!(c.retone_committed, crate::config::RetoneMode::MarkLineEnd);
        let back = Tuning::from_config(&c);
        assert!(back.choice_is("retone_committed", "mark_line_end"));
        for value in ["off", "mark", "mark_line_end", "keep_position"] {
            let parsed: Tuning =
                toml::from_str(&format!("retone_committed = \"{value}\"")).expect("a block");
            assert!(parsed.choice_is("retone_committed", value), "{value}");
        }
        // An old block's dropped scope key still loads.
        let old: Tuning =
            toml::from_str("retone_committed = \"mark\"\nretone_scope = \"anywhere\"")
                .expect("old block");
        assert!(old.choice_is("retone_committed", "mark"));
    }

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

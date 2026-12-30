// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! The main key path: `process_char`, the Off path, the uinput
//! (Flow) paths, and the word-end macro/auto-restore/rewrite machinery.

use super::*;

/// How a word end relates to a shortcode candidate word: `None` is a normal
/// word; `Word` is a candidate ending on another terminator (it never
/// word-macro-expands); `Close` is the closing ':' of `:name:` (it also
/// restores the raw keys when the lookup matched nothing).
pub(super) enum CandidateEnd {
    None,
    Word,
    Close,
}

/// Fold a key's own delete into the drift repair prepended at the top of
/// the same key. The repair's commit lands behind its presses (the server
/// parks it until the echoes return), so a following `DeleteBefore` would
/// press before the suffix re-lands and eat a kept prefix character
/// (`tô` repaired, then deleted, came back as `ôoo` for `too`). The folded
/// delete counts once: presses grow only past the repaired suffix, and the
/// edit's insert rides the repair commit.
/// Consecutive commits or protocol deletes in one key's action list become
/// one message: clients keep only the last of two adjacent commits and only
/// one of two adjacent surrounding deletes.
pub(super) fn merge_adjacent_actions(actions: &mut Vec<Action>) {
    let mut merged: Vec<Action> = Vec::with_capacity(actions.len());
    for action in actions.drain(..) {
        match (merged.last_mut(), action) {
            (Some(Action::Commit(prev)), Action::Commit(next)) => prev.push_str(&next),
            (Some(Action::DeleteBefore(prev)), Action::DeleteBefore(next)) => *prev += next,
            (_, action) => merged.push(action),
        }
    }
    *actions = merged;
}

fn fold_repair_overlapped_delete(actions: &mut Vec<Action>) {
    let mut i = 0;
    while i + 2 < actions.len() {
        let (backspaces, commit) = match &actions[i] {
            Action::RewriteByBackspace { backspaces, commit } => (*backspaces, commit.clone()),
            _ => {
                i += 1;
                continue;
            }
        };
        let delete = match &actions[i + 1] {
            Action::DeleteBefore(n) => *n,
            _ => {
                i += 1;
                continue;
            }
        };
        let insert = match &actions[i + 2] {
            Action::Commit(s) => s.clone(),
            _ => {
                i += 1;
                continue;
            }
        };
        let suffix = commit.chars().count() as u32;
        let eaten = delete.min(suffix);
        let kept: String = commit.chars().take((suffix - eaten) as usize).collect();
        actions[i] = Action::RewriteByBackspace {
            backspaces: backspaces + (delete - eaten),
            commit: format!("{kept}{insert}"),
        };
        actions.remove(i + 1);
        actions.remove(i + 1);
        i += 1;
    }
}

impl Engine {
    /// Process one character (already decoded from a keysym).
    pub fn process_char(&mut self, c: char) -> Vec<Action> {
        if !crate::bamboo_wrapper::is_word_terminator(c) {
            self.macro_blocked = false;
        }
        let mut preset = self.cancel_inline_macro_preview(c);
        preset.extend(self.flush_preedit_shorthand(c));
        self.prev_screen_valid = self.wrapper.is_valid();
        self.prev_screen = if self.effective_mode() == Mode::Preedit {
            let word = self.wrapper.output();
            let raw = self.wrapper.raw().to_string();
            if raw.is_empty() {
                word
            } else {
                let keys = self.wrapper.restore_raw();
                if word == raw && keys != raw
                    || self.should_auto_restore(
                        &word,
                        &raw,
                        self.wrapper.is_valid_prefix(),
                        self.wrapper.is_valid(),
                        false,
                    )
                {
                    keys
                } else {
                    word
                }
            }
        } else if let Some((_, fix)) = &self.deferred_fix {
            // The pending Flow Backspace correction is the word the slow
            // path would already show before this key; folding the key into
            // it must keep that screen for the next Backspace's restore
            // decision.
            fix.clone()
        } else {
            self.tail.clone()
        };
        // A Backspace rewrite still waiting for the key release lands first,
        // so a key pressed straight after applies on the rewritten screen.
        let mut actions = std::mem::take(&mut preset);
        actions.extend(self.take_deferred_inline_backspace_actions());
        actions.extend(self.take_deferred_macro_revert_actions());
        let terminator_ends_suggestions = self.suggestions
            && self.dodge_inline_autocomplete
            && crate::bamboo_wrapper::is_word_terminator(c);
        actions.extend(self.process_char_inner(c));
        if terminator_ends_suggestions {
            self.suggestions = false;
        }
        fold_repair_overlapped_delete(&mut actions);
        merge_adjacent_actions(&mut actions);
        self.last_was_key = true;
        actions
    }

    /// A shorthand shown on its last key in an inline mode stays a preview
    /// until the word ends: a normal key takes it back to the raw keys and
    /// keeps composing (`vn` `X` gives `vnX`, as in Preedit), while a word
    /// terminator lands the expanded word.
    fn cancel_inline_macro_preview(&mut self, c: char) -> Vec<Action> {
        let Some((shown, raw)) = self.inline_macro_preview.take() else {
            return Vec::new();
        };
        let mark_key = crate::bamboo_wrapper::method_mark_key(
            self.wrapper.method(),
            c,
            raw.chars().any(crate::bamboo_wrapper::is_vowel_letter),
        );
        if (crate::bamboo_wrapper::is_word_terminator(c)
            && !crate::bamboo_wrapper::ms_letter_key(self.wrapper.method(), c)
            && !mark_key)
            || raw.is_empty()
        {
            return Vec::new();
        }
        let mode = self.effective_mode();
        if !matches!(
            mode,
            Mode::Surrounding | Mode::Flow | Mode::ForwardBackspace
        ) {
            return Vec::new();
        }
        let shown_chars = shown.chars().count() as u32;
        let raw_chars = raw.chars().count();
        let mut actions = Vec::new();
        if mode == Mode::Flow {
            let out = encode(self.charset, &raw);
            let want = replace_tail(&self.tail, shown_chars as usize, &out);
            actions.extend(self.per_key_coalesce(want));
        } else {
            actions.push(self.delete_action(mode, shown_chars, raw_chars));
            if !raw.is_empty() {
                actions.push(Action::Commit(encode(self.charset, &raw)));
            }
        }
        self.wrapper.replay_raw(&raw);
        self.tail = raw;
        self.word_mode = Some(mode);
        self.macro_revert = None;
        actions
    }

    /// The optional preview that reopens when Backspace returns a word to
    /// a shorthand's raw keys.
    pub(super) fn preview_macro_after_backspace(&mut self, mode: Mode) -> Vec<Action> {
        if !self.macro_enabled
            || !matches!(
                self.macro_timing,
                crate::config::MacroTimingConfig::PreviewAfterBackspace
            )
        {
            return Vec::new();
        }
        if mode == Mode::Flow {
            self.macro_now_flow(mode).unwrap_or_default()
        } else if matches!(mode, Mode::Surrounding | Mode::ForwardBackspace) {
            self.macro_now_inline(mode).unwrap_or_default()
        } else {
            Vec::new()
        }
    }

    /// Instant shorthand timing in Preedit: the preview shown on the last key
    /// lands as committed text before the next ordinary key starts its own
    /// word, so the key goes after the replacement instead of rebuilding the
    /// preedit from the raw keys.
    fn flush_preedit_shorthand(&mut self, c: char) -> Vec<Action> {
        if !matches!(self.macro_timing, crate::config::MacroTimingConfig::Instant)
            || self.effective_mode() != Mode::Preedit
            || (crate::bamboo_wrapper::is_word_terminator(c)
                && !crate::bamboo_wrapper::ms_letter_key(self.wrapper.method(), c)
                && !crate::bamboo_wrapper::method_mark_key(
                    self.wrapper.method(),
                    c,
                    self.wrapper
                        .raw()
                        .chars()
                        .any(crate::bamboo_wrapper::is_vowel_letter),
                ))
            || !self.wrapper.has_composition()
        {
            return Vec::new();
        }
        let raw = self.wrapper.raw().to_string();
        let word = self.wrapper.output();
        let valid = self.wrapper.is_valid();
        let Some(exp) = self.instant_macro(&raw, &word, valid) else {
            return Vec::new();
        };
        let _ = self.wrapper.finish_word();
        self.release_word_mode();
        self.tail.clear();
        self.reopen_word = None;
        self.reopen_restored = false;
        let encoded = encode(self.charset, &exp);
        let mut actions = self.hide_if_visible();
        actions.push(Action::Commit(encoded.clone()));
        if let Some(ch) = encoded.chars().last() {
            self.note_char(ch);
        }
        actions
    }

    /// A terminator key: a landed word becomes the new reopen record for the
    /// Backspace that may erase this terminator; a terminator typed on an
    /// empty word is a literal sitting between the record's terminator and
    /// the caret, so it must be erased first.
    fn note_reopen(
        &mut self,
        mode: Mode,
        reopen: Option<String>,
        landed: String,
        plain: bool,
        raw_screen: bool,
    ) {
        if mode == Mode::Flow || mode == Mode::Off {
            return;
        }
        if landed.is_empty() {
            if reopen.is_some() {
                self.reopen_word = reopen;
                self.reopen_literals += 1;
            }
        } else {
            self.reopen_word = Some(landed);
            self.reopen_plain = plain;
            self.reopen_raw_screen = raw_screen;
            self.reopen_literals = 0;
        }
    }

    fn process_char_inner(&mut self, c: char) -> Vec<Action> {
        self.macro_revert = None;
        let tail_ended_word = self.tail_ends_word;
        self.tail_ends_word = false;
        if self.reopen_restored {
            self.reopen_word = None;
            self.reopen_restored = false;
        }
        self.reopen_erasing = false;
        let reopen = self.reopen_word.take();
        self.landed_after_finish = None;
        self.landed_plain = false;
        self.landed_raw_screen = false;
        // The strip's landed-word list belongs to the space that ended the
        // word: a later mark (a second space, `.`, `,`) closes it instead.
        self.strip_key = Some(c);
        // The idle-commit clock: only stamped while the feature is on, so
        // the default path costs nothing.
        if self.idle_commit_delay_ms() > 0 {
            self.last_key_at = Some(Instant::now());
        }
        // Re-enter an idle-committed word: the next word character un-commits
        // it (a protocol delete erases the committed text) and replays the
        // raw keys into a live composition, so the word continues as if the
        // pause never happened. Only when the delete is provably safe AND
        // can undo the whole word (the last report must have seen it — the
        // clamp hard rule): otherwise the commit stays final and the key
        // starts a fresh word. Any terminator discards the re-entry instead.
        let mut reentry_delete: Option<Action> = None;
        if let Some((raw, committed, reopened)) = self.idle_committed.take() {
            let need = committed.chars().count() as u32;
            if (reopened || !crate::bamboo_wrapper::is_word_terminator(c))
                && self.effective_mode() == Mode::Preedit
                && self.preedit_reentry_delete_ok(need, reopened)
            {
                debug_log::log("buf commit=reentry");
                // The committed word is still the screen before the key: a
                // Backspace after it must return to that word, not delete a
                // character of the raw keys (`aa ` Backspace `g` Backspace).
                self.prev_screen = committed;
                self.prev_screen_valid = true;
                self.wrapper.replay_raw(&raw);
                reentry_delete = Some(Action::DeleteBefore(need));
            }
        }
        // Emoji shortcode candidate: the word typed directly after ':'
        // composes like any word — the closing ':' looks the raw keys up
        // (macros first, then the emoji table) and rewrites the shown text
        // to the emoji; any other word end leaves the composed word, so
        // Vietnamese typing after ':' works. Runs even with Vietnamese
        // processing off — shortcodes are not marks, they are replacements
        // (see `process_char_off`).
        if !self.emoji_word
            && self.emoji_enabled
            && !self.wrapper.has_composition()
            && !self.url_word
            && self.last_char == Some(':')
            && !crate::bamboo_wrapper::is_word_terminator(c)
        {
            self.emoji_word = true;
        }

        if !self.wrapper.is_enabled() || self.effective_mode() == Mode::Off {
            return self.process_char_off(c);
        }

        // The completion evidence is per word: a terminator ends it, so the
        // next word picks its delete transport again. The terminator key can
        // still rewrite this word (a macro at the word end, an emoji
        // shortcode's closing ':'); clear it for mode resolution, then keep
        // it for that rewrite and drop it once the key is done.
        let terminator_ends_suggestions = self.suggestions
            && self.dodge_inline_autocomplete
            && crate::bamboo_wrapper::is_word_terminator(c);
        if terminator_ends_suggestions {
            self.suggestions = false;
        }

        let mode = self.key_mode();
        if terminator_ends_suggestions {
            self.suggestions = true;
        }
        // Flow only: a same-letter press after a release waits for key-up
        // before composing, so a hold is not cut by an injected delete.
        self.wrapper.set_defer_doubles(
            mode == Mode::Flow
                && self.wrapper.keep_repeats_raw_on()
                && !self.flow_atomic_route_ready(),
        );

        // Experimental retone of a committed word: a tone key typed after the
        // caret was moved to a word's end repairs that word instead of
        // starting a new one (see `retone`). Off = nothing runs here. A retone
        // still waiting for its report belongs to the key that armed it, so
        // any later key drops it and leaves the typed letter alone.
        if self.retone.is_on() {
            self.pending_retone = None;
            if let Some(actions) = self.retone_at_caret(c, mode) {
                return actions;
            }
        }

        // URL bypass, one way in: a real URL (`://` completed by this `/`,
        // or the word `www` ending at the previous `.`) opens a span that
        // keeps the whole address raw until a sentence boundary. No built-in
        // character starts a bypass — punctuation in prose never blocks
        // marks. The URL evidence comes from the word that just ended
        // (`note_url_pending`); `last_char` is its terminator.
        if !self.url_word && !self.wrapper.has_composition() {
            let scheme_arm =
                c == '/' && self.scheme_pending && matches!(self.last_char, Some(':') | Some('/'));
            let www_arm = self.www_pending && !crate::bamboo_wrapper::is_word_terminator(c);
            if self.bypass_url && (scheme_arm || www_arm) {
                self.url_word = true;
                self.url_span = scheme_arm || www_arm;
                self.raw_word_start = self.tail.chars().count();
            }
        }
        // The URL evidence is only good for the key right after it.
        self.scheme_pending = false;
        self.www_pending = false;
        if self.url_word {
            let mut actions = Vec::new();
            // The address is typed straight into the application, key by key:
            // a batch still parked would land after all of them and the URL
            // came out reordered (`//example.com/a?b=c https:`). Land it now,
            // in the order the keys were typed.
            if let Some((_, text)) = self.per_key_park.take() {
                actions.push(Action::CommitNow(text));
            }
            if self.preedit_visible {
                self.preedit_visible = false;
                actions.push(Action::HidePreedit);
            }
            // Span mode: the URL-internal separators belong to the address
            // and keep it raw (`?x=1&y=2#top`, hyphens). Per-word mode: only
            // `-`/`+` stay inside (`--` must still become an em dash in
            // normal text).
            let keep = if self.url_span {
                URL_SPAN_KEEP.contains(&c)
            } else {
                matches!(c, '-' | '+')
            };
            if crate::bamboo_wrapper::is_word_terminator(c) && !keep {
                self.url_word = false;
                self.url_span = false;
                self.emoji_word = false;
                self.tail.clear();
            } else {
                self.tail.push(c);
            }
            self.note_char(c);
            actions.push(Action::Forward);
            return actions;
        }

        // The uinput modes: the raw key goes straight to the application and
        // bamboo keeps composing internally; nothing is committed until the
        // word ends (see `process_char_uinput`). Per-key display features
        // (em-dash, double space) stay off here — these modes are for
        // terminals and games, where rewriting before the word ends cannot
        // work anyway.
        if mode == Mode::Flow {
            return self.process_char_uinput(mode, c, tail_ended_word);
        }

        // `--` -> `—`: the first `-` was already forwarded by the terminator
        // path, so this key replaces it.
        // The rewrite needs a delete transport; without one the second '-'
        // stays literal instead of duplicating the replacement.
        if self.em_dash
            && (self.deletes_allowed() || forwards_delete(mode))
            && c == '-'
            && self.last_char == Some('-')
        {
            // The first `-` may still be a live composition (the French VNI
            // preset marks `-` as nặng, literal with no vowel): the dash
            // replaces that text, so the wrapper must not compose from it.
            let had_preedit = self.preedit_visible;
            let shown = (mode == Mode::Preedit && had_preedit).then(|| self.preedit_text());
            let mut actions = self.hide_if_visible();
            self.wrapper.reset();
            self.release_word_mode();
            if let Some(shown) = shown {
                // Hiding the preedit took the whole word with it, and a
                // delete counted from the app's report would eat the
                // character before it (`s)--` lost its `)`): the commit
                // carries the word with the dash in place of its last `-`.
                let base = shown.strip_suffix('-').unwrap_or(&shown);
                actions.push(Action::Commit(format!("{base}—")));
            } else {
                actions.push(self.delete_action(mode, 1, 1));
                actions.push(Action::Commit("—".into()));
            }
            self.tail = replace_tail(&self.tail, 1, "—");
            self.reopen_word = reopen;
            self.note_char('—');
            return actions;
        }

        // Double space -> ". ": drop the first space, insert the period, let
        // this space through.
        if self.double_space_period
            && (self.deletes_allowed() || forwards_delete(mode))
            && c == ' '
            && self.last_char == Some(' ')
            // The space already after a sentence end (`. `, `! `, `? `) takes
            // no second period: a triple space is one period and plain spaces.
            && !self.sentence_end
        {
            let mut actions = self.hide_if_visible();
            // The space travels with the period: a commit after an injected
            // delete waits for the echoes, and a forwarded space overtook it
            // in Preedit (`a  b  c` -> `a. b .c`).
            actions.push(self.delete_action(mode, 1, 2));
            actions.push(Action::Commit(". ".into()));
            // The space is ours now that it travels inside the commit: the
            // tracked region must hold it, or the next word's edit counts one
            // character short and erases the space (`  x` gave `.x` in
            // Surrounding).
            self.tail = replace_tail(&self.tail, 1, ". ");
            if reopen.is_some() {
                self.reopen_word = reopen;
                self.reopen_literals += 1;
            }
            self.note_char('.');
            self.note_char(' ');
            return actions;
        }

        // If the resolved mode is not preedit but a stale preedit string is
        // still on screen (mode resolved per client, ST data arriving later),
        // clear it first so the client never shows both preedit and commits.
        let mut actions = Vec::new();
        if let Some(del) = reentry_delete {
            // The un-commit delete must reach the client before the preedit
            // string that replaces the committed text.
            actions.push(del);
        }
        if mode != Mode::Preedit && self.preedit_visible {
            actions.push(Action::HidePreedit);
        }

        // Surrounding-text verification runs before the key changes anything,
        // while the composition still matches `tail`.
        actions.extend(self.verify_surrounding(mode));

        // Auto-capitalization: first letter of a word that starts a sentence.
        // The uppercase character is fed to the composition itself, so
        // bamboo-core keeps the word's case for later transformations.
        let cap = self.auto_capitalize
            && c.is_alphabetic()
            && !self.wrapper.has_composition()
            && self.capitalize_next;
        if !self.wrapper.has_composition() {
            // The strip's accept re-applies this decision when a candidate is
            // picked for the word in flight — `note_char` below clears
            // `capitalize_next` once the word started (the uinput rewrite
            // records it for the same reason).
            self.cap_word = cap;
        }
        let c = if cap {
            c.to_uppercase().next().unwrap_or(c)
        } else {
            c
        };

        // The literal text before this word (`[` kept literal at the word
        // start) is not the word's: the legacy-charset rewrite keeps it.
        if !self.wrapper.has_composition() {
            self.tail_prefix = self.tail.clone();
        }
        match self.wrapper.process_char(c) {
            Outcome::PassThrough => {
                if mode != Mode::Preedit {
                    if let Some(actions) = self.macro_now_inline(mode) {
                        return actions;
                    }
                }
                // A literal inside a live word is erasable like the keys
                // around it: Backspace removes it before the terminator. One
                // outside a word sits between the terminator and the caret,
                // so it has to be erased first.
                if self.wrapper.has_composition() {
                    self.reopen_word = reopen;
                } else if reopen.is_some() {
                    self.reopen_word = reopen;
                    self.reopen_literals += 1;
                }
                if cap {
                    // The app would insert the raw (lowercase) key itself, so
                    // commit the uppercase letter instead of forwarding.
                    let upper: String = c.to_uppercase().collect();
                    self.tail.push_str(&upper);
                    self.note_char(c);
                    actions.push(Action::Commit(upper));
                    actions
                } else if mode == Mode::Preedit && self.preedit_visible {
                    // The preedit still shows the word before this literal
                    // key. Forwarding it would insert the key into the
                    // buffer while the old preedit stays on screen and the
                    // word end commits both (`}}} ` for `}6` Backspace `} `).
                    self.note_char(c);
                    let logical = self.preedit_text();
                    if logical.is_empty() {
                        self.preedit_visible = false;
                        actions.push(Action::HidePreedit);
                    } else {
                        let text = self.preedit_display(&logical);
                        let cursor = text.chars().count() as u32;
                        actions.push(Action::UpdatePreedit { text, cursor });
                    }
                    actions
                } else {
                    self.tail.push(c);
                    self.note_char(c);
                    actions.push(Action::Forward);
                    actions
                }
            }
            Outcome::Finish {
                word,
                keys,
                valid,
                valid_prefix,
            } => {
                let raw = keys.raw.clone();
                if self.emoji_word && c == ':' {
                    // The closing ':' of a shortcode: try the rewrite while
                    // the flag is still up (`uinput_rewrite` keys its
                    // per-key branch on it). No URL evidence is recorded —
                    // a shortcode context is not prose.
                    let close = self.emoji_close_rewrite(mode, &word, &raw);
                    self.emoji_word = false;
                    if let Some(mut close) = close {
                        // The word is gone from the wrapper (the Finish
                        // reset it): close the strip with the rewrite.
                        close.extend(self.suggest_step());
                        return close;
                    }
                    // Miss: the shortcode stays as typed — the raw keys, not
                    // the composed word, and no word-macro expansion.
                    actions.extend(self.on_finish(
                        mode,
                        word,
                        keys,
                        valid,
                        valid_prefix,
                        CandidateEnd::Close,
                    ));
                    let landed = self.landed_after_finish.take().unwrap_or_default();
                    let plain = self.landed_plain;
                    let raw_screen = self.landed_raw_screen;
                    self.landed_plain = false;
                    self.landed_raw_screen = false;
                    self.note_reopen(mode, reopen, landed, plain, raw_screen);
                    self.note_char(c);
                    actions.extend(self.suggest_step());
                    return actions;
                }
                let candidate = if self.emoji_word {
                    CandidateEnd::Word
                } else {
                    CandidateEnd::None
                };
                self.emoji_word = false;
                // The word just ended on this terminator: record URL
                // evidence (`://` scheme, `www.`) before the state is cleared.
                self.note_url_pending(&raw, c);
                actions.extend(self.on_finish(mode, word, keys, valid, valid_prefix, candidate));
                let landed = self.landed_after_finish.take().unwrap_or_default();
                let plain = self.landed_plain;
                let raw_screen = self.landed_raw_screen;
                self.landed_plain = false;
                self.landed_raw_screen = false;
                self.note_reopen(mode, reopen, landed, plain, raw_screen);
                // The terminator itself reaches the application last.
                self.note_char(c);
                actions.extend(self.suggest_step());
                actions
            }
            Outcome::Edit(edit) => {
                if mode != Mode::Preedit {
                    if let Some(actions) = self.macro_now_inline(mode) {
                        return actions;
                    }
                }
                // The key only composes a word after the terminator: erasing
                // it again with Backspace leaves the terminator, so the word
                // before it stays reopenable.
                self.reopen_word = reopen;

                // Only a real edit changes the in-flight word; a Consumed
                // no-op must not re-emit the list and reset the server's
                // page.
                let changed = !edit.is_empty();
                actions.extend(self.on_edit(mode, edit));
                if changed {
                    actions.extend(self.suggest_step());
                }
                actions
            }
        }
    }

    /// The closing ':' of a shortcode candidate: look the raw name up —
    /// macros first, then the emoji tables — and rewrite the shown
    /// `:<shown>` text through the same delete+commit machinery as the
    /// macro expansion. `shown` is the text between the colons as the
    /// application holds it (the composed word in the inline modes; Flow
    /// erases by the tracked tail instead); `raw` is what the user typed,
    /// and what the lookup uses. `None` = no match (or no delete
    /// transport): the caller leaves the text as typed and lets the ':'
    /// close it. Nothing about the typed text is logged (engine rule).
    fn emoji_close_rewrite(&mut self, mode: Mode, shown: &str, raw: &str) -> Option<Vec<Action>> {
        let name = raw.to_lowercase();
        // A user macro keyed ":name:" wins over the emoji table, the
        // same precedence macros have over every other replacement.
        let replacement = self
            .macros
            .expand(
                &format!(":{name}:"),
                false,
                &self.time_format,
                &self.date_format,
            )
            .or_else(|| self.emojis.lookup(&name).map(str::to_string))?;
        debug_log::log("ext emoji=shortcode matched=1");
        if mode == Mode::Flow {
            // None: the closing ':' is part of the shortcode and must not
            // reach the application. Land the in-flight batch first: the
            // erase must count against the screen the tail models. The
            // committed ':' sits one char before the candidate's region, so
            // the erase covers both — and the commit stays synchronous,
            // riding the server's echo wait (the per-key coalesce would
            // diff against the region alone and leave the ':' on screen).
            let mut actions = Vec::new();
            if let Some((_, text)) = self.per_key_park.take() {
                actions.push(Action::CommitNow(text));
            }
            // A standing browser completion selection takes one of the
            // Backspaces; the marker style pays for it like every other Flow
            // rewrite.
            let mut n = (1 + self.tail.chars().count()) as u32;
            let marker = self.completion_selection_stands() && self.marker_delete();
            if self.completion_selection_stands() {
                n += 1;
                self.completion_selection = false;
            }
            if n > 1 {
                actions.push(if marker {
                    Action::InjectMarkerBackspaces(n)
                } else {
                    Action::InjectBackspaces(n)
                });
            }
            // The replacement lands through the charset encoder like every
            // word end; the tail mirrors the screen it just created.
            let encoded = encode(self.charset, &replacement);
            actions.push(Action::Commit(encoded.clone()));
            if self.post_delay_ms > 0 {
                actions.push(Action::PostDelay(self.post_delay_ms));
            }
            self.tail = encoded;
            if let Some(ch) = self.tail.chars().last() {
                self.note_char(ch);
            }
            return Some(actions);
        }
        if !(self.deletes_allowed() || forwards_delete(mode)) {
            // No delete transport: the rewrite would duplicate the
            // replacement over the composed text — keep the text as typed.
            return None;
        }
        let mut actions = Vec::new();
        // The replacement lands through the charset encoder like every word
        // end; the erase width is the encoded form's, the screen it creates.
        let encoded = encode(self.charset, &replacement);
        if mode == Mode::Preedit {
            // The candidate word is still live preedit: hide it and erase
            // only the committed leading ':'.
            actions.extend(self.hide_if_visible());
            actions.push(self.delete_action(mode, 1, encoded.chars().count()));
        } else {
            // The screen shows the raw keys while the wrapper composes the
            // shortcode word (`:ghost` shows `ghost`, the wrapper holds
            // `ghót`): erase by the tracked screen text, not the composed
            // output, or the leading ':' stays behind (`:👻`).
            let screen_chars = if self.tail.is_empty() {
                shown.chars().count()
            } else {
                self.tail.chars().count()
            };
            actions.push(self.delete_action(
                mode,
                (1 + screen_chars) as u32,
                encoded.chars().count(),
            ));
        }
        let last = encoded.chars().last();
        actions.push(Action::Commit(encoded));
        // The word is gone from the screen: a stale tail made the next
        // Backspace and word model operate on text that is no longer there.
        self.tail.clear();
        // The closing ':' is consumed by the shortcode, not left on screen:
        // remembering it armed the next word as a shortcode candidate
        // (`:ghost:smile:` turned the following text into an emoji).
        if let Some(ch) = last {
            self.note_char(ch);
        } else {
            self.last_char = None;
        }
        Some(actions)
    }

    /// Clamp a delete count to what the client's last surrounding-text report
    /// says exists before the cursor. Defensive against app-side rewrites
    /// racing between our verify and the delete (mutter segfaults on
    /// out-of-range deletes even with the capability present).
    pub(super) fn clamp_delete(&self, n: u32) -> u32 {
        // A report that never described our own text says nothing about what
        // sits before the caret (Chrome's tab-search box while Docs holds the
        // word), and this client's delete goes out as real key presses.
        if self.key_delete_only() {
            return n;
        }
        match &self.surrounding {
            Some((text, cursor)) => {
                let have = text.chars().take(*cursor as usize).count() as u32;
                n.min(have)
            }
            None => n,
        }
    }

    /// Prefix length (in chars) of the last ST report — what the client
    /// showed before the cursor when it last spoke.
    fn report_prefix_len(&self) -> usize {
        self.surrounding.as_ref().map_or(0, |(text, cursor)| {
            (*cursor as usize).min(text.chars().count())
        })
    }

    /// The delete half of a rewrite for this keystroke: the protocol delete
    /// (or the server's uinput fallback) in the inline modes, key events
    /// forwarded through IBus in the ForwardBackspace mode.
    pub(super) fn delete_action(&mut self, mode: Mode, n: u32, insert_len: usize) -> Action {
        // Experimental: a browser's inline completion is a selection starting
        // at the caret we committed behind, so a forwarded Backspace deletes
        // that selection instead of our character (`o` + `r` → `oỏ`). The
        // protocol delete targets the caret itself, so the app drops its
        // completion and the marked word lands where it belongs.
        if self.autocomplete_selection() {
            // Address-bar fix, marker style: `·` starts no suggestion, so the
            // browser drops its inline completion and its selection before the
            // deletes arrive, and real key presses then remove exactly our own
            // characters. That is the reference strategy (ArecaIME's Keys
            // backend): the protocol delete made Chrome drop the suggestion
            // together with one of our letters. Only the marker style changes —
            // "raw" and every non-browser client keep the protocol delete,
            // and with the switch off this whole branch is skipped.
            if self.marker_delete() {
                return Action::ForwardBackspaces(n);
            }
            // "Xoá thẳng" types nothing: the first Backspace takes Chrome's
            // completion selection (log 09/12 09:52 — `del mode=flow n=1
            // op=inject` left `d` on screen, the suggestion gone), so one more
            // removes our own characters.
            if self.completion_selection_stands() {
                self.completion_selection = false;
                // One shot: the selection is deleted here, so a later rewrite
                // in the same word has nothing left to pay for (`đóc` arrived
                // as `óc` when the extra survived).
                self.completion_selection = false;
                return Action::ForwardBackspaces(n + 1);
            }
            return self.tracked_delete(n, insert_len);
        }
        if self.forward_by_keys(mode) {
            Action::ForwardBackspaces(n)
        } else {
            self.tracked_delete(n, insert_len)
        }
    }

    /// Whether this keystroke's delete rides forwarded key events. The forward
    /// mode presses keys only where a report is missing (terminal, XIM), where
    /// the client already proved it drops protocol deletes, or for the browser
    /// and Electron family, which drops them by design (Google Docs in Chrome
    /// doubled every word through the protocol). Every other reporting client
    /// gets the protocol delete: one message, no wait, and the only transport
    /// that reaches a client whose IM context discards forwarded key events
    /// (GTK4 on Ubuntu 26.04: the raw word stayed and the marked one was
    /// appended, then erased by its own deletes). The experimental switch
    /// lets that family take the protocol route when its report proves it
    /// holds our own word; a foreign report keeps the forwarded keys.
    fn forward_by_keys(&self, mode: Mode) -> bool {
        let browser_forward = self.client_cannot_delete_surrounding()
            && !(self.forward_report_delete && self.report_describes_our_word());
        forwards_delete(mode)
            && (self.drops_deletes()
                || browser_forward
                || (self.report_prefix_len() == 0 && !self.x11_delete_without_report_ok()))
    }

    /// Delete count for this keystroke. The forward modes delete with real key
    /// events, which remove exactly what is on screen; clamping to the last
    /// surrounding-text report would under-delete there (the report can
    /// predate the commit). The protocol path keeps the clamp.
    pub(super) fn delete_count(&self, mode: Mode, n: u32) -> u32 {
        if self.forward_by_keys(mode) {
            n
        } else {
            self.clamp_delete(n)
        }
    }

    /// A `DeleteBefore` whose delivery the next ST report proves or refutes
    /// (see `awaiting_delete_proof`). Pure deletions (no paired insert)
    /// cannot be told apart from a stale report, so they stay untracked.
    fn tracked_delete(&mut self, n: u32, insert_len: usize) -> Action {
        // Hard rule (see `delete_count`): never ask for more characters than
        // the last report says sit before the caret. An out-of-range delete
        // aborts mutter (`before >= start`) and hangs the desktop.
        let n = self.clamp_delete(n);
        if insert_len == 0 || self.key_delete_only() {
            return Action::DeleteBefore(n);
        }
        let prefix = self.report_prefix_len();
        let healthy = prefix.saturating_sub(n as usize) + insert_len;
        let swallowed = prefix + insert_len;
        if swallowed != healthy {
            self.awaiting_delete_proof = Some(DeleteProof {
                healthy,
                swallowed,
                base: self.tail.clone(),
                insert_len,
            });
            self.delete_proof_seen = 0;
        }
        Action::DeleteBefore(n)
    }

    /// English mode: forward everything, but macros still work when
    /// `macro_in_off_mode` is set (the wrapper tracks the raw keys).
    fn process_char_off(&mut self, c: char) -> Vec<Action> {
        match self.wrapper.process_char(c) {
            Outcome::Finish { keys, valid, .. } => {
                let raw = keys.raw;
                if self.emoji_word && c == ':' {
                    // The closing ':' of a shortcode in Off mode: the name
                    // is the tracked tail (everything is raw here).
                    let shown = std::mem::take(&mut self.tail);
                    let mode = self.effective_mode();
                    let close = self.emoji_close_rewrite(mode, &shown, &raw);
                    self.emoji_word = false;
                    if let Some(actions) = close {
                        return actions;
                    }
                    // Miss: fall through — the raw text stays and the ':'
                    // closes the shortcode as typed.
                }
                let candidate = self.emoji_word;
                self.emoji_word = false;
                // Expansion rewrites committed text; without a delete
                // transport the commit would duplicate the raw keys.
                // A shortcode candidate word never word-macro-expands.
                if !candidate
                    && self.macro_enabled
                    && !self.macro_blocked_at_word_end()
                    && self.macro_in_off_mode
                    && !raw.is_empty()
                    && self.deletes_allowed()
                {
                    if let Some(exp) = self.expand_macro(&raw, &raw, valid) {
                        // The expansion lands through the charset encoder
                        // like every word end.
                        let encoded = encode(self.charset, &exp);
                        let mut actions = Vec::new();
                        if !self.tail.is_empty() {
                            actions.push(self.tracked_delete(
                                self.tail.chars().count() as u32,
                                encoded.chars().count(),
                            ));
                        }
                        actions.push(Action::Commit(encoded.clone()));
                        // Word ended: drop the tracked tail (same reason as
                        // `on_finish`).
                        if let Some(c) = encoded.chars().last() {
                            self.note_char(c);
                        }
                        self.tail.clear();
                        actions.push(Action::Forward);
                        return actions;
                    }
                }
                self.tail.clear();
                self.note_char(c);
                vec![Action::Forward]
            }
            _ => {
                if let Some(actions) = self.macro_now_off() {
                    return actions;
                }
                self.tail.push(c);
                self.note_char(c);
                vec![Action::Forward]
            }
        }
    }

    fn macro_blocked_at_word_end(&self) -> bool {
        self.macro_blocked
            && !matches!(
                self.macro_timing,
                crate::config::MacroTimingConfig::PreviewAfterBackspace
            )
    }

    fn expand_macro(&self, raw: &str, word: &str, valid: bool) -> Option<String> {
        if !self.macro_enabled {
            return None;
        }
        // A key sequence that already forms a valid Vietnamese word is much
        // more likely normal typing than a shorthand ("cam", "moi") — do
        // not expand it. `macro_expand_valid_words` opts out of the guard:
        // a colliding shorthand then makes that word reachable only by
        // backspacing one key out.
        if valid && !self.macro_expand_valid_words {
            return None;
        }
        let expand = |key: &str| {
            self.macros.expand(
                key,
                self.capitalize_macro,
                &self.time_format,
                &self.date_format,
            )
        };
        // The shown word comes first: the keys can compose into another word
        // (`coffee` shows `cofee`), and the shorthand follows the screen.
        expand(word).or_else(|| if word != raw { expand(raw) } else { None })
    }

    /// The shorthand the typed word completes right now: no longer key may
    /// start with it, or the longer one could never be typed (`tk` waits
    /// while `tks` exists).
    fn instant_macro(&self, raw: &str, word: &str, valid: bool) -> Option<String> {
        let exp = self.expand_macro(raw, word, valid)?;
        if self.macros.has_longer_key(raw, self.capitalize_macro)
            || self.macros.has_longer_key(word, self.capitalize_macro)
        {
            return None;
        }
        Some(exp)
    }

    /// Remember an immediate expansion so the next Backspace can take it
    /// back to the raw keys without the last one.
    fn arm_macro_revert(&mut self, shown: &str, raw: &str, mode: Mode) {
        self.macro_revert = Some(MacroRevert {
            shown: shown.to_string(),
            raw: replace_tail(raw, 1, ""),
            mode,
        });
    }

    /// Whether the revert's deletes are injected Backspace presses, which
    /// cannot land while the user's Backspace is held: Flow's per-key route
    /// injects them, and the inline modes inject when the server has no
    /// protocol delete for this client (Google Docs' hidden textarea).
    pub(super) fn revert_waits_for_release(&self, mode: Mode) -> bool {
        match mode {
            Mode::Flow => true,
            _ => {
                self.uinput_available()
                    && self.may_inject()
                    && (!forwards_delete(mode) || self.transport_types_text())
            }
        }
    }

    /// An inline Backspace rewrite held for the release fires first when the
    /// next key arrives before the key-up.
    pub(super) fn take_deferred_inline_backspace_actions(&mut self) -> Vec<Action> {
        match self.deferred_inline_backspace.take() {
            Some((_, pending)) => {
                debug_log::log("del mode=backspace why=deferred_inline_on_key");
                pending
            }
            None => Vec::new(),
        }
    }

    /// The inline Backspace rewrite for one wrapper edit: erase and commit
    /// the replacement, then keep the tail, last character and strip in step.
    pub(super) fn inline_backspace_rewrite(
        &mut self,
        mode: Mode,
        edit: &crate::bamboo_wrapper::Edit,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        if edit.delete_chars > 0 {
            let insert_len = edit.insert.chars().count();
            actions.push(self.delete_action(
                mode,
                self.delete_count(mode, edit.delete_chars as u32),
                insert_len,
            ));
        }
        if !edit.insert.is_empty() {
            actions.push(Action::Commit(edit.insert.clone()));
            self.tail = replace_tail(&self.tail, edit.delete_chars, &edit.insert);
        } else {
            self.tail = replace_tail(&self.tail, edit.delete_chars, "");
        }
        if actions.is_empty() {
            // Nothing to delete and nothing to insert: the key is swallowed.
            // Silent until a "held Backspace stops" report made the difference
            // between this and a forwarded key impossible to see.
            debug_log::log(&format!(
                "del ok=0 why=consumed mode={mode:?} dc={} ins={}",
                edit.delete_chars,
                edit.insert.chars().count()
            ));
            actions.push(Action::Consumed);
        }
        if actions != vec![Action::Consumed] {
            let last = self.tail.chars().last();
            self.note_after_erase(last);
        }
        // The Backspace changed the in-flight word: the strip follows it down
        // (list for the shorter word, or hide once nothing completes it) —
        // the preedit arm's contract, inline flavor.
        actions.extend(self.suggest_step_after_erase());
        actions
    }

    /// A revert held for the Backspace release fires now: a key pressed
    /// before the release still lands after the restored word.
    pub(super) fn take_deferred_macro_revert_actions(&mut self) -> Vec<Action> {
        match self.deferred_macro_revert.take() {
            Some((_, revert)) => {
                debug_log::log("del mode=backspace why=deferred_revert_on_key");
                self.revert_macro(revert)
            }
            None => Vec::new(),
        }
    }

    /// The immediate expansion's Backspace: erase the expansion and put the
    /// raw prefix back as the live word, the key never having been typed.
    pub(super) fn revert_macro(&mut self, revert: MacroRevert) -> Vec<Action> {
        let mode = revert.mode;
        let shown = revert.shown.chars().count();
        self.wrapper.replay_raw(&revert.raw);
        // The restored word reads as typing those keys would: the raw keys
        // when the composed shape is not a word (`cofe`, not `còe`), and the
        // wrapper is told the screen holds those keys so the next Backspace
        // and key follow the restored-word path.
        let word = self.wrapper.output();
        let restore = if self.should_auto_restore(
            &word,
            &revert.raw,
            self.wrapper.is_valid_prefix(),
            self.wrapper.is_valid(),
            false,
        ) {
            Some(self.wrapper.restore_raw())
        } else {
            self.restore_raw_word()
        };
        let shown_text = match restore {
            Some(raw) => {
                self.wrapper.resync_output_to(&raw);
                raw
            }
            None => word,
        };
        let mut actions = Vec::new();
        match mode {
            Mode::Flow => {
                let out = encode(self.charset, &shown_text);
                let want = replace_tail(&self.tail, shown, &out);
                if revert.raw.is_empty() {
                    self.release_word_mode();
                } else {
                    self.word_mode = Some(Mode::Flow);
                }
                actions.extend(self.per_key_coalesce(want));
            }
            Mode::Off => {
                let out = encode(self.charset, &revert.raw);
                if !out.is_empty() {
                    actions.push(self.tracked_delete(shown as u32, out.chars().count()));
                    actions.push(Action::Commit(out.clone()));
                } else {
                    actions.push(self.tracked_delete(shown as u32, 0));
                }
                self.tail = out;
            }
            _ => {
                let out = encode(self.charset, &shown_text);
                actions.push(self.delete_action(mode, shown as u32, out.chars().count()));
                if !out.is_empty() {
                    actions.push(Action::Commit(out.clone()));
                }
                if revert.raw.is_empty() {
                    self.release_word_mode();
                } else {
                    self.word_mode = Some(mode);
                }
                self.tail = replace_tail(&self.tail, shown, &out);
            }
        }
        if let Some(c) = self.tail.chars().last() {
            self.note_char(c);
        }
        actions
    }

    /// A shorthand on its last key in the inline modes: the word is replaced
    /// on the spot and ends, and Backspace can take it back.
    fn macro_now_inline(&mut self, mode: Mode) -> Option<Vec<Action>> {
        if self.emoji_word || !self.wrapper.has_composition() {
            return None;
        }
        if matches!(self.macro_timing, crate::config::MacroTimingConfig::WordEnd) {
            return None;
        }
        if !self.deletes_allowed() && !forwards_delete(mode) {
            return None;
        }
        let raw = self.wrapper.raw().to_string();
        let word = self.wrapper.output();
        let valid = self.wrapper.is_valid();
        let exp = self.instant_macro(&raw, &word, valid)?;
        let (word, _keys, _valid, _prefix) = self.wrapper.finish_word();
        let encoded = encode(self.charset, &exp);
        // A literal bracket kept before the word lives in `tail` as its
        // prefix: only the word after that prefix is the macro's to erase.
        let (prefix, old_word) = match self.tail.strip_prefix(self.tail_prefix.as_str()) {
            Some(rest) => (self.tail_prefix.clone(), rest.to_string()),
            None => (String::new(), self.tail.clone()),
        };
        let mut actions = self.hide_if_visible();
        if !old_word.is_empty() {
            actions.push(self.delete_action(
                mode,
                old_word.chars().count() as u32,
                encoded.chars().count(),
            ));
        }
        actions.push(Action::Commit(encoded.clone()));
        if !word.is_empty() {
            self.prev_committed_word = self.last_committed_word.take();
            self.last_committed_word = Some(word);
        }
        if let Some(c) = encoded.chars().last() {
            self.note_char(c);
        }
        self.tail = format!("{prefix}{encoded}");
        self.release_word_mode();
        self.strip_landing = false;
        self.arm_macro_revert(&encoded, &raw, mode);
        if matches!(
            self.macro_timing,
            crate::config::MacroTimingConfig::Preview
                | crate::config::MacroTimingConfig::PreviewAfterBackspace
        ) {
            self.inline_macro_preview = Some((encoded.clone(), raw));
        }
        actions.extend(self.suggest_step());
        Some(actions)
    }

    /// The same in Flow: the expansion lands through the per-key batch with
    /// no terminator.
    fn macro_now_flow(&mut self, mode: Mode) -> Option<Vec<Action>> {
        if self.emoji_word || !self.wrapper.has_composition() {
            return None;
        }
        if matches!(self.macro_timing, crate::config::MacroTimingConfig::WordEnd) {
            return None;
        }
        let raw = self.wrapper.raw().to_string();
        let word = self.wrapper.output();
        let valid = self.wrapper.is_valid();
        let exp = self.instant_macro(&raw, &word, valid)?;
        // The screen base holds only the keys already landed for this word;
        // the triggering key has not been emitted yet. Count the word's
        // characters against the tracked tail (prefix excluded) or the kept
        // prefix loses its punctuation in a fast burst.
        let old_word_chars = self
            .tail
            .strip_prefix(self.tail_prefix.as_str())
            .map_or_else(|| self.tail.chars().count(), |rest| rest.chars().count());
        let (word, _keys, _valid, _prefix) = self.wrapper.finish_word();
        if !word.is_empty() {
            self.prev_committed_word = self.last_committed_word.take();
            self.last_committed_word = Some(word);
        }
        self.release_word_mode();
        self.strip_landing = false;
        let shown = encode(self.charset, &exp);
        self.arm_macro_revert(&shown, &raw, mode);
        if matches!(
            self.macro_timing,
            crate::config::MacroTimingConfig::Preview
                | crate::config::MacroTimingConfig::PreviewAfterBackspace
        ) {
            self.inline_macro_preview = Some((shown.clone(), raw));
        }
        let mut actions = self.uinput_rewrite(&exp, None, old_word_chars);
        actions.extend(self.suggest_step());
        Some(actions)
    }

    /// The same in OFF mode, with macros still on there.
    fn macro_now_off(&mut self) -> Option<Vec<Action>> {
        if self.emoji_word
            || !self.macro_enabled
            || !self.macro_in_off_mode
            || !self.deletes_allowed()
        {
            return None;
        }
        let raw = self.wrapper.raw().to_string();
        if raw.is_empty() {
            return None;
        }
        let valid = self.wrapper.is_valid();
        let exp = self.instant_macro(&raw, &raw, valid)?;
        let encoded = encode(self.charset, &exp);
        let mut actions = Vec::new();
        if !self.tail.is_empty() {
            actions.push(
                self.tracked_delete(self.tail.chars().count() as u32, encoded.chars().count()),
            );
        }
        actions.push(Action::Commit(encoded.clone()));
        if let Some(c) = encoded.chars().last() {
            self.note_char(c);
        }
        self.tail.clear();
        // The shorthand ends the word: the wrapper's raw keys belong to it.
        let _ = self.wrapper.finish_word();
        let mode = self.effective_mode();
        self.arm_macro_revert(&encoded, &raw, mode);
        Some(actions)
    }

    /// The preedit string shown to the client. The preedit is sent with
    /// `IBUS_ENGINE_PREEDIT_COMMIT`, so the client commits whatever it
    /// displays when it resets the context (a mouse click, a focus change):
    /// the display must therefore already be the final text — the macro
    /// expansion and the auto-restore to the raw keys, exactly like
    /// ibus-bamboo shows the processed string in its preedit.
    pub(super) fn preedit_text(&mut self) -> String {
        self.preedit_text_with_macro(true)
    }

    /// A Backspace that leaves a shorthand's raw keys (`vna` -> `vn`) shows
    /// those keys rather than re-opening the macro preview: the inline modes
    /// do the same.
    pub(super) fn preedit_text_after_backspace(&mut self) -> String {
        self.preedit_text_with_macro(false)
    }

    fn preedit_text_with_macro(&mut self, allow_macro: bool) -> String {
        let word = self.wrapper.output();
        let raw = self.wrapper.raw();
        if raw.is_empty() {
            return word;
        }
        // Bamboo keeps the keys literal when it cannot compose them, so the
        // word can BE the raw keys (`lifsfsfsfsfsf` + `t`): the tone keys a
        // later one replaced still do not belong in the text.
        let keys = self.wrapper.restore_raw();
        if word == raw && keys != raw {
            // The preedit shows the keys, not bamboo's raw output (`ifxj}`
            // shows `ij}`): a Backspace must shorten those shown keys, not
            // commit the full raw output and eat one char of it.
            self.wrapper.note_screen_raw();
            self.preedit_shows_keys = true;
            return keys;
        }
        let valid = self.wrapper.is_valid();
        let preview_after_backspace = matches!(
            self.macro_timing,
            crate::config::MacroTimingConfig::PreviewAfterBackspace
        );
        if (allow_macro || preview_after_backspace)
            && !matches!(self.macro_timing, crate::config::MacroTimingConfig::WordEnd)
        {
            if let Some(exp) = self.instant_macro(raw, &word, valid) {
                self.preedit_shows_keys = false;
                return exp;
            }
        }
        let restore =
            if self.should_auto_restore(&word, raw, self.wrapper.is_valid_prefix(), valid, false) {
                Some(self.wrapper.restore_raw())
            } else {
                self.restore_raw_word()
            };
        if let Some(keys) = restore {
            // The keys a later tone key made redundant stay out: the user's
            // `f`/`s` toggles are one tone, not fifteen letters.
            // The preedit IS the screen in this mode: record that it holds
            // the keys, so the rest of the word stays raw (`tirer` kept
            // `tier`). The delta base stays bamboo's: moving it made the next
            // key's edit empty, and a forwarded raw key landed before the
            // preedit (`rguerrilla`).
            self.wrapper.note_screen_raw();
            self.preedit_shows_keys = true;
            return keys;
        }
        self.preedit_shows_keys = false;
        word
    }

    /// The preedit string as the application displays and commits it: the
    /// chosen legacy charset is applied to the visible text while the
    /// internal composition stays Unicode, matching what the committed modes
    /// send. Unicode output is already the display form.
    pub(super) fn preedit_display(&self, text: &str) -> String {
        match self.charset {
            Charset::Unicode => text.to_string(),
            _ => encode(self.charset, text),
        }
    }

    /// Auto Non-VN restore decision: the composed word differs from the raw
    /// keys and is not a Vietnamese syllable, so the raw keys go back. The
    /// check is the prefix one — what ibus-bamboo uses while typing — so a
    /// still-extendable state like `đuo` stays composed instead of flickering
    /// back to `dduo`. A word with an undone mark (`tê` + 'e' → `tee`) is
    /// never restored. Shared by the preedit display and
    /// the word end so the client commits the same string a word break would.
    /// With `extended_onsets` off (the default) no f/j/w word composes a
    /// valid prefix, so English words restore through the generic path; with
    /// the switch on the owner opted in — `fỏ` stays, and the switch's tip
    /// warns English words may compose (`fire` -> `fỉe`).
    /// The raw keys of this word when the composition cannot become a
    /// Vietnamese word any more (see `should_auto_restore`), or `None` while
    /// it still can. The verdict is taken on what the word composes to, not on
    /// what the screen shows: a word already restored keeps appending raw
    /// letters, and only the key that adds the impossible shape moves it.
    fn restore_raw_word(&self) -> Option<String> {
        if self.wrapper.hold_at_word_end()
            || self.wrapper.hold_is_live()
            || self.wrapper.deferred_double_active()
        {
            return None;
        }
        let output = self.wrapper.output();
        let raw = self.wrapper.raw();
        let word = output.as_str();
        // Bamboo keeps the keys literal when it cannot compose them, so the
        // word can BE the raw keys (`lifsfsfsfsfsf` + `t`). The tone keys a
        // later one replaced still do not belong on screen.
        let keys = self.wrapper.restore_raw();
        if word == raw {
            return (keys != raw).then_some(keys);
        }
        // Only a shape that can never become a word goes back mid-word: the
        // lenient prefix verdict is not enough here (`uế` is built as `ues`,
        // a tone before the final vowel), so the misplaced-tone branch is
        // narrowed to the `ie` cluster, which no Vietnamese word has.
        // "Âm cuối mở rộng" finals are the standard ones for every check.
        let check = if self.wrapper.extended_finals() {
            crate::bamboo_wrapper::standard_final_word(word)
        } else {
            word.to_string()
        };
        let word = &check;
        let impossible = !self.wrapper.is_valid_prefix()
            || crate::bamboo_wrapper::has_impossible_tone(word)
            // A tone on a word that also holds a letter Vietnamese never
            // writes: the mark keys marked an English word (`windowf` ->
            // `windờ`). Without a tone it is an undone mark key or a Telex
            // word still being built (`huongwrw`, `raww`).
            || crate::bamboo_wrapper::has_buried_foreign_tone(word);
        (self.auto_restore
            && !self.wrapper.is_valid()
            && !self.wrapper.undo_in_word()
            // Already the raw keys: the composition is in a raw state of its
            // own (an undone mark) and rewriting it would only corrupt the
            // tracking (`huongwrw` + Backspace duplicated the word).
            && word != raw
            // A literal `w` with no tone is a mark key the wrapper is undoing
            // (`huongwrw`); with a tone it is an English word (`windờ`), which
            // `impossible` above already allows.
            && (!word.contains(['w', 'W'])
                || crate::bamboo_wrapper::has_buried_foreign_tone(word))
            && impossible)
            .then(|| self.wrapper.restore_raw())
    }

    /// `at_word_end` is true only from the word-end paths: the lenient prefix
    /// verdict belongs to a word still being typed, and a vowel group or final
    /// no syllable writes is litter once the word is closed.
    /// A modifier key still on its way to a vowel shape keeps the composition:
    /// `ddroo` is `đrô` with its second `o` not applied yet, so that word end
    /// still has a key to give. A digit counts in the VNI family.
    fn shape_key_pending(&self) -> bool {
        let raw = self.wrapper.raw();
        let mut tail = raw.chars().rev();
        let last = tail.next().map(|c| c.to_ascii_lowercase());
        let prev = tail.next().map(|c| c.to_ascii_lowercase());
        match (prev, last) {
            (Some(p), Some(l)) => {
                matches!(
                    (p, l),
                    ('o', 'o') | ('a', 'a') | ('e', 'e') | ('a', 'w') | ('o', 'w') | ('u', 'w')
                ) || l.is_ascii_digit()
            }
            _ => false,
        }
    }

    /// A word built on an onset the syllable table has no entries for. The
    /// "âm đầu mở rộng" row decides which of them compose: z and p always
    /// allowed there, f, j and w only in `All`. The dead-end rule reads the
    /// syllable table, so it would hand such a word back to its keys (`zông`,
    /// `pún`, `fưng`). The keys must be the word plus its mark keys only: a
    /// word that also lost letters (`perest` -> `pết`) is not the user
    /// building a syllable.
    fn extended_onset_word(&self, word: &str, raw: &str) -> bool {
        let Some(first) = word
            .chars()
            .next()
            .map(|c| c.to_lowercase().next().unwrap_or(c))
        else {
            return false;
        };
        let limit = match first {
            'p' | 'z' if self.extended_onsets.keeps_zp() => 2,
            'f' | 'j' | 'w' if self.extended_onsets.keeps_fjw() => 2,
            _ => return false,
        };
        // The row widens the onset, not the syllable shape: the extended
        // onset must be the single first letter, its vowel group must follow
        // directly and appear once (`fỉe`, `fụw`, `fdfaÂhĂ`, `pdÔiiespa` and
        // a word carrying literal digits stay English and go back to keys).
        let mut runs = 0u32;
        let mut first_vowel = None;
        let mut prev_vowel = false;
        for (i, c) in word.chars().enumerate() {
            let vowel = crate::bamboo_wrapper::is_vowel(c);
            if vowel && !prev_vowel {
                first_vowel.get_or_insert(i);
                runs += 1;
            }
            prev_vowel = vowel;
        }
        word.chars().all(char::is_alphabetic)
            && runs == 1
            && first_vowel == Some(1)
            && !crate::bamboo_wrapper::has_impossible_tone(word)
            && !crate::bamboo_wrapper::has_impossible_rhyme(word)
            && raw.chars().count() <= word.chars().count() + limit
    }

    fn should_auto_restore(
        &self,
        word: &str,
        raw: &str,
        valid_prefix: bool,
        valid: bool,
        at_word_end: bool,
    ) -> bool {
        if !self.auto_restore || word.is_empty() || word == raw {
            return false;
        }
        // A key is being held: the screen carries the raw trail the hold
        // streams, and rewriting it at a word break changes letters under the
        // user's finger (`ôooooooo` + space used to become `ooooooooo`).
        if self.wrapper.hold_at_word_end()
            || self.wrapper.hold_is_live()
            || self.wrapper.deferred_double_active()
        {
            return false;
        }
        // Microsoft layout: a digit that types ă/â/ê/ô/đ is a letter only
        // when the word continues past it (`0i`, `n1ng`). A word ending on
        // the digit was a number (`3.14`, `x1`, `01.`), so its keys come back.
        if at_word_end
            && !self.wrapper.kept_composition()
            && crate::bamboo_wrapper::ms_digit_word_end(self.wrapper.method(), word, raw)
        {
            return true;
        }
        // A word built on an onset the syllable table has no entries for keeps
        // its syllable: the row says which onsets count, and nothing in the
        // table can speak for them (`pết`, `pắk`, `zông`). An invalid word
        // whose tone landed on a foreign letter is not that syllable
        // (`fỪo`): the inline restore hands it back, so the preedit must too.
        if !self.wrapper.kept_composition()
            && self.extended_onset_word(word, raw)
            && (valid || !crate::bamboo_wrapper::has_buried_foreign_tone(word))
        {
            return false;
        }
        // "Âm cuối mở rộng" finals (`g`, `k`, `nk`, `h`) are the standard
        // ones (`ng`, `c`, `nh`) for every check below, as bamboo reads them.
        let check = if self.wrapper.extended_finals() {
            crate::bamboo_wrapper::standard_final_word(word)
        } else {
            word.to_string()
        };
        let word = check.as_str();
        // The engine already wrote this word's raw keys over the composition
        // (the mid-word restore), so the keys ARE the text: a following mark
        // key that bamboo reads as the undo of a mark recomposes a shorter
        // word (`tirer` showed `tier`, and `undo_in_word` below then kept it
        // in the preedit while every committing mode appended the raw key).
        // Only while the word cannot become Vietnamese any more: a shape that
        // still can (`thuorw` -> `thuở`) leaves the restore behind.
        if self.wrapper.screen_holds_raw_keys() && !valid && !valid_prefix {
            return true;
        }
        if valid_prefix {
            // The prefix verdict is lenient, and it is what keeps an
            // extendable `đuo` composed — but it also calls `lìe` (`life`)
            // extendable. A tone on a vowel a later vowel of the cluster takes
            // cannot become a word, so it restores while typing as well: the
            // user sees `life`, not `lìe` until a space.
            if !valid && crate::bamboo_wrapper::has_misplaced_tone(word) {
                return !self.wrapper.undo_in_word();
            }
            // A tone on an English word that kept a letter Vietnamese never
            // writes (`windowf` -> `windờ`): the mark key marked a word that
            // cannot carry one.
            if !valid && crate::bamboo_wrapper::has_buried_foreign_tone(word) {
                return !self.wrapper.undo_in_word();
            }
            // A final no syllable writes is decided while typing: nothing typed
            // later turns `k` into a legal ending, so `ask` gives its keys back
            // at the `k` instead of waiting for the space.
            if !at_word_end
                && !self.wrapper.kept_composition()
                && crate::bamboo_wrapper::has_impossible_final(word)
            {
                return !self.wrapper.undo_in_word() || !self.wrapper.undo_from_a_repeat();
            }
            // Plain letters no word begins with are a dead end: `guét`, `gủu`,
            // `pẻu` (guest, guru, peru) can never become Vietnamese, while
            // `quet` shares the same vowel group and does begin a word. Three
            // letters is past the abbreviations (`đc`), and a modifier key
            // still on its way to a shape keeps the composition (`ddroo` is on
            // the way to `đrô`).
            if !at_word_end
                && !self.wrapper.kept_composition()
                && !self.shape_key_pending()
                && word.chars().count() >= 3
                && !crate::suggest::SuggestTable::begins_a_word(
                    &crate::suggest::SuggestTable::plain_letters(word),
                )
            {
                return !self.wrapper.undo_in_word() || !self.wrapper.undo_from_a_repeat();
            }
            // Closed, a word is kept composed only while its letters can still
            // spell one: `yes` kept `ýe`, `ask` kept `ák`. Mid-word the lenient
            // verdict stands, because an untoned group is still being built
            // (`uo` becomes `uô`, `ưo` becomes `ươ`).
            // A kept word (`hạo6` in VNI) is the user's own digits: its shape is
            // not a syllable and it never was meant to be one.
            if at_word_end
                && !self.wrapper.kept_composition()
                && crate::bamboo_wrapper::has_impossible_rhyme(word)
            {
                return !self.wrapper.undo_in_word() || !self.wrapper.undo_from_a_repeat();
            }
            return false;
        }
        // The undo only speaks for the method's escape, the same mark key
        // pressed right after itself. A repeat away from its twin took away a
        // mark the user did not aim at, so the word still goes back to its raw
        // keys (`lists`, `a.m.`); without this the lost letter stayed lost.
        !self.wrapper.undo_in_word() || !self.wrapper.undo_from_a_repeat()
    }

    /// The uinput mode (Flow): the application keeps the raw keystroke;
    /// bamboo transforms internally. The per-key display applies every
    /// composition-changing key immediately through the injected transport;
    /// the word end only lands the terminator.
    fn process_char_uinput(
        &mut self,
        mode: Mode,
        mut c: char,
        tail_ended_word: bool,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        self.tail_plain = false;
        self.reopen_erasing = false;
        self.landed_raw_screen = self.wrapper.screen_holds_raw_keys() || self.word_keys_on_screen;
        // `--` -> `—` on the same screen rule as the inline modes, before the
        // wrapper sees the key: a literal `-` may be a live composition there
        // (the French VNI preset marks `-` as nặng), and feeding the second
        // `-` composed two hyphens instead of the dash.
        if self.em_dash
            && c == '-'
            && self.last_char == Some('-')
            && (self.deletes_allowed() || forwards_delete(mode))
        {
            self.wrapper.reset();
            self.release_word_mode();
            // A caret key cleared the tracked region while the previous `-`
            // is still on screen before the caret: rewrite from that one
            // character, or the commit only adds `—` after it (`-—`).
            if !self.tail.ends_with('-') {
                self.tail = "-".to_string();
            }
            return self.per_key_coalesce(replace_tail(&self.tail, 1, "—"));
        }
        // Auto-capitalize: the first key of a sentence feeds the letter
        // capitalized into the composition, as the inline modes do, so the
        // capital is part of the shown word. Deciding it only at the word end
        // left a word closed by Enter lowercase: Flow's rewrite is parked and
        // lands after the newline.
        if !self.wrapper.has_composition() {
            self.tail_prefix = self.tail.clone();
            self.cap_word = self.auto_capitalize && self.capitalize_next && c.is_alphabetic();
            if self.cap_word {
                c = c.to_uppercase().next().unwrap_or(c);
            }
            // The previous word's region has landed (its own commit or the
            // batch's) — this word's region starts empty, so the coalesce
            // diffs and erases stay INSIDE the word and can never touch
            // what came before it. A batch still in flight spans the
            // boundary: keep coalescing onto it — EXCEPT for a shortcode
            // candidate: its closing-':' erase must cover the committed ':'
            // one char before the region, so a spanning batch is landed now
            // and the region starts at the word.
            if self.emoji_word {
                if let Some((_, text)) = self.per_key_park.take() {
                    actions.push(Action::CommitNow(text));
                }
                self.tail.clear();
                self.landed_region.clear();
                self.landed_region_ends_word = false;
                self.landed_double_space = false;
                self.region_plain = true;
            } else if self.per_key_park.is_none() {
                // Remember the region that just landed: erasing a stray key
                // from the new one gives the finished word back to the
                // composition. A transient word typed and erased after a
                // terminator leaves `tail` empty while the screen still
                // holds the previous region; keep that region.
                if !self.tail.is_empty() {
                    self.landed_region = std::mem::take(&mut self.tail);
                    self.landed_region_ends_word = tail_ended_word;
                    self.landed_double_space =
                        self.landed_double_space && self.landed_region.ends_with(". ");
                }
                self.region_plain = true;
                self.undo_key_at = None;
            } else {
                // The batch in flight carries an earlier word: a word end
                // must rewrite the whole parked region, not just this word.
                self.park_spans_word = true;
            }
        }
        // A key arriving before the deferred correction fires cancels it and
        // folds the correction into this key. The wrapper's output no longer
        // matches the screen here — the ToneFirst pop keeps the letter the
        // user's Backspace deleted (`tung` in the wrapper, `tùn` on screen) —
        // so the compose delta below is applied to the fix's text (the output
        // it is measured against), never to the believed screen.
        let folded_fix = self.deferred_fix.take();
        // The undo of a mark is one key event: remember where the raw keys
        // stood when it happened, so only an immediate Backspace treats it as
        // the erase to restore (`undo_in_word` itself stays set for the whole
        // word and made every later Backspace restore instead of deleting).
        let undo_before = self.wrapper.undo_in_word();
        // The legacy branch re-encodes the whole tracked screen; the old
        // composition is only the word after any prefix, so remember its
        // encoded form to leave that prefix in place.
        let old_encoded = if self.charset == Charset::Unicode {
            String::new()
        } else {
            encode(self.charset, &self.wrapper.output())
        };
        let outcome = self.wrapper.process_char(c);
        if !undo_before && self.wrapper.undo_in_word() {
            self.undo_key_at = Some(self.wrapper.raw().chars().count());
        }
        match outcome {
            Outcome::PassThrough => {
                if folded_fix.is_none() {
                    if let Some(actions) = self.macro_now_flow(mode) {
                        return actions;
                    }
                }
                // The key produced no composition change (an inapplicable
                // mark key, say) — it is still a literal on screen. The
                // literal joins the coalesced batch; the wrapper re-syncs
                // its own delta tracking to the raw keys on this path.
                // `want` is built from the pre-key tail — coalescing with
                // the tail already grown would look like "no change" and
                // cancel the pending insert. A pending Backspace correction
                // is the text this literal lands on, not the stale tail.
                let want = match &folded_fix {
                    Some((_, fix)) => format!("{fix}{c}"),
                    None => format!("{}{}", self.tail, c),
                };
                actions.extend(self.per_key_coalesce(want));
                actions
            }
            Outcome::Edit(edit) => {
                if folded_fix.is_none() {
                    if let Some(actions) = self.macro_now_flow(mode) {
                        return actions;
                    }
                }
                // A key typed here composes the word again: the screen is the
                // composition now, not the keys a Backspace left on it. The
                // inline modes clear this in `on_edit`, which this path never
                // calls, and a stale flag made every later word end land the
                // composed text (`lists` + Backspace, then `guru` gave `gủu`).
                self.word_keys_on_screen = false;
                // The engine finalized the previous word at the 32-slot
                // overflow boundary: land it the way a word end does (minus
                // the terminator — the key that arrived starts the next
                // word), or the coalesced rewrite would erase it at the word
                // end together with the fresh word.
                if let Some(word) = self.wrapper.take_pending_commit() {
                    // A batch still in flight carries the finished word's
                    // tail: land it now (the shortcode close's sequence), or
                    // replacing the parked insert would drop that text.
                    if let Some((_, text)) = self.per_key_park.take() {
                        actions.push(Action::CommitNow(text));
                    }
                    self.landed_region = word;
                    self.landed_region_ends_word = false;
                    self.landed_double_space = false;
                    self.region_plain = true;
                    self.tail.clear();
                    self.undo_key_at = None;
                }
                // The transformed output stays internal; the composed delta
                // applies immediately through the injected transport.
                let mut want = if self.charset == Charset::Unicode {
                    match &folded_fix {
                        // The delta counts characters of the wrapper's
                        // output, which the pop left longer than the screen;
                        // on the fix's text the count stays true, and the
                        // coalesce below diffs the result against the real
                        // screen.
                        Some((_, fix)) => replace_tail(fix, edit.delete_chars, &edit.insert),
                        None => replace_tail(&self.tail, edit.delete_chars, &edit.insert),
                    }
                } else {
                    // Legacy encodings change the character count: the
                    // screen must hold the whole re-encoded tail, keeping the
                    // prefix before the word's old composition. The old
                    // composition may already be the raw keys on screen, so
                    // prefer the prefix recorded when the word started; a
                    // prefix already landed outside the tail is not part of
                    // it and must not be guessed from a word suffix.
                    let prefix = if self.tail_prefix.is_empty() {
                        self.tail.strip_suffix(&old_encoded).unwrap_or_default()
                    } else if self.tail.starts_with(self.tail_prefix.as_str()) {
                        self.tail_prefix.as_str()
                    } else {
                        ""
                    };
                    format!("{prefix}{}", encode(self.charset, &self.wrapper.output()))
                };
                // These modes stream every key to the application, so the
                // composed shape is what the user sees: `lìe` for `life`. A
                // shape that cannot become a Vietnamese word restores on the
                // key that creates it, as the preedit does — the raw keys go
                // through the same coalesce the word end rewrites with.
                // Split a committed prefix (an earlier word, punctuation) off
                // the tail so the restore speaks only for this word; without
                // the split a fast batch spanning a word boundary skipped the
                // restore (`2pore` became `2pỏe`).
                let word = self.wrapper.output();
                let encoded_word = if self.charset == Charset::Unicode {
                    word.clone()
                } else {
                    encode(self.charset, &word)
                };
                if let Some(prefix) = want
                    .strip_suffix(&encoded_word)
                    .filter(|prefix| self.tail.starts_with(*prefix))
                    .map(str::to_string)
                {
                    // Same one decision as the inline modes and the preedit.
                    let restore = if self.should_auto_restore(
                        &word,
                        self.wrapper.raw(),
                        self.wrapper.is_valid_prefix(),
                        self.wrapper.is_valid(),
                        false,
                    ) {
                        Some(self.wrapper.restore_raw())
                    } else {
                        self.restore_raw_word()
                    };
                    if let Some(raw) = restore {
                        let restored = if self.charset == Charset::Unicode {
                            raw
                        } else {
                            encode(self.charset, &raw)
                        };
                        want = format!("{prefix}{restored}");
                        // The batch lands the raw keys: the next key's delta
                        // must count from them, not from the composed word
                        // this restore erases (`tiired` without a space).
                        self.wrapper.resync_output_to(&restored);
                    }
                }
                // A key only keeps the region "plain" while the composition
                // is still the raw keys; the first real transform (a mark,
                // `dd` -> đ) makes it a word, and a word is never restored
                // over an erased region.
                self.region_plain &= self.wrapper.output() == self.wrapper.raw();
                actions.extend(self.per_key_coalesce(want));
                // The composed word changed: the strip follows it, like the
                // common path's Edit arm. An empty edit must not re-emit —
                // it would reset the server's page with the same list.
                if !edit.is_empty() {
                    actions.extend(self.suggest_step());
                }
                actions
            }
            Outcome::Finish {
                word,
                keys,
                valid,
                valid_prefix,
            } => {
                // A correction still pending when the word breaks is the
                // word: the wrapper popped a key the screen still shows
                // (`việt` + two Backspaces + space is `viê `).
                let old_word = if word == keys.raw && keys.restore != keys.raw {
                    keys.restore.clone()
                } else {
                    word.clone()
                };
                // The screen usually ends on the composed word or on the raw
                // keys it restored; a forwarded Backspace can leave a shorter
                // text there that the wrapper recomposed from (`huong` against
                // `hưở`). Counting the composition then erased three characters
                // of five and left the word's head behind.
                let encoded_old = encode(self.charset, &old_word);
                let tail_ends_old = !self.tail.is_empty() && self.tail.ends_with(&encoded_old);
                let old_word_chars = if self.tail.is_empty() || tail_ends_old {
                    encoded_old.chars().count()
                } else {
                    self.tail.chars().count()
                };
                let word = match &folded_fix {
                    Some((_, fix)) => {
                        // The deferred correction carries the whole screen
                        // (prefix included); when the base already keeps that
                        // prefix, passing it again as the word duplicates it.
                        if tail_ends_old {
                            let prefix = self.tail.strip_suffix(&encoded_old).unwrap_or_default();
                            fix.strip_prefix(prefix).unwrap_or(fix).to_string()
                        } else {
                            fix.clone()
                        }
                    }
                    None => word,
                };
                // The per-key path lands its word here, not through
                // `on_finish`: the strip's landed-word gate is set the same
                // way — only a space keeps the next-word list.
                self.strip_landing = !word.is_empty() && self.strip_key == Some(' ');
                actions.extend(self.on_finish_uinput(
                    mode,
                    word,
                    keys,
                    (valid, valid_prefix),
                    Some(c),
                    old_word_chars,
                ));
                // The word ended: the strip closes with it, like the common
                // path's Finish arm.
                actions.extend(self.suggest_step());
                actions
            }
        }
    }

    /// Whether the screen report still holds `base` with no batch in flight.
    /// A parked per-key commit has not landed on the screen yet, so a protocol
    /// delete counted from its base would hit the character before it unless
    /// the report already ends with that base.
    fn flow_restore_base_on_screen(&self, base: &str) -> bool {
        if self.per_key_park.is_some() {
            let seen = self.surrounding.as_ref().is_some_and(|(text, cursor)| {
                let end = text
                    .char_indices()
                    .nth(*cursor as usize)
                    .map_or(text.len(), |(byte, _)| byte);
                text[..end].ends_with(base)
            });
            if !seen {
                return false;
            }
        }
        self.pending_injected == 0
            && !self
                .reported_base(base)
                .is_some_and(|reported| self.batch_still_in_flight(&reported, base))
    }

    /// The atomic rewrite: one protocol delete plus the commit that replaces
    /// it, in a single action list, so the application draws one frame instead
    /// of the half-deleted word. `base` is what the screen holds right now (the
    /// tail minus anything still parked). `None` keeps the caller's per-key
    /// route: the switch is off, the client has no protocol delete, or it has
    /// been seen dropping one.
    fn atomic_rewrite_to(
        &mut self,
        base: &str,
        want: &str,
        base_is_on_screen: bool,
        typing_key: bool,
    ) -> Option<Vec<Action>> {
        // A real report is required, except for the direct-X11 opt-in: the
        // server keeps its DeleteBefore on the protocol channel there (it
        // checks the same x11_delete_without_report_ok guard), so the delete
        // and the commit stay in one dispatch instead of going through
        // injected keys.
        if !self.flow_atomic_rewrite {
            return None;
        }
        // The route is decided once per word: switching it mid-word mixed a
        // protocol delete with injected keys and turned `các cậu` into
        // `cauậu` (Chrome's report flapped between two contexts).
        // The safety facts are re-read every keystroke even for a locked word:
        // a report that vanished or a client that just swallowed a delete must
        // never get another protocol delete sent blind.
        let x11_no_report =
            typing_key && self.x11_delete_without_report_ok() && !self.backspace_down;
        let reachable = self.protocol_delete_ok()
            && (self.surrounding_data_ok() || x11_no_report)
            && !self.key_delete_only()
            && !self.drops_deletes();
        if !reachable {
            // Only a measured client fact locks the word onto the per-key
            // route; `key_delete_only` can be true merely because the first
            // report has not arrived yet, or does not describe our word yet.
            // The per-key arm locks the route when a rewrite actually uses it.
            if self.drops_deletes() {
                self.atomic_word = Some(false);
            }
            return None;
        }
        match self.atomic_word {
            Some(false) => return None,
            Some(true) => {}
            None => {
                // Only a client that proved it holds our own text, never
                // swallowed a delete, and reports around the caret may take
                // the protocol route — or a direct X11 client whose protocol
                // delete is the same D-Bus channel as this commit.
                let usable = self.report_describes_our_word() || x11_no_report;
                // No report yet is not a verdict about this word: the route
                // locks when a rewrite actually happens (see the per-key arm),
                // so a report arriving mid-word cannot switch it.
                if !usable {
                    return None;
                }
            }
        }
        // The delete count comes from `base`, so the client's own report must
        // already show it: while one of our commits is still on its way, that
        // commit and this delete reach the application on separate channels,
        // the delete is counted from a screen that never had the commit — and
        // the commit itself can be lost. The owner's `các` came out `ácác`.
        // The ordered per-key route takes the rewrite instead.
        if !base_is_on_screen {
            return None;
        }
        let base_chars = base.chars().count();
        let common = base
            .chars()
            .zip(want.chars())
            .take_while(|(a, b)| a == b)
            .count();
        let d = base_chars - common;
        let insert: String = want.chars().skip(common).collect();
        // An append needs no delete, and the per-key route already appends
        // without a visible intermediate state.
        if d == 0 {
            return None;
        }
        let had_completion_selection = self.completion_selection;
        let delete = self.delete_action(Mode::Flow, d as u32, insert.chars().count());
        if matches!(delete, Action::ForwardBackspaces(_))
            || matches!(delete, Action::DeleteBefore(n) if n as usize != d)
        {
            // The forwarded transport presses keys, and a delete clamped
            // below `d` would leave text behind: neither is atomic.
            self.completion_selection = had_completion_selection;
            return None;
        }
        self.atomic_word = Some(true);
        self.per_key_park = None;
        self.park_after_delete = None;
        self.park_applied = false;
        self.park_grace_until = None;
        self.last_echo_at = None;
        self.tail = want.to_string();
        let last = self
            .wrapper
            .output()
            .chars()
            .last()
            .or_else(|| self.tail.chars().last());
        if let Some(c) = last {
            self.note_char(c);
        }
        debug_log::log(&format!("del mode=flow atomic=1 n={d}"));
        Some(vec![delete, Action::Commit(insert)])
    }

    /// The per-key display's single in-flight batch: `want` is the text the
    /// screen must hold once the batch lands. The diff against what the
    /// application certainly holds (the tail minus the pending insert)
    /// becomes extra injected Backspaces, and the pending commit's text is
    /// REPLACED — one commit per batch, emitted by the main-loop tick past
    /// the deadline, so deletes can never overtake it and fast typing
    /// coalesces instead of mis-ordering. An empty diff cancels the park.
    pub(super) fn per_key_coalesce(&mut self, want: String) -> Vec<Action> {
        self.per_key_coalesce_with(want, true)
    }

    /// The deferred Flow Backspace correction: the key belonged to Backspace,
    /// so it keeps the per-key route even on the X11 direct client.
    pub(super) fn per_key_coalesce_after_backspace(&mut self, want: String) -> Vec<Action> {
        self.per_key_coalesce_with(want, false)
    }

    fn per_key_coalesce_with(&mut self, want: String, typing_key: bool) -> Vec<Action> {
        let pending_len = self
            .per_key_park
            .as_ref()
            .map_or(0, |(_, t)| t.chars().count());
        // A parked commit that spans earlier words holds a prefix before the
        // tracked region (`xin chao ` parked while `tail` reads `chao `). The
        // prefix rides along in the commit target; only the region stays in
        // `tail`, which the strip and the word-end reads expect.
        let split_prefix: String = match &self.per_key_park {
            Some((_, parked))
                if pending_len > self.tail.chars().count()
                    && parked.ends_with(self.tail.as_str()) =>
            {
                parked
                    .chars()
                    .take(pending_len - self.tail.chars().count())
                    .collect()
            }
            _ => String::new(),
        };
        let full_want = if split_prefix.is_empty() {
            want.clone()
        } else {
            format!("{split_prefix}{want}")
        };
        self.per_key_coalesce_target(full_want, want, typing_key)
    }

    /// The same with the commit target and the tracked region named apart:
    /// `want` is the text the screen must hold once the batch lands,
    /// `region` is what `tail` reads afterwards (the last word's own region
    /// when the batch spans earlier words).
    fn per_key_coalesce_target(
        &mut self,
        want: String,
        region: String,
        typing_key: bool,
    ) -> Vec<Action> {
        let pending_len = self
            .per_key_park
            .as_ref()
            .map_or(0, |(_, t)| t.chars().count());
        let h_len = self.tail.chars().count().saturating_sub(pending_len);
        let assumed: String = self.tail.chars().take(h_len).collect();
        // A report that stops short of `assumed` proves the client has not
        // applied our last flush; the deletes must be counted from what it
        // shows, or the rewrite eats one character too many.
        let seen = self.reported_base(&assumed);
        // A report exactly one batch short means that batch is still in the
        // air: a protocol delete counted from it would reach the client before
        // our own commit does, and can lose that commit outright.
        let in_air = seen.as_ref().is_some_and(|reported| {
            self.batch_still_in_flight(reported, &assumed)
                // A report that shows less of our word than we believe, while
                // one of our own flushes is recent, was written before that
                // flush landed: the client is behind us, not ahead.
                || self.report_trails_our_flush(
                    reported.chars().count(),
                    assumed.chars().count(),
                )
        });
        let base_is_on_screen = !in_air;
        let h = match seen {
            Some(reported) if !in_air => reported,
            _ => assumed.clone(),
        };
        // The pre-batch screen state, re-derived at every coalesce — the
        // focus-bounce stash reads it while the batch is parked.
        self.in_flight_landed = h.clone();
        // Experimental: one dispatch instead of a delete and a parked commit.
        // While Backspace is down the delete has to wait for the release, so
        // the per-key parked route carries it instead.
        if !self.backspace_down {
            if let Some(actions) = self.atomic_rewrite_to(&h, &want, base_is_on_screen, typing_key)
            {
                self.tail = region;
                return actions;
            }
        }
        let common = h
            .chars()
            .zip(want.chars())
            .take_while(|(a, b)| a == b)
            .count();
        let d = h.chars().count() - common;
        let insert: String = want.chars().skip(common).collect();
        let mut actions = Vec::new();
        if d > 0 {
            // This word rewrites through the per-key route: no later keystroke
            // may switch it to the protocol delete mid-word.
            self.atomic_word = Some(false);
            let action = if self.completion_selection_stands() {
                // The per-key route faces the same completion selection as the
                // one-shot one: the first Backspace takes it, the rest remove
                // our own characters. Flow used to skip this branch entirely and
                // kept Chrome's suggestion, so `đóc` came out `dđóc` in both
                // styles (owner, 09/12 10:5x). The selection is spent here.
                let marker = self.marker_delete();
                self.completion_selection = false;
                if marker {
                    Action::InjectMarkerBackspaces(d as u32 + 1)
                } else {
                    Action::InjectBackspaces(d as u32 + 1)
                }
            } else {
                // Never the protocol delete here: this route exists because the
                // client is one whose protocol deletes cannot be trusted, and a
                // dropped one turns the rewrite into an append — Chrome's search
                // box showed `pus` + `ú` = `pusú` from a `DeleteBefore(2)` that
                // never landed (log 09/12 12:08).
                Action::InjectBackspaces(d as u32)
            };
            if self.backspace_down {
                self.held_inject_actions.push(action);
                if self.held_inject_at.is_none() {
                    self.held_inject_at = Some(Instant::now());
                }
            } else {
                actions.push(action);
            }
        }
        if insert.is_empty() {
            // The pending insert is fully retracted: cancel the park — the
            // deletes erase back to the common prefix on their own.
            self.per_key_park = None;
            self.park_after_delete = None;
            self.park_applied = false;
            self.park_grace_until = None;
        } else {
            let deadline = Instant::now() + self.per_key_delay();
            let after_delete: Option<String> =
                (self.flow_report_wait && d > 0).then(|| h.chars().take(common).collect());
            // A new batch resets the evidence: the old batch's report state
            // says nothing about this one.
            self.park_reported = false;
            self.park_lost = false;
            self.park_echo_lost = false;
            // What the next delivery will write, and what it was counted
            // from: a rewrite whose base came from a report that predates our
            // last commit duplicates the word (the owner's `cácác`), and this
            // line is the only place that says which base won.
            debug_log::log_text(&format!(
                "buf park base={:?} insert={:?} on_screen={} in_air={} d={d}",
                h, insert, base_is_on_screen as u8, in_air as u8
            ));
            match &mut self.per_key_park {
                Some((dl, text)) => {
                    text.clear();
                    text.push_str(&insert);
                    *dl = deadline;
                }
                slot @ None => {
                    *slot = Some((deadline, insert));
                    self.park_spans_word = false;
                    self.park_after_delete = None;
                    self.park_applied = false;
                    self.park_grace_until = None;
                }
            }
            if let Some(prefix) = after_delete {
                self.park_after_delete = Some(prefix);
                self.park_applied = false;
                self.park_grace_until = None;
            }
        }
        self.tail = region;
        let last = self
            .wrapper
            .output()
            .chars()
            .last()
            .or_else(|| self.tail.chars().last());
        if let Some(c) = last {
            self.note_char(c);
        }
        actions
    }

    /// The uinput modes' Backspace under the per-key display. The screen
    /// holds the committed word, so the user's real Backspace — the one key
    /// that never needs injecting — deletes the last character through the
    /// pass-through path: on a mutter relay the injected Backspaces lost
    /// their echo presses while the commit landed, and the word duplicated.
    /// The raw↔screen mapping survives by reverse-mapping: raw keys are
    /// popped until the recomposition matches the post-delete screen, so
    /// later keys keep transforming the word (`tieng` BS `g` `s` still
    /// gives `tiếng`). A word whose post-delete screen no raw prefix
    /// reproduces (no raw keys at all — the rebuild repair path — or an
    /// encoding that changes character counts) is released — plain text
    /// from there, the accepted cost of dropping the injection.
    /// The Flow screen target after erasing one visible character and the
    /// extra Backspaces that character needs beyond the physical key: one
    /// physical Backspace removes one codepoint, while a legacy encoding can
    /// spell one marked letter as two or three codepoints (NFD `e` plus its
    /// mark, VNI `e` plus `ø`).
    fn flow_backspace_erase(&self) -> (String, u32, Option<String>) {
        let output = self.wrapper.output();
        let screen_model = matches!(
            self.backspace_tone,
            BackspaceToneConfig::WholeChar | BackspaceToneConfig::WholeCharRestore
        );
        // "Delete & release the key" pops a trailing tone key back to the raw
        // word; a legacy charset spells the marked letter in two characters,
        // so erasing by the encoded width took the base letter too (`boy1`
        // Backspace gave `bo`).
        let take_tone_back =
            !self.backspace_tone_follow_style && screen_model && !self.wrapper.undid_mark() && {
                let raw = self.wrapper.raw();
                let tone_tail = raw.chars().last().is_some_and(|last| {
                    crate::bamboo_wrapper::tone_keys(self.wrapper.method())
                        .contains(&last.to_ascii_lowercase())
                });
                tone_tail && crate::bamboo_wrapper::has_tone_marker(&output)
            };
        let width = match self.backspace_tone {
            // Tone-first and unikey walk remove one raw key, which can be a
            // lone encoded tone mark (`o'` in VIQR -> `o`); erasing the whole
            // encoded letter here took the base letter too.
            BackspaceToneConfig::ToneFirst | BackspaceToneConfig::UnikeyWalk => 1,
            BackspaceToneConfig::WholeChar | BackspaceToneConfig::WholeCharRestore
                if take_tone_back =>
            {
                1
            }
            BackspaceToneConfig::WholeChar | BackspaceToneConfig::WholeCharRestore => output
                .chars()
                .last()
                .map(|c| encode(self.charset, &c.to_string()).chars().count())
                .unwrap_or(1)
                .max(1),
        };
        let target = replace_tail(&self.tail, width, "");
        // The wrapper re-tracks Unicode screen text, not the legacy-encoded
        // form the application holds. With no live composition (a terminator
        // just landed) the shortened tail is the only screen text.
        let unicode = if !output.is_empty() {
            let mut chars: Vec<char> = output.chars().collect();
            chars.pop();
            Some(chars.into_iter().collect::<String>())
        } else if self.charset == Charset::Unicode || self.tail_plain {
            None
        } else {
            Some(crate::bamboo_wrapper::decode(self.charset, &target))
        };
        (target, width.saturating_sub(1) as u32, unicode)
    }

    /// Injected Backspaces emitted during the Backspace press itself must
    /// wait for the key release: on a Wayland relay they are dropped while the
    /// physical key is still down (`ins ok=0 why=echo_stale`), so the second
    /// half of an encoded legacy letter never got erased.
    fn hold_flow_backspace_inject(&mut self, actions: &mut Vec<Action>, extra: u32) {
        if extra == 0 {
            return;
        }
        let action = Action::InjectBackspaces(extra);
        if self.backspace_down {
            self.held_inject_actions.push(action);
            if self.held_inject_at.is_none() {
                self.held_inject_at = Some(Instant::now());
            }
        } else {
            actions.push(action);
        }
    }

    /// Finish a Flow Backspace that erased part of an encoded legacy letter:
    /// consume the key and remove the whole letter with one protocol delete
    /// when the client reports enough text before the caret, so the screen
    /// changes in one dispatch instead of one character now and the rest
    /// after the key release. Clients without a usable protocol delete keep
    /// the forwarded press plus the held injected Backspace.
    fn finish_flow_backspace_forward(&mut self, actions: &mut Vec<Action>, extra: u32) {
        if extra > 0 {
            let width = extra + 1;
            if actions.is_empty()
                && self.protocol_delete_ok()
                && !self.drops_deletes()
                && !self.autocomplete_selection()
                && !self.completion_selection_stands()
                && self.clamp_delete(width) == width
            {
                debug_log::log(&format!("del mode=flow backspace=protocol n={width}"));
                actions.push(Action::DeleteBefore(width));
                return;
            }
            self.hold_flow_backspace_inject(actions, extra);
        }
        actions.push(Action::Forward);
    }

    /// A raw key that composes a shape (`ô` from `oo`, `đ` from `dd`, `ư`
    /// from `w` or `]`) can be walked back on a non-syllable word without
    /// the plain screen-character delete losing the composed letter.
    fn flow_backspace_shape_key(&self) -> bool {
        let method = self.wrapper.method();
        let raw = self.wrapper.raw();
        let mut chars = raw.chars().rev();
        let Some(last) = chars.next() else {
            return false;
        };
        let prev = chars.next();
        // A shape key that changed an earlier vowel instead of landing as
        // the last output character (`ccaya` -> `ccây`: the final `a` is a
        // Telex shape key behind the final `y`).
        let shaped = self
            .wrapper
            .output()
            .chars()
            .last()
            .is_some_and(|out| !out.eq_ignore_ascii_case(&last));
        let telex_shape = matches!(last.to_ascii_lowercase(), 'a' | 'e' | 'o' | 'd' | 'w')
            && (shaped || prev.is_some_and(|p| p.eq_ignore_ascii_case(&last)));
        match method {
            Method::Vni
            | Method::VniFrench
            | Method::MsLayout
            | Method::TelexVni
            | Method::TelexVniViqr
                if matches!(last, '6'..='9') =>
            {
                true
            }
            Method::Telex | Method::TelexW | Method::TelexVni | Method::TelexVniViqr => telex_shape,
            Method::Telex2 => telex_shape || matches!(last, '[' | ']' | '{' | '}'),
            _ => false,
        }
    }

    /// The trailing word in the client report just before the terminator at
    /// the caret, if the report ends with one.
    fn reported_word_before_terminator(&self) -> Option<String> {
        let (text, cursor) = self.surrounding.as_ref()?;
        let prefix: String = text.chars().take(*cursor as usize).collect();
        let mut chars = prefix.chars();
        let last = chars.next_back()?;
        // An editing key (Enter, Tab) closes the word; erasing its newline
        // must not bring the word back live.
        if !crate::bamboo_wrapper::is_word_terminator(last) || matches!(last, '\n' | '\r' | '\t') {
            return None;
        }
        let before: String = chars.collect();
        // The report holds the whole screen before the caret: only the
        // trailing word before the terminator is reopened (`toi la ` -> `la`).
        let behind: String = before
            .chars()
            .rev()
            .take_while(|c| !c.is_whitespace() && !crate::bamboo_wrapper::is_word_terminator(*c))
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        // A digit or symbol before the word (`9A`) is a literal prefix, not
        // part of the word to reopen; a token that is all digits stays whole
        // (a number word like `9`).
        let behind = match behind.char_indices().find(|(_, c)| c.is_alphabetic()) {
            Some((at, _)) if at > 0 => behind[at..].to_string(),
            _ => behind,
        };
        (!behind.is_empty()).then_some(behind)
    }

    /// Flow: deleting a terminator after a reopened word was fully erased
    /// brings the word before it back live from the client report, the same
    /// way the inline modes use `reopen_inline_before_terminator`.
    fn flow_reopen_before_terminator(&mut self) -> bool {
        let Some(behind) = self.reported_word_before_terminator() else {
            return false;
        };
        let stored = self.flow_unicode_word.take().filter(|word| {
            if self.charset == Charset::Unicode {
                word == &behind
            } else {
                encode(self.charset, word) == behind
            }
        });
        let screen = if let Some(word) = stored {
            word
        } else if self.charset == Charset::Unicode || self.tail_plain {
            behind.clone()
        } else {
            crate::bamboo_wrapper::decode(self.charset, &behind)
        };
        self.tail = behind;
        if self.reopen_screen(&screen) {
            self.region_plain = false;
            if self.landed_raw_screen {
                self.wrapper.note_screen_raw();
                self.landed_raw_screen = false;
            }
            self.note_backspace_forwarded();
            return true;
        }
        self.wrapper.reset();
        self.release_word_mode();
        self.idle_committed = None;
        self.tail.clear();
        self.note_backspace_forwarded();
        false
    }

    pub(super) fn backspace_per_key(&mut self) -> Vec<Action> {
        let mut actions = Vec::new();
        // A second Backspace that beats the first correction is one more
        // character off the corrected word, not a reason to drop the
        // correction: the screen still shows the pre-correction text, so the
        // correction is re-measured against it at the tick (`tiếng` + two
        // Backspaces gives `tiên`, `toàn` + two gives `toa`).
        if let Some((deadline, pending)) = self.deferred_fix.take() {
            if self.fix_from_tone_key && !pending.is_empty() {
                self.deferred_fix = Some((
                    Instant::now()
                        + Duration::from_millis(
                            self.rule_tuning
                                .flow_backspace_restore_delay_ms
                                .unwrap_or(self.flow_backspace_restore_delay_ms),
                        ),
                    replace_tail(&pending, 1, ""),
                ));
                debug_log::log("del mode=per_key fix=fold");
                return actions;
            }
            // A ToneFirst or UnikeyWalk correction from a live word is still
            // pending: this press steps back from the corrected word, not
            // from the stale screen. The reopen path keeps its plain delete.
            if self.fix_from_tone_model && !self.reopen_erasing && !self.tail.is_empty() {
                if pending.is_empty() {
                    self.deferred_fix = Some((deadline, pending));
                    debug_log::log("del mode=per_key fix=fold");
                    return actions;
                }
                self.wrapper.set_backspace_tone(self.backspace_tone);
                if self.wrapper.has_composition() && self.wrapper.backspace().is_some() {
                    let want = encode(self.charset, &self.wrapper.output());
                    self.deferred_fix = Some((
                        Instant::now()
                            + Duration::from_millis(
                                self.rule_tuning
                                    .flow_backspace_restore_delay_ms
                                    .unwrap_or(self.flow_backspace_restore_delay_ms),
                            ),
                        want,
                    ));
                    if !self.wrapper.has_composition() {
                        self.release_word_mode();
                    }
                    debug_log::log("del mode=per_key fix=fold");
                    return actions;
                }
            }
            // Any other correction is dropped: the user is deleting, and the
            // rewrite would put back the character this key removes.
            self.fix_from_tone_key = false;
            self.fix_from_tone_model = false;
        }
        // The last key undid a mark, so bamboo shows the raw keys
        // again (`chào` + `f` gives `chaof`). The wrapper works out the target
        // with the user's "Backspace xóa dấu" setting, exactly like the inline
        // modes (ToneFirst and UnikeyWalk pop the key and the mark returns,
        // WholeChar deletes a visible character). The user's own Backspace
        // does the deleting; the correction that brings the mark back is
        // deferred to the main loop, because injected Backspaces emitted while
        // this key is being handled never reach the application (measured in
        // the owner's log: 3 injected presses, no echo, only the commit
        // landed, and the word duplicated).
        // The undone mark is seen two ways: `undo_in_word` with the key it
        // happened on (the narrow shape, still tracked), or — for the setting
        // that returns the mark by itself — the one-shot flag the wrapper
        // consumes. Flow's per-key rewrite clears the first pair, which is why
        // "Trả lại dấu" lost the mark there while Preedit kept it.
        // "Xoá cả chữ" deletes a visible character on purpose, so it is the one
        // model where an undone mark must not bring the mark back.
        let restore_by_flag = self.wrapper.undid_mark()
            && !matches!(self.backspace_tone, BackspaceToneConfig::WholeChar);
        if (self.wrapper.undo_in_word()
            && self.undo_key_at == Some(self.wrapper.raw().chars().count()))
            || restore_by_flag
        {
            let old_encoded = encode(self.charset, &self.wrapper.output());
            self.wrapper.set_backspace_tone(self.backspace_tone);
            if self.wrapper.backspace().is_some() {
                if restore_by_flag
                    && !matches!(self.backspace_tone, BackspaceToneConfig::WholeCharRestore)
                {
                    // Only the restore model consumes the flag itself.
                    self.wrapper.take_undid_mark();
                }
                let prefix = self.tail.strip_suffix(&old_encoded).map(str::to_string);
                let word_want = encode(self.charset, &self.wrapper.output());
                let want = format!("{}{}", prefix.as_deref().unwrap_or_default(), word_want);
                // Experimental: the key belongs to the engine, so the word is
                // rewritten in one dispatch and never shows the half-deleted
                // form (see `atomic_rewrite_to`).
                let base = self.tail.clone();
                let on_screen = self.flow_restore_base_on_screen(&base);
                if let Some(atomic) = self.atomic_rewrite_to(&base, &want, on_screen, false) {
                    self.undo_key_at = None;
                    if restore_by_flag
                        && !matches!(self.backspace_tone, BackspaceToneConfig::WholeCharRestore)
                    {
                        self.wrapper.take_undid_mark();
                    }
                    debug_log::log("del mode=per_key fix=atomic");
                    return atomic;
                }
                self.undo_key_at = None;
                if let Some((_, text)) = self.per_key_park.take() {
                    actions.push(Action::CommitNow(text));
                }
                // What the application will hold once it applies this key.
                self.tail = replace_tail(&self.tail, 1, "");
                self.deferred_fix = Some((
                    Instant::now()
                        + Duration::from_millis(
                            self.rule_tuning
                                .flow_backspace_restore_delay_ms
                                .unwrap_or(self.flow_backspace_restore_delay_ms),
                        ),
                    want,
                ));
                debug_log::log("del mode=per_key fix=undone_mark");
                self.note_backspace_forwarded();
                actions.push(Action::Forward);
                return actions;
            }
        }
        // The tracked region is already fully erased and the screen behind
        // the caret still holds the landed word with its terminator. This
        // Backspace deletes that terminator — one key press, one character,
        // nothing injected — and when nothing but the word remains it comes
        // back for editing unchanged, its tone included (erasing a terminator
        // is a delete, not a tone edit: `chào ` + Backspace must stay
        // `chào`).
        if self.tail.is_empty()
            && !self.landed_region.is_empty()
            && !(self.url_word || self.emoji_word)
        {
            // The report holds the token actually typed before the erased
            // terminator; `landed_region` can lag behind when that token did
            // not compose (a digit), and reopening it would bring an older
            // word back.
            let behind: String = self.reported_word_before_terminator().unwrap_or_else(|| {
                let mut behind: Vec<char> = self.landed_region.chars().collect();
                behind.pop();
                behind.into_iter().collect()
            });
            self.landed_region.clear();
            self.landed_region_ends_word = false;
            self.landed_double_space = false;
            self.tail = behind.clone();
            let bare_word = !behind
                .chars()
                .last()
                .is_some_and(crate::bamboo_wrapper::is_word_terminator);
            let stored = self.flow_unicode_word.take().filter(|word| {
                if self.charset == Charset::Unicode {
                    word == &behind
                } else {
                    encode(self.charset, word) == behind
                }
            });
            let screen = if let Some(word) = stored {
                word
            } else if self.charset == Charset::Unicode {
                behind
            } else {
                crate::bamboo_wrapper::decode(self.charset, &behind)
            };
            if bare_word && self.reopen_screen(&screen) {
                self.region_plain = false;
                if self.landed_raw_screen {
                    self.wrapper.note_screen_raw();
                    self.landed_raw_screen = false;
                }
                self.reopen_erasing = true;
            } else {
                // A failed rebuild leaves the replayed keys composed: reset
                // keeps the wrapper from believing text the screen does not
                // hold.
                self.wrapper.reset();
                self.release_word_mode();
                self.idle_committed = None;
                self.reopen_erasing = false;
            }
            self.note_backspace_forwarded();
            actions.push(Action::Forward);
            return actions;
        }
        if self.reopen_erasing
            && self.tail.is_empty()
            && self.landed_region.is_empty()
            && !self.wrapper.has_composition()
        {
            if self.flow_reopen_before_terminator() {
                actions.push(Action::Forward);
                return actions;
            }
            self.reopen_erasing = false;
        }
        // "Xoá dấu trước" (ToneFirst) on a live tracked word. The
        // inline modes drop the tone (`tùng` -> `tung`) while a plain
        // Backspace would lose the last screen character (`tùn`), so the
        // screen rewrite is deferred past the key release like the restore
        // above. The pop needs a composition that still describes the screen
        // this key deletes FROM — a dead word (composition already reset) is
        // re-tracked by the plain path below onto the post-delete screen;
        // popping that would delete a second character (`tungf ` + two
        // Backspaces ate the `g`).
        let region_len = self.tail.chars().count();
        let tail_is_mark = self.tail.chars().last().is_some_and(|last| {
            crate::bamboo_wrapper::is_word_terminator(last)
                && crate::bamboo_wrapper::method_mark_key(
                    self.wrapper.method(),
                    last,
                    self.wrapper
                        .raw()
                        .chars()
                        .any(crate::bamboo_wrapper::is_vowel_letter),
                )
        });
        if matches!(
            self.backspace_tone,
            BackspaceToneConfig::ToneFirst | BackspaceToneConfig::UnikeyWalk
        ) && self.wrapper.has_composition()
            // A word that is not Vietnamese is on screen as its raw keys
            // (`push`): popping the last key and recomposing turns the delete
            // into a tone edit (`pus` reads as `pú`), so one Backspace painted
            // `pusú`. Plain text is deleted one character at a time instead.
            // A word that visibly carries a tone still takes the tone first,
            // valid syllable or not (`xuỜ` + Backspace is `xuƠ`).
            && (self.wrapper.is_valid()
                || crate::bamboo_wrapper::has_tone_marker(&self.wrapper.output())
                // A shape key (`6`..`9` in the VNI family, `oo` in Telex)
                // leaves a letter without a tone mark; the Unikey walk still
                // undoes that key on an invalid word.
                || self.flow_backspace_shape_key())
            && !self.url_word
            // Erasing a word terminator is a delete of that character: the
            // word behind it comes back for editing, it does not lose its
            // tone (`chào ` + Backspace must stay `chào`). A punctuation
            // mark inside the word (`u?(`) is part of the word, not its
            // terminator.
            && (tail_is_mark
                || !self
                    .tail
                    .chars()
                    .last()
                    .is_some_and(crate::bamboo_wrapper::is_word_terminator))
            // A digit ends the word for the Telex-family presets but is not a
            // terminator character, so the check above misses it: erasing the
            // digit is a delete too (`việt` + `6` + Backspace stays `việt`).
            && (tail_is_mark || !self.tail_ends_word)
            // A one-key plain region over a finished word is the litter-erase
            // case: the plain path below erases the stray key, and the next
            // Backspace deletes the terminator to re-enter the word.
            && !(region_len == 1
                && self.region_plain
                && !self.landed_region.is_empty())
        {
            let target = replace_tail(&self.tail, 1, "");
            // A cancelled correction (a key arrived first) leaves the
            // composition ahead of the tail, and stacking another mode
            // rewrite on that would put text back the user is deleting — the
            // plain path below handles that case. The composition may be only
            // the word after punctuation, so compare against its suffix.
            let old_encoded = encode(self.charset, &self.wrapper.output());
            let prefix = self.tail.strip_suffix(&old_encoded).map(str::to_string);
            let in_sync = prefix.is_some();
            if in_sync {
                self.wrapper.set_backspace_tone(self.backspace_tone);
                if self.wrapper.backspace().is_some() {
                    let want = encode(self.charset, &self.wrapper.output());
                    let full_want = format!("{}{want}", prefix.as_deref().unwrap_or_default());
                    let differs = full_want != target;
                    if differs {
                        let base = self.tail.clone();
                        let on_screen = self.flow_restore_base_on_screen(&base);
                        if let Some(atomic) =
                            self.atomic_rewrite_to(&base, &full_want, on_screen, false)
                        {
                            debug_log::log("del mode=per_key fix=tone_first atomic=1");
                            if !self.wrapper.has_composition() {
                                self.release_word_mode();
                            }
                            self.note_backspace_forwarded();
                            return atomic;
                        }
                    }
                    if let Some((_, text)) = self.per_key_park.take() {
                        actions.push(Action::CommitNow(text));
                    }
                    self.tail = target;
                    if differs {
                        self.deferred_fix = Some((
                            Instant::now()
                                + Duration::from_millis(
                                    self.rule_tuning
                                        .flow_backspace_restore_delay_ms
                                        .unwrap_or(self.flow_backspace_restore_delay_ms),
                                ),
                            full_want,
                        ));
                        self.fix_from_tone_model = true;
                        debug_log::log("del mode=per_key fix=tone_first");
                    }
                    if !self.wrapper.has_composition() {
                        self.release_word_mode();
                    }
                    self.note_backspace_forwarded();
                    actions.push(Action::Forward);
                    return actions;
                }
            }
        }
        // A word the last key reverted to its raw keys is not on screen as a
        // composition: dropping the stray key brings the word back (`tùng` +
        // 'g' + Backspace is `tùng`, not `tungf`), the whole-char models
        // included.
        if matches!(self.backspace_tone, BackspaceToneConfig::WholeCharRestore)
            && self.wrapper.reverted_live()
            && !(self.url_word || self.emoji_word)
            && !self.tail_ends_word
        {
            let target = replace_tail(&self.tail, 1, "");
            let in_sync = encode(self.charset, &self.wrapper.output()) == self.tail;
            if in_sync && self.wrapper.backspace().is_some() {
                let want = encode(self.charset, &self.wrapper.output());
                if want != target {
                    let base = self.tail.clone();
                    let on_screen = self.flow_restore_base_on_screen(&base);
                    if let Some(atomic) = self.atomic_rewrite_to(&base, &want, on_screen, false) {
                        debug_log::log("del mode=per_key fix=reverted atomic=1");
                        if !self.wrapper.has_composition() {
                            self.release_word_mode();
                        }
                        self.note_backspace_forwarded();
                        return atomic;
                    }
                }
                if let Some((_, text)) = self.per_key_park.take() {
                    actions.push(Action::CommitNow(text));
                }
                self.tail = target;
                if want != self.tail {
                    self.deferred_fix = Some((
                        Instant::now()
                            + Duration::from_millis(
                                self.rule_tuning
                                    .flow_backspace_restore_delay_ms
                                    .unwrap_or(self.flow_backspace_restore_delay_ms),
                            ),
                        want,
                    ));
                    debug_log::log("del mode=per_key fix=reverted");
                }
                if !self.wrapper.has_composition() {
                    self.release_word_mode();
                }
                self.note_backspace_forwarded();
                actions.push(Action::Forward);
                return actions;
            }
        }
        // A tone key is the last raw key and the user asked for the key back
        // (`backspace_tone_follow_style` off): the unikey walk gives the word
        // back without it, so the screen edit is more than the one character
        // the application's own Backspace deletes (`tiếng` + Backspace gives
        // `tiêng`, not `tiến`). Deferred past the key release like the undone
        // mark: injected deletes sent while the key is down never arrive.
        let last_key_is_tone = self.wrapper.raw().chars().last().is_some_and(|k| {
            crate::bamboo_wrapper::tone_keys(self.wrapper.method())
                .contains(&k.to_ascii_lowercase())
        });
        if !self.backspace_tone_follow_style
            && self.wrapper.has_composition()
            && !(self.url_word || self.emoji_word)
            && !self.tail_ends_word
            && last_key_is_tone
            // The word on screen is its raw keys (auto-restore): the last
            // key is literal text, not an acting tone key, so Backspace
            // deletes it instead of recomposing the letter before it.
            && self.wrapper.output() != self.wrapper.raw()
            // An undone mark has its own arm above: that word's raw keys are
            // already the user's own deletion trail.
            && !self.wrapper.undid_mark()
        {
            let raw_now = self.wrapper.raw().to_string();
            let old_encoded = encode(self.charset, &self.wrapper.output());
            let prefix = self.tail.strip_suffix(&old_encoded).map(str::to_string);
            if self.wrapper.backspace().is_some() {
                let want = encode(self.charset, &self.wrapper.output());
                let full_want = format!("{}{want}", prefix.as_deref().unwrap_or_default());
                if full_want == replace_tail(&self.tail, 1, "") {
                    // An ordinary letter: the plain path below pops it again.
                    self.wrapper.replay_raw(&raw_now);
                } else {
                    let base = self.tail.clone();
                    let on_screen = self.flow_restore_base_on_screen(&base);
                    if let Some(atomic) =
                        self.atomic_rewrite_to(&base, &full_want, on_screen, false)
                    {
                        debug_log::log("del mode=per_key fix=mark atomic=1");
                        if !self.wrapper.has_composition() {
                            self.release_word_mode();
                        }
                        return atomic;
                    }
                    if let Some((_, text)) = self.per_key_park.take() {
                        actions.push(Action::CommitNow(text));
                    }
                    self.deferred_fix = Some((
                        Instant::now()
                            + Duration::from_millis(
                                self.rule_tuning
                                    .flow_backspace_restore_delay_ms
                                    .unwrap_or(self.flow_backspace_restore_delay_ms),
                            ),
                        full_want,
                    ));
                    self.fix_from_tone_key = true;
                    debug_log::log("del mode=per_key fix=mark");
                    if !self.wrapper.has_composition() {
                        self.release_word_mode();
                    }
                    // The key is consumed, not forwarded: the screen still
                    // holds the marked word, so the correction measured
                    // against it erases the mark's own character itself.
                    return actions;
                }
            }
        }
        // The pass-through Backspace deletes one character of the FINAL
        // screen: land the in-flight batch first, or the key deletes a
        // character the batch was still going to add.
        self.land_parked_batch(&mut actions);
        let (mut target, mut extra, mut target_unicode) = self.flow_backspace_erase();
        // "Xóa từng ký tự" leaves a word that is on screen as its raw keys
        // (`push`) alone: no recomposition, no correction queued for it.
        // Plain text on screen (`push`) is not the only press this model owns:
        // a word whose shortened form no key order reaches lands here too, and
        // popping a raw key would take the tone off instead of the character.
        let screen_model = matches!(
            self.backspace_tone,
            BackspaceToneConfig::WholeChar | BackspaceToneConfig::WholeCharRestore
        );
        let original = self.wrapper.raw().to_string();
        let raw_len = self.wrapper.raw().chars().count();
        let old_output = self.wrapper.output();
        let old_encoded = encode(self.charset, &old_output);
        let screen_was_raw = old_output == original;
        // The wrapper composes only the word after punctuation, while `tail`
        // tracks that punctuation and the earlier text too. Measure the pop
        // against the word's own span so emptying it keeps the prefix.
        let (prefix, word_before) = if !self.tail_prefix.is_empty() {
            match self.tail.strip_prefix(self.tail_prefix.as_str()) {
                Some(rest) => (self.tail_prefix.clone(), rest.to_string()),
                None => match self.tail.strip_suffix(&old_encoded) {
                    Some(prefix) => (prefix.to_string(), old_encoded.clone()),
                    None => (String::new(), self.tail.clone()),
                },
            }
        } else {
            match self.tail.strip_suffix(&old_encoded) {
                Some(prefix) => (prefix.to_string(), old_encoded.clone()),
                None => (String::new(), self.tail.clone()),
            }
        };
        let mut word_target = target
            .strip_prefix(prefix.as_str())
            .unwrap_or(target.as_str())
            .to_string();
        let mut matched = false;
        if matches!(
            self.backspace_tone,
            BackspaceToneConfig::ToneFirst | BackspaceToneConfig::UnikeyWalk
        ) && raw_len > 0
        {
            // These models pop the trailing raw key rather than erasing a
            // fixed encoded width: `foo` loses one shape mark while a lone
            // Telex 2 `]` or `w` loses the whole two-character VIQR letter
            // `u+`. Measure the screen after the pop itself.
            if self.wrapper.backspace().is_some() {
                let want = encode(self.charset, &self.wrapper.output());
                let old_len = word_before.chars().count();
                let want_len = want.chars().count();
                if want_len < old_len && word_before.starts_with(&want) {
                    target = format!("{prefix}{want}");
                    word_target = want;
                    extra = (old_len - want_len).saturating_sub(1) as u32;
                    target_unicode = None;
                    matched = true;
                } else if screen_was_raw
                    && want_len >= old_len
                    && want != word_before
                    && !crate::bamboo_wrapper::same_base_letters(&word_before, &want)
                {
                    // The pop rearranged the letter instead of only shortening
                    // the screen (`]d` loses `d` and leaves ư, VIQR `u+`):
                    // forward the press and correct the screen after release.
                    self.tail = replace_tail(&self.tail, 1, "");
                    self.deferred_fix = Some((
                        Instant::now()
                            + Duration::from_millis(
                                self.rule_tuning
                                    .flow_backspace_restore_delay_ms
                                    .unwrap_or(self.flow_backspace_restore_delay_ms),
                            ),
                        format!("{prefix}{want}"),
                    ));
                    self.note_backspace_forwarded();
                    self.finish_flow_backspace_forward(&mut actions, 0);
                    return actions;
                } else {
                    self.wrapper.replay_raw(&original);
                }
            }
        }
        if !matched {
            for _ in 0..raw_len {
                if self.wrapper.backspace().is_none() {
                    break;
                }
                if encode(self.charset, &self.wrapper.output()) == word_target {
                    matched = true;
                    break;
                }
            }
        }
        if !matched {
            // The pop search only deletes whole raw keys — a screen whose
            // tone outlives its key (`tùng` -> `tùn`) never matches. The
            // re-encoder rebuilds a live composition for it instead, so the
            // next mark key keeps editing here too. A legacy encoding that
            // lost the letter's case (TCVN3 `Ò` and `ò` share a byte) uses
            // the stored Unicode word so the raw keys keep their capitals.
            let stored = self
                .flow_unicode_word
                .take()
                .filter(|word| encode(self.charset, word) == word_target);
            if let Some(word) = stored {
                matched = self.reopen_screen(&word);
            } else {
                let screen_target = target_unicode.as_deref().unwrap_or(&word_target);
                matched = self.reopen_screen(screen_target);
            }
        }
        if matched {
            // Tracking survives: the recomposition IS the post-delete
            // screen, so the next keys keep transforming the word.
            self.tail = target;
            if self.landed_raw_screen {
                self.wrapper.note_screen_raw();
                self.landed_raw_screen = false;
            }
            if self.wrapper.has_composition() {
                self.reopen_erasing = true;
            } else {
                self.release_word_mode();
            }
        } else {
            // No prefix of the raw keys deletes to the screen's text: the
            // recomposition changes an earlier character (`push` minus one
            // letter recomposes `pus` to `pú`), or the shortened word is not
            // typeable at all (`yéu` minus `u` is `yé`, which this machine types
            // `ýe`). "Xóa từng ký tự" wants the character deleted there; the
            // other models keep the correction.
            if screen_model {
                let screen_target = target_unicode.as_deref().unwrap_or(&word_target);
                if !self.reopen_screen(screen_target) {
                    // A clean wrapper has no composition to clear; resetting
                    // would drop the reopen stash the next Backspace needs
                    // for a directly typed Unicode word.
                    if self.wrapper.has_composition()
                        || !self.wrapper.raw().is_empty()
                        || !self.wrapper.output().is_empty()
                    {
                        self.wrapper.reset();
                    }
                    self.release_word_mode();
                }
                self.tail = target.clone();
                self.idle_committed = None;
                self.note_backspace_forwarded();
                self.finish_flow_backspace_forward(&mut actions, extra);
                debug_log::log("del mode=per_key fix=plain why=not_matched");

                return actions;
            }
            self.wrapper.replay_raw(&original);
            let old_len = self.tail.chars().count();
            let want = match self.wrapper.backspace() {
                Some(_) if !self.wrapper.output().is_empty() => {
                    let want = format!("{prefix}{}", encode(self.charset, &self.wrapper.output()));
                    // Same rule as the wrapper's own undo: a correction may
                    // move a mark and keep the letters (`viẹt` -> `viet`), but
                    // one that keeps the length AND changes the letters deletes
                    // nothing (`toool` -> `toooo`).
                    if want.chars().count() >= old_len
                        && !crate::bamboo_wrapper::same_base_letters(&self.tail, &want)
                    {
                        self.wrapper.reset();
                        self.release_word_mode();
                        self.tail = target.clone();
                        self.idle_committed = None;
                        self.note_backspace_forwarded();
                        self.finish_flow_backspace_forward(&mut actions, extra);
                        debug_log::log("del mode=per_key fix=released");

                        return actions;
                    }
                    want
                }
                _ => {
                    // A composition that dies with the key stays untracked;
                    // the screen edit is the user's own Backspace.
                    self.wrapper.reset();
                    self.release_word_mode();
                    self.tail = target.clone();
                    self.idle_committed = None;
                    self.note_backspace_forwarded();
                    self.finish_flow_backspace_forward(&mut actions, extra);

                    return actions;
                }
            };
            let base = self.tail.clone();
            let on_screen = self.flow_restore_base_on_screen(&base);
            if let Some(atomic) = self.atomic_rewrite_to(&base, &want, on_screen, false) {
                debug_log::log("del mode=per_key fix=recompose atomic=1");
                if !self.wrapper.has_composition() {
                    self.release_word_mode();
                }
                self.note_backspace_forwarded();
                return atomic;
            }
            self.tail = target;
            self.deferred_fix = Some((
                Instant::now()
                    + Duration::from_millis(
                        self.rule_tuning
                            .flow_backspace_restore_delay_ms
                            .unwrap_or(self.flow_backspace_restore_delay_ms),
                    ),
                want,
            ));
            debug_log::log("del mode=per_key fix=recompose");
            if !self.wrapper.has_composition() {
                self.release_word_mode();
            }
            self.note_backspace_forwarded();
            self.finish_flow_backspace_forward(&mut actions, extra);

            return actions;
        }
        self.note_backspace_forwarded();
        self.finish_flow_backspace_forward(&mut actions, extra);

        actions
    }

    /// Word end in the uinput mode: coalesce the Vietnamese word plus the
    /// optional terminator into the per-key batch (the screen diff lands it).
    /// The editing-key reset passes `None`, finishing the word without a
    /// forwarded terminator. When the word equals the raw keys (English text,
    /// auto-restored words) nothing is transformed — the batch only appends
    /// the terminator when one is present.
    pub(super) fn on_finish_uinput(
        &mut self,
        mode: Mode,
        word: String,
        keys: crate::bamboo_wrapper::WordKeys,
        validity: (bool, bool),
        c: Option<char>,
        old_word_chars: usize,
    ) -> Vec<Action> {
        let (valid, valid_prefix) = validity;
        self.landed_after_finish = None;
        self.landed_plain = false;
        let restore_raw = keys.restore;
        let raw = keys.raw;
        // Same shape as the preedit: the composition collapsed to the keys
        // themselves, and the replaced tone keys must not reach the screen.
        let word = if word == raw && restore_raw != raw {
            restore_raw.clone()
        } else {
            word
        };
        // The key that just arrived closed the word and is the last character
        // of the tracked region: Backspace erases that key, not the word.
        self.tail_ends_word = true;
        // A word that reached its end is a word, not litter: it never gives a
        // previous region back if the user later erases it.
        self.region_plain = false;
        // `tail` is the text the application holds (the progressively
        // committed word) — the word-end rewrites below erase by it, so it
        // must survive.
        let candidate = self.emoji_word;
        self.emoji_word = false;
        if candidate && c == Some(':') {
            // The closing ':' of a shortcode: the rewrite erases the shown
            // name plus the committed ':' before it, and no URL evidence is
            // recorded — a shortcode context is not prose.
            if let Some(actions) = self.emoji_close_rewrite(mode, &raw, &raw) {
                return actions;
            }
            // Miss: the shortcode stays as typed — the composed name is on
            // screen, so the raw keys + ':' go through the batch.
            return self.uinput_rewrite(&raw, c, 0);
        }
        // The word just ended on this terminator: record URL evidence
        // (`://` scheme, `www.`) before the state is cleared.
        if let Some(c) = c {
            self.note_url_pending(&raw, c);
        }
        // Taken before `note_char` below updates the flag for the next word.
        let cap = std::mem::take(&mut self.cap_word);
        let prev_last = self.last_char;
        self.release_word_mode();
        if let Some(c) = c {
            self.note_char(c);
        }

        // Macros win, as in every mode: the expansion replaces the raw keys.
        // A shortcode candidate word never word-macro-expands — the ':name:'
        // key is the emoji path's own lookup.
        if !raw.is_empty() && !candidate && !self.macro_blocked_at_word_end() {
            if let Some(exp) = self.expand_macro(&raw, &word, valid) {
                return self.uinput_rewrite(&exp, c, old_word_chars);
            }
        }

        let word = if cap { capitalize_first(&word) } else { word };
        if debug_log::enabled() {
            debug_log::log(&format!(
                "buf end mode=flow word={word:?} raw={raw:?} valid={} undo={} kept={} restore={} del={} keyonly={} st={} relay={}",
                u8::from(valid),
                u8::from(self.wrapper.undo_in_word()),
                u8::from(self.wrapper.kept_composition()),
                u8::from(self.auto_restore && !valid && !self.wrapper.undo_in_word()),
                u8::from(self.deletes_allowed()),
                u8::from(self.key_delete_only()),
                u8::from(self.surrounding_data_ok()),
                u8::from(self.relay_context()),
            ));
        }
        // Pair rewrites on the terminator, as the inline modes do: `--` ->
        // `—`, a second space -> `. `. The character the key replaces is
        // either still in the in-flight word or in the landed region before
        // it.
        if let Some(c) = c {
            if word.is_empty()
                && (self.deletes_allowed() || forwards_delete(mode))
                && ((self.em_dash && c == '-')
                    || (self.double_space_period && c == ' ' && !self.sentence_end))
            {
                let base = if self.tail.ends_with(c) {
                    self.tail.clone()
                } else if self.landed_region.ends_with(c) && prev_last == Some(c) {
                    self.landed_region_ends_word = false;
                    std::mem::take(&mut self.landed_region)
                } else if prev_last == Some(c) {
                    // The caret key cleared the tracked regions; the previous
                    // key still sits before the caret.
                    c.to_string()
                } else {
                    String::new()
                };
                if base.ends_with(c) {
                    let (want, why) = if c == '-' {
                        (replace_tail(&base, 1, "—"), "em_dash")
                    } else {
                        (format!("{}. ", replace_tail(&base, 1, "")), "double_space")
                    };
                    // The period starts a sentence: the next word is capitalized
                    // like after a typed `. `.
                    if c == ' ' {
                        self.note_char('.');
                        self.note_char(' ');
                        self.landed_double_space = true;
                    } else {
                        self.landed_double_space = false;
                    }
                    self.tail = base;
                    debug_log::log(&format!("key rewrite={why}"));
                    return self.per_key_coalesce(want);
                }
            }
        }
        // A key that ends no word of its own (a terminator arriving before the
        // word before it landed) belongs to the parked batch it follows. A
        // rewrite for that empty word alone measured its deletes against the
        // keys already on screen and erased the whole word: `chao` with `.`
        // and a space inside one park window came out as a space.
        if word.is_empty() {
            if let Some(c) = c {
                if let Some((_, parked)) = &mut self.per_key_park {
                    parked.push(c);
                    self.tail.push(c);
                    self.note_char(c);
                    return Vec::new();
                }
            } else {
                return Vec::new();
            }
        }
        if word == raw || word.is_empty() {
            // Nothing was transformed: no rewrite, no flash. The terminator
            // still joins the in-flight batch — a forwarded key would race
            // the pending commit.
            return self.uinput_rewrite(&word, c, old_word_chars);
        }

        // A Backspace left the keys in the application and no key composed
        // since, so the text on screen is the word (`lists` and one Backspace
        // hold `list`). The terminator lands that text as it stands: the
        // coalesce writes the terminator alone, so nothing is erased.
        if self.word_keys_on_screen && !self.tail.is_empty() {
            let keys = self.tail.clone();
            let n = keys.chars().count();
            return self.uinput_rewrite(&keys, c, n);
        }

        // A mid-word restore also wrote this word's keys over the
        // application's text, so the keys are what the user sees: land them
        // even when the composed word passes the shape check (`perest`
        // composes to a `pết` bamboo accepts, and the word end kept `pết`).
        // The tracked text must be the keys themselves: a flag left by an
        // earlier word must not land a composed word as keys (`buxom`
        // composed `buõm`, and the space kept it). A batch spanning an
        // earlier word keeps that prefix in `tail`, so match the current
        // word's raw keys at its end.
        if self.wrapper.screen_holds_raw_keys()
            && !self.tail.is_empty()
            && !restore_raw.is_empty()
            && self.tail.ends_with(&restore_raw)
        {
            let n = restore_raw.chars().count();
            return self.uinput_rewrite(&restore_raw, c, n);
        }

        // Auto Non-VN restore: bamboo "corrected" a word that is not a
        // Vietnamese syllable (English typing). The raw keys already sit in
        // the application — keep them instead of rewriting the word into a
        // syllable the user never meant (same gate as the inline modes).
        // A held key's letters are already on screen and must not be
        // rewritten at a word break (`ôooooooo` + space used to turn into
        // `ooooooooo` under the finger).
        // Same gate as the inline modes, so an extendable word stays composed
        // in every mode: `gièm` is not a syllable but is still a prefix.
        if self.should_auto_restore(&word, &raw, valid_prefix, valid, true) {
            self.wrapper.reset();
            // Auto-capitalize still needs the rewrite — otherwise the
            // sentence starts lowercase. The app holds the composed word,
            // so even an unchanged `text` needs it (the coalesce diffs
            // against what really landed).
            let restore = restore_raw;
            let text = if cap {
                capitalize_first(&restore)
            } else {
                restore
            };
            return self.uinput_rewrite(&text, c, old_word_chars);
        }

        // No app-autofill hold-back here: the per-key rewrites are
        // backward-only (the suggestion sits after the caret), so a rewrite
        // cannot eat the text the app appended.
        self.uinput_rewrite(&word, c, old_word_chars)
    }

    /// The word-end delivery: coalesce `text` plus `terminator` (the key
    /// that ended the word) into the per-key batch. The terminator travels
    /// inside the parked commit so it is applied strictly after the
    /// deletes on every display server (a mutter relay delivered a
    /// forwarded terminator ahead of the Backspaces, the erase ate it and
    /// one raw letter survived — and the terminator's own injected-key
    /// echo never returned through the relay's ibus path at all, so a
    /// key-event terminator is unusable there).
    fn uinput_rewrite(
        &mut self,
        text: &str,
        terminator: Option<char>,
        old_word_chars: usize,
    ) -> Vec<Action> {
        // The whole rewrite coalesces into the in-flight batch — the diff
        // against what the app certainly holds becomes extra Backspaces
        // and the pending commit's text is replaced.
        // The word lands through the charset encoder like every word end:
        // the in-flight per-key stream already shows the encoded tail, and
        // a word end that flipped back to Unicode rewrote a legacy screen
        // with raw codepoints at its last step (TCVN3 typed `®­îc` and
        // committed `được`).
        let source = text;
        if terminator.is_some() && !source.is_empty() {
            self.flow_unicode_word = Some(source.to_string());
        }
        let text = encode(self.charset, source);
        self.tail_plain = self.charset != Charset::Unicode
            && crate::bamboo_wrapper::decode(self.charset, &text) != source;
        // The word landed before the terminator can end a sentence itself
        // (a restored raw `!`), so record it before the terminator's own
        // note keeps that sentence state (`a ! d` stayed lowercase in Flow).
        if terminator.is_some() {
            if let Some(ch) = source.chars().last() {
                self.note_char(ch);
            }
        }
        let want_word = match terminator {
            Some(c) => format!("{text}{c}"),
            None => text.to_string(),
        };
        // A terminator typed inside the park window makes the batch span
        // earlier words: the pending text before this word has to stay, and
        // only the word's own `old_word_chars` characters at the end of the
        // tracked text are replaced. The count is in encoded characters: a
        // legacy charset can hold two characters for one marked letter
        // (`e` plus its mark), which is what the screen and `tail` hold.
        // Three shapes share the rule:
        // - the parked insert holds the whole region (`tail` was cut to the
        //   last word by an earlier word end, `xin chao `: parked is longer);
        // - the parked insert fills `tail` (nothing has landed);
        // - `tail` starts with already landed text before the parked insert
        //   (`a1a1` in one burst).
        let pending = self
            .per_key_park
            .as_ref()
            .map_or(0, |(_, t)| t.chars().count());
        let parked_text = self.per_key_park.as_ref().map(|(_, t)| t.clone());
        let tail_len = self.tail.chars().count();
        let (base, region_only) = match &parked_text {
            Some(parked) if pending > tail_len && parked.ends_with(self.tail.as_str()) => {
                (parked.clone(), true)
            }
            Some(_) if pending == tail_len => (self.tail.clone(), true),
            _ => (self.tail.clone(), false),
        };
        let base_chars: Vec<char> = base.chars().collect();
        // `old_word_chars == 0` with a non-empty text is a forced
        // replacement of the whole region (an emoji miss restoring the raw
        // keys); an empty text is a bare terminator that extends the region
        // instead.
        let keep = if old_word_chars == 0 && !text.is_empty() {
            0
        } else {
            base_chars.len().saturating_sub(old_word_chars)
        };
        let mut full_want: String = base_chars[..keep].iter().collect();
        full_want.push_str(&want_word);
        let region = if region_only {
            want_word
        } else {
            full_want.clone()
        };
        self.per_key_coalesce_target(full_want, region, false)
    }

    /// Word end: macros and auto-restore replace the committed word, preedit
    /// commits the word it still holds, and everything moves on; then the
    /// state-B surface offers the landed word's next-word predictions (the
    /// legacy path emits nothing there). A shortcode candidate word never
    /// word-macro-expands — the ':name:' key is the emoji path's own lookup
    /// — and a missed close puts the raw keys back instead of the composed
    /// word.
    pub(super) fn on_finish(
        &mut self,
        mode: Mode,
        word: String,
        keys: crate::bamboo_wrapper::WordKeys,
        valid: bool,
        valid_prefix: bool,
        candidate: CandidateEnd,
    ) -> Vec<Action> {
        self.strip_landing = !word.is_empty() && self.strip_key == Some(' ');
        let mut actions = self.on_finish_inner(mode, word, keys, valid, valid_prefix, candidate);
        // The state-B surface: only when the in-flight word is actually
        // gone. The wrapper releases the word lazily — its output can still
        // be the finished word here — and re-running the state-A step on
        // that stale word would re-open the strip the landing just closed.
        if self.wrapper.output().chars().count() < 2 {
            actions.extend(self.suggest_step());
        }
        actions
    }

    /// The landing itself — every branch returns through the wrapper above,
    /// which is the single state-B hook point.
    fn on_finish_inner(
        &mut self,
        mode: Mode,
        word: String,
        keys: crate::bamboo_wrapper::WordKeys,
        valid: bool,
        valid_prefix: bool,
        candidate: CandidateEnd,
    ) -> Vec<Action> {
        let restore_raw = keys.restore;
        let raw = keys.raw;
        let raw_restore = encode(self.charset, &restore_raw);
        self.landed_raw_screen = self.word_keys_on_screen
            || (self.wrapper.screen_holds_raw_keys()
                && !restore_raw.is_empty()
                && (self.tail.is_empty() || self.tail.ends_with(&raw_restore)));
        // Same shape as the preedit: the composition collapsed to the keys
        // themselves, and the replaced tone keys must not reach the screen.
        let word = if word == raw && restore_raw != raw {
            restore_raw.clone()
        } else {
            word
        };
        let mut actions = self.hide_if_visible();
        // The strip's context memory: the word as Finish carried it, before
        // the macro/auto-restore rewrites below replace what actually lands
        // (the context follows the typed word). The uinput and OFF word ends
        // never reach this path — the strip does not run on those modes.
        if !word.is_empty() {
            self.prev_committed_word = self.last_committed_word.take();
            self.last_committed_word = Some(word.clone());
        }
        let inline = mode != Mode::Preedit;
        let skip_macro = !matches!(candidate, CandidateEnd::None);
        let force_raw = matches!(candidate, CandidateEnd::Close) && word != raw;

        // Macros win over auto-restore. Inline expansion rewrites committed
        // text; without a delete transport the commit would duplicate the
        // raw keys the application already holds.
        if !raw.is_empty() && !skip_macro && !self.macro_blocked_at_word_end() {
            let expansion = if inline && !self.deletes_allowed() && !forwards_delete(mode) {
                None
            } else {
                self.expand_macro(&raw, &word, valid)
            };
            if let Some(exp) = expansion {
                // The expansion lands through the charset encoder like every
                // word end; the erase width is the encoded form's, the
                // screen it creates.
                let encoded = encode(self.charset, &exp);
                if inline && !self.tail.is_empty() {
                    let erase = self
                        .tail
                        .strip_prefix(self.tail_prefix.as_str())
                        .map_or_else(|| self.tail.chars().count(), |rest| rest.chars().count());
                    if erase > 0 {
                        actions.push(self.delete_action(
                            mode,
                            erase as u32,
                            encoded.chars().count(),
                        ));
                    }
                }
                actions.push(Action::Commit(encoded.clone()));
                // The word ended and its terminator is forwarded next, so
                // nothing of ours sits before the caret any more. Keeping the
                // expansion here made the next macro rewrite delete it a
                // second time — a stale, too-long delete that reached past the
                // text the client held (mutter aborts on that).
                self.landed_after_finish = Some(encoded.clone());
                if let Some(c) = encoded.chars().last() {
                    self.note_char(c);
                }
                self.tail.clear();
                self.release_word_mode();
                actions.push(Action::Forward);
                return actions;
            }
        }

        // Auto Non-VN restore: the composed word is not a Vietnamese syllable
        // and differs from the raw keys -> put the raw keys back (see
        // `should_auto_restore`; the prefix verdict keeps `đuo` composed).
        // `force_raw` (a shortcode close that matched nothing) restores the
        // raw keys regardless of validity.
        let kept_prefix = valid_prefix;
        if debug_log::enabled() {
            debug_log::log(&format!(
                "buf end mode={mode:?} word={word:?} raw={raw:?} valid={} prefix={kept_prefix} undo={} kept={} restore={} del={} keyonly={} st={} relay={}",
                u8::from(valid),
                u8::from(self.wrapper.undo_in_word()),
                u8::from(self.wrapper.kept_composition()),
                u8::from(
                    force_raw || self.should_auto_restore(&word, &raw, kept_prefix, valid, true)
                ),
                u8::from(self.deletes_allowed()),
                u8::from(self.key_delete_only()),
                u8::from(self.surrounding_data_ok()),
                u8::from(self.relay_context()),
            ));
        }
        if (force_raw || self.should_auto_restore(&word, &raw, kept_prefix, valid, true))
            // Inline restore rewrites committed text; without a delete
            // transport the raw keys are already on screen, so there is
            // nothing to restore.
            && (!inline || self.deletes_allowed() || forwards_delete(mode))
        {
            let restore = restore_raw;
            if inline && !self.tail.is_empty() {
                // Only the word's own characters on screen are erased: the
                // tracked tail may carry a committed literal prefix (the ". "
                // of double space, a forwarded bracket) that stays.
                let encoded_word = encode(self.charset, &word);
                let encoded_restore = encode(self.charset, &restore);
                let erase = if self.wrapper.screen_holds_raw_keys()
                    && !restore.is_empty()
                    && self.tail.ends_with(&encoded_restore)
                {
                    // A mid-word restore already put the raw keys on screen.
                    encoded_restore.chars().count() as u32
                } else if !word.is_empty() && self.tail.ends_with(&encoded_word) {
                    encoded_word.chars().count() as u32
                } else if !restore.is_empty() && self.tail.ends_with(&encoded_restore) {
                    encoded_restore.chars().count() as u32
                } else {
                    self.tail.chars().count() as u32
                };
                if erase > 0 {
                    actions.push(self.delete_action(mode, erase, restore.chars().count()));
                }
            }
            actions.push(Action::Commit(restore.clone()));
            self.landed_after_finish = Some(restore.clone());
            // Word ended (see the macro branch above): the forwarded terminator
            // is not ours, so the tracked tail must go.
            if let Some(c) = raw.chars().last() {
                self.note_char(c);
            }
            self.tail.clear();
            self.release_word_mode();
            actions.push(Action::Forward);
            return actions;
        }

        if mode == Mode::Preedit && !word.is_empty() {
            // The preedit holds the keys a Backspace restored, and that is the
            // word on screen; committing the recomposed `lít` instead rewrote
            // a word the user never saw. No erase is involved here.
            let text = if force_raw {
                &raw
            } else if (self.word_keys_on_screen || self.preedit_shows_keys)
                && !restore_raw.is_empty()
            {
                &restore_raw
            } else {
                &word
            };
            let committed = encode(self.charset, text);
            // A legacy encoding that cannot round-trip (TCVN3 `Ò` and `ò`
            // share a byte) would reopen as the wrong word: keep the Unicode
            // text and skip the decode for it. Every other encoding keeps the
            // encoded screen text so the reopened region erases by it.
            let lossy = self.charset != Charset::Unicode
                && crate::bamboo_wrapper::decode(self.charset, &committed) != *text;
            actions.push(Action::Commit(committed.clone()));
            self.landed_plain = lossy;
            self.landed_after_finish = Some(if lossy { text.to_string() } else { committed });
        } else if self.landed_raw_screen && !restore_raw.is_empty() {
            // The screen holds the keys a Backspace restored, not the
            // composition the terminator reads: reopening must remember the
            // raw text or the next key deletes against the composed length
            // and duplicates the word (`u?e` Backspace `6` Backspace `e`).
            self.landed_after_finish = Some(encode(self.charset, &restore_raw));
        } else {
            self.landed_after_finish = Some(word.clone());
        }
        self.tail.clear();
        self.preedit_shows_keys = false;
        self.release_word_mode();
        actions.push(Action::Forward);
        actions
    }

    /// One keystroke's edit, per display mode.
    fn on_edit(&mut self, mode: Mode, edit: crate::bamboo_wrapper::Edit) -> Vec<Action> {
        if edit.is_empty() {
            return vec![Action::Consumed];
        }
        // A key typed after the Backspace composes the word again: the screen
        // is the composition now, not the keys the delete left there.
        self.word_keys_on_screen = false;
        // The engine finalized the previous word at the 32-slot overflow
        // boundary and the edit is relative to the fresh one-char word it
        // started: land the committed word first, or the delete below would
        // erase it from the application (the "xóa trắng" of the overflow).
        let mut actions = Vec::new();
        if let Some(word) = self.wrapper.take_pending_commit() {
            if mode == Mode::Preedit {
                // The client holds the word only as preedit — commit it in
                // the chosen charset, like every other Preedit word end.
                actions.push(Action::Commit(encode(self.charset, &word)));
            } else {
                // Inline modes hold it in the application already: only the
                // tracked region ends here, and the edit below appends the
                // fresh word the current key started.
                self.tail.clear();
            }
        }
        if mode == Mode::Preedit {
            let logical = self.preedit_text();
            let text = self.preedit_display(&logical);
            let cursor = text.chars().count() as u32;
            self.preedit_visible = true;
            // The screen holds the preedit, not `tail`: `last_char` must
            // follow what the user sees or the pair rewrites read the space
            // before the word (`a  b  c`).
            if let Some(ch) = logical.chars().last() {
                self.note_char(ch);
            }
            actions.push(Action::UpdatePreedit { text, cursor });
            return actions;
        }
        match self.charset {
            // Unicode is one char per char, so the delta from bamboo-core can
            // be replayed directly.
            Charset::Unicode => {
                if edit.delete_chars > 0 && !self.deletes_allowed() && !forwards_delete(mode) {
                    // No surrounding data yet: never send a delete (mutter
                    // segfaults on clients whose buffer it never saw). Keep
                    // the composition and pass the key through; the client's
                    // SetSurroundingText (sent right after our
                    // RequireSurroundingText) unblocks rewriting.
                    if debug_log::enabled() {
                        debug_log::log(&format!(
                            "key forward=raw why=no_transport client={:?}",
                            self.client
                        ));
                    }
                    // The application keeps the raw keystrokes; re-align the
                    // tracking so later keys edit the text actually shown.
                    self.wrapper.resync_output_to_raw();
                    self.tail = self.wrapper.raw().to_string();
                    actions.push(Action::Forward);
                    return actions;
                }
                // A shape that cannot become a Vietnamese word restores on
                // the key that creates it, as the preedit does: these modes
                // commit every key, so the composed insert would put `lìe` on
                // screen for `life`. The rewrite needs a delete transport;
                // without one the composed form stays until the word end.
                // The delete below erases `tail`, so it must model exactly this
                // word: when punctuation or an earlier word sits in it, the
                // raw keys cannot describe the region and the word end keeps
                // the decision.
                let out = self.wrapper.output();
                let after = replace_tail(&self.tail, edit.delete_chars, &edit.insert);
                // The tracked tail can carry a committed literal prefix (the
                // ". " of double space, a forwarded bracket): the composition
                // sits at its end. Split it so the restore decides on the
                // word it saw on screen, not the prefix (erasing the prefix
                // lost `a. life ` -> `alife `).
                let prefix = after
                    .strip_suffix(out.as_str())
                    .filter(|prefix| self.tail.starts_with(*prefix));
                if (self.deletes_allowed() || forwards_delete(mode)) && prefix.is_some() {
                    let prefix = prefix.unwrap_or_default();
                    let screen_word = &self.tail[prefix.len()..];
                    // One decision, every mode: the shape the preedit already
                    // gives back to its keys is given back here at the same
                    // key, or the screen showed `túe` for `tues` until the
                    // word end. `restore_raw_word` keeps the narrower cases it
                    // alone covers.
                    let word = out;
                    let restore = if self.should_auto_restore(
                        &word,
                        self.wrapper.raw(),
                        self.wrapper.is_valid_prefix(),
                        self.wrapper.is_valid(),
                        false,
                    ) {
                        Some(self.wrapper.restore_raw())
                    } else {
                        self.restore_raw_word()
                    };
                    if let Some(raw) = restore {
                        // A restoring word keeps appending: only the key that
                        // first goes raw has a composed word to erase.
                        let suffix = raw
                            .strip_prefix(screen_word)
                            .map_or(raw.clone(), str::to_string);
                        if suffix == raw {
                            let n = screen_word.chars().count() as u32;
                            // The hard rule (see `delete_count`): never erase
                            // more than the last report says sits before the
                            // caret. A clamped delete would leave part of the
                            // composed word behind and duplicate it, so the
                            // key keeps the composed form and the word end
                            // decides.
                            let d = self.delete_count(mode, n);
                            if d < n {
                                return actions;
                            }
                            if n > 0 {
                                actions.push(self.delete_action(mode, n, raw.chars().count()));
                            }
                        }
                        if !suffix.is_empty() {
                            actions.push(Action::Commit(suffix.clone()));
                        }
                        // The screen holds the raw keys now: the wrapper must
                        // diff the next key against them, not the composed
                        // word this restore just erased.
                        self.wrapper.resync_output_to(&raw);
                        self.tail = format!("{prefix}{raw}");
                        if let Some(c) = raw.chars().last() {
                            self.note_char(c);
                        }
                        return actions;
                    }
                }
                if edit.delete_chars > 0 {
                    let insert_len = edit.insert.chars().count();
                    actions.push(self.delete_action(
                        mode,
                        self.delete_count(mode, edit.delete_chars as u32),
                        insert_len,
                    ));
                }
                let insert = edit.insert;
                if !insert.is_empty() {
                    actions.push(Action::Commit(insert.clone()));
                }
                self.tail = replace_tail(&self.tail, edit.delete_chars, &insert);
                if let Some(c) = self.tail.chars().last() {
                    self.note_char(c);
                }
                actions
            }
            // Legacy encodings change the character count (VNI `â` -> `aâ`),
            // so bamboo-core's Unicode delta is unusable; rewrite the word.
            _ if !self.deletes_allowed() && !forwards_delete(mode) => {
                // Same gate as the Unicode arm: the rewrite delete cannot
                // reach the application, and the paired commit would
                // duplicate the word from the second keystroke on.
                if debug_log::enabled() {
                    debug_log::log(&format!(
                        "key forward=raw why=no_transport legacy=1 client={:?}",
                        self.client
                    ));
                }
                self.wrapper.resync_output_to_raw();
                self.tail = self.wrapper.raw().to_string();
                actions.push(Action::Forward);
                actions
            }
            _ => {
                if self.deletes_allowed() || forwards_delete(mode) {
                    let out = self.wrapper.output();
                    let restore = if self.should_auto_restore(
                        &out,
                        self.wrapper.raw(),
                        self.wrapper.is_valid_prefix(),
                        self.wrapper.is_valid(),
                        false,
                    ) {
                        Some(self.wrapper.restore_raw())
                    } else {
                        self.restore_raw_word()
                    };
                    if let Some(raw) = restore {
                        let (prefix, old_word) =
                            match self.tail.strip_prefix(self.tail_prefix.as_str()) {
                                Some(rest) => (self.tail_prefix.clone(), rest.to_string()),
                                None => (String::new(), self.tail.clone()),
                            };
                        let encoded = encode(self.charset, &raw);
                        if !old_word.is_empty() {
                            actions.push(self.delete_action(
                                mode,
                                old_word.chars().count() as u32,
                                encoded.chars().count(),
                            ));
                        }
                        if !encoded.is_empty() {
                            actions.push(Action::Commit(encoded.clone()));
                        }
                        self.wrapper.resync_output_to(&raw);
                        self.tail = format!("{prefix}{encoded}");
                        if let Some(c) = self.tail.chars().last() {
                            self.note_char(c);
                        }
                        return actions;
                    }
                }
                actions.extend(self.rewrite(mode));
                if let Some(c) = self.wrapper.output().chars().last() {
                    self.note_char(c);
                }
                actions
            }
        }
    }

    /// Land the parked per-key batch before a press the application applies
    /// itself: the press deletes what is on screen, and the parked insert
    /// arriving after it would take the letter the press was aimed at
    /// (`tues` + Backspace losing `e` instead of `s`).
    fn land_parked_batch(&mut self, actions: &mut Vec<Action>) {
        if let Some((_, text)) = self.per_key_park.take() {
            debug_log::log(&format!(
                "del mode=per_key_batch len={}",
                text.chars().count()
            ));
            actions.push(Action::CommitNow(text));
        }
    }

    /// The Backspace that lands inside a restored word: one raw key goes, the
    /// rest recomposes, and the display follows the ordinary restore rule, so
    /// every mode erases the letter the user sees (`ues` -> `ue`, `user` ->
    /// `use`).
    pub(super) fn backspace_restored(
        &mut self,
        mode: Mode,
        allow_recompose: bool,
        allow_single: bool,
    ) -> Vec<Action> {
        self.reopen_erasing = true;
        let raw = self.wrapper.restore_raw();
        // A literal prefix the word sits after (`{ier` under "not at word
        // start") stays on screen: the press deletes only the word's keys.
        // A key after the restore can compose the word again (`Ỡ` from `{4`),
        // and then the screen ends on the composed output, not the raw keys.
        let old_output = self.wrapper.output();
        let prefix = self
            .tail
            .strip_suffix(&raw)
            .or_else(|| self.tail.strip_suffix(old_output.as_str()))
            .unwrap_or_default()
            .to_string();
        let mut keys = raw.clone();
        keys.pop();
        if keys.is_empty() {
            // The press empties the word. The preedit holds it alone, so
            // hiding is the whole delete: a forwarded press ate a character
            // the application really holds (`a user` + four Backspaces left
            // `a`, the space gone). The committing modes hold the last letter
            // on screen and erase it there: emitting nothing left `a u`
            // standing for a press that deleted a key.
            let actions = match mode {
                Mode::Preedit => {
                    self.preedit_visible = false;
                    vec![Action::HidePreedit]
                }
                // Flow's application holds the keys on screen, so one
                // forwarded press is the erase. The uinput rewrite injected a
                // Backspace that a relayed client never applied: the owner's
                // Text Editor log shows five presses, five `op=inject`, five
                // `echo_stale`, one letter gone.
                Mode::Flow => {
                    let mut actions = Vec::new();
                    self.land_parked_batch(&mut actions);
                    actions.push(Action::Forward);
                    actions
                }
                _ if self.tail.is_empty() => Vec::new(),
                _ => vec![self.delete_action(mode, 1, 0)],
            };
            self.wrapper.reset();
            self.tail.clear();
            // The word is gone: a stale reopen record would bring its last
            // letter back on the next Backspace (`lists` + one extra press).
            self.reopen_word = None;
            self.reopen_restored = false;
            self.reopen_plain = false;
            self.reopen_raw_screen = false;
            self.release_word_mode();
            self.note_backspace_forwarded();
            return actions;
        }
        self.wrapper.reload_raw(&keys);
        let composed = self.wrapper.output();
        let single_letter =
            composed.chars().count() == 1 && keys.chars().count() == 1 && composed != keys;
        // In a burst the previous screen still holds the prefix before the
        // word; compare the word's own part of it, not the whole tail.
        let prev_word = self
            .prev_screen
            .strip_prefix(prefix.as_str())
            .unwrap_or(self.prev_screen.as_str());
        let screen_matches = composed == prev_word || encode(self.charset, &composed) == prev_word;
        let recompose = (allow_recompose && screen_matches || allow_single && single_letter)
            && !composed.is_empty()
            && composed != keys;
        if !recompose {
            // The screen loses the letter and stays on the keys: the word was
            // given back to them, so a mark must not come back (`user` + two
            // Backspaces is `us`; recomposing wrote `ú`, which is a different
            // word and not what the press asked for).
            self.wrapper.resync_output_to(&keys);
            self.word_keys_on_screen = true;
        } else {
            // The screen shows the composed word again, so the word end must
            // land that word, not the raw keys the restore left behind.
            self.word_keys_on_screen = false;
            self.preedit_shows_keys = false;
        }
        let text = if recompose { composed } else { keys.clone() };
        let encoded = encode(self.charset, &text);
        let full = format!("{prefix}{encoded}");
        if mode == Mode::Flow && recompose {
            let mut actions = Vec::new();
            self.land_parked_batch(&mut actions);
            let base = self.tail.clone();
            let on_screen = self.flow_restore_base_on_screen(&base);
            if let Some(atomic) = self.atomic_rewrite_to(&base, &full, on_screen, false) {
                self.tail = full;
                if let Some(c) = self.tail.chars().last() {
                    self.note_char(c);
                }
                debug_log::log("del mode=per_key fix=restored atomic=1");
                self.note_backspace_forwarded();
                actions.extend(atomic);
                return actions;
            }
            self.tail = replace_tail(&self.tail, 1, "");
            self.deferred_fix = Some((
                Instant::now()
                    + Duration::from_millis(
                        self.rule_tuning
                            .flow_backspace_restore_delay_ms
                            .unwrap_or(self.flow_backspace_restore_delay_ms),
                    ),
                full,
            ));
            self.fix_from_tone_key = true;
            self.note_backspace_forwarded();
            actions.push(Action::Forward);
            return actions;
        }
        if mode == Mode::Flow {
            // Same transport, same reason: the forwarded press erases the
            // letter on screen (the short keys are the rest of the word) and
            // the model follows it. The parked uinput rewrite paid an injected
            // pair per press that the client dropped.
            let mut actions = Vec::new();
            self.land_parked_batch(&mut actions);
            let screen_keys = format!("{prefix}{}", encode(self.charset, &raw));
            if self.tail != screen_keys {
                // A key after the restore composed the word again (`đnaa`),
                // so the application holds that composed text and a forwarded
                // press would delete one character of it (`đna`). The press
                // rewrites the screen to the keys instead.
                let base = self.tail.clone();
                let on_screen = self.flow_restore_base_on_screen(&base);
                if let Some(atomic) = self.atomic_rewrite_to(&base, &full, on_screen, false) {
                    debug_log::log("del mode=per_key fix=restored atomic=1");
                    self.note_backspace_forwarded();
                    actions.extend(atomic);
                    return actions;
                }
                self.tail = replace_tail(&self.tail, 1, "");
                self.deferred_fix = Some((
                    Instant::now()
                        + Duration::from_millis(
                            self.rule_tuning
                                .flow_backspace_restore_delay_ms
                                .unwrap_or(self.flow_backspace_restore_delay_ms),
                        ),
                    full,
                ));
                debug_log::log("del mode=per_key fix=restored");
            } else {
                self.tail = full;
            }
            if let Some(c) = self.tail.chars().last() {
                self.note_char(c);
            }
            self.note_backspace_forwarded();
            actions.push(Action::Forward);
            return actions;
        }
        if mode == Mode::Preedit {
            self.preedit_visible = true;
            // The screen now ends on the shortened key text: a restored `.`
            // arms the next capital, an erased `!` drops it.
            self.note_after_erase(text.chars().last());
            let shown = self.preedit_display(&text);
            let cursor = shown.chars().count() as u32;
            return vec![Action::UpdatePreedit {
                text: shown,
                cursor,
            }];
        }
        let mut actions = Vec::new();
        // Erase what the word occupies on screen, not the raw keys: after a
        // key composed the restored word again (`{4` shows one `Ỡ`), deleting
        // the raw key count also took the character before the word.
        let erased = (self.tail.chars().count() - prefix.chars().count()) as u32;
        if !self.tail.is_empty() && erased > 0 {
            actions.push(self.delete_action(mode, erased, keys.chars().count()));
        }
        actions.push(Action::Commit(encoded.clone()));
        self.tail = full;
        if let Some(c) = self.tail.chars().last() {
            self.note_char(c);
        }
        actions
    }

    /// Replace the whole composition with its legacy-encoded form. Needed
    /// because those encodings change the character count (VNI `â` -> `aâ`),
    /// so bamboo-core's Unicode delta is unusable.
    pub(super) fn rewrite(&mut self, mode: Mode) -> Vec<Action> {
        let text = encode(self.charset, &self.wrapper.output());
        // A literal prefix the word sits after (`[aa` under "not at word
        // start") stays on screen: only the word's own characters are
        // replaced. A stale record keeps the old whole-tail erase.
        let (prefix, old_word) = match self.tail.strip_prefix(self.tail_prefix.as_str()) {
            Some(rest) => (self.tail_prefix.clone(), rest.to_string()),
            None => (String::new(), self.tail.clone()),
        };
        let mut actions = Vec::new();
        if !old_word.is_empty() {
            actions.push(self.delete_action(
                mode,
                old_word.chars().count() as u32,
                text.chars().count(),
            ));
        }
        if !text.is_empty() {
            actions.push(Action::Commit(text.clone()));
        }
        self.tail = format!("{prefix}{text}");
        actions
    }
}

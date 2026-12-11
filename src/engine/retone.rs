// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Experimental (`retone_committed`): a tone key typed at the end of a word
//! that is already committed repairs that word's mark instead of starting a
//! new word. The caret has to be moved there first — an arrow key or a click —
//! so plain typing after a word lands exactly as it always did.

use super::*;

impl Engine {
    /// The caret moved through the application's text (an arrow key, or the
    /// client's `Reset`, which GTK fires on a click). Only the next tone key
    /// may start a retone, only if the client reports the caret afterwards,
    /// and only while the feature is on — with it off this writes nothing.
    pub fn note_caret_move(&mut self) {
        if self.retone.is_on() {
            self.retone_armed_at = Some(Instant::now());
            self.retone_armed_cursor = self.surrounding.as_ref().map(|(_, cursor)| *cursor);
            self.retone_armed_click = false;
        }
    }

    /// The user backed the caret out of the text after a word (the owner's
    /// `Xin chao các bạn nhé`, Backspace until `Xin chao|`) and wants to fix
    /// that word's mark: arm the next tone key, the way an arrow key does.
    /// Only a Backspace that left no composition arms — one our own word
    /// consumed belongs to that word, not to the word before it.
    pub(super) fn note_retone_after_backspace(&mut self) {
        if self.retone.is_on() && !self.wrapper.has_composition() {
            self.retone_armed_at = Some(Instant::now());
            // The report the caret is read from arrives after the key lands,
            // so the pre-delete cursor is only the "it moved" baseline.
            self.retone_armed_cursor = self.surrounding.as_ref().map(|(_, cursor)| *cursor);
            self.retone_armed_click = false;
        }
    }

    /// The client's `Reset`: GTK fires it on a click. Its report still shows
    /// the caret from before the click, so nothing about the caret may be read
    /// from it — the report after the key is the only evidence.
    pub(super) fn note_caret_click(&mut self) {
        if self.retone.is_on() {
            self.retone_armed_at = Some(Instant::now());
            self.retone_armed_cursor = None;
            self.retone_armed_click = true;
        }
    }

    /// The word the caret sits in or right after, from the last report. A
    /// caret between two letters is inside the word, and the letters after it
    /// belong to the word as much as the ones before.
    fn word_at_caret(&self) -> Option<String> {
        let (text, cursor) = self.surrounding.as_ref()?;
        let chars: Vec<char> = text.chars().collect();
        let at = (*cursor as usize).min(chars.len());
        let (start, end) = run_bounds(&chars, at);
        (!start.eq(&end)).then(|| chars[start..end].iter().collect())
    }

    /// Whether the caret sits between the word's letters rather than right
    /// after them. The "word end only" scope refuses to rewrite from inside:
    /// a key typed there is an edit, and rewriting the word would drop the
    /// mark of a word the user still needs (`chà|o` + `f` -> `chafo`).
    fn caret_is_inside_word(&self) -> bool {
        let Some((text, cursor)) = self.surrounding.as_ref() else {
            return false;
        };
        let chars: Vec<char> = text.chars().collect();
        let at = (*cursor as usize).min(chars.len());
        let (start, end) = run_bounds(&chars, at);
        start < at && at < end
    }

    /// The word `word` with tone key `c` applied. Its own wrapper, so the
    /// composition in flight keeps whatever the user does next. The word is
    /// rebuilt from its *untoned* base — rebuilt from the toned screen the
    /// re-encoder would spell the old mark into the raw keys, and the key
    /// would then append a letter instead of moving the mark. The same key
    /// over its own tone takes the mark off, as it does inside a word. The
    /// presets the re-encoder does not cover (MsLayout, VniFrench) keep
    /// plain typing.
    fn retoned_word(&self, word: &str, c: char) -> Option<String> {
        // The remove-mark key takes the mark off the word as it stands. The
        // untoned base below has no mark for it to remove, so the probe would
        // type the letter instead (`chao` + `z` -> `chaoz`).
        if crate::bamboo_wrapper::remove_mark_keys(self.wrapper.method())
            .contains(&c.to_ascii_lowercase())
        {
            if !crate::bamboo_wrapper::has_tone_marker(word) {
                return None;
            }
            return Some(crate::bamboo_wrapper::without_tone(word));
        }
        let base = crate::bamboo_wrapper::without_tone(word);
        let mut probe = BambooWrapper::new(self.wrapper.method(), self.base_config.bamboo_config());
        if !probe.retrack_from_screen(&base) {
            return None;
        }
        probe.process_char(c);
        let toned = probe.output().to_string();
        if toned == word {
            return Some(base);
        }
        if toned.is_empty() || toned == word || !probe.is_valid() {
            return None;
        }
        Some(toned)
    }

    /// The experimental retone: `Some(actions)` when `c` repairs the committed
    /// word at the caret, `None` to let the key type as usual.
    pub(super) fn retone_at_caret(&mut self, c: char, mode: Mode) -> Option<Vec<Action>> {
        // One key may start a retone; a second tone key keeps the chain alive
        // (below), any other key ends it.
        let armed_at = self.retone_armed_at.take();
        let armed_cursor = self.retone_armed_cursor.take();
        let click = std::mem::take(&mut self.retone_armed_click);
        armed_at?;
        if !click && self.surrounding.is_none() {
            // A terminal emulator sends no `SetSurroundingText` at all — its
            // capability word omits the bit (measured: `ctx caps=0b1001` in
            // Alacritty) — so an arrow move leaves nothing to repair.
            debug_log::log("buf retone skipped why=no_report ok=0");
            return None;
        }
        // An arrow key's report describes the caret it moved to, so the move
        // must be real (a click where the caret already sat is the user about
        // to type something else) and a word we could repair must be there. A
        // click's report is stale, so both checks are skipped for it.
        if !click {
            let cursor = self.surrounding.as_ref()?.1;
            if armed_cursor == Some(cursor) {
                return None;
            }
        }
        // The caret's place decides for the shipped scope: a key typed
        // inside the word is an edit, not a repair. A click's report is
        // stale, so the landing report (`settle_pending_retone`) is the one
        // that can still refuse below.
        if !click
            && self.retone_scope == crate::config::RetoneScope::WordEnd
            && self.caret_is_inside_word()
        {
            debug_log::log("buf retone skipped why=inside_word ok=0");
            return None;
        }
        if !self.wrapper.is_enabled()
            || self.wrapper.has_composition()
            || self.charset != Charset::Unicode
            || self.password_quiet
            || self.suggest_open
            || self.emoji_word
            || self.url_word
        {
            return None;
        }
        let key = c.to_ascii_lowercase();
        // The remove-mark key rides along: taking a mark off a finished word is
        // this feature's job too (`chào` + `z` -> `chao`), and it is the one
        // way left to do it — a tone key over its own mark keeps the mark.
        if !crate::bamboo_wrapper::tone_keys(self.wrapper.method()).contains(&key)
            && !crate::bamboo_wrapper::remove_mark_keys(self.wrapper.method()).contains(&key)
        {
            return None;
        }
        if !click {
            let word = self.word_at_caret()?;
            // A lone ASCII letter is a variable or an initial far more often
            // than a syllable someone wants marked.
            if word.chars().count() == 1 && word.is_ascii() {
                return None;
            }
            // Nothing to rewrite means nothing to forward either: the key types
            // as usual.
            self.retoned_word(&word, key)?;
        }
        debug_log::log(&format!("buf retone mode={mode:?} click={click} pending=1"));
        self.pending_retone = Some(PendingRetone { key });
        // The key goes out as plain text. Only the report behind it proves
        // where the application put it, and the rewrite waits for that proof:
        // deleting from a believed caret removed the wrong characters, twice in
        // one session (measured live).
        Some(vec![Action::Forward])
    }

    /// Compare the report that just arrived with the landing a pending retone
    /// predicted, and rewrite the word *where the key really landed*.
    ///
    /// The prediction cannot be the caret index: a click's report carries the
    /// caret from before the click (measured live — the report said 12 while
    /// the key landed at 8), so the word and the offset both have to come from
    /// the report that shows the key. What is required is the proof that the
    /// key is there and nowhere else: the new text is the old one with exactly
    /// this key inserted once, and the caret sits right behind it.
    pub(super) fn settle_pending_retone(&mut self) -> Vec<Action> {
        let Some(pending) = self.pending_retone.take() else {
            return Vec::new();
        };
        let Some((text, cursor)) = self.surrounding.clone() else {
            return Vec::new();
        };
        let chars: Vec<char> = text.chars().collect();
        // The application's own report has to hold the key right before the
        // caret: that is where it put it, and nothing before the key can be
        // compared (its report window changes between reports). Caps Lock
        // uppercases the key on its way to the application, so the match is
        // read case-insensitively — a whole-caps word is retone's main case.
        let at = cursor as usize;
        if at == 0
            || chars
                .get(at - 1)
                .is_none_or(|c| c.to_ascii_lowercase() != pending.key)
        {
            // A canvas editor reports its hidden textarea instead of the
            // document (Google Docs sends "_" or the whole document as a
            // selection), so this is the line that names the reason.
            debug_log::log(&format!(
                "buf retone skipped why=no_key_at_caret ok=0 key={}",
                pending.key
            ));
            return Vec::new();
        }
        let at = at - 1;
        // The letter as the application typed it: the kept letter must come
        // back the way the user's keyboard sent it (`CHÀOF`, not `CHÀOf`).
        let typed = chars[at];
        // The word the key landed in, key included: inside a word the letters
        // after the caret belong to it as well.
        let (start, end) = run_bounds(&chars, at);
        // The rewrite replaces the word plus the key, whatever character the
        // key is. VNI spells its tone keys with digits and VIQR with
        // punctuation — neither is alphabetic, so the run stopped short of
        // the key: the delete left the digit on screen and the mismatched
        // offset built a DeleteSurrounding outside every clamp, the shape
        // mutter aborts on (the owner's GNOME session died on it).
        let end = end.max(at + 1);
        // Letters after the key mean it landed inside the word: the "word
        // end only" scope leaves the text exactly as the user sees it
        // (their letter stays where the application put it) instead of
        // rewriting the whole word.
        if self.retone_scope == crate::config::RetoneScope::WordEnd && end > at + 1 {
            debug_log::log("buf retone skipped why=inside_word ok=0");
            return Vec::new();
        }
        let handled = end - start;
        let word: String = chars[start..start + handled]
            .iter()
            .enumerate()
            .filter(|(offset, _)| start + offset != at)
            .map(|(_, c)| *c)
            .collect();
        // A lone ASCII letter is a variable or an initial far more often than
        // a syllable someone wants marked.
        if word.is_empty() || (word.chars().count() == 1 && word.is_ascii()) {
            return Vec::new();
        }
        let Some(toned) = self.retoned_word(&word, pending.key) else {
            return Vec::new();
        };
        // Only the mark may change: a key that would rewrite letters is not
        // this feature's business.
        if crate::bamboo_wrapper::without_tone(&toned) != crate::bamboo_wrapper::without_tone(&word)
        {
            return Vec::new();
        }
        // The in-word rule, kept identical here: a tone key over the mark the
        // word already has drops the mark and keeps the letter the
        // application typed (`chào` + `f` -> `chaof`, the `buf mark=undone`
        // shape), so the caret sits where the user put the key. Both caret
        // choices share it — "Sửa, về cuối" only walks the caret afterwards.
        // The remove-mark key is the one exception: it drops the mark without
        // leaving its letter.
        let remover = crate::bamboo_wrapper::remove_mark_keys(self.wrapper.method())
            .contains(&pending.key.to_ascii_lowercase());
        let mut landed = toned.clone();
        if toned == crate::bamboo_wrapper::without_tone(&word) && !remover {
            let mut chars: Vec<char> = toned.chars().collect();
            chars.insert(at - start, typed);
            landed = chars.into_iter().collect();
            debug_log::log("buf retone keep=letter why=same_mark");
        }
        let n = handled as u32;
        debug_log::log(&format!("buf retone len={n} mode=confirmed"));
        self.tail = landed.clone();
        if let Some(last) = landed.chars().last() {
            self.note_char(last);
        }
        self.last_committed_word = Some(landed.clone());
        // Another tone key fixes the mark again, as it does inside a word: the
        // report behind this rewrite is its evidence, so no cursor to compare.
        self.retone_armed_at = Some(Instant::now());
        self.retone_armed_cursor = None;
        let mode = self.key_mode();
        let caret = at as i32 + 1;
        let offset = start as i32 - caret;
        // The key inside the word leaves letters behind the caret, so the
        // delete starts before it: only the protocol delete can reach those,
        // and only a client that takes it (never one proven to drop it) should
        // see it. The key transports press Backspace at the caret, which this
        // feature leaves alone rather than eat the wrong characters.
        let delete = if offset == -(n as i32) {
            self.delete_action(mode, n, landed.chars().count())
        } else if self.protocol_delete_ok() && !self.drops_deletes() {
            Action::DeleteSurrounding {
                offset,
                n: handled as u32,
            }
        } else {
            debug_log::log("buf retone skipped why=no_reaching_delete");
            return Vec::new();
        };
        let mut actions = vec![delete, Action::Commit(encode(self.charset, &landed))];
        // The word is rewritten as one commit, which leaves the caret right
        // after it — the word's end, where a repair starts and where the user
        // keeps typing. "Sửa, về cuối" walks the rest of the line with Right
        // presses, the only transport that can move a caret; a line end the
        // report window hides (or a soft wrap) still stops there.
        if self.retone == crate::config::RetoneMode::MarkLineEnd {
            // The rewritten run occupies [start, end) on screen; the caret
            // sits right behind it, so the line's tail is what follows it.
            let rest = chars
                .get(end..)
                .unwrap_or_default()
                .iter()
                .take_while(|c| **c != '\n')
                .count();
            if rest > 0 {
                debug_log::log(&format!("buf retone caret=line_end n={rest}"));
                actions.push(Action::ForwardRight(rest as u32));
            }
        }
        actions
    }
}

/// Bounds of the run of letters around `index` in `chars`: the whole word when
/// the index sits inside it, or the word that ends right at it.
fn run_bounds(chars: &[char], index: usize) -> (usize, usize) {
    let mut start = index.min(chars.len());
    while start > 0 && chars[start - 1].is_alphabetic() {
        start -= 1;
    }
    let mut end = index.min(chars.len());
    while end < chars.len() && chars[end].is_alphabetic() {
        end += 1;
    }
    (start, end)
}

// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Surrounding-text bookkeeping: ingest client reports, then verify and
//! repair the believed `tail` against them.

use super::*;

impl Engine {
    /// Record the client's `SetSurroundingText(text, cursor, anchor)` report.
    /// Returns actions when the report resolves a deferred client `Reset`
    /// (the click-mid-preedit detection, see `on_client_reset`).
    pub fn set_surrounding(&mut self, text: String, cursor: u32) -> Vec<Action> {
        self.set_surrounding_with_anchor(text, cursor, cursor)
    }

    /// Same, with the selection anchor from the protocol report. A report
    /// with `anchor != cursor` describes a selection, not the word we
    /// committed: comparing it against `tail` and repairing would delete the
    /// selected text, so the report is dropped and the next caret-only one
    /// re-syncs.
    pub fn set_surrounding_with_anchor(
        &mut self,
        text: String,
        cursor: u32,
        anchor: u32,
    ) -> Vec<Action> {
        // Only a selection report describes a completion; a caret with text
        // after it is ordinary mid-line editing.
        self.completion_selection = false;
        if anchor != cursor {
            // Experimental: a browser's inline completion arrives as a
            // selection that starts exactly at the caret we left behind
            // (`anchor=1 cursor=11` for a typed `o` behind `opencode.ai`).
            // The report still describes something other than the word we
            // committed, so it stays ignored, but it arms the raw
            // passthrough: the next rewrite delete would land on that
            // selection instead of our characters.
            // Chrome has reported the same selection both ways round: caret in
            // `anchor` with the completion's end in `cursor` (`anchor=1
            // cursor=11`), and today the other way (`anchor=15 cursor=1`).
            // Reading only the anchor left the fix dead in the omnibox, which
            // stacked `dđ` again (log 09/12 07:52, `anchor=selection ...`).
            // ArecaIME's rule for the same report: the selection starts exactly
            // where our own text ends and runs to the end of the line. A
            // selection anywhere else is the user's, and acting on it would
            // delete their text.
            let tail_len = self.tail.chars().count();
            let caret = usize::try_from(cursor).unwrap_or(usize::MAX);
            let anchored = usize::try_from(anchor).unwrap_or(usize::MAX);
            let start = caret.min(anchored);
            let end = caret.max(anchored);
            let line_end = text.chars().take_while(|c| *c != '\n').count();
            // Our own word may follow text already on the line, so the
            // selection starts at the end of the tail, not at offset zero.
            let tail_before_start = start
                .checked_sub(tail_len)
                .is_some_and(|from| text.chars().skip(from).take(tail_len).eq(self.tail.chars()));
            if self.dodge_inline_autocomplete
                && !self.tail.is_empty()
                && tail_before_start
                && end == line_end
                && end > start
            {
                self.suggestions = true;
                // This report *is* the proof that a delete reaches our own
                // characters: the selection starts where our word ends, so
                // the text before that caret is ours. Without it a browser is
                // "key only" (`key_delete_only`), the protocol delete is
                // refused, and the delete rides a forwarded Backspace over the
                // completion instead — `đóc` came out as `dđóc`.
                self.report_tracks_tail = true;
                self.completion_selection = true;
                // Caret-aligned and truthful about everything before the
                // caret: the clamp and the delete-proof rule both read it,
                // and the protocol delete needs a report to be allowed. Our
                // own word ends at `tail_len`, whichever field carried it.
                debug_log::log("st anchor=caret why=inline_completion del=protocol");
                self.surrounding = Some((text, tail_len as u32));
                return Vec::new();
            }
            debug_log::log(&format!(
                "st anchor=selection anchor={anchor} cur={cursor} dropped=1"
            ));
            self.surrounding = None;
            self.pending_retone = None;
            return Vec::new();
        }
        let cursor = cursor as usize;
        let len = text.chars().count();
        // Cursor and length only — never the text. Per-report site: gate the
        // format so clients that report on every keystroke do not allocate
        // while the log is off.
        if debug_log::enabled() {
            debug_log::log(&format!(
                "st cur={cursor} len={len} comp={}",
                self.wrapper.has_composition()
            ));
        }
        // Settle the rewrite-delete delivery proof: a report whose prefix is
        // exactly the swallowed shape (delete missing, insert landed) proves
        // this client drops rewrite deletes. Without real-key injection
        // there is then no working delete transport, and the mode walk
        // serves the following words through the forwarded-Backspace
        // transport. A stale report shows neither delete nor insert, so it
        // never matches the swallowed shape.
        if let Some(proof) = &self.awaiting_delete_proof {
            let healthy = proof.healthy;
            let swallowed = proof.swallowed;
            let base = proof.base.clone();
            let insert_len = proof.insert_len;
            let shape = cursor.min(len);
            let prefix_end = text
                .char_indices()
                .nth(cursor)
                .map_or(text.len(), |(byte, _)| byte);
            let prefix_text = &text[..prefix_end];
            // The swallowed shape still holds the whole old word, so the
            // text before the inserted tail ends with the base; a report
            // whose window changed size can hit the cursor count by accident
            // (a line-only report then a whole-document one) without that.
            let head_chars = prefix_text.chars().count().saturating_sub(insert_len);
            let head_end = prefix_text
                .char_indices()
                .nth(head_chars)
                .map_or(prefix_text.len(), |(byte, _)| byte);
            let swallowed_now = swallowed != healthy
                && shape == swallowed
                && prefix_text[..head_end].ends_with(base.as_str());
            let shows_tail = !self.tail.is_empty() && prefix_text.ends_with(self.tail.as_str());
            if swallowed_now {
                self.delete_proof_seen += 1;
                if self.delete_proof_seen >= 2 {
                    self.awaiting_delete_proof = None;
                    self.delete_proof_seen = 0;
                    self.delete_dropped = true;
                    self.note_delete_verdict(true);
                    debug_log::log("del mode=swallowed why=report_proof n=2");
                } else {
                    // Keep the proof armed: the next report either repeats
                    // this shape (a client that really drops it) or carries
                    // the deleted text (a client that was one frame late).
                    debug_log::log("del mode=proof pending n=1");
                }
            } else if shape == healthy || shows_tail {
                self.awaiting_delete_proof = None;
                self.delete_proof_seen = 0;
                debug_log::log("del mode=proof kept=delete_landed");
            }
        }
        // Does this report describe the word we committed, or the shorter one
        // we typed on the way to it? A browser reports its own search box
        // while another widget (Chrome's tab search, Docs' canvas) holds the
        // text, and no protocol delete reaches that widget — see
        // `key_delete_only`. Only a report with a word to compare moves the
        // verdict: an empty one says nothing either way.
        if !self.tail.is_empty() {
            let prefix_end = text
                .char_indices()
                .nth(cursor)
                .map_or(text.len(), |(byte, _)| byte);
            let actual = &text[..prefix_end];
            self.report_tracks_tail =
                actual.ends_with(self.tail.as_str()) || self.tail.starts_with(actual);
        }
        // The previous report (only the inline-suggestion check below still
        // needs it); the incoming text is cloned once for the store.
        let pre_click = self.surrounding.replace((text.clone(), cursor as u32));
        let mut actions = Vec::new();
        // Evidence for the parked per-key batch: a report newer than it that
        // still holds its base (`in_flight_landed`) proves the deletes never
        // applied there; any report at all is recorded either way. A report
        // ending with the prefix the deletes leave behind proves the opposite:
        // the deletes landed, so the commit no longer waits for the grace.
        if self.per_key_park.is_some() {
            let prefix_end = text
                .char_indices()
                .nth(cursor)
                .map_or(text.len(), |(byte, _)| byte);
            let actual = &text[..prefix_end];
            self.park_reported = true;
            self.park_lost = actual.ends_with(self.in_flight_landed.as_str());
            if self.flow_report_wait {
                if let Some(expected) = self.park_after_delete.clone() {
                    if !self.park_lost && actual.ends_with(&expected) {
                        self.park_applied = true;
                        if let Some(action) = self.take_due_per_key_commit() {
                            debug_log::log("buf flush=per_key why=report");
                            actions.push(action);
                        }
                    }
                }
            }
        }
        // The experimental retone rides this report: the pending key's landing
        // is settled against it before anything else runs.
        let settled = if self.retone.is_on() {
            self.settle_pending_retone()
        } else {
            Vec::new()
        };
        actions.extend(settled);
        // Inline autocomplete: the app appends suggestion text after the
        // caret without the caret moving past it. Only the transition from
        // "caret at the end" counts — text after the caret is normal when
        // editing mid-line from the first report on.
        if !self.suggestions && self.wrapper.has_composition() {
            if let Some((old_text, old_cursor)) = &pre_click {
                if *old_cursor as usize >= old_text.chars().count()
                    && cursor < len
                    && text.starts_with(old_text.as_str())
                {
                    self.suggestions = true;
                    debug_log::log("st anchor=after_caret why=preedit");
                }
            }
        }
        actions
    }

    /// Compare what the client reports before the cursor with what we believe
    /// we committed (`tail`) and repair the difference.
    ///
    /// Works on string slices, never collecting the report: the report can be
    /// a whole paragraph and this runs on every keystroke. Only the short
    /// `tail` walks its own characters; every offset in the report is derived
    /// from the caret's byte position or stepped from the end.
    pub(super) fn verify_surrounding(&mut self, mode: Mode) -> Vec<Action> {
        if self.tail.is_empty() {
            return Vec::new();
        }
        let Some((text, cursor)) = &self.surrounding else {
            return Vec::new();
        };
        // Byte offset of the caret inside the report — past the end when the
        // cursor overshoots, the same clamp a `take(cursor)` collect had.
        let prefix_end = text
            .char_indices()
            .nth(*cursor as usize)
            .map_or(text.len(), |(byte, _)| byte);
        let actual: &str = &text[..prefix_end];
        let tail: &str = &self.tail;
        // Diagnostic for the head-loss class: the report holds less text than
        // the composition. Every candidate passes here, so a report that shows
        // up without a matching `st fix=head_lost` names the test that dropped
        // it (mode, or the suffix shape). Cheap and text-free by design.
        if debug_log::enabled() && actual.chars().count() < tail.chars().count() {
            debug_log::log(&format!(
                "st probe=short tail_len={} actual_len={} mode={mode:?} suffix={}",
                tail.chars().count(),
                actual.chars().count(),
                tail.ends_with(actual)
            ));
        }
        if actual.ends_with(tail) {
            self.repair_delete = None;
            return Vec::new();
        }
        // The client lost the head of the word: an inline completion dropped
        // together with the characters a protocol delete asked for, so the
        // screen now holds a suffix of what we believe we wrote (Chrome's
        // omnibox does this, and every commit-as-you-type mode then kept
        // rewriting a head that was gone — the leading letter stayed lost for
        // the whole word). Nothing is deleted here: the application's text is
        // adopted, which is safe in any mode. Preedit is left alone — it owns
        // its composition and a report there is not evidence about it.
        if mode != Mode::Preedit
            && !actual.is_empty()
            && actual.chars().count() < tail.chars().count()
            && tail.ends_with(actual)
        {
            debug_log::log(&format!(
                "st fix=head_lost tail_len={} kept={}",
                tail.chars().count(),
                actual.chars().count()
            ));
            // Owned copy: the report borrow must end before the state moves.
            let prefix = actual.to_string();
            self.sync_from_surrounding(&prefix);
            return Vec::new();
        }
        // Only Surrounding verifies the delete-shaped drifts: preedit still
        // owns the composition and the forward transports keep their own
        // bookkeeping, so a repair delete there would eat real text.
        if mode != Mode::Surrounding {
            return Vec::new();
        }
        if !self.deletes_allowed() {
            return Vec::new();
        }
        // A report that does not even contain the believed word is stale (it
        // predates our last commit — fast typing) or reflects an app-side
        // deletion we cannot safely undo; either way, do nothing rather than
        // tear the composition down (this used to eat characters).
        let contains = actual.contains(tail);
        // The caret is the insertion point, so the believed word must end at
        // or right before it. Chrome's find bar reports a page fragment that
        // merely contains the typed word, with the caret far past it;
        // adopting that text deleted the real input ("em tun" → "g").
        let gap = contains.then(|| suffix_gap(actual, tail)).flatten();
        if gap.is_some_and(|gap| gap > 2) {
            debug_log::log(&format!(
                "st verify=ignore why=unanchored tail_len={} gap={}",
                tail.chars().count(),
                gap.unwrap_or(0)
            ));
            debug_log::log_text(&format!(
                "st verify=ignore tail={:?} actual={:?}",
                brief(tail),
                brief(actual)
            ));
            return Vec::new();
        }
        let k = common_suffix_len(tail, actual);
        let a2 = &actual[..byte_before_suffix(actual, k)];
        let t2 = &tail[..byte_before_suffix(tail, k)];
        let a2_starts_t2 = a2.starts_with(t2);
        // `a2 longer than t2`: once a2 starts with t2 the counts differ
        // exactly when a char exists past t2's length — bounded by the tail,
        // never a full walk of the report.
        let extra_in_middle =
            a2_starts_t2 && a2.chars().take(t2.chars().count() + 1).count() > t2.chars().count();
        if !extra_in_middle && !contains {
            debug_log::log(&format!(
                "st verify=ignore why=stale tail_len={} actual_bytes={}",
                tail.chars().count(),
                actual.len()
            ));
            debug_log::log_text(&format!(
                "st verify=ignore why=stale tail={:?} actual={:?}",
                brief(tail),
                brief(actual)
            ));
            return Vec::new();
        }
        if extra_in_middle {
            // The client holds extra characters right before the common
            // suffix — a `DeleteSurroundingText` it swallowed earlier.
            let extra = a2.chars().count() - t2.chars().count();
            debug_log::log(&format!("st verify=drift suffix={k} extra={extra}"));
            debug_log::log_text(&format!(
                "st verify=drift tail={:?} actual={:?}",
                brief(tail),
                brief(actual)
            ));
            if self.repair_delete_forbidden() {
                // Mutter-relayed contexts: a repair delete here segfaults the
                // compositor. Accept the drift (the next healthy report or a
                // rebuild clears it) instead of risking the session.
                self.repair_delete = None;
                return Vec::new();
            }
            // Copied before any `&mut self`: `actual` borrows the stored
            // report, and the borrow must end before the engine state moves.
            let commit = actual[a2.len()..].to_string();
            let extra = extra as u32;
            let offset = -((k as i32) + extra as i32);
            if self.repair_delete.is_some() || self.drops_deletes() {
                // A repair was already attempted since the last verified
                // state and the text is still off: the client drops the
                // protocol delete (the drift shape may differ each time).
                // Press real Backspace keys instead — (k + extra) presses
                // remove the extra characters and the common suffix, then the
                // suffix is re-typed.
                self.delete_dropped = true;
                self.repair_delete = None;
                return vec![Action::RewriteByBackspace {
                    backspaces: k as u32 + extra,
                    commit,
                }];
            }
            self.repair_delete = Some((offset, extra));
            return vec![Action::DeleteSurrounding { offset, n: extra }];
        }
        // Some other desync (the user edited the text, another IME wrote to
        // it...). Never delete blindly: rebuild the composition from what the
        // application actually holds.
        debug_log::log(&format!(
            "st sync=surrounding prefix_len={}",
            actual.chars().count()
        ));
        debug_log::log_text(&format!("st sync=surrounding actual={:?}", brief(actual)));
        // Owned copy for the same borrow reason as above; the sync path is
        // the rare app-edited-the-text case, not the per-keystroke path.
        let prefix = actual.to_string();
        self.sync_from_surrounding(&prefix);
        Vec::new()
    }

    /// Align the engine with the application's text after an unrecoverable
    /// desync (the app rewrote its own text, a suggestion replaced the word,
    /// the user edited by hand...). The wrapper is rebuilt from the real text
    /// so tone keys keep working on the word that is actually there; the
    /// wrapper's own `last_output` tracking keeps the next delta correct
    /// despite the rebuild.
    fn sync_from_surrounding(&mut self, actual_prefix: &str) {
        let text = actual_prefix.to_string();
        self.repair_delete = None;
        if self.charset == Charset::Unicode {
            self.wrapper.rebuild(&text);
            self.tail = self.wrapper.output().to_string();
        } else {
            // Encoded text cannot be rebuilt faithfully; just adopt it.
            self.wrapper.reset();
            self.tail = text
                .rsplit(|c: char| crate::bamboo_wrapper::is_word_terminator(c))
                .next()
                .unwrap_or("")
                .to_string();
        }
    }
}

/// Chars from the end of the last `tail` occurrence to the end of `actual`,
/// or `None` when `actual` does not contain `tail`.
fn suffix_gap(actual: &str, tail: &str) -> Option<usize> {
    let pos = actual.rfind(tail)?;
    Some(actual[pos + tail.len()..].chars().count())
}

/// Length of the common character suffix of `tail` and `actual`.
fn common_suffix_len(tail: &str, actual: &str) -> usize {
    tail.chars()
        .rev()
        .zip(actual.chars().rev())
        .take_while(|(a, b)| a == b)
        .count()
}

/// Byte offset of the boundary before the last `k` characters of `s`
/// (the whole string when `k` is 0) — steps from the end, O(k).
fn byte_before_suffix(s: &str, k: usize) -> usize {
    if k == 0 {
        return s.len();
    }
    s.char_indices()
        .rev()
        .nth(k - 1)
        .map_or(0, |(byte, _)| byte)
}

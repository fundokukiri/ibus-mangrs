---
name: mangrs-debug-log
description: Writing and reading the MăngRS debug log — the fixed line format, the nine closed tags, ok=0, rep= collapse, the three tiers (decision, typed text, key events), adding a log line safely, and the grep table for answering a typing bug. Use when adding debug_log calls, reading ~/.cache/ibus-mangrs/debug.log to diagnose typing, delete or mode behaviour, or deciding which tier a line belongs in.
---

# MăngRS debug log

The log is how every typing bug is diagnosed, so its shape is a contract, not a convenience.

## Format

Every line is `<epoch_ms> <tag> <key>=<value> …`:

- `<epoch_ms>` — milliseconds since the epoch, cross-referenceable with `journalctl`.
- `<tag>` — one of the closed set `debug_log::TAGS` (nine: `cfg`, `ctx`, `key`, `st`, `ins`,
  `del`, `buf`, `ext`, `adapt`). It is the first word after the timestamp.
- `key=value` pairs follow. `ok=0` marks a failure.
- Identical consecutive lines collapse into one line followed by a summary carrying `rep=<n>`.
  A flip between two states is two lines, because the state really changed.

A unit test walks `src/` and fails when a log call's literal does not open with a tag, so a new
line cannot invent a spelling.

## Three tiers

- **Decision tier** (`debug_log`): engine decisions only — cursors, sizes, delete counts. Never
  the typed text, so it can be attached to a bug report as-is.
- **Typed-text tier** (`debug_log_text`, effective only while the decision tier is on): adds the
  surrounding-text content and the verify tail/actual diffs. Must not be attached to an issue.
- **Key-event tier** (`debug_log_keys`, also only while the decision tier is on): one line per
  key event (keyval/state). Off by default, because it fills the file with per-keystroke spam —
  turn it on only when debugging the input path itself (keymaps, modifiers, hotkey routing).

Deferred-commit lines record lengths only. Never log typed text or keystrokes outside the
typed-text tier.

## Reading it

| Question | Grep |
| --- | --- |
| What did the delete path do? | `grep ' del '` |
| Which transport was chosen, and why | `grep 'ctx backend='` |
| Did a report arrive with the wrong state | `grep ' st '` |
| Why was a commit deferred or parked | `grep ' buf commit='` |
| Which hotkey action fired | `grep 'ctx hotkey='` |
| Every failure, whatever its family | `grep ' ok=0'` |
| What the client claimed about surrounding text | `grep 'ctx caps='` |
| Does this client drop rewrite deletes | `grep 'mode=swallowed'` |
| Did the adaptive wait move, and why | `grep ' adapt '` |

## Rules

- The file is strictly append-only. The debug page follows it by offset, so nothing may be
  rewritten behind the reader.
- A repeated line is not rewritten; it becomes `rep=`. Do not add a counter yourself.
- The tag set is closed. A new family means a new tag in `debug_log::TAGS` and a line in this
  table, in the same change.
- `debug_log_paused` stops the writer and leaves the file as it is; the page's _Tạm dừng_
  switch. It is not a way to clear the log.

## Verify

- `cargo test --lib debug_log` — the tag-enforcing test fails on a literal without a tag.
- After a fix, read the reproduction back with the greps above rather than re-reading the file.

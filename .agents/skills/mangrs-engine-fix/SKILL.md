---
name: mangrs-engine-fix
description: Hard invariants for MăngRS engine code — the delete transport, protocol boundary, panic ban, prediction-model opening, builtin-row cache, and config migration. Use before editing anything under src/engine or src/server, changing delete/key handling, touching the prediction model or suggest row cache, or renaming config keys or files.
---

# MăngRS engine fixes

Read `docs/internal/ARCHITECTURE.md` before touching engine code. It carries protocol facts, engine invariants,
bamboo-core quirks, and the delete-transport rules. The rules below are the ones earned by real
crashes and by measured freezes — treat them as hard rules.

## Latency

Latency matters. No heavy allocation, blocking I/O, or expensive work in the key path.

## Protocol boundary

Keep IBus out of the typing logic. The `engine` module stays protocol-free and unit-testable; only
the `server` module touches D-Bus. Prefer behavior signals (capabilities, ST reports) over
program-name matching; when a name match is unavoidable, comment what behavior it stands for.

## No panics

Never panic in the engine — a crash breaks typing desktop-wide. No `unwrap()` / `expect()` in
engine or IBus event paths; tests and provably unreachable branches only, with a comment.
`unsafe` only for FFI/uinput, with documented invariants.

## Delete transport

The delete-transport safety rules in `docs/internal/ARCHITECTURE.md` are hard rules, each earned by a real crash.
Violating them logs users out. Read that section before changing any delete/key path.

## Prediction model

The prediction model parses once per file version. `apply_config` opens it through
`predict::locate_shared()` (cache keyed by path/mtime/len, engine holds `Arc<PredictModel>`), never
a bare `predict::open()`.

A per-apply open rescans and resorts the whole vocabulary, ~1.1 s of CPU per engine construction on
the model (100 MB, shipped as 14 parts), which alone made full test runs ~28 minutes of 16-core
pegging on the model-carrying host (commit 872d6ce).

## Builtin-row cache

The row builder `builtin_rows_with` walks every model row, so call it only through
`suggest::cached_builtin_rows`, which keeps the rows per model identity. The engine reuses that
table until the model or `dictionary.txt` moves.

## Config migration

Renaming config keys or files requires a migration step (`Config::migrate_old_config`). Config
hot-reloads from `~/.config/ibus-mangrs/config.toml` within ~1s; restart IBus only after
reinstalling the binary or component XML.

## Identity must stay in sync

Crate `ibus_mangrs`, binary `ibus-engine-mangrs`, bus name `org.freedesktop.IBus.mangrs`, engine
name `ibus-mangrs` — all must match `data/system/ibus-mangrs.xml` or the daemon silently never
spawns the engine. Five display modes live in `ModeConfig::ALL`: Preedit (default), Surrounding,
Flow, ForwardBackspace, OFF.

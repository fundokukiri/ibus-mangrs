---
name: mangrs-config-key
description: Checklist for adding, renaming or removing a MăngRS config key — the struct field, serde default, from_key aliases, legacy-dir migration, per-app Tuning override, the GUI row in both content files, and the ARCHITECTURE key list. Use when adding or changing any key in config.toml, renaming a config file or directory, or wiring a new setting into the settings window.
---

# MăngRS config key

`src/config.rs` is the most-churned file in the project, and a key is never only a field: it has
to load, migrate, persist, reach the engine, and appear in the window. Miss one place and the
key either silently never applies or resets the whole config.

## The places a key touches

1. **The struct field.** `pub <key>: <type>` with a doc comment that says what the user sees,
   not what the code does.
2. **A serde default.** Every field is `#[serde(default)]`-backed through `impl Default for
   Config`; a key added without a default makes an old file fail to parse. Enum keys also need a
   `#[serde(rename = "...")]` spelling that matches `from_key`.
3. **`from_key` aliases.** `MethodConfig::from_key`, `ModeConfig::from_key` and the other enums
   accept bamboo-core's spellings and every historical name. An alias is what keeps a
   hand-edited or migrated file loading instead of falling back to defaults.
4. **Legacy migration.** `Config::migrate_old_config` copies a pre-rename `unikey`/`r-unikey`
   directory next to the new one. Renaming a key or a file means adding a migration step here;
   nothing is rewritten behind the user's back.
5. **The experimental gate, if it is one.** A key that ships off goes under
   `experimental_features`: the engine forces the shipped default while the gate is closed, and
   the saved values stay in the file and reapply when it opens.
6. **Per-app override.** If the value can differ per application, add the field to
   `app_tuning::Tuning` as `Option<T>` (`skip_serializing_if = "Option::is_none"`), and have the
   getter read `rule_tuning.<field>.unwrap_or(global)`. Only what the engine reads per key
   belongs here — a row that changes nothing must not exist.
7. **The GUI row.** Add the switch/spin/entry to the owning page under `src/gui/pages/`, and the
   text to **both** `data/contents/gui-content.toml` and `gui-content.en.toml`. The two files
   must keep the same key set (634 keys each today); a key in one and not the other shows a
   fallback in one language.
8. **The ARCHITECTURE key list.** The `## Configuration` paragraph in `docs/internal/ARCHITECTURE.md`
   enumerates every key with its meaning and default. Add the key there too or the next reader
   believes it does not exist.

## Rules

- One key, one meaning. `auto_correct` is the standing example: a separate `auto_restore`
  switched nothing visible, so it was folded into one switch and one key.
- Removed values parse as their replacement (`unicode_channel`'s `clipboard` parses as `commit`);
  a removed *key* must load and be ignored (`visible_modes`), never fail the file.
- No measurements, dates or history in the field comment — those belong in `docs/internal/CHANGELOG.md` or the
  commit body.
- A new key is a behavior change: it comes with a test that fails without it, and the change
  gets tests in the three core display modes when the key reaches the key path.

## Verify

- `cargo test --lib config` — parsing, aliases and defaults.
- `cargo test --features gui --lib gui::text` — the content-parity and one-line-subtitle tests.
- A hand-written TOML with only the new key still loads; a TOML with an unknown key is ignored.

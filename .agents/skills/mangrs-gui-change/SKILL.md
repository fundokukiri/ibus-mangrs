---
name: mangrs-gui-change
description: Working rules for the MăngRS GTK4 settings window — stable sidebar page names, gui-content.toml key parity, Pango markup escaping, the one-line subtitle test, the debounced save funnel, adding a page, and never presenting windows on the owner's desktop. Use when editing src/gui or src/gui/pages, adding a settings page or row, changing any user-visible text, or touching the save/reload path.
---

# MăngRS GUI change

`src/gui` plus `src/gui/pages` is the most-edited area of the tree. The window is its own
subsystem: it only writes `config.toml` and never talks D-Bus to the engine.

## Page names are an API

The 13 sidebar names are stable, because the engine opens pages by name:
`typing`, `tone`, `tune`, `macros`, `emoji`, `data`, `rules`, `panel`, `hotkeys`,
`experimental`, `other`, `debugging`, `about`. The engine passes `--page=<name>`, and
`content.rs` maps old names onto the current ones (`general` → `typing`, `shortcuts` → `hotkeys`,
`dictionary`/`backup` → `data`, `apps` → `rules`, `menupanel` → `panel`); an unknown name falls
back to the first page rather than failing. Renaming a page means adding it to that mapping too.
The engine's single-instance window cannot be passed arguments, so a one-shot request file
(`~/.config/ibus-mangrs/tuning-request`) plus `-gui --tuning-window` is how the per-app dialog
opens.

`pages/` also holds embedded helpers that are not sidebar pages: `nhip` (the typing-rhythm
table, reused by the tune page and the per-app dialog), `debug_tools` (the debug page's side
column), `key_value_editor` (shared by the three tables), `import_dialog`, `app_tuning_dialog`.
A new sidebar page is a file in `pages/`, an entry in the `pages` array in `content.rs`, and a
match arm that builds it — nothing else.

## Text lives in data files, not in code

Every user-visible string is a key in `data/contents/gui-content.toml` (Vietnamese) and
`gui-content.en.toml` (English), read through `t(key, default)`.

- **Both files, same key set.** A key in one and not the other falls back in one language.
- **Markup.** Row titles and subtitles render as plain text, so a bare `&` is safe there. Group
  titles and descriptions are Pango markup with no opt-out: escape `&` as `&amp;`.
- **One line.** `every_row_subtitle_fits_one_line` fails when a subtitle wraps on a narrow
  window. The long form belongs in the row's tooltip (`tips.*`).
- Icon names, the mode/charset/method lists and the menu design defaults are functional data,
  not content: they stay in the code.

## The save funnel

The window writes through a debounced `save_all` (in `src/gui/mod.rs`). Reprint carefully:

- It remembers the last write of macros/dictionary/emoji and skips the lists that did not
  change; rewriting a 20k-word dictionary on every knob step is what made the window sticky.
- It records the mtime it wrote (`self_saved_mtime`) so the live-reload poll skips its own
  save; an external writer still reloads.
- `suppress_save` blocks the funnel while `external_reload` pushes file contents into widgets,
  because programmatic updates fire the same change handlers a user edit does.

A save that the process can die before flushing (the `--tuning-window` dialog) flushes itself on
close: spin `update()`, then `save_all()`.

## Never present windows on the desktop

The GTK scenario tests call `win.present()`, so they run through `scripts/gui-test.sh` on a
throwaway broadway display, never a bare `cargo test --features gui`. The suite enforces it:
`gtk_widget_scenarios` panics unless the display is broadway. Broadway proves the widgets,
never the look — layout, colours and Wayland behaviour still need the owner's eyes.

## Verify

- `./scripts/gui-test.sh` for the whole suite; `--lib gui::tests` for the GTK scenarios.
- `cargo test --features gui --lib gui::text` for the text tests.
- Prove a widget test still catches a broken feature by breaking it in the smallest way,
  watching the named test fail, then restoring from git and confirming `git status` is clean.

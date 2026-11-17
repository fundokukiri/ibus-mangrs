# Changelog

All notable, user-visible changes to ibus-mangrs (MăngRS) are documented here, newest first.
The project versions independently of `bamboo-core`; each release gets a tag `ibus-mangrs-<version>`.
Only the two most recent released versions are kept here, each as a brief summary — older
releases live in the git tags and on the GitHub releases page. Detailed round-by-round
debugging history lives in `DEVLOG.md` (internal).

## [Unreleased]

## [v1.2.5] - 18/11/2026

The display modes collapse to five contracts — Preedit, Surrounding, Flow, Forward Backspace
and OFF — with every removed mode's config keys migrating on load, per-page display-mode
visibility (_Displayed modes_), and settings tooltips that state each mode's contract and
limits. Flow: the accented letters always show per key, a marked word stays editable after a
delete, and one Backspace deletes exactly one character — erasing a mistyped stray in front of
a finished word no longer stripped its tone or ate a letter (`chịu t` + two Backspaces keeps
`chịu`), and a key typed fast after a tone edit no longer erases the word's first letter. The
"No underline" mode becomes "Surrounding text" with drift repair, the Clipboard word-delivery
channel is gone (words always commit through IBus), and the GNOME logout crash is fixed — the
engine no longer opens a mutter RemoteDesktop session there.

## [v1.2.2] - 13/11/2026

Security hardening: the installer stops adding the user to the `input` group (that group can
read every keyboard, so any of your programs could log every keystroke) — `/dev/uinput` goes
to the session user through logind's `uaccess` (rule `70-uinput.rules`) — and the debug log
is created `0600`. Flow/Turbo mark editing ships: "Hoàn dấu sau Backspace" on its own
"Thử nghiệm" switch, carrying "Xóa dấu trước". The URL bypass narrows to real URLs, emoji
shortcodes compose through after `:`, the mode rename finishes with no legacy keys, the
"Thử nghiệm" tab becomes one row per feature, and bamboo-core 0.5.5 keeps repeated tone keys
on the word and restores `f`/`j`/`w` word openings. Fixed: erasing after `:` killed
Vietnamese typing, a digit after a finished word eroded it in Flow/Turbo, and two
"Hoàn dấu"-related character losses.

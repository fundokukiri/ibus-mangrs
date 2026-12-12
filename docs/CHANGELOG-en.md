# Changelog

[Tiếng Việt](../CHANGELOG.md) | **English**

User-visible changes to typing and to the settings window, newest first. The Vietnamese original,
CHANGELOG.md at the repository root, is the source for the What's new tab on mangrs.site and for the
GitHub release body.

One section per release, grouped under Added, Changed, Fixed, with an empty group left out. Released
sections are never edited.

## [Unreleased]

### Fixed

- Pressing Update now a second time installs the package already on disk, verified against the
  release's checksum list, instead of downloading it again; the folder goes once the install ends.
- Narrowing the settings window and widening it again keeps the page you were on instead of
  returning to General.

## [v1.3.8] - 12/12/2026

Backspace in Flow erases one character per press again, every mode shows a restored word as typed,
and English words stop repeating a character.

### Changed

- The update dialog shows download progress, read from the downloader's own meter.
- The settings window no longer waits on system probes while it builds; they load in the background.

### Fixed

- Backspace in Flow erases one character per press; the injected key never reached the document, so
  several presses were needed.
- A restored word shows the keys that were typed in all four modes, not a composed form until the
  next space.
- A restored word keeps every key when typing continues; a mark key no longer shortens it, and Flow
  no longer repeats a character mid-word.
- English words no longer repeat a character in Surrounding and Forward Backspace ("tired" came out
  as "tiired").
- A word no longer loses its first letter in an application that ignores protocol deletes.
- A corrupt prediction model no longer freezes the engine; the file is skipped and typing continues.
- The bug report hides typed text under every log field, not only the two it knew about.
- Pausing mid-word and typing on keeps the word instead of overwriting it ("viet", a pause, "n" gave
  "n" rather than "vietn").
- A mark key repairs a word typed with Caps Lock ("CHÀO" and "s" give "CHÁO", "z" gives "CHAO").
- VNI and VIQR repair a committed word without crashing the session; the delete stays inside the
  word.
- Picking a suggestion with the VIQR charset commits the right word instead of being refused as
  stale.
- A slow application no longer receives inserted text before its own deletes ("chaoào").
- A suggestion keeps the upper and lower case of the word being typed.
- The emoji menu no longer lands in the middle of a word in Flow.
- Flow with a legacy charset commits that charset at the end of a word, not Unicode.
- A model download is checked against its hash and never replaces a good model with a broken one.
- Update now works on a machine with no installer registered for the package; the window installs
  through the package manager under pkexec.
- An update through the system installer no longer reports success before it starts, and Cancel
  stops the download at once.
- Saving settings right after a hotkey change keeps both changes.

## [v1.3.7] - 09/12/2026

The settings window checks for a new version every hour and downloads the package into a temporary
directory that is deleted once the install ends; the debug log is a single file.

## [v1.3.6] - 09/12/2026

Chrome's address bar no longer repeats characters, Backspace on the per-character setting erases
exactly one character ("push" gives "pus"), and the model installs from the window, not by hand.

## [v1.3.5] - 08/12/2026

The prediction model downloads from the settings window and needs no root, the window can check for
and install a new release, and the one-line installer takes a prebuilt package where one exists.

## [v1.3.4] - 07/12/2026

Releases ship .deb and .rpm packages next to the tarball, and the debug page names the engine that
is actually typing.

## [v1.3.3] - 07/12/2026

The prediction model moved to its own repository, so a source download is about 1.6 MB instead of
96 MB. English words show the keys as typed ("life" no longer becomes "lìe"), and Flow, Surrounding
and Forward Backspace stop losing or repeating characters.

## [v1.3.2] - 05/12/2026

A held key streams raw characters instead of composing marks, and Backspace right after a tone key
takes that key back ("ue", not "ú"). Typing no longer degrades to raw keys until an IBus restart.

## [v1.3.1] - 02/12/2026

A tone key repairs the mark of a word already on screen, and every app rule can carry its own copy
of the typing tuning table.

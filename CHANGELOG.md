# Changelog

All notable, user-visible changes to ibus-mangrs (MăngRS) are documented here, newest first.
The project versions independently of `bamboo-core`; each release gets a tag `ibus-mangrs-<version>`.
Only the two most recent released versions are kept here, each as a brief summary — older
releases live in the git tags and on the GitHub releases page. Detailed round-by-round
debugging history lives in `DEVLOG.md` (internal).

## [Unreleased]

### Added

- Show/hide display modes on the General page (_Displayed modes_): a hidden mode leaves the
  mode row, the App Rules pickers, the panel menu and the cycle hotkey, and the engine never
  applies it as a global mode or a rule mode. The shipped set is Preedit, Surrounding, Flow,
  Forward Backspace and OFF; Turbo, Select and Forward Selection start hidden. Existing
  configs keep every mode they already use.

### Changed

- The mode descriptions in the settings tooltips now state what each of the five modes does
  and where it works — which client capability or backend each one needs — and the removed
  modes' names are gone from every row and tooltip. The panel menu maps old saved entries
  onto the five modes instead of dropping them, and the Tuning texts follow the always-on
  Flow behavior. Old settings keep loading. Not yet verified in the live settings window.
- Deleting a marked word in Flow keeps the word editable: Backspace re-tracks the shortened
  word and an undone mark comes back following the "Xóa dấu bằng Backspace" setting, without
  any switch. The two experimental switches ("Sửa dấu sau Backspace", "Hoàn dấu sau
  Backspace") are gone from the Experimental tab; the wait-before-rewrite field stays as its
  own Tuning row. Old config files with the removed keys keep loading (they are ignored).
  Not yet verified in live apps.
- Flow now always shows the accented letters as you type: the word-end-only display and its
  "Hiện dấu từng bước ở Flow" switch are gone from the Tuning tab, and the delay field stays
  as its own row there (default 20 ms, was 60). Old config files with `flow_per_key` keep
  loading (the key is ignored).
- The "Forward Selection" mode is now "Forward Backspace": profiles whose apps mishandle a
  forwarded Backspace move onto the forwarded-Backspace transport (owner-approved). Old
  `forwardselect` config keys, app rules and visible lists keep working and load as Forward
  Backspace.
- The "Smooth (Forward)" mode is now Flow: with an injection backend it types exactly like
  Flow; without one, word rewrites go through forwarded Backspace keys (verified live on
  GNOME 51 on 15/11). Old `smoothforward`/`smooth-forward` config keys, app rules and
  visible lists keep working and load as Flow.
- The Select mode is now Flow: the same raw-forward typing, and the word-end rewrite erases
  the latin tail with Backspace keys instead of Shift+Left + Delete. Old `select` config keys
  and app rules keep working and load as Flow.
- The Turbo mode is now Flow: same per-key marks display, and rewrites defer to app autofill
  where Flow did (Turbo used to rewrite regardless). Old `turbo` config keys and app rules
  keep working and load as Flow.
- The "No underline" mode (NonPreedit) is now "Surrounding text": commit-as-you-type rewrites
  gain drift repair (the engine checks the application's surrounding-text report and heals
  dropped deletes and manual edits). Old `nonpreedit`/`non-preedit` config keys and app rules
  keep working and load as Surrounding.
- The panel menu's default display group now lists Preedit, Surrounding, Flow and OFF.
- The three uinput pacing rows (typing pace, Backspace pace, post-word delay) share one row
  with three columns on the Tuning tab; each field keeps its own tooltip and the row subtitle
  shows the shipped defaults.
- The "Clipboard (Ctrl+V)" word-delivery channel is gone: the Vietnamese word always commits
  through IBus, so typing never reads or replaces the clipboard. Old config files with
  `unicode_channel = "clipboard"` keep loading (they now use the commit channel), and the
  "Kênh gửi chữ" group on the Tuning tab is removed.

### Fixed

- In Flow, erasing a mistyped word in front of a finished one ate one character too many:
  `chịu` + space + `t` + two Backspaces showed `chiu` (the tone stripped) instead of
  `chịu`, `thùng kia` + four Backspaces showed `thung`, and after typing a tone key a second
  time (the screen shows the raw `tungf`) space and two Backspaces lost the last letter
  (`tun` instead of `tung`). The Backspace that erased the stray word also pulled back the
  space, so the next Backspace landed inside the finished word — and a word re-entered from
  the screen could be popped a second time. One Backspace now deletes exactly one character,
  and the finished word comes back unchanged when its space is deleted. Verified in a
  preliminary live test in Flow mode (18/11).
- In Flow, a key typed immediately after the second Backspace of a tone edit could erase the
  word's first letter: `tungf` + space + Backspace + Backspace + a fast `s` showed `úng`
  instead of `túng`. The folded rewrite measured its deletion against a text state the
  pending tone fix had not landed yet; it now derives the rewrite against the screen. Not
  yet verified in live apps.
- The whole GNOME session could log out while typing or switching windows (gnome-shell
  crashed inside libeis; three logouts on 15/11). The engine no longer acquires a mutter
  RemoteDesktop session on GNOME: Uinput stays the injection backend there and the orange
  screen-sharing indicator is gone (verified live on 15/11). The mutter-side crash itself
  is not fixed (upstream), so libei stays available for explicit testing only.
- Switching windows or saving settings no longer rebuilds the active injection backend from
  scratch — a healthy held backend is kept, so no mutter session or kernel device is
  abandoned behind the caller's back.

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

## [v1.2.0] - 11/11/2026

The full VI/EN interface switch: a "Ngôn ngữ" row rebuilds the whole window, the panel menu
and every picker in the chosen language. Every settings change reaches the panel live without
a restart (the restart button stays as a maintenance action), the $TIME/$DATE rows become
preset dropdowns with a live preview, the experimental gate locks its rows while showing
shipped defaults, the online installer gets step-by-step progress and `--demo`, uninstall.sh
is rewritten, and the built-in app rules are removed.

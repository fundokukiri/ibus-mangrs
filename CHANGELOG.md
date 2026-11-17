# Changelog

All notable, user-visible changes to ibus-mangrs (MăngRS) are documented here, newest first.
The project versions independently of `bamboo-core`; each release gets a tag `ibus-mangrs-<version>`.
Detailed round-by-round debugging history lives in `DEVLOG.md` (internal). Compressed on 18/11
by owner request: every release keeps all of its user-visible changes, shortened.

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

### Changed

- The installer no longer adds your user to the `input` group — that group can read every
  keyboard (`/dev/input/event*`), so any of your programs could log every keystroke,
  including on the lock screen. `/dev/uinput` now goes to the user of the active session
  through logind's session ACL (udev rule `70-uinput.rules`), which ends with the session.
  An older install removes you from the group and tells you how to add it back if another
  tool of yours needs raw input access; log out and back in for it to take effect. The
  installer deletes an old `80-uinput.rules` (udev reads every file in the directory).
  Arch users also get a package post-install reminder.
- The debug log (`debug_log = true`) is now created `0600`, and an existing one is tightened
  on the next start: its typed-text tier can contain what you typed.
- Moved to `bamboo-core` 0.5.5: a mark key that cannot extend a finished syllable keeps the
  word and lands that key literally (VNI `hạo` + `6` gives `hạo6`), a repeated Telex tone
  key keeps the word (`việt` + `f` gives `việtf`), and English words starting with `f`, `j`
  and `w` (`fire`, `window`) no longer pick up marks mid-word.
- The experimental "Sửa dấu sau Backspace (Flow/Turbo)" switch also gives a finished word
  back: a stray mark key on the next key (`chào` + `f`) plus Backspace removes the stray key
  and the space, and `chào` is editable again (`s` gives `cháo`). Erasing a word you really
  typed never brings the word before it back.
- "Hoàn dấu sau Backspace (Flow/Turbo)" is a switch of its own on the "Thử nghiệm" tab with
  a delay field (default 150 ms): with it on, a repeated key that undid a mark comes back —
  `chào`, `f` again (raw keys show), Backspace gives `chào` with "Unikey" or "Xóa dấu
  trước", `chao` with "Cả ký tự". The mark returns after you let go of Backspace (rewriting
  while the key was held or still down duplicated the word in testing). Only the key that
  undid the mark restores.
- "Hoàn dấu sau Backspace" also carries "Xóa dấu trước": a Backspace on a finished word
  drops the tone (`tùng` becomes `tung`) instead of eating the last letter (`tùn`).
- The "Không gõ dấu sau URL" feature only engages inside a real URL: typing a scheme
  (`https://`, `http://`, any `word://`) or `www.` keeps the whole address raw up to a
  space/Enter/sentence punctuation — query and fragment included. No punctuation starts a
  bypass any more, so words type Vietnamese right after `: = # ? & % ~ @ . _ /`
  (`mục tiêu:phát triển`, `#Bằng`, `?tùng`). The experimental "Thêm ký tự giữ nguyên dấu"
  row remains the way to keep words raw after custom characters.
- With "Gõ tắt emoji" on, a word typed right after `:` no longer loses its tones: it
  composes like any word, and only the closing `:` decides — the name is looked up by the
  raw keys (a `:name:` macro first, then the emoji table), a match becomes the emoji, a miss
  keeps the text as typed. Erasing the word with Backspace also ends the candidate.
- The "Thử nghiệm" tab: each feature is now ONE row — the switch on the left, the value
  control on the right — with hover tooltips naming the feature, one-line descriptions and
  one aligned column layout. Both locales updated.
- The Flow/Turbo mode values `smooth`/`supersmooth` become `flow`/`turbo` everywhere
  including config.toml, and the settings keys become `flow_per_key`,
  `flow_per_key_delay_ms` and `flow_backspace_retrack`. A config written by an older version
  still loads, but the renamed settings and menu entries fall back to their defaults — after
  upgrading, either delete `~/.config/ibus-mangrs/config.toml` once (your typing dictionary,
  macros and emoji data are separate files and survive) or re-pick the settings.

### Fixed

- Typing `:` and then erasing with Backspace (no space/enter in between) left Vietnamese
  typing broken — every following letter came out raw as in a URL (`x:abc` erased, then
  `vieetj` gave `x:vieetj`). Erasing the whole word now brings Vietnamese typing back right
  away; erasing only part of it keeps the remaining text raw.
- In Flow/Turbo, a digit typed right after a finished word (`việt` + `6`) closed the word,
  and erasing it with Backspace stripped the tone (`viêt`) and then kept eating one letter
  per press (`viê`, ...). The digit ends the word for the Telex presets, so erasing it just
  deletes it: `việt` comes back intact.
- Real-key injection (Flow/Turbo/Select and the Backspace fallback) could stay off for the
  whole session when the engine started before the system granted it `/dev/uinput` — common
  right after login. The engine now retries the open every couple of seconds.
- Flow/Turbo with "Hoàn dấu sau Backspace" on: Backspace right after a space ate the tone of
  the word before it (`chào ` became `chao`), and pressing again kept eating one letter per
  press. Erasing the space now only deletes the space and gives the word back for editing.
- Flow/Turbo with "Hoàn dấu sau Backspace" on: letters typed after a word whose mark was
  undone (`chào`, `f`, then more letters) made the next ordinary Backspace inject deletes,
  so the word lost two or three characters at once. The engine now recognizes an undone mark
  only when the keystroke actually removes that mark; bamboo's own revert of an invalid word
  no longer counts.

## [v1.2.0] - 11/11/2026

The settings window speaks English: a "Ngôn ngữ" row on "Cài đặt khác" switches the whole
interface — settings window, panel menu, per-app rule picker, every combo item list —
between Vietnamese (the install default) and English, rebuilding the window in place on the
page being viewed. Separately, the $TIME/$DATE format rows on "Gõ tắt" become preset
dropdown menus.

### Added

- Online uninstall one-liner (`curl -fsSL .../scripts/uninstall.sh | sh`) with the same
  step-and-check presentation as the installer; `PURGE_CONFIG=1` also removes
  `~/.config/ibus-mangrs`; `--demo` (or `MANGRS_DEMO=1`) previews the whole install or
  removal without touching anything.
- The "Ngôn ngữ" choice (Tiếng Việt / English) in the "Giao diện" group: all interface
  strings live in `data/gui-content.toml` (Vietnamese) and the new `data/gui-content.en.toml`
  (English), both owner-editable; a key-parity test keeps the files complete.
- Experimental rows on the "Thử nghiệm" tab: "Phím điều hướng khi còn từ" (what the first
  arrow key does while a word is still underlined — the shipped swallow, commit-and-forward
  in one reply, or commit plus the key re-emitted after the commit), "Trễ hiện dấu từng
  bước (ms)" (0-500 ms pacing for the Flow/Turbo per-key display), and "Sửa dấu sau
  Backspace (Flow/Turbo)" (erase a character of a finished word and a mark key keeps it
  transforming: `tùn` + `s` -> `tún`).

### Changed

- The online installer prints modern CLI-installer progress: each phase is a step line that
  closes with a check, and the source download renders a real percentage bar. Colors turn
  off automatically when the output is piped.
- "Định dạng giờ ($TIME)" and "Định dạng ngày ($DATE)" on "Gõ tắt" are dropdown menus of
  preset strftime patterns with a live preview of the formatted result; a saved format not
  in the list stays as its own selectable entry instead of being overwritten.
- The panel menu, the per-app rule picker and every combo item list follow the chosen
  language now — they were Vietnamese code labels before. Shipped folder labels and the
  emoji picker's hint line render in the chosen language too; a label you renamed yourself
  is never rewritten, and emoji names are your own table.
- Every settings change reaches the panel menu live: the engine re-reads the config on its
  own run loop (within about a second, no typing needed) and refreshes the menu with
  per-item updates. The "Khởi động lại IBus" button is gone — toggles, JSON import,
  restore-defaults and the language pick all apply without a restart, so XIM apps
  (JetBrains) are never interrupted from the window. A manual one stays at the bottom of
  "Cài đặt khác" for maintenance and brings the `ibus-x11` bridge back with the daemon, so
  unlike a terminal `ibus restart` it does not break XIM apps until the next logout.
- The "Tính năng thử nghiệm" switch moves from "Cài đặt khác" into the head of the "Thử
  nghiệm" tab itself, and the tab moves above "Tinh chỉnh" and never hides. Switching the
  gate off now locks every experimental row and shows the shipped defaults on them — what
  is on screen is what typing does — while config.toml keeps the saved values, which come
  back when the gate reopens.

### Fixed

- Importing a backup or running "Khôi phục mặc định" could overwrite the just-written
  shorthand/dictionary/emoji files with the pre-import values (an unsuppressed save ran
  mid-refresh).
- Switching language kept the closed window alive with a 500 ms poller behind it; rapid
  double-picks could open a duplicate window.
- A hand-edited `language` value in config.toml behaved as Vietnamese at runtime but failed
  the debug-build round-trip assert; it normalizes like the menu design does.

## [v1.1.9]

The engine process gets a shorter name, and the uinput and forward modes get their own
names — **Flow**, **Turbo**, **Forward Backspace**, **Forward Selection** — instead of
borrowing "Smooth"/"Super Smooth" (fcitx5-lotus uses those for its own modes) or the long
internal "ForwardKeyEvent" strings. Display names only — config keys, saved rules and this
upgrade need no migration.
Core: bamboo-core 0.5.4 (crates.io — the git pin rides the same code, now published)

### Changed

- The app-rule list starts empty: fresh installs no longer get the 12 built-in rules —
  every rule on it is one the user added. Rules already saved in an existing `config.toml`
  are untouched.
- The engine process renames to `ibus-engine-mangrs` (was `ibus-engine-ibus-mangrs`): the
  name System Monitor and `pkill`/`pgrep` show, and the installed path. Installing this
  build needs an IBus restart (the component XML changes).
- The focus extension installs through the official GNOME channel (`gnome-extensions
  install`, no manager app required); the first successful install surfaces a "Đăng xuất"
  button on the row (GNOME caches extension modules until a logout).
- The settings dropdowns no longer drift: the selected value of "Chế độ gõ", "Kiểu gõ" and
  "Bảng mã" used to jump back toward the center after every pick.
- New "Thử nghiệm" tab: every gated feature moves onto one sidebar tab; the master switch
  hides and shows the whole tab, states stay saved as before.
- Mode renames everywhere: "Smooth (uinput)" -> **"Flow (uinput)"**, "Super Smooth (uinput)"
  -> **"Turbo (uinput)"**, "ForwardKeyEvent (Backspace)" -> **"Forward Backspace"**,
  "ForwardKeyEvent II (Shift+Left)" -> **"Forward Selection"**. Preedit, Non-preedit,
  Surrounding, Select and OFF keep their names.
- Clearer Vietnamese labels: "Nở gõ tắt cả trên từ hợp lệ" -> "Gõ tắt nở cả trên từ hợp lệ",
  "Né thêm ký tự riêng" -> "Thêm ký tự giữ nguyên dấu", "Cửa sổ xả commit" -> "Xả commit khi
  echo lạc", "Cửa sổ xả sau (ms)" -> "Xả sau (ms)".
- "Hiện dấu từng bước ở Smooth" ("Tinh chỉnh" page) no longer carries the Thử nghiệm
  marking: it moves to the renamed "Cấu hình uinput" group and follows its switch even when
  the gate is off; it is also **on by default** now — Smooth and Super Smooth show the
  composed word per key out of the box (`ee` turns into `ê` as it lands).
- README (English + Vietnamese) refreshed: per-distro dependency install commands, a `wget`
  fallback for the one-line install, and the stale bits corrected.
- The one-line installer: no longer installs `git`; finishes the job on GNOME by putting
  MăngRS first in the input sources automatically; openSUSE (zypper) supported and Fedora
  Silverblue pointed at `rpm-ostree`; the dependency list slims down (`make` gone
  everywhere, Debian needs only `gcc libc6-dev`); build-only packages installed by the run
  are removed again after a successful install (`KEEP_BUILD_DEPS=1` opts out).

### Fixed

- The "Thử nghiệm" tab's first group title renders correctly again — a raw `&` in "Dấu & gõ
  tắt" hit the Pango markup parser and logged a GTK warning on every window open.

## [v1.1.8] - 08/11/2026

### Added

- "Xóa dấu bằng Backspace" ("Dấu & tự động"): how Backspace treats a word that carries a
  tone. "Xóa dấu trước" (default) drops the whole tone in one Backspace (`hạ` -> `ha`);
  "Xóa cả dấu và chữ" deletes the screen's last character (`việt` -> `việ` -> `vi`);
  "Unikey (lùi từng phím)" undoes the last raw key, so a cycled tone walks back through
  every tone it passed (`hạ` `hã` `hả` `hà` `há` `ha`). The Smooth, Super Smooth and Select
  modes keep the raw-key undo whatever the dropdown says.
- Tính năng thử nghiệm ("Cài đặt khác", off by default): one master switch gates every
  experimental feature below; off, their rows are hidden and the engine treats every one as
  off; on, rows and values come back exactly as left.
- The experimental features it gates: "Nở gõ tắt cả trên từ hợp lệ" (a shorthand keyed like
  a real Vietnamese word can expand), "Né thêm ký tự riêng" (extra characters that keep the
  next word raw, on top of the built-in `/ : @ . _ ~ = # & % ?` — for `sudo !!`, `` `code`
  ``), "Viết hoa sau ký tự thêm" (extra sentence-start triggers next to `. ! ?` + Enter),
  "Tùy chỉnh hồi clipboard" (the wait before the clipboard channel restores your clipboard),
  "Cửa sổ xả commit" (the lost-echo wait after injected Backspaces), "Chấp nhận từ khi nghỉ
  gõ" (a preedit word left alone past the pause commits as if a space was typed), and "Hiện
  dấu từng bước ở Smooth" (Smooth/Super Smooth show the composed word progressively, marks
  stay editable mid-word).

### Changed

- The Auto display mode is gone ("Tự động"): a config file or an app rule still set to Auto
  loads as Preedit; the mode list has nine entries and the cycle wraps straight back after
  OFF.
- Smooth / Super Smooth / Select now work in Wayland apps (GNOME Text Editor, Firefox): the
  rewrite lands as one ordered unit — the commit (word and its terminator together) waits
  60 ms past the last injected key, so the word and its space apply strictly after the
  erase. Verified live on GNOME Text Editor.
- "Thông báo nhanh" switch ("Giao diện", on by default) turns every toast in the settings
  window off; error dialogs always show.
- Double-space period is no longer experimental.
- Installing the focus extension asks first (confirmation dialog).

### Fixed

- Uninstall now removes the app icon and the desktop entry left under `/usr`
  (root/sudo-aware, so it also works piped from `curl`).
- Typing `dd` (`đ`) and then another `d` no longer resurrects the raw keys (`ddd`): the
  composition is kept in every display mode; `ddc` still gives `đc`.
- Backspace in the middle of a word no longer duplicates it with the per-key display on:
  `việt` + Backspace came out as `việtêt` on mutter-relayed Wayland. The deletion is now
  done by the user's own Backspace, and the engine reverse-maps its raw keys so the word
  stays editable.
- Typing a VNI-family digit that cannot apply no longer collapses the word: `hạo` + `6`
  came out as `hao123456`. The composed word is kept (`hạo6`) and the key lands literally,
  as unikey does.

## [v1.1.7] - 07/11/2026

### Added

- Two-tier debug log: the plain "Ghi log gỡ lỗi" log records engine decisions only (no
  typed text, safe to attach to a bug report); a "Log cả nội dung đang gõ" switch restores
  the full content for reproducing lost/wrong-character bugs.
- Backups carry the emoji table (format version 2); importing an old version-1 backup
  leaves the emoji table untouched.

### Changed

- Debug-log lines for deferred commits and clipboard pastes record the text length instead
  of the text itself.
- Surrounding mode no longer copies the surrounding text on every keystroke: the per-key
  cost no longer grows with the text before the caret (measured 514 µs -> 119 µs per key
  with a 100,000-character report).
- Per-app rules no longer re-scan on every keystroke: the resolution is cached per focused
  app and refreshed when the config changes.

### Fixed

- Pair-rewrite features could eat the character in front of them after a Backspace
  correction: with "Gạch ngang dài" on, `a-` Backspace `-` turned the whole `a-` into `—`;
  with "2 dấu cách = chấm" on, `a` Space Backspace Space became `. `; deleting a fired
  emoji and retyping the name ate one character. The engine kept the deleted character as
  the "last typed" context; it no longer does.
- A panic while the engine lock was held recovered in the key path but silently stopped the
  main loop's stale-echo flushes for the rest of the session; both paths now recover the
  same way.

## [v1.1.6] - 07/11/2026

Since v0.1.4 the GNOME panel menu is fully editable from the settings window, two new display
modes fix duplicated text on Chrome, Electron apps, GNOME Console and Sublime Text, per-app rules
reach X11/XIM and Wayland-native apps, a second hotkey turns Vietnamese on and off, and the
settings window — now built on libadwaita with a GNOME Settings sidebar — gains a restart banner
and a real app icon. The engine also gains five typing methods, the Auto mode, an app-rule picker
at the caret and emoji shortcodes with a picker window. The one-line installer now works on Arch,
Ubuntu/Debian and Fedora. Core: `bamboo-core 0.5.3` (unchanged).

### Added

- Five typing methods from bamboo-core's presets: **Telex 2**, **Telex W** (`z` removes the
  tone: `asz` -> `a`), **Telex + VNI**, **Telex + VNI + VIQR** and **VNI bàn phím Pháp**.
- New **"Tự động" (Auto)** display mode: the engine picks the safest mode per app by itself;
  per-app rules still override it.
- **App-rule picker at the caret**: a hotkey opens a popup of the display modes for the
  focused app — a pick updates that app's rule in place and commits the word in progress
  first.
- **Emoji shortcodes**: typing `:name:` rewrites to the emoji (opt-in; 1,940 built-in emoji
  with Vietnamese and English keywords; your own pairs in `~/.config/ibus-mangrs/emoji.toml`
  override or extend the table) — and the **emoji picker at the caret**: recent picks first,
  typing is the search (diacritic-insensitive), digits pick, arrows navigate, Enter commits
  the glyph.
- Display modes "ForwardKeyEvent (Backspace)" and "ForwardKeyEvent II (Shift+Left)": the
  typed tail is deleted with forwarded key events, so Chrome, Electron apps, GNOME Console
  and Sublime Text stop showing doubled words. They need no `/dev/uinput` (GNOME Wayland
  works); opt-in per app.
- Per-app rules for apps that never report a name: the pattern `none`, X11/XWayland apps
  named from the active window's WM_CLASS, and Wayland-native apps through the "MăngRS
  Focus" GNOME Shell extension (GNOME 46-51).
- Two X11/XIM switches (off by default): "Xoá đuôi từ ở app X11" (tail delete over IBus
  without real-key injection) and "Preedit cho app XIM" (the underlined mode for JetBrains
  and other Java/XIM apps).
- "Phím tắt bật/tắt tiếng Việt": a second hotkey that flips Vietnamese typing; both hotkeys
  are key recorders now, and modifier-only combinations such as `Control+Shift` are accepted.
- The one-line installer detects the distro (Arch, Debian/Ubuntu, Fedora), installs only the
  missing build packages, refuses too-old GTK with a readable message, and no longer runs
  anything as root.
- Custom shortcuts assignable to 14 functions: mode cycling, the emoji picker, charset and
  method cycling, the eight text switches, and opening the settings window on a chosen page.
- Panel menu editor (the *Menu panel* tab): folders, functions, radio groups, separators,
  reordering, renaming and a reset to the shipped menu; saved in `config.toml` and reaching
  the panel within a second; a missing or broken design keeps the familiar shipped menu.
- Settings window icon plus the desktop entry "MăngRS Cấu hình", the same logo in the
  top-bar input menu, the "Ẩn gạch chân" row, and a configurable panel popup (which quick
  toggles and which modes it lists).
- The settings window rebuilt on libadwaita with a grouped sidebar (one unique icon per
  page, Ctrl+F search): every raw table dims with its switch and releases the caret when
  disabled; the Từ điển / Emoji / Gõ tắt editors become bounded cards with live counts and
  "Mở tệp" buttons; the App rules page gets the flush add card, drag reordering with undo
  and a "Thử luật" verdict row; Cài đặt khác groups the extension/backup rows; the Giới
  thiệu tab gets a consistent dim icon set and proper link rows.

### Changed

- The "Default Typing" display mode is gone: old configs and rules with `defaulttyping`
  load as OFF, and the new Auto mode takes the first slot in the panel, the settings combo
  and the rules dropdown.
- Setting names now match what the engine does: "Từ sai trả phím gốc" (invalid syllables
  revert to raw keys), "Không dấu sau URL" (no marks after URL characters), and the panel's
  settings entry reads "Cấu hình".

### Fixed

- In NonPreedit/Surrounding, backspacing into a macro expansion and retyping the macro
  duplicated the text and could freeze GNOME Shell (hard reset needed): the rewrite no
  longer deletes past the text the app reported.
- A mark key after a hyphen inside an address composed Vietnamese (`https://alo-tungf.com`
  turned into `https://alo-tùng.com`): the URL bypass now spans hyphens.
- ForwardKeyEvent II left the raw word in place and inserted the accented one after it
  (`xin chàoao`): the selected tail is now erased before the commit.
- The settings mode combo showed "Surrounding text" for a `preedit` config, and a save then
  wrote the wrong mode back.
- Row subtitles containing `&` (the "Không dấu sau URL" character list) and the "Sao lưu &
  khôi phục" group title rendered empty.
- The dictionary editor's dim placeholder swallowed the first click while the word list was
  empty.
- The hotkey recorder rejected usable combinations — Shift+~, Ctrl+Shift, F10-F12 — with
  "Phím này không dùng được"; punctuation records as its character now.
- The "Ẩn gạch chân" switch in the settings window never saved; the save trigger was
  missing.

## [0.1.4] — 02/11/2026

In Preedit mode (the default), typing a Vietnamese word and then clicking somewhere else or
switching to another window no longer loses the word: the app now commits it, because the
preedit tells the app to commit it on a reset — the same thing ibus-bamboo does. The extra
"click behavior" and "auto-release time" settings are gone, since they existed only to work
around that loss. Core: `bamboo-core 0.5.3`.

### Changed

- Removed the "Thời gian tự nhả" and "Hành vi khi click" settings; the keys are ignored if
  they remain in `config.toml`.
- While typing in Preedit mode, a macro key now shows its expansion before the word ends
  (`gs` shows `giờ sáng` underlined), so a click commits the expansion, not the raw `gs`.
- A half-typed word whose syllable is still incomplete (`đuo`, `đuoc`) stays composed
  instead of briefly reverting to the raw keys at each keystroke; the revert is kept for
  words that are not Vietnamese at all (`windowf`).

### Fixed

- Preedit mode: typing a Vietnamese word without space or Enter, then clicking elsewhere or
  switching window, made the typed word disappear. The preedit is now sent with
  `IBUS_ENGINE_PREEDIT_COMMIT`, exactly like ibus-bamboo.
- Typing `được` (Telex `dduocwj`) flickered through `dduo` and `dduoc` before the finished
  word appeared. A word that is still a valid Vietnamese prefix no longer reverts to its
  raw keys mid-word.

## [0.1.3] — 01/11/2026

Fixes across every typing mode: a macro word no longer breaks when typing continues after a
pause, auto-capitalize works in the three uinput modes, one bad line in `config.toml` no
longer resets all settings, and the clipboard channel gives your clipboard back even when
the paste fails. Core: `bamboo-core 0.5.3`. Download:
https://github.com/fundokukiri/ibus-mangrs/releases/tag/v0.1.3

### Changed

- The spell-check word list is gone from the settings window and the installers: it never
  changed what you type, so typing is unaffected; `~/.config/ibus-mangrs/vn-words.txt` no
  longer has an effect.

### Fixed

- Typing a macro key, pausing, then typing another key corrupted the word (`gs` + wait +
  `s` left `giờ sá`): the late key now starts a new word instead of rewriting the expansion
  from the raw keys.
- "Tự viết hoa" did nothing in the uinput modes: `xin chao. tieengs` produced `tiếng`
  instead of `Tiếng`.
- One typo in `config.toml` silently reset every setting to its default, and the settings
  window then wrote those defaults over the file. Only the offending line is ignored now,
  and it is reported in `~/.cache/ibus-mangrs/debug.log`.
- The "Không gạch chân" mode could delete text around the caret when the application
  reported surrounding text that did not match; only "Surrounding text" repairs now.
- With `unicode_channel = "clipboard"`, a failed Ctrl+V left your clipboard holding the
  Vietnamese word instead of what you had copied; the original content is restored now.
- With the same setting, the word could appear and then be deleted again when the paste
  fell back to a plain commit; the commit now waits for the injected Backspace keys.
- Losing focus, or changing a setting, in the middle of a macro word committed the raw keys.
- In the "Select" mode, a failed Delete key press left the typed tail selected and the next
  word replaced it; the tail is now deleted with a Backspace in that case.
- With more than one registry file in `~/.config/ibus/bus/`, the engine could connect to a
  daemon that is no longer running; it now uses the newest file.
- Importing a settings backup left the switches at their old values, so the next save wrote
  those back over the imported settings.

## [0.1.1] — 31/10/2026

Three uinput display modes (Smooth, Super Smooth, Select) that press real keys instead of
rewriting over the IBus protocol, plus OFF and Default Typing as selectable modes; a bundled
38 350-word Vietnamese spell-check dictionary; raw-key bypass for URLs/emails/paths and safer
macro expansion; the settings window redesigned with an About page. Core: bamboo-core 0.5.3.
Download: [v0.1.1](https://github.com/fundokukiri/ibus-mangrs/releases/tag/v0.1.1).

### Added

- Bundled Vietnamese word list (38 350 words) for spell checking, installed to
  `/usr/share/ibus-mangrs/vn-words.txt`; a file at `~/.config/ibus-mangrs/vn-words.txt`
  overrides it.
- The install script and the Arch package set up `/dev/uinput` permissions automatically
  (udev rule + `input` group), so backspace-based tone repair works out of the box.
- The three uinput display modes — **Smooth**, **Super Smooth** and **Select** — for
  terminals, games and apps that mishandle protocol deletes. Raw keys are forwarded while
  typing; the latin tail is erased with real Backspaces (or Shift+Left selection) at word
  end and the Vietnamese word is delivered over CommitText or, optionally, the clipboard
  (with automatic restore). Pacing is configurable (defaults 20/5/10 ms).
- **OFF** and **Default Typing** as selectable display modes: OFF keeps macros and
  auto-capitalize while typing raw; Default Typing forwards every key untouched.
- Words typed directly after a URL/email/path character (`/ : @ . _ ~ = # & % ?`) stay raw —
  `example.tieeng` no longer becomes `example.tiêng` while you type web addresses, emails
  and file paths.
- Shorthand keys that form a valid Vietnamese word (e.g. a macro keyed `cam`) no longer
  expand while you are typing that word normally.
- The settings window has an **About page** (logo, author, MIT license, credits), and the
  quick-settings popup is no longer stretched wide by long labels.

## [0.1.0] — 31/10/2026

First public release. MăngRS types Vietnamese on IBus with Telex, VNI, VIQR and Microsoft
layouts, shows the composition inline with an underline (preedit, the default) or without one,
and repairs itself on apps that swallow text deletions. Comes with a GTK4 settings window, a
per-app rule system, macros, and a custom dictionary. Core: bamboo-core 0.5.3. Download:
[ibus-mangrs-0.1.0](https://github.com/fundokukiri/ibus-mangrs/releases/tag/v0.1.0).

### Added

- Vietnamese typing for IBus with four layouts: Telex, VNI, VIQR, and Microsoft layout.
- Three display modes: preedit (underline, the default), non-preedit (no underline, rewrites
  the word tail), and surrounding text (verifies what the app reports and repairs drift).
- Output charsets: Unicode plus 10 legacy encodings (NFD, TCVN3, VNI, VIQR, VISCII, VPS,
  CP1258, BKHCM, Vietware X, Vietware Full).
- Typing options: modern tone placement (`hòa` instead of `hoà`), free tone marking
  (`hoangf` -> `hoàng`), spell check, auto-restore of non-Vietnamese words, w->ư,
  `[`/`]` -> `ơ`/`ư`, `--` -> `—`, auto-capitalize, double space -> period.
- Macros in `~/.config/ibus-mangrs/macros.toml` with `$TIME`/`$DATE` and capitalization,
  plus a custom dictionary whose words are never auto-restored.
- Per-application rules (known delete-swallowing apps default to preedit, Sublime Text to
  surrounding text), a GTK4 settings window (config changes apply within ~1 second),
  backup/restore as one JSON file, and debug logging to `~/.cache/ibus-mangrs/debug.log`.

### Changed

- The engine is known as **MăngRS** (`ibus-mangrs`); old `unikey`/`r-unikey` configurations
  in `~/.config/` are migrated automatically on first run.
- Preedit is the install default display mode (previously non-preedit).

### Fixed

- GNOME Shell no longer crashes to the login screen when typing tone marks: the engine
  deletes over the protocol only when the app reports its surrounding text, otherwise
  presses real Backspace keys through `/dev/uinput`.
- Characters no longer disappear or duplicate after Backspace (`tie` -> Backspace -> `n`
  produced `tn`): the engine tracks its own output instead of trusting bamboo-core's stale
  internal delta.
- Undoing a tone mark no longer poisons the next keystrokes (`too` + `l` produced `toool`).
- Typing digits next to a word no longer erases the word: digits end the word instead of
  reaching the typing engine.
- Chrome and Electron apps no longer duplicate characters (`tungùng`): they auto-switch to
  preedit, and Chrome's search suggestions no longer eat marks.
- Sublime Text and JetBrains XToolkit can type Vietnamese again: apps that never identify
  themselves get real Backspace injection instead of raw mark keys.
- A typed accent no longer flashes and vanishes: commits after Backspace injection wait for
  the injected keys to arrive, in order.
- Moving the caret inside an open preedit no longer scrambles the word.
- Picking an item in the Charset / Input Method / Display menus always applies the picked
  item (previously the last item in the group won regardless of choice).
- The engine no longer breaks typing after switching windows quickly.
- Backspace inside a word follows the unikey convention: it undoes the last typed key and
  the word recomposes from the remaining keys — results are now deterministic.
- The last word typed in preedit mode no longer vanishes when the config changes mid-word.

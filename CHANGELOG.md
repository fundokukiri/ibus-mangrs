# Changelog

All notable, user-visible changes to ibus-mangrs (MăngRS) are documented here, newest first.
The project versions independently of `bamboo-core`; each release gets a tag `ibus-mangrs-<version>`.
Detailed round-by-round debugging history lives in `DEVLOG.md` (internal).

## [Unreleased]

### Added

- Show/hide display modes on the General page (_Displayed modes_): a hidden mode leaves the
  mode row, the App Rules pickers, the panel menu and the cycle hotkey, and the engine never
  applies it as a global mode or a rule mode. The shipped set is Preedit, Surrounding, Flow,
  Forward Backspace, Smooth Forward and OFF; Turbo, Select and Forward Selection start
  hidden. Existing configs keep every mode they already use.
- New display mode "Smooth (Forward)" (`smoothforward`): types like Flow/Turbo — raw keys
  while typing, per-key marks — but every rewrite travels as forwarded Backspace keys plus
  the commit over IBus. It needs no `/dev/uinput`, no udev rule and no device permission,
  and it works where uinput is forbidden (the GNOME Wayland relay). Games and XIM clients
  should stay on Flow/Turbo or Forward Selection. Verified live on GNOME 51 (GNOME Console,
  Sublime Text) on 15/11.

### Changed

- The mode descriptions in the settings tooltips now state what each of the five modes
  does and where it works — which client capability or backend each one needs (Preedit,
  Surrounding, Flow, Forward Backspace, OFF) — and the removed modes' names are gone from
  every row and tooltip. The panel menu maps old saved entries onto the five modes
  instead of dropping them, and the Tuning texts follow the always-on Flow behavior. Old
  settings keep loading. Not yet verified in the live settings window.
- Deleting a marked word in Flow keeps the word editable: Backspace re-tracks the
  shortened word and an undone mark comes back following the "Xóa dấu bằng Backspace"
  setting, without any switch. The two experimental switches ("Sửa dấu sau Backspace",
  "Hoàn dấu sau Backspace") are gone from the Experimental tab; the wait-before-rewrite
  field stays as its own Tuning row. Old config files with the removed keys keep loading
  (they are ignored). Not yet verified in live apps.
- Flow now always shows the accented letters as you type: the word-end-only display and
  its "Hiện dấu từng bước ở Flow" switch are gone from the Tuning tab, and the delay
  field stays as its own row there. Old config files with `flow_per_key` keep loading
  (the key is ignored).
- The "Forward Selection" mode is now "Forward Backspace": profiles whose apps mishandle
  a forwarded Backspace move onto the forwarded-Backspace transport (owner-approved). Old
  `forwardselect` config keys, app rules and visible lists keep working and load as
  Forward Backspace.
- The "Smooth (Forward)" mode is now Flow: with an injection backend it types exactly
  like Flow; without one, word rewrites go through forwarded Backspace keys. Old
  `smoothforward`/`smooth-forward` config keys, app rules and visible lists keep
  working and load as Flow.
- The Select mode is now Flow: the same raw-forward typing, and the word-end rewrite
  erases the latin tail with Backspace keys instead of Shift+Left + Delete. Old
  `select` config keys and app rules keep working and load as Flow.
- The Turbo mode is now Flow: same per-key marks display, and rewrites defer to app
  autofill where Flow did (Turbo used to rewrite regardless). Old `turbo` config keys
  and app rules keep working and load as Flow.
- The "No underline" mode (NonPreedit) is now "Surrounding text": commit-as-you-type
  rewrites gain drift repair (the engine checks the application's surrounding-text report
  and heals dropped deletes and manual edits). Old `nonpreedit`/`non-preedit` config keys
  and app rules keep working and load as Surrounding.
- The panel menu's default display group now lists Preedit, Surrounding, Flow and OFF.
- The three uinput pacing rows (typing pace, Backspace pace, post-word delay) share one
  row with three columns on the Tuning tab; each field keeps its own tooltip and the row
  subtitle shows the shipped defaults.
- The per-key marks row ("Hiện dấu từng bước ở Flow") now sits on the Tuning tab as one
  merged row — the switch and its delay field share it, like the merged rows on the
  Experimental tab. The delay no longer needs the experimental switch on, and its default
  is 20 ms (was 60).
- The "Clipboard (Ctrl+V)" word-delivery channel is gone: the Vietnamese word always
  commits through IBus, so typing never reads or replaces the clipboard. Old config files
  with `unicode_channel = "clipboard"` keep loading (they now use the commit channel),
  and the "Kênh gửi chữ" group on the Tuning tab is removed.

### Fixed

- In Flow, erasing a mistyped word in front of a finished one ate one
  character too many: `chịu` + space + `t` + two Backspaces showed `chiu`
  (the tone stripped) instead of `chịu`, `thùng kia` + four Backspaces showed
  `thung`, and after typing a tone key a second time (the screen shows the raw
  `tungf`) space and two Backspaces lost the last letter (`tun` instead of
  `tung`). The Backspace that erased the stray word also pulled back the
  space, so the next Backspace landed inside the finished word — and a word
  re-entered from the screen could be popped a second time. One Backspace now
  deletes exactly one character, and the finished word comes back unchanged
  when its space is deleted. Verified in a preliminary live test in Flow mode
  (18/11).
- In Flow, a key typed immediately after the second Backspace of a tone edit
  could erase the word's first letter: `tungf` + space + Backspace + Backspace
  + a fast `s` showed `úng` instead of `túng`. The folded rewrite measured its
  deletion against a text state the pending tone fix had not landed yet; it
  now derives the rewrite against the screen. Not yet verified in live apps.
- The whole GNOME session could log out while typing or switching windows (gnome-shell
  crashed inside libeis; three logouts on 15/11). The engine no longer acquires a mutter
  RemoteDesktop session on GNOME: Uinput stays the injection backend there and the orange
  screen-sharing indicator is gone (verified live on 15/11). The mutter-side crash itself
  is not fixed (upstream), so libei stays available for explicit testing only.
- Switching windows or saving settings no longer rebuilds the active injection backend
  from scratch — a healthy held backend is kept, so no mutter session or kernel device is
  abandoned behind the caller's back.

## [v1.2.2] - 13/11/2026

### Changed

- The installer no longer adds your user to the `input` group. That group can read every
  keyboard of the machine (`/dev/input/event*`), so being in it made any of your programs able
  to log every keystroke, including on the lock screen. `/dev/uinput` now goes to the user of
  the active session through logind's session ACL (udev rule `uaccess`), which ends with the
  session. If an older version added you to `input`, the installer removes it and tells you how
  to add it back if another tool of yours needs raw input access; log out and back in for the
  change to take effect. The rule is now `70-uinput.rules`; the installer deletes an old
  `80-uinput.rules` (udev reads every file in the directory, so the old one would keep the group
  access). Arch users also get a reminder from the package's post-install message.
- The debug log (`debug_log = true`) is now created `0600`, and an existing one is tightened on
  the next start: its typed-text tier can contain what you typed.

### Fixed

- Flow/Turbo with "Hoàn dấu sau Backspace" and "Xóa dấu trước": a digit typed right after a
  finished word (`việt` + `6`) closed the word, and erasing that digit with Backspace stripped
  the tone (`viêt`); every later Backspace then took one more character off (`viê`, ...). The
  digit ends the word for the Telex presets, so erasing it must just delete it: `việt` comes
  back intact, exactly as it does after a space.
- Real-key injection (Flow/Turbo/Select and the Backspace fallback) could stay off for the whole
  session when the engine started before the system granted it `/dev/uinput` — common right
  after login, when the installer had just changed the rule, or when `ibus restart` came before
  the session ACL. The engine now retries the open every couple of seconds instead of remembering
  the first failure.
- Flow/Turbo with "Hoàn dấu sau Backspace" on: Backspace right after a space ate the tone of
  the word before it (`chào ` became `chao`), and pressing again kept eating one letter per
  press (`cha`, …). Erasing the space now only deletes the space and gives the word back for
  editing; the tone is dropped on the next Backspace, as "Xóa dấu trước" intends. Verified by
  the engine test suite; live-app behavior not yet checked.
- Flow/Turbo with "Hoàn dấu sau Backspace" on: typing letters after a word whose mark was
  undone (for example `chào`, `f`, then more letters) made the next ordinary Backspace inject
  deletes, so the word lost two or three characters at once and the text jumped around. The
  engine now recognizes an undone mark only when the keystroke actually removes that mark;
  bamboo's own revert of an invalid word no longer counts. Verified by the engine test suite;
  live-app behavior not yet checked.

### Changed

- Moved to `bamboo-core` 0.5.5. A mark key that cannot extend a finished syllable now keeps
  the word and lands that key literally (VNI `hạo` then `6` gives `hạo6`, not the raw keys
  back), and a repeated Telex tone key keeps the word as well (`việt` then `f` gives `việtf`).
  Because 0.5.5 also accepts `f`, `j` and `w` as opening letters, English words starting with
  them (`fire`, `window`) used to pick up marks mid-word; they now go back to the letters you
  typed instead. Verified by the engine test suite; live-app behavior not yet checked.

- The experimental "Sửa dấu sau Backspace (Flow/Turbo)" switch now also gives a finished word
  back: with it on, type a mark key on the next key by mistake (`chào` + `f`), press
  Backspace — the stray key and the space go away and `chào` is editable again, so `s` gives
  `cháo`. Erasing a word you really typed never brings the word before it back. Flow and
  Turbo, per-key marks on; the switch stays experimental and off by default. Verified by the
  engine test suite; live-app behavior not yet checked.
- "Hoàn dấu sau Backspace (Flow/Turbo)" is a switch of its own on the "Thử nghiệm" tab, with a
  delay field starting at 0 (default 150 ms): with it and "Sửa dấu sau Backspace" on, a repeated
  key that undid a mark comes back — type `chào`, press `f` again (the raw keys show, `chaof`),
  then Backspace gives `chào` with "Unikey" or "Xóa dấu trước", and `chao` with "Cả ký tự". The
  mark returns after you let go of Backspace (plus the chosen delay): the engine has to wait
  until the key is up before rewriting the word (rewriting during the key duplicated the word in
  testing, and so did rewriting while the key was still held). Only the key that undid the mark
  restores: a Backspace after that deletes normally instead of putting the mark back. Verified
  by the engine test suite; live-app behavior not yet checked.
- "Hoàn dấu sau Backspace (Flow/Turbo)" now also carries "Xóa dấu trước": with that setting a
  Backspace on a finished word drops the tone (`tùng` becomes `tung`) instead of eating the
  last letter (`tùn`), the same as the other display modes. It waits for you to let go of
  Backspace, like the mark restore. Switch and delay are the same pair on "Thử nghiệm".
  Verified by the engine test suite; live-app behavior not yet checked.
- The "Không gõ dấu sau URL" feature now only engages inside a real URL: typing a scheme
  (`https://`, `http://`, any `word://` link) or `www.` keeps the whole address raw up to a
  space/Enter/sentence punctuation — query and fragment included (`…?x=1&y=2#top`). No
  punctuation starts a bypass any more, so words type Vietnamese right after any of
  `: = # ? & % ~ @ . _ /` (`mục tiêu:phát triển`, `x=cộng`, `#Bằng`, `?tùng`, `a@tùng`,
  `_tùng`, `/tùng`). The experimental "Thêm ký tự giữ nguyên dấu" row remains the way to
  keep words raw after custom characters. Verified by the engine test suite; live-app
  behavior not yet re-checked.
- With the "Gõ tắt emoji" feature on, a word typed right after `:` no longer loses its
  tones: it composes like any word, and only the closing `:` decides — the name is
  looked up by the raw keys (a `:name:` macro first, then the emoji table), a match
  becomes the emoji, a miss keeps the text as typed. Erasing the word with Backspace
  also ends the candidate, so `x:abc` + Backspace×3 + `vieetj` gives `x:việt` again.
  Verified by the engine test suite; live-app behavior not yet re-checked.

- The "Thử nghiệm" tab is reorganized: each feature is now ONE row — the on/off switch on
  the left, the value control on the right of the same row (each pair used to be two
  separate rows). Hovering a row shows a tooltip naming the feature it belongs to, and the
  titles say the feature outright (e.g. "Gõ tắt: nở cả trên từ hợp lệ", "Hiện dấu từng
  bước Flow: trễ (ms)"). The "Thử nghiệm" badge sits under the feature's description line
  instead of floating in the control area; descriptions are one short line with the full
  explanation in the tooltip; every text block, switch, divider and value box shares one
  fixed position so all rows read as one aligned column; on the merged rows the control
  group sits right after the text block instead of floating at the row's end, so text and
  controls read as one balanced unit.
  Vietnamese and English both updated; the "Tính năng thử
  nghiệm" gate locking and saved-value behavior are unchanged.
- The Flow/Turbo mode names are now consistent everywhere, config.toml included: the mode
  values `smooth`/`supersmooth` become `flow`/`turbo`, the settings keys become
  `flow_per_key`, `flow_per_key_delay_ms` and `flow_backspace_retrack`, and a saved panel
  menu design uses the new entry keys. A config written by an older version still loads
  without errors, but the renamed settings and menu entries fall back to their defaults —
  after upgrading, either delete `~/.config/ibus-mangrs/config.toml` once (your typing
  dictionary, macros and emoji data are separate files and survive) or re-pick the
  settings in the window. Also fixed the one leftover old-name label: the "Cấu hình
  uinput" group on "Tinh chỉnh" said "Smooth, Super Smooth và Select" — now "Flow, Turbo
  và Select".

### Fixed

- Typing `:` and then erasing with Backspace (no space/enter in between) left Vietnamese
  typing broken — every following letter came out raw as in a URL. Example: typing
  `x:abc`, erasing it with Backspace, then typing `vieetj` + space produced `x:vieetj `
  instead of `x:việt `. Cause: the "stay raw after URL" state was released only by
  space/enter; erasing the text with Backspace did not turn it off. Erasing the whole
  word with Backspace now brings Vietnamese typing back right away; erasing only part of
  it keeps the old behavior (the remaining text stays raw).

## [v1.2.0] - 11/11/2026

The settings window speaks English: a "Ngôn ngữ" row on "Cài đặt khác" switches the
whole interface — settings window, panel menu, per-app rule picker, every combo item
list — between Vietnamese (the install default) and English, rebuilding the window in
place on the page being viewed. Panel-menu folder labels stay user data and are not
translated. Separately, the $TIME/$DATE format rows on "Gõ tắt" become preset dropdown
menus: the shipped defaults first, a format an older config saved stays selectable as
its own entry, and the live preview of the formatted result stays on the row.

### Added

- Online uninstall one-liner (`curl -fsSL .../scripts/uninstall.sh | sh`) with the same
  step-and-check presentation as the installer, plus `PURGE_CONFIG=1` to also remove
  `~/.config/ibus-mangrs`; `--demo` (or `MANGRS_DEMO=1`) previews the removal without
  deleting anything.
- `--demo` on the online installer (also `MANGRS_DEMO=1`, and `curl ... | sh -s -- --demo`):
  the whole install runs as a no-op simulation — every step and the download bar render,
  but nothing is installed, downloaded or touched.
- The "Ngôn ngữ" choice (Tiếng Việt / English) in the "Giao diện" group of "Cài đặt
  khác" — the full interface renders in the chosen language. All interface strings now
  live in `data/gui-content.toml` (Vietnamese) and the new `data/gui-content.en.toml`
  (English), both owner-editable; a key-parity test keeps the files complete.
- Experimental "Phím điều hướng khi còn từ" row on the "Thử nghiệm" tab: what the first
  arrow key does while a word is still underlined in Preedit — the shipped swallow
  (default, unchanged), commit-and-forward in one reply (ibus-bamboo's sequence), or
  commit plus the key re-emitted as a ForwardKeyEvent signal after the commit. The last
  two move the caret on the first press.
- Experimental "Trễ hiện dấu từng bước (ms)" row on the "Thử nghiệm" tab: how many
  milliseconds a keystroke waits before its accented letter lands in Flow/Turbo — lower
  shows marks sooner, higher merges the steps into fewer updates. Range 0–500 ms (0 by
  request for experiments; a too-low value can reorder text on Wayland), default 60
  (today's behavior); the row hides while the experimental gate is off, and the
  anti-duplication safety margin is not tunable.
- Experimental "Sửa dấu sau Backspace (Flow/Turbo)" row on the "Thử nghiệm" tab: erase a
  character of a finished word and type a mark key — the word keeps transforming
  (`tùn` + `s` → `tún`) instead of the letter landing literally, like editing in
  Preedit. Off by default (today's plain-text behavior); only applies while "Hiện dấu
  từng bước ở Flow" is on, and presets whose mark keys the re-encoder does not cover
  (bàn phím Microsoft, AZERTY) fall back to plain text.

### Changed

- The online installer prints modern CLI-installer progress: each phase is a step line that
  closes with a check, and the source download renders a real percentage bar
  (`[####....]  62%   42.1/67.8 MB`, an MB counter when the size is unknown — bar verified
  in demo only so far). Colors turn off automatically when the output is piped.
- "Định dạng giờ ($TIME)" and "Định dạng ngày ($DATE)" on "Gõ tắt" are dropdown menus of
  preset strftime patterns (giờ: %H:%M, %H:%M:%S, %Hh%M, %I:%M %p; ngày: %d/%m/%Y,
  %d-%m-%Y, %d.%m.%Y, %Y-%m-%d, %d/%m/%y) with the selected pattern rendered at the
  row's end, like the other combos, with a live preview of the formatted result in the
  subtitle — the spot the static "Ví dụ" line used to hold. A saved format that is not
  in the list stays as its own selectable entry instead of being overwritten.
- The panel menu, the per-app rule picker and every combo item list (display modes,
  character sets, typing methods, on/off choices, text channels) follow the chosen
  language now — they were Vietnamese code labels before (owner-reported leftovers).
- Shipped default folder labels in the panel menu ("Cấu hình nhanh") and the separator
  entry in the menu editor render in the chosen language too. The label stored in the
  saved menu design is never rewritten — a folder you renamed shows its own text.
- The emoji picker's hint line ("Emoji — gõ chữ để tìm…" / the search-results line)
  renders in the chosen language too. Emoji names are the user's own table and stay
  as saved.
- Every settings change reaches the panel menu live: the engine re-reads the config
  on its own run loop (within about a second, no typing needed) and refreshes the menu
  with per-item updates — GNOME applies only those, not a full re-register. The
  "Khởi động lại IBus" button is gone: toggles, JSON import, restore-defaults and the
  language pick all apply without a restart, so XIM apps (JetBrains) are never
  interrupted from the window. A manual "Khởi động lại IBus" stays at the bottom of
  "Cài đặt khác" (centered, for maintenance — a stuck daemon, a hand-installed engine
  binary) and brings the `ibus-x11` bridge back with the daemon, so unlike a terminal
  `ibus restart` it does not break XIM apps (JetBrains) until the next logout.
- The "Tính năng thử nghiệm" switch moves from "Cài đặt khác" into the head of the
  "Thử nghiệm" tab itself, and the tab moves above "Tinh chỉnh" in the sidebar and
  never hides. Switching the gate off now locks every experimental row and shows the
  shipped defaults on them — what is on screen is what typing does — while
  config.toml keeps the saved values, which come back when the gate reopens
  (previously the rows and the tab simply vanished).

### Fixed

- Importing a backup or running "Khôi phục mặc định" could overwrite the just-written
  shorthand/dictionary/emoji files with the pre-import values: the refresh fired the
  row handlers and an unsuppressed save ran mid-refresh. The refreshes suppress the
  funnel like the live-reload path always did.
- Switching language kept the closed window alive with a 500ms poller behind it (one
  poller + one full window tree per switch); rapid double-picks could open a duplicate
  window. The rebuild replaces its pending idle and removes the previous poller.
- A hand-edited `language` value in config.toml behaved as Vietnamese at runtime but
  failed the debug-build round-trip assert; it normalizes like the menu design does.

## [v1.1.9]

The engine process gets a shorter name. The uinput and forward modes also get their own
names — **Flow**, **Turbo**, **Forward Backspace**, **Forward Selection** — instead of
borrowing "Smooth"/"Super Smooth" (fcitx5-lotus uses those for its own modes) or the long
internal "ForwardKeyEvent" strings; every other name stays. Display names only — config
keys, saved rules and this upgrade need no migration.

### Added

- The "Thử nghiệm" tab's first group title renders correctly again — a raw `&` in
  "Dấu & gõ tắt" hit the Pango markup parser and logged a GTK warning on every window
  open (the visible title was unaffected on most themes).

### Changed

- **The app-rule list starts empty**: fresh installs no longer get the 12 built-in rules
  (Chrome/Chromium-family apps, VS Code, Slack, Discord, GNOME Console pinned to Preedit;
  Sublime Text to Surrounding) in "Danh sách luật" — every rule on it is one the user added.
  Rules already saved in an existing `config.toml` are untouched. With the default "Chế độ
  gõ" (Preedit) nothing changes in those apps; NonPreedit is still auto-guarded by the
  engine, but Surrounding on a Chromium app can corrupt one word before the engine notices
  the dropped deletes (not yet verified in real apps).
- **The engine process renames to `ibus-engine-mangrs`** (was `ibus-engine-ibus-mangrs`):
  the name System Monitor and `pkill`/`pgrep` show, and the installed path
  `/usr/lib/ibus-mangrs/ibus-engine-mangrs`. Engine name, bus name and the panel menu are
  unchanged. Installing this build needs an IBus restart (the component XML changes).

- **The focus extension installs through the official GNOME channel**: the button now hands
  GNOME a proper zip via `gnome-extensions install` (the same tool the Extensions apps call)
  instead of writing files into the extension directory itself. No manager app is required —
  the install needs only the `gnome-extensions` tool that ships with GNOME Shell; if the
  enable step fails, the note points at the Extensions apps and the enable command. The
  first successful install surfaces a "Đăng xuất" button right on the row (GNOME caches
  extension modules until a logout); it stays for the session and is gone afterwards.
- **The settings dropdowns no longer drift**: on the "Chung" page the selected value of
  "Chế độ gõ", "Kiểu gõ" and "Bảng mã" used to jump back toward the center after every pick
  (fixed only by reopening the window). The value label is now built by the combo's own item
  factory and born right-aligned, so every pick shows an aligned label; the popup list keeps
  the default look including the checkmark on the selected item.
- **New "Thử nghiệm" tab**: every gated feature (gõ tắt trên từ hợp lệ, ký tự giữ nguyên
  dấu, viết hoa sau ký tự thêm, hồi clipboard, cửa sổ xả, chấp nhận khi nghỉ) moves onto
  one sidebar tab. The "Tính năng thử nghiệm" switch ("Cài đặt khác") now hides and shows
  the whole tab instead of eleven scattered rows — states stay saved as before. The amber
  "Thử nghiệm" badge stays on each feature's switch (the twin entry/spin rows carry none),
  the tab's sidebar label glows the same amber, and the switches themselves turn amber
  when on — one warning color across the tab.
- **Mode renames**: "Smooth (uinput)" → **"Flow (uinput)"**, "Super Smooth (uinput)" →
  **"Turbo (uinput)"**, "ForwardKeyEvent (Backspace)" → **"Forward Backspace"**,
  "ForwardKeyEvent II (Shift+Left)" → **"Forward Selection"** — in the settings dropdown, the
  panel menu, the app-rule picker and the mode-cycle hotkey alike. Preedit, Non-preedit,
  Surrounding, Select and OFF keep their names.
- **Clearer Vietnamese labels**: "Nở gõ tắt cả trên từ hợp lệ" → "Gõ tắt nở cả trên từ hợp lệ",
  "Né thêm ký tự riêng" → "Thêm ký tự giữ nguyên dấu", "Cửa sổ xả commit" → "Xả commit khi
  echo lạc", "Cửa sổ xả sau (ms)" → "Xả sau (ms)".
- **"Hiện dấu từng bước ở Smooth"** ("Tinh chỉnh" page) no longer carries the Thử nghiệm

Core: bamboo-core 0.5.4 (crates.io — the git pin rides the same code, now published)

### Changed

- **README (English + Vietnamese) refreshed**: per-distro dependency install commands
  (Arch / Debian-Ubuntu / Fedora, matching the installer exactly), a `wget` fallback for the
  one-line install, and the stale bits corrected — 9 display modes (Auto is gone), the two
  new typing features, `bamboo-core` 0.5.4 from crates.io (the old submodule note), and the
  current test counts.
- The one-line installer no longer installs `git` — nothing in the download-build-install
  chain uses it, so less gets pulled in on a fresh machine.
- **The one-line installer finishes the job on GNOME**: after installing it puts MăngRS
  first in the GNOME input sources automatically (existing sources are kept behind it), so
  the keyboard works right after `ibus restart` — no Settings → Keyboard detour. openSUSE
  (zypper) joins the supported distros, and Fedora Silverblue systems get a clear pointer
  to `rpm-ostree install` instead of a half-working `dnf`.
- **The dependency list slims down**: `make` is gone everywhere — nothing in the build calls
  it (cargo is the build system), and no C is compiled at all (gcc only links). Debian swaps
  the heavy `build-essential` for just `gcc libc6-dev` (linker + crt objects), dropping
  `g++`, `make` and `dpkg-dev` from a fresh machine.
- **The one-line installer cleans up after itself**: once the install succeeds, the
  build-only packages that this run installed (the toolchain, the `-dev`/`-devel` headers)
  are removed again. Packages already on the machine are never touched, the runtime
  libraries the engine links stay, and Rust (rustup) stays with a printed hint on how to
  remove it. `KEEP_BUILD_DEPS=1` opts out.

- **"Hiện dấu từng bước ở Flow"** ("Tinh chỉnh" page) no longer carries the Thử nghiệm
  marking: it moves from "Nâng cao" up to the renamed **"Cấu hình uinput"** group (formerly
  "Tốc độ gõ (uinput)") and now follows its switch even when **"Tính năng thử nghiệm"** is
  off — before, the master switch hid the row and forced the feature off engine-side. It is
  also **on by default** now: Smooth and Super Smooth show the composed word per key out of
  the box (`vie` appears as itself, `ee` turns into `ê` as it lands); turn the switch off
  to get the word-end rewrite back. Config files that saved the switch keep their choice.

## [v1.1.8] - 08/11/2026

### Added

- **"Xóa dấu bằng Backspace"** ("Dấu & tự động" page): how Backspace treats a word that
  carries a tone. "Xóa dấu trước" (default) drops the whole tone in one Backspace, the
  letters stay (`hạ` -> `ha` -> `h`). "Xóa cả dấu và chữ" deletes the screen's last
  character — a marked one goes with its tone, one character per Backspace on long
  words too (`việt` -> `việ` -> `vi` -> `v`; `hùng` -> `hùn` -> `hù` -> `h`). "Unikey (lùi
  từng phím)" undoes the last raw key, so a cycled tone walks back through every tone
  it passed (`hạ` `hã` `hả` `hà` `há` `ha`). The Smooth, Super Smooth and Select modes
  keep the raw-key undo whatever the dropdown says.
- **Tính năng thử nghiệm** ("Cài đặt khác" → "Nâng cao", off by default): one master switch
  gates every experimental feature below. Off, their rows are hidden on all pages and the
  engine treats every one of them as off; on, the rows come back with the switches and values
  exactly as they were left — nothing is wiped while the gate is closed.

- **Nở gõ tắt cả trên từ hợp lệ** ("Gõ tắt" page, marked Thử nghiệm, off by default): a shorthand
  keyed like a real Vietnamese word (`cam`) can now expand. Off, the real word always wins.
- **Né thêm ký tự riêng** ("Dấu & tự động" page, marked Thử nghiệm, off by default): extra
  characters that keep the following word raw, on top of the built-in `/ : @ . _ ~ = # & % ?` —
  for `sudo !!`, `` `code` ``, `'quoted'`, `<tags>`. `-` is never accepted so `--` still becomes
  an em dash; turning the switch off applies the built-in set alone but keeps your characters
  saved — they come back when you switch it on again.
- **Viết hoa sau ký tự thêm** ("Dấu & tự động" page, marked Thử nghiệm, off by default): extra
  sentence-start triggers next to the built-in `. ! ?` + Enter (a colon, a closing quote);
  the switch off applies the built-in set alone and keeps your characters saved.
- **Tùy chỉnh hồi clipboard** ("Tinh chỉnh" page, marked Thử nghiệm, off by default): the wait
  before the clipboard channel restores your clipboard after a paste (100–5000 ms, built-in
  600). Too early can lose the paste in slow apps, too long can clobber a fresh copy; the
  restore itself can never be disabled, and the switch off applies the built-in 600 while
  keeping your value saved.
- **Cửa sổ xả commit** ("Tinh chỉnh" → "Nâng cao", marked Thử nghiệm, off by default): the
  lost-echo wait after injected Backspaces (50–1000 ms, built-in 150). Increase when an accent
  flashes and reverts; decrease when words appear late. Mistuning either way has real costs —
  the subtitles warn about both, and the switch off applies the built-in 150 while keeping
  your value saved.
- **Chấp nhận từ khi nghỉ gõ** ("Tinh chỉnh" → "Nâng cao", marked Thử nghiệm, off by default):
  a preedit word left alone past the pause (300–2000 ms, built-in 700) commits as if a space
  was typed. Keep typing and the word continues as if the pause never happened (in apps whose
  surrounding-text report proves the undo safe).
- **Hiện dấu từng bước ở Smooth** ("Tinh chỉnh" → "Nâng cao", marked Thử nghiệm, off by
  default): Smooth/Super Smooth show the composed word progressively — `ee` displays `ê`
  a beat after the key lands — instead of holding the raw keys until the word ends.
  Marks stay editable mid-word: Backspace deletes the last visible character like plain
  text and the word keeps composing (`việt` Backspace `t` → `việt` again). Fast bursts
  coalesce into one batch per word; Select keeps the word-end rewrite.

### Changed

- **The Auto display mode is gone** ("Tự động" — the first entry of the mode dropdown, the
  panel mode menu and the display-mode hotkey cycle): it picked a mode per app from what
  the app reported and is no longer maintained. A config file or an app rule still set to
  Auto loads as Preedit (the factory default); the mode list now has nine entries and the
  cycle wraps straight back after OFF.
- **Smooth / Super Smooth / Select now work in Wayland apps** (GNOME Text Editor,
  Firefox…): they no longer fall back to preedit on mutter-relayed apps. A live
  re-measurement refuted the earlier belief that injected keys never reach such apps —
  what raced was the ordering between the commit and the injected keys. The rewrite now
  lands as one ordered unit: the commit — word and its terminator together (`tiếng `) —
  waits 60 ms past the last injected key, so the word and its space apply strictly after
  the erase. Verified live on GNOME Text Editor in both Smooth and Select (`tiếng `).
- **"Thông báo nhanh" switch** ("Cài đặt khác" → "Giao diện", on by default): turns every
  toast in the settings window off — additions, deletions (their undo toasts included),
  export/import, extension install and reset confirmations. Error dialogs always show.
- **Double-space period is no longer experimental**: "Nhấn “Space” hai lần thành dấu chấm"
  lost its Thử nghiệm badge and is always visible, independent of the new experimental
  master switch.
- **Installing the focus extension asks first**: the "Cài đặt" button on "Cài đặt khác" now
  opens a confirmation dialog (same shape as "Khôi phục…") before writing the extension
  files.

### Fixed

- Uninstall left the app icon (`ibus-mangrs.png`) and the desktop entry
  (`org.freedesktop.IBus.mangrs.desktop`) installed under `/usr`: the settings window kept
  its launcher and icon after removal. The uninstaller (root/sudo-aware, so it also works
  piped from `curl`) now removes both and refreshes the icon/desktop caches.
- Typing `dd` (`đ`) and then another `d` no longer resurrects the raw keys: the
  screen showed `ddd` — at once in Preedit, or at the word end in the other modes —
  because the auto-restore treated the undone composition as an English word. The
  composition `dd` is kept in every display mode; `ddc` still gives `đc` as before.
- Backspace in the middle of a word no longer duplicates it with "Hiện dấu từng
  bước ở Smooth" on: `việt` + Backspace came out as `việtêt` on mutter-relayed Wayland
  (the engine's injected Backspaces were lost while their commit landed). The deletion
  is now done by the user's own Backspace passing through to the app, and the engine
  reverse-maps its raw keys so the word stays editable; the Backspace path no longer
  injects anything. Verified live on a mutter-relayed Wayland app.
- Typing a VNI-family digit that cannot apply no longer collapses the word: `hạo` + `6`
  came out as `hao123456` (every digit typed as a tone came back as text) in the "VNI",
  "Telex + VNI" and "Telex + VNI + VIQR" kiểu gõ. The composed word is kept (`hạo6`) and
  the key lands literally, as unikey does; English typing and Telex letter marks behave
  exactly as before. Fixed upstream-neutral in the engine's bamboo-core wrapper; not yet
  verified in a live desktop session.

## [v1.1.7] - 07/11/2026

### Added

- **Two-tier debug log**: the plain "Ghi log gỡ lỗi" log now records engine decisions only
  (cursors, sizes, delete counts) and no longer contains the typed text, so the log file can be
  attached to a bug report as-is. A new "Log cả nội dung đang gõ" switch ("Cài đặt khác", off by
  default, needs the decision log on) restores the full content — surrounding-text content and
  verify diffs — for reproducing lost/wrong-character bugs.
- **Backups carry the emoji table**: the exported JSON (now format version 2) includes
  `~/.config/ibus-mangrs/emoji.toml` and importing it restores the shortcodes. Importing an old
  version-1 backup still leaves the emoji table untouched instead of wiping it.

### Changed

- Debug-log lines for deferred commits and clipboard pastes record the text length instead of the
  text itself.
- Typing in the Surrounding display mode no longer copies the surrounding text on every
  keystroke: in a long document the per-key cost no longer grows with the text before the caret
  (measured 514 µs → 119 µs per key with a 100,000-character report), and the verify/repair
  decisions are unchanged.
- Per-app rules no longer re-scan on every keystroke: the resolution is cached per focused app
  and refreshed when the config changes, so a long rule list costs the same as an empty one on
  the key path.

### Fixed

- Pair-rewrite features could eat the character in front of them after a Backspace correction:
  with "Gạch ngang dài" on, `a-` Backspace `-` turned the whole `a-` into `—` instead of typing
  `a-`; with "2 dấu cách = chấm" on, `a` Space Backspace Space became `. ` instead of `a `; and
  with emoji shortcodes on, deleting a fired emoji and retyping the name ate one character
  (`x:fire:` Backspace `fire:` produced `🔥` instead of `x🔥`). The engine kept the deleted
  character as the "last typed" context after a forwarded Backspace, so the next key paired with
  text that was no longer on screen and its rewrite deleted a real character in front.
- A panic while the engine lock was held recovered in the key path but silently stopped the main
  loop's stale-echo flushes for the rest of the session; both paths now recover the same way.

## [v1.1.6] - 07/11/2026

Since v0.1.4 the GNOME panel menu is fully editable from the settings window, two new display
modes fix duplicated text on Chrome, Electron apps, GNOME Console and Sublime Text, per-app rules
reach X11/XIM and Wayland-native apps, a second hotkey turns Vietnamese on and off, and the
settings window — now built on libadwaita with a GNOME Settings sidebar — gains a restart banner
and a real app icon. The engine also gains five typing methods, the Auto mode, an app-rule picker
at the caret and emoji shortcodes with a picker window. The one-line installer now works on Arch,
Ubuntu/Debian and Fedora. Core: `bamboo-core 0.5.3` (unchanged).

### Added

- Five typing methods from bamboo-core's presets: **Telex 2** (`[` `]` type ơ/ư even with the
  bracket keys off), **Telex W** (`z` removes the tone: `asz` → `a`), **Telex + VNI**,
  **Telex + VNI + VIQR** and **VNI bàn phím Pháp** (marks on `" ' ( -` for French keyboards).
- New **"Tự động" (Auto)** display mode: the engine picks the safest mode per app by itself —
  preedit where possible, Surrounding for apps that report their text, ForwardKeyEvent for known
  delete-droppers (Chrome, Electron), ForwardKeyEvent II for XIM (JetBrains). It heads the mode
  lists; per-app rules still override it.
- **App-rule picker at the caret**: an assignable hotkey opens a popup of the ten display modes
  for the focused app — the mode in force is highlighted, digits/arrows/Enter pick, and a pick
  updates that app's rule in place. Opening it commits the word in progress first, so picking
  mid-word cannot break typing.
- **Emoji shortcodes**: typing `:name:` rewrites to the emoji (opt-in, off by default) — 1,940
  built-in emoji with Vietnamese and English keywords; your own `name = "glyph"` pairs in
  `~/.config/ibus-mangrs/emoji.toml` override or extend the table.
- **Emoji picker at the caret** on an assignable hotkey: the ten most recent picks first, typing
  is the search (diacritic-insensitive — `cuoi` finds "cười"), digits pick, arrows navigate,
  Left/Right turn pages, Enter commits the glyph straight into the text.
- The **one-line installer** now detects the distro (Arch, Debian/Ubuntu, Fedora), installs only
  the missing build packages, refuses too-old GTK with a readable message and no longer runs
  anything as root from the start.
- The emoji picker menu (opened by its hotkey at the caret) navigates with the keyboard:
  Up/Down move the highlight across the page and into the neighbouring one, Left/Right turn
  pages, and Enter commits the highlighted emoji (the panel highlights the current row);
  the auxiliary line names the new keys. Digits 1-9/0, typing to search, Backspace, Page
  Up/Down and Escape behave as before. Mouse-wheel scrolling is not possible on an IBus
  candidate popup — the panel draws it and the engine receives no mouse events.
- The settings sidebar is grouped and renamed: Chung / Dấu và tự động / Gõ tắt / Emoji /
  Từ điển, then Luật theo app / Menu trên panel / Phím tắt, then Tinh chỉnh / Cài đặt khác,
  with Giới thiệu pinned at the bottom — one thin separator between groups, a consistent
  unique monochrome icon per page (the two keyboard icons no longer clash), and Ctrl+F
  opens the sidebar search. The magnifier button toggles the search field (second press
  hides it), the group spacing is tighter, and "Cài đặt khác" carries the ⋯ glyph. Links,
  page contents and navigation are unchanged, and adwaita-icon-theme is now an explicit
  dependency.
- The *Giới thiệu* tab got a consistent icon set (dim monochrome prefixes: terminal, avatar,
  web, certificate, heart, info) and proper dim external-link markers on its three link rows
  (Mã nguồn GitHub, Tác giả, Trang chủ) — the rows open the links themselves and the old
  light-blue share buttons are gone; "Credits" reads "Ghi công" and the whole row now opens
  the detailed About dialog. Links, dialog content, logo and version line are unchanged.
- The raw tables (Gõ tắt, Emoji, Từ điển) dim their content together with their switch, and
  turning a switch off while the caret is inside its table (by hand or through a live
  config reload) now releases the caret instead of leaving it blinking in the disabled
  editor; the text itself is never touched.
- The *Từ điển* tab is rebuilt: the word list lives in a bounded card that scrolls inside
  (with a dim example block while empty), a live "<n> từ" count sits in the group header
  next to a proper "Mở tệp" button with its icon, the editor dims together with the
  "Dùng từ điển cá nhân" switch instead of looking active while off, and the one-line rule
  "Mỗi dòng một từ." moved into the group description. File location, format and saving are
  unchanged.
- The *Emoji* tab is rebuilt: the shortcode switch (":ten:" in monospace) is followed by an
  activatable "Phím tắt mở bảng emoji" row that shows the current shortcut as keycaps and
  jumps to the Phím tắt page when clicked, the self-repeating group header and the floating
  sentence are gone, and the shortcode table lives in a bounded card that scrolls inside
  (with a dim example block while empty), shows a live "<n> mục" count, an informational
  line when a line is missing "=", and disables together with the switch. Keys, table
  format and saving are unchanged.
- The *Gõ tắt* tab is rebuilt: the $TIME/$DATE formats live in proper entry rows with a
  dim live preview of the formatted time/date while typing (an invalid pattern shows
  nothing), the macro editor is a bounded card that scrolls inside instead of filling the
  page, shows a dim example block while empty, a live "<n> mục" count, a "Mở tệp" button
  for macros.toml, and an informational line when a line is missing "="; the description
  prints $TIME/$DATE in monospace and the row title typo "Gõ tắt khi tắt tiếng việt" reads
  "Gõ tắt khi tắt tiếng Việt". Config keys, macros.toml format and saving are unchanged.
- The *Dấu & tự động* tab reads cleaner: "W thành ư" and "[ ] thành ơ ư" say "Chọn vị trí
  áp dụng" instead of listing their own options, and the double-space row is titled
  "Nhấn “Space” hai lần thành dấu chấm" with a short subtitle and a small amber "Thử nghiệm"
  badge before its switch (the switch also announces the trial status to screen readers).
- The *Chung* tab is decluttered: the duplicate "Trạng thái" header and the group
  descriptions that repeated their own row titles are gone, the mode-listing subtitle under
  "Chế độ gõ" became "Cách đưa chữ vào ứng dụng" (and "Kiểu gõ" reads "Cách gõ dấu tiếng
  Việt"), and the selected value can no longer be squeezed to an ellipsis at the default
  window width — the longest mode name ("ForwardKeyEvent II (Shift+Left)") shows whole.
- The *App rules* page is rebuilt to the GNOME mockup: the add form is one flush card with a
  name pill (caption over a frameless entry) and three identical round icon buttons (copy,
  apply, seen apps), the mode dropdown and "Thêm luật" share one equal-width line, each rule
  is a single line with a drag handle, a fixed priority-number column, a flat mode dropdown
  and a ⋮ menu (Lên/Xuống/Xóa — replacing the chevron/trash icons), rules reorder by
  dragging with an accent drop line, deleting toasts "Đã xóa luật" with "Hoàn tác", and the
  "Thử luật" result row shows a status icon with a live verdict ("Khớp luật #n: <mode>" /
  "Không khớp luật nào"). Group titles now read "Danh sách luật" and "Thử luật"; rules,
  order and the config format are unchanged.
- The *Cài đặt khác* tab is reshaped into four groups: the extension installer hides on
  non-GNOME desktops and shows whether it is already installed ("Cài lại" after), the backup
  rows carry icon buttons aligned to one width with a JSON file filter and success toasts
  ("Đã xuất cấu hình" / "Đã nhập cấu hình"), file paths in subtitles are monospace, and
  "Khôi phục mặc định" sits next to the debug log with its confirmation dialog.
- Custom shortcuts can now be assigned to 14 functions: Đổi chế độ gõ, Mở bảng emoji, Xoay
  bảng mã, Xoay kiểu gõ, the eight text switches (Tự viết hoa, Viết tắt, Khôi phục từ nước
  ngoài, Từ sai trả phím gốc, Không dấu sau URL, Từ điển của tôi, 2 dấu cách = chấm, Gạch
  ngang dài) and opening the settings window on the Gõ tắt or Cài đặt page. Bật/tắt tiếng
  Việt and chọn luật theo app keep their dedicated rows above and are no longer offered here.
- Panel menu editor (the *Menu panel* tab): folders (one level), functions, the
  Bảng mã / Kiểu gõ / Chế độ gõ radio groups, separators, reordering, renaming and a reset to the
  shipped menu; the design is saved in `config.toml` (`menu`) and reaches the panel within a
  second. A missing or broken design keeps the familiar shipped menu. Rows are compact one-liners
  with unified type icons, groups and folders are native expanders whose children stay on the same
  card under a guide line, the header carries a flat "Thêm mục" picker and an icon reset button,
  and adding or deleting toasts.
- Display modes "ForwardKeyEvent (Backspace)" and "ForwardKeyEvent II (Shift+Left)": the typed
  tail is deleted with forwarded key events instead of the delete signal, so Chrome, Electron apps
  (VS Code, Slack, Discord), GNOME Console and Sublime Text stop showing doubled words. They need
  no `/dev/uinput`, so they also work on GNOME Wayland; opt-in per app, not a default.
- Per-app rules for apps that never report a name: the pattern `none`, X11/XWayland apps named from
  the active window's WM_CLASS, and Wayland-native apps through the "MăngRS Focus" GNOME Shell
  extension (GNOME 46-51). The quick-add list offers "gnome-shell (app Wayland)" and
  "(app không báo tên)".
- Two X11/XIM switches, both off by default (*Tinh chỉnh* → *Tương thích X11/XIM*): "Xoá đuôi từ ở
  app X11" lets a direct X11 client such as Sublime Text delete the rewritten tail over IBus
  without real-key injection, and "Preedit cho app XIM" gives JetBrains and other Java/XIM apps the
  underlined mode.
- "Phím tắt bật/tắt tiếng Việt": a second hotkey that flips Vietnamese typing, updating the panel
  check mark instantly. Both hotkeys are key recorders now — click, press the combination, done;
  Escape cancels and Backspace clears — and modifier-only combinations such as `Control+Shift` are
  accepted.
- "Khởi động lại IBus" button at the bottom center of the settings window, shown after any saved
  change; a failed restart shows an error dialog. The window itself stays open through the restart.
- Settings window icon plus the desktop entry "MăngRS Cấu hình" in the app grid, and the same logo
  in the top-bar input menu (the "vi" badge stays as the fallback when the icon cannot load).
- "Ẩn gạch chân" row in the settings window — the preedit underline switch is no longer reachable
  only from the panel menu.
- Panel popup is configurable: which quick toggles it shows (`quick_menu`), which display modes its
  "Chế độ gõ" group lists (`menu_modes`), and both customization lists start collapsed.

### Changed

- The "Default Typing" display mode is gone: old configs and rules with `defaulttyping` load as
  OFF, and the new "Tự động" (Auto) mode takes the first slot in the panel, the settings combo
  and the rules dropdown.
- Setting names now match what the engine does: "Từ sai trả phím gốc" (invalid syllables revert
  to raw keys), "Không dấu sau URL" (no marks after URL characters), and the panel's settings
  entry reads "Cấu hình".

### Fixed

- In NonPreedit/Surrounding, backspacing into a macro expansion and retyping the macro duplicated
  the text (`ttltTôi tên là Tùng`) and could freeze GNOME Shell (hard reset needed): the rewrite
  no longer deletes past the text the app reported.
- A mark key after a hyphen inside an address composed Vietnamese — `https://alo-tungf.com`
  turned into `https://alo-tùng.com`; the URL bypass now spans hyphens.
- ForwardKeyEvent II left the raw word in place and inserted the accented one after it
  (`xin chàoao`, cascading into garbage): the selected tail is now erased before the commit.
- The settings mode combo showed "Surrounding text" for a `preedit` config, and a save then
  wrote the wrong mode back.
- Row subtitles containing `&` (the "Không dấu sau URL" character list) and the "Sao lưu &
  khôi phục" group title rendered empty.
- The dictionary editor's dim placeholder swallowed the first click while the word list was
  empty.
- The hotkey recorder rejected usable combinations — Shift+~, Ctrl+Shift, F10-F12 — with "Phím
  này không dùng được"; punctuation records as its character now, F10-F12 work, and Shift+~
  renders as a keycap instead of dim text.
- The "Ẩn gạch chân" switch in the settings window never saved: toggling it changed nothing on
  disk and a reopen showed it off again; the save trigger was missing.

## [0.1.4] — 02/11/2026

In Preedit mode (the default), typing a Vietnamese word and then clicking somewhere else or
switching to another window no longer loses the word: the app now commits it, instead of clearing
it, because the preedit tells the app to commit it on a reset — the same thing ibus-bamboo does.
The extra "click behavior" and "auto-release time" settings are gone, since they existed only to
work around that loss. Core: `bamboo-core 0.5.3`.

### Changed

- Removed the "Thời gian tự nhả" and "Hành vi khi click" settings (the `preedit_commit_timeout_ms`
  and `click_action` keys). They were workarounds for the word loss fixed below and are no longer
  needed; the keys are ignored if they remain in `config.toml`.
- While typing in Preedit mode, a macro key now shows its expansion before the word ends: typing
  `gs` shows `giờ sáng` underlined. The app commits what the preedit shows, so without this a
  click would have committed the raw `gs`.
- A half-typed word whose syllable is still incomplete (`đuo`, `đuoc`) now stays composed instead
  of briefly reverting to the raw keys at each keystroke. This is what ibus-bamboo does; the
  revert is kept for words that are not Vietnamese at all (`windowf`).

### Fixed

- Preedit mode: typing a Vietnamese word without space or Enter, then clicking elsewhere (or
  switching window) before it committed, made the typed word disappear. The preedit is now sent
  with `IBUS_ENGINE_PREEDIT_COMMIT`, so the client commits the word itself when it resets the
  input context, exactly like ibus-bamboo. Verified over D-Bus (the preedit carries the commit
  mode, and a Reset/FocusOut no longer makes the engine commit, so nothing is duplicated); a real
  mouse click in a real application has not been tested yet.
- Typing `được` (Telex `dduocwj`) flickered through `dduo` and `dduoc` before the finished word
  appeared. A word that is still a valid Vietnamese prefix no longer reverts to its raw keys
  mid-word, so `đuo` stays `đuo`; non-Vietnamese words like `windowf` are still restored.
  Verified over D-Bus, not yet in a real application.

## [0.1.3] — 01/11/2026

Fixes across every typing mode: a macro word no longer breaks when typing continues after a
pause, auto-capitalize works in the three uinput modes, one bad line in `config.toml` no longer
resets all settings, and the clipboard channel gives your clipboard back even when the paste
fails. Core: `bamboo-core 0.5.3`. Download:
https://github.com/fundokukiri/ibus-mangrs/releases/tag/v0.1.3

### Changed

- The spell-check word list is gone from the settings window ("Giới thiệu" page) and from the
  installers. It never changed what you type — spelling correction is the engine's syllable
  check — so typing is unaffected. If you created `~/.config/ibus-mangrs/vn-words.txt` to extend
  that list, the file now has no effect.

### Fixed

- Typing a macro key, pausing, then typing another key corrupted the word: with
  `gs = "giờ sáng"`, typing `gs`, waiting for the commit, then `s` left `giờ sá` on screen and
  ate the following character. The late key now starts a new word instead of rewriting the
  expansion from the raw keys.
- "Tự viết hoa" did nothing in the Smooth, Super Smooth and Select modes: `xin chao. tieengs`
  produced `tiếng` instead of `Tiếng`.
- One typo in `config.toml` (for example `w2u = "everywhre"`) silently reset every setting to
  its default, and the settings window then wrote those defaults over the file. Only the
  offending line is ignored now, and it is reported in `~/.cache/ibus-mangrs/debug.log`.
- The "Không gạch chân" mode could delete text around the caret when the application reported
  surrounding text that did not match, although only "Surrounding text" is meant to repair. It
  no longer does.
- With `unicode_channel = "clipboard"`, a failed Ctrl+V left your clipboard holding the
  Vietnamese word instead of what you had copied. The original content is restored now.
- With the same setting, the Vietnamese word could appear and then be deleted again when the
  paste fell back to a plain commit ("the accent flashes and reverts"). The commit now waits for
  the injected Backspace keys.
- Losing focus, or changing a setting, in the middle of a macro word committed the raw keys
  (`gs` instead of `giờ sáng`). Verified over D-Bus with a synthetic client, not yet in a real
  application.
- In the "Select" mode, a failed Delete key press left the typed tail selected and the next word
  replaced it. The tail is now deleted with a Backspace in that case.
- On a machine with more than one registry file in `~/.config/ibus/bus/`, the engine could
  connect to a daemon that is no longer running and stop receiving keys. It now uses the newest
  file.
- Importing a settings backup (JSON) in the settings window left the switches at their old
  values, so the next save wrote those back over the imported settings. The widget mapping now
  has a test; the import itself has not been clicked through by hand yet.

## [0.1.1] — 31/10/2026

Three uinput display modes (Smooth, Super Smooth, Select) that press real keys instead of
rewriting over the IBus protocol, plus OFF and Default Typing as selectable modes; a bundled
38 350-word Vietnamese spell-check dictionary; raw-key bypass for URLs/emails/paths and safer
macro expansion; the settings window redesigned with an About page and a balanced tab bar;
`/dev/uinput` permissions set up automatically by the installer. Core: bamboo-core 0.5.3.
Download:
[v0.1.1](https://github.com/fundokukiri/ibus-mangrs/releases/tag/v0.1.1).

### Added

- Bundled Vietnamese word list (38 350 words) for spell checking, installed to
  `/usr/share/ibus-mangrs/vn-words.txt`; a file at `~/.config/ibus-mangrs/vn-words.txt` overrides
  it (data source and license: `data/README.md`).
- The install script and the Arch package now set up `/dev/uinput` permissions automatically
  (udev rule + `input` group), so backspace-based tone repair works out of the box.
- Three uinput display modes that press real keys instead of rewriting over the IBus protocol —
  **Smooth**, **Super Smooth** and **Select** — for terminals, games and apps that mishandle
  protocol deletes. Raw keys are forwarded while typing; the latin tail is erased with real
  Backspaces (or Shift+Left selection) at word end and the Vietnamese word is delivered over
  CommitText or, optionally, the clipboard (with automatic restore). Pacing is configurable
  (defaults 20/5/10 ms). Modes fall back to preedit wherever real-key injection is impossible.
- **OFF** and **Default Typing** as selectable display modes: OFF keeps macros and
  auto-capitalize while typing raw; Default Typing forwards every key untouched. Both reachable
  from the menu, the GUI, the cycle hotkey and App Rules.
- Words typed directly after a URL/email/path character (`/ : @ . _ ~ = # & % ?`) stay raw —
  `example.tieeng` no longer becomes `example.tiêng` while you type web addresses, emails and
  file paths (toggle in the Typing tab, on by default).
- Shorthand keys that form a valid Vietnamese word (e.g. a macro keyed `cam`) no longer expand
  while you are typing that word normally; macro keys must not be valid Vietnamese words.
- The settings window has an **About page** (logo, author, MIT license, credits) and the
  quick-settings popup is no longer stretched wide by long labels; hint text is small and dimmed.
  The menu entry that opens the window is now called *Cài đặt…*, and the *MăngRS* entry opens the
  GitHub page.

## [0.1.0] — 31/10/2026

First public release. MăngRS types Vietnamese on IBus with Telex, VNI, VIQR and Microsoft
layouts, shows the composition inline with an underline (preedit, the default) or without one,
and repairs itself on apps that swallow text deletions. Comes with a GTK4 settings window, a
per-app rule system, macros, and a custom dictionary. Core: bamboo-core 0.5.3. Download:
[ibus-mangrs-0.1.0](https://github.com/fundokukiri/ibus-mangrs/releases/tag/v0.1.0).

### Added

- - Vietnamese typing for IBus with four layouts: Telex, VNI, VIQR, and Microsoft layout; switching
  from the input-source menu or the settings window.
- Three display modes: preedit (underline, the default), non-preedit (no underline, rewrites the
  word tail), and surrounding text (verifies what the app reports and repairs drift). Switch from
  the menu, the GUI, or an assignable cycle hotkey such as `Control+Alt+v`.
- Output charsets: Unicode plus 10 legacy encodings (NFD, TCVN3, VNI, VIQR, VISCII, VPS, CP1258,
  BKHCM, Vietware X, Vietware Full).
- Typing options: modern tone placement (`hòa` instead of `hoà`), free tone marking (`hoangf` →
  `hoàng`), spell check, auto-restore of non-Vietnamese words, w→ư, `[`/`]` → `ơ`/`ư`, `--` →
  `—`, auto-capitalize after `. ! ?` and Enter, double space → period.
- Macros in `~/.config/ibus-mangrs/macros.toml` with `$TIME`/`$DATE` and capitalization, plus a
  custom dictionary in `~/.config/ibus-mangrs/dictionary.txt` whose words are never auto-restored.
- Per-application rules (GUI Applications tab): each app can get its own display mode; known
  delete-swallowing apps (Chrome, Electron, VS Code, Slack…) default to preedit, Sublime Text to
  surrounding text.
- GTK4 settings window (6 tabs, Vietnamese labels); config changes apply within ~1 second
  without restarting IBus.
- Backup/restore of config, macros and dictionary as one JSON file.
- Debug logging (GUI General tab or `debug_log = true`) writing engine decisions to
  `~/.cache/ibus-mangrs/debug.log` — attach this file when reporting bugs.

### Changed

- - The engine is known as **MăngRS** (`ibus-mangrs`); old `unikey`/`r-unikey` configurations in
  `~/.config/` are migrated automatically on first run.
- Preedit is the install default display mode (previously non-preedit).

### Fixed

- - GNOME Shell no longer crashes to the login screen when typing tone marks. The engine used to
  send text deletions to apps whose buffer it had never seen; it now deletes over the protocol
  only when the app reports its surrounding text, otherwise presses real Backspace keys through
  `/dev/uinput`.
- Characters no longer disappear or duplicate after Backspace (`tie` → Backspace → `n` produced
  `tn`): the typing engine tracks its own output instead of trusting bamboo-core's stale internal delta.
- Undoing a tone mark no longer poisons the next keystrokes (`too` + `l` produced `toool`): the
  word now commits exactly what is on screen.
- Typing digits next to a word (Telex/VIQR) no longer erases the word (`x1` kept `x1` instead of
  deleting it): digits end the word instead of reaching the typing engine.
- Chrome and Electron apps no longer duplicate characters (`tungùng`): they auto-switch to
  preedit, and text rewritten by Chrome's search suggestions no longer eats marks (`tùng` → `tungf`).
- The Chrome search bar no longer swallows typed text when its report doesn't concern the word
  being typed.
- Sublime Text and JetBrains XToolkit can type Vietnamese again: apps that never identify
  themselves now get real Backspace injection instead of raw mark keys.
- A typed accent no longer flashes and vanishes ("mark then revert"): commits after Backspace
  injection wait for the injected keys to arrive, in order.
- Moving the caret inside an open preedit no longer scrambles the word into the wrong position.
- Picking an item in the Charset / Input Method / Display menus always applies the picked item —
  previously the last item in the group won regardless of choice ("always VIQR", "always preedit").
- The engine no longer breaks typing after switching windows quickly (stale capability state was
  carried across focus changes).
- Backspace inside a word now follows the unikey convention: it undoes the last typed key and the
  word recomposes from the remaining keys — previously backspacing through a composed word could
  delete nothing (`toool`+Backspace kept "tool") or corrupt the marks when retyping (`mừi`
  instead of `mười`); results are now deterministic.
- The last word typed in preedit mode no longer vanishes when the config changes mid-word (GUI
  menu click, mode-cycle hotkey, or an external config rewrite): the word on screen is committed
  before the engine rebuilds instead of being silently dropped.

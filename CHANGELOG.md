# Changelog

All notable, user-visible changes to ibus-mangrs (MăngRS) are documented here, newest first.
The project versions independently of `bamboo-core`; each release gets a tag `ibus-mangrs-<version>`.
Only the two most recent released versions are kept here, each as a brief summary — older
releases live in the git tags and on the GitHub releases page. Detailed round-by-round
debugging history lives in `DEVLOG.md` (internal).

## [Unreleased]

Core: v0.6.1 (bamboo-core, shows both horns on `uow` and swaps them for `uô` when you type `o` after it)

### Added

- The "Gỡ lỗi" tab is two columns now, so nothing needs scrolling to reach the rest: the log on
  the left, the tools on the right, and a status bar across the top saying whether the engine runs
  (with its PID, uptime and version) next to the average and worst delay of the last 200
  keystrokes and the log's size. The window opens at 1180x740, wide enough for both columns, and only
  a window the user narrows tips the right column under the log. The
  page sits in a centred column with the same margins as the other tabs instead of running to the
  window's edges.
- The log is the main area: a filter box that matches any part of a line regardless of case, a
  list to show one kind of line (Phím, Chèn, Xoá, Bộ đệm, Lỗi), a pause button and a delete button.
  Each line shows how long after the line above it arrived, its kind in the theme's colour, and the key
  decoded: `BackSpace (0xff08) thả` instead of `key keyval=0xff08 state=0x40000000`. While the log is
  paused, a "+n dòng mới" count says how much arrived. Only the lines that just
  arrived are decoded and drawn, and the two answers that come from other programs are read away
  from the typing path, so the page keeps up while the engine writes a line per keystroke instead of
  stopping every second.
- "Thử gõ" puts a real text box on the page: typing in it goes through IBus, so the log beside it
  moves within a second and the delay numbers update. The line under it shows the box's text
  underlined plus whether the engine reports a word being composed.
- The right column reads like the rest of the window: status dot, label on the left, answer in
  monospace on the right, and its four sections as small captions over their cards. "Thử gõ" is a
  text field with a placeholder and, under it, the `buffer:` line saying what is in the field plus
  whether a word is being composed. The rows that disagree are tinted amber and the sentence saying
  what to do sits under the card in the warning colour, so a row stays one line tall. The two file
  rows end in a button that copies their path. Everything fits the window without scrolling: at
  1366x768 the column needs exactly the room it has, warnings included.
- The diagnostics are grouped as Hệ thống (the IBus version, Extension, then the machine: operating
  system, kernel, DE/WM and the session), Cách chèn (the
  global typing mode, the configured backend and the one the log shows) and Tệp (`config.toml`,
  `debug.log`). Technical words stay in English so a row reads the same in both languages, and DE/WM
  no longer repeats the session it already sits above. The engine's name and this build's version
  live in the status bar instead of taking two rows; both still travel in the copied report. A row
  copies its value on a click.
- "Sao chép báo cáo" copies those rows, the `config.toml` in force and the last 50 log lines, as
  Markdown, and only what a maintainer cannot infer: a "Cách tái hiện" block with empty lines for
  the application, the typing mode, the steps, the text typed, what was expected and what happened,
  then the environment rows (version, extension, session, operating system, kernel, DE/WM, IBus
  version) with a row worth a look marked "cần xem" and its advice as a sub-bullet, and then
  `config.toml` and the last log lines in fenced blocks. The engine name, the registration, the
  insertion rows and the two paths stay on screen only, so an issue opens with the useful part. With "Ẩn nội dung gõ và macro khi sao chép" on — the default — the text you typed
  is replaced by `***` and the macros appear as one line with their count, so a shortcut holding a
  password stays out of the report.

- GNOME Shell itself can be given a mode again: Shift+~ in the overview search or the Alt+F2
  box writes a "GNOME Shell" rule instead of refusing as an unnamed app, so its preedit can be
  kept from hiding the typed text.
- Typing in GNOME's search field no longer uses the previous app's mode: while the overview
  (or the Alt+F2 box) is open, the focused window underneath used to be reported as the app, so
  a rule set for it applied to the search field too.
- App Rules show the app's own name in the list, while the rule still stores and matches the
  reported class: the name comes from the app's `.desktop` entry when it has one (ONLYOFFICE,
  LocalSend, Files) and is read out of the class otherwise ("Text Editor", "Telegram",
  "Spotify", "IntelliJ IDEA"). A mode set for one window of an app now applies to every window
  of it instead of adding another rule each time.
- An App Rule keeps working when the app is named by a different source ("Text Editor"
  seen as the window class, the flatpak id or the program name now match one rule), so
  turning the focus extension off no longer loses rules made while it was on.
- Shift+~ opens the mode menu in a terminal window too: an app that names nothing at
  all (Alacritty, other Wayland terminals) now gets a rule that applies to unnamed apps
  only, instead of the menu refusing to open.
- A new experimental switch, "Sửa lỗi gõ trong ô địa chỉ", keeps a browser's own completion out
  of the way: typing `o` then `r` in an address bar used to leave `oỏ`, now the word takes its
  mark as usual.
- The "Gõ tắt" tab keeps the time and the date format on one row, with a live example under the
  title ("11:23 · 24.11.2026").
- The installer now places the prediction model in `~/.config/ibus-mangrs/` instead of skipping
  the step silently, so a fresh install has word suggestions.
- Experimental switches that are on can take custom shortcuts; they never join the panel menu.
- Picks are remembered with no switch of their own: learning rides "Gợi ý từ (n-gram)", and
  "Xoá dữ liệu đã học" moved to "Cài đặt nâng cao".
- The caret menu's emoji rows read as names instead of shortcodes ("grinning face with big…")
  and the closest match comes first: typing "meo" leads with the cat faces.

### Changed

- A fresh install starts with the settings most people ended up choosing. Backspace removes the
  whole marked character (`việt` → `việ` → `vi`), the two compatibility switches ("Xoá đuôi app
  X11", "Preedit app XIM") ship on, "Chờ viết lại từ" is 5 ms, the Flow wait before restoring a
  mark after Backspace is 5 ms instead of 150, and "Chọn luật theo app" and Emoji are bound to
  `Shift+~` and `Ctrl+~` out of the box. A config file already on disk keeps the values it stores.
- The strip's slots follow how common the model says each candidate is, single words and
  compounds on one scale; the next-word list follows the word that just landed (`xin ` offers
  `chào`) and narrows with the next letter to pairs the model has seen.
- A bare digit types into the word again, and `` ` `` or `Alt`+`1`-`5` picks any slot, so every
  input method gets the strip (VNI, VIQR and the Microsoft layout used to keep it off).
- The mode menu at the caret hints its own keys (`firefox · Gạch chân · ↑↓ rồi Enter`).
- Both pacing rows carry a title, the column labels are one short word each with the explanation
  in a tooltip, and their columns share one width.
- Hotkey values sit in one fixed, right-aligned column, and modifier-only combos (Ctrl+Shift)
  show as keycaps with a "+" like every other shortcut.
- Row ⋮ menus and the two app dropdowns read from the left edge, and the add item reads "Thêm".
- The panel menu's display group lists all five modes; a file with the old four-entry default is
  upgraded on load.
- Restart is an amber button that asks first, and the debug confirmation is red.
- Tabs renamed ("Dấu & Chính tả", "Menu panel"), sidebar icons added, app name is now "MăngRS".
- Every group shows only its title, each row description is one short line, and every tooltip is
  one or two plain sentences.
- The experimental tab's badge sits on the title line, its switches are amber, and the three
  debug switches are one confirmed mode.
- Removed: "Chế độ gõ hiển thị", the two per-word trigger lists, "Thử luật", "Kiểu hiển thị gợi
  ý" and the dead "Nhịp gõ chữ" knob.
- The settings window saves once per burst instead of rewriting all four files on every change.
- The tab names in the sidebar are bold, so the list reads like a heading per page, and the
  "[Thử nghiệm]" tag on each trial row is bold so it no longer reads as part of the row's name.

### Fixed

- Typing `uow` now gives `ươ` straight away instead of `uơ` that only the next letter turned into
  `ươ`, so `uow` and `cuow` read `ươ` and `cươ`, while `thuowr` still reads `thuở`. An `o` after it
  swaps the pair instead of undoing the horn: `ruowifo` reads `ruồi`, `muownso` reads `muốn`,
  `xuwoongs` reads `xuống`.
- The extension row in "Cài đặt nâng cao" says which situation it is in instead of only "đã
  cài": "Chưa cài" with a "Cài đặt" button, "Bản trên máy cũ hơn bản trong app" with "Cập nhật",
  "Đã cài nhưng chưa bật" with "Bật", "Đã bật, cần đăng xuất để GNOME tải" with "Đăng xuất", and
  "Đang chạy" with two buttons instead, "Tắt" and "Gỡ"; "Gỡ" also sits next to "Bật" while the
  extension is switched off, so removing it never needs the Extensions app. Turning an installed extension back on
  needs no logout and the row says "Đang chạy" as soon as the shell answers; every action asks
  for confirmation first, and the row re-reads itself each time the tab is opened.
- Shift+~ shows one line of text instead of the mode list while no app can be named, with
  nothing to click or pick, so no rule is written for the wrong app. The line is "Chưa cài
  extension MăngRS Focus" when it is not installed and "Extension MăngRS Focus chưa bật" when it
  is installed but off. Its "GNOME Shell" entry in the settings window is hidden while absent.
- Turning the focus extension off no longer loses Vietnamese typing across the desktop: a rule
  saved for "GNOME Shell" used to match every Wayland app while the extension was off (they all
  report that same name), forcing its mode everywhere even with Preedit set as the global mode.
  The rule now applies only while the shell's own search field or Alt+F2 box holds the keyboard.
- A pick right after Backspace no longer glues or scrambles the word (`xin chao`, space,
  Backspace, `Alt+1` gives `xin chào`), and a pick while Flow holds the word no longer arrives
  as `Alt+Backspace`.
- Picks now really reorder the suggestions: each one multiplies the word's score (+5%), so 3
  picks lift it three places.
- The strip closes with the word: after a pick, after a second space, a full stop or a comma,
  and when the word is erased (used to list `lỗi`, `được`, `phép` under an empty box).
- Turning the experimental master switch off and on no longer resets "Gợi ý từ khi gõ", "Giữ từ
  khi gõ thêm phím lạ" and "Giữ phím lặp nguyên bản".
- "Độ trễ Flow" is no longer taller than "Nhịp gõ phím ảo"; both rows are 55px.
- Modifier-only shortcuts keep the padding and 6px gaps of a normal combo, so "Ctrl + Shift"
  lines up with "Ctrl + Alt + V".
- An assigned shortcut no longer jumps to the left of its column.
- Typing a number no longer opens the suggestion strip with emoji (`1` offered a clock face,
  `143` fifteen hearts, `100` a hundred points, and the keycap glyph rendered as a stray mark):
  a typed number now leaves the strip to the words alone.
- Turning a switch or a knob no longer makes typing and the IBus menu on the panel stutter: the
  engine used to rebuild its whole suggestion table on every settings change, the settings window
  re-read every list it had not touched, and the panel was sent all 38 of its items every time
  instead of only the ones that changed.
- The debug tab's log box always shows the newest line at the bottom: it no longer stops following
  by itself after a scroll, and it re-pins as the text grows. "Tạm dừng cuộn" is the only thing that
  stops it.
- The debug tab's log box follows the file as it is written: no more switching to another tab and
  back to see new lines, and no more partial lines. The engine writes the file append-only (a repeat
  run is counted on the line that ends it) and the window reads it four times a second.
- The debug tab's "Xoá log" button works: the window empties at once and the engine goes on logging
  into a new `debug.log` without an IBus restart, instead of writing into the file it no longer has.
- Picking a value in a settings dropdown no longer needs a second click: the clicked item got the
  checkmark while the window kept the old value and the list stayed open. The click was only
  heard inside a strip of the row as tall as its text, so a click near the row's edge moved the
  checkmark and committed nothing; the whole row takes the click now.
- Shift+~ no longer claims the focus extension is off when the shell only answered late: the picker
  asks a second time, with a longer wait and a fresh bus connection, before it shows the "chưa bật"
  warning. Both attempts are logged as `ext picker=retry answered=…` and `ext ok=0 why=timeout`, so a
  report can tell a slow shell from a missing extension.

## [v1.2.7] - 23/11/2026

The suggestion strip arrives as an experimental feature: while a word is in flight a floating
box shows it with a five-slot page of candidates — three single words, then the two strongest
compounds, a keyword emoji taking the last slot — picked with `1`-`5`, chained after a landed
word with what most often follows it, and able to learn from your picks. Spelling grows the
"Âm cuối mở rộng" and "Âm đầu mở rộng" switches, plus the experimental "Giữ từ khi gõ phím
lạ", "Giữ phím lặp nguyên bản (Flow)" and "Backend ưu tiên". The emoji picker gains all 259
country flags and phrase-shaped search, and lists emoji only. Fixed: a client without preedit
capability no longer loses tone marks (the automatic mode keeps the forwarded Backspace
transport), apps on the real-key path (Sublime, XWayland) type tone marks again after a
replugged keyboard, a dropdown no longer hovers the row under the cursor unprompted, toggling
a setting no longer freezes the settings window, words past 32 transformations keep composing,
and a word-start `w` types `ưo` with "W thành ư" on "mọi vị trí".

### Added

- Experimental "Học từ khi chọn gợi ý" on the "Thử nghiệm" tab: every suggestion you pick
  bumps that word's count (and the word-after-word pair) in two 0600 files under the config
  folder, and picked words rank higher inside their own language band the next time — never
  above the Vietnamese band. The "Xoá dữ liệu đã học" row wipes both files after a confirm.
  Password and PIN fields never learn (and keep the suggestion strip quiet). Off by default;
  needs "Gợi ý từ (n-gram)" on.

- Experimental "Gợi ý từ (n-gram)" on the "Thử nghiệm" tab — the two suggestion switches are
  one now: while a word is in flight, a floating input box opens above the caret, the
  word-in-flight shows in the box's input line with the prediction model's suggestions under
  it, and the app's field stays clean until the word commits. The very first letter already
  opens the list; its first page always has the same five slots — three single words that
  finish what you typed, then the two strongest compounds (two or three words: `sinh` offers
  `sinh viên`), while a matching emoji takes the last slot ahead of the second compound
  (`h` shows `học`, `họ`, `hello`, `học sinh`, `học sinh giỏi`); after a word lands with a
  space the strip stays open with the words that most often follow it (`xin ` offers
  `chào`), and the next letter rebuilds the list from both that letter and the word before.
  English words join on a plain-ASCII prefix (`hel` offers `hello`) and emoji arrive through
  their keywords (`meo` shows the cat faces, up to 3). `1`-`5` or a mouse click picks one —
  the word lands followed by a space, ready for the next one (a Backspace takes the space
  back first) — the popup's prev/next buttons or `Ctrl+,`/`Ctrl+.` page the list, the arrows
  keep their caret role, `Escape` dismisses it for the word. A display combo on the row
  picks where the word shows: the floating box (shipped default), the mirror or the classic
  inline preedit beside the strip — the navigation keys are identical in all three. It
  serves every mode with a working delete transport — Preedit plus Surrounding, Forward
  Backspace and Flow, where a pick erases the word the field already holds through that
  mode's own transport first; modes without a transport keep the strip off. Telex, Telex 2,
  Telex W and VIQR presets only (the other presets use the digits as tone keys). The
  dictionary itself no longer offers suggestions — its spelling-fix role moves to a later
  spell-check. Needs the prediction model file installed; without one only the emoji
  keywords open the strip. Off by default behind "Bật thử nghiệm"; not yet verified in real
  apps in this shape — the owner has not run it live.

- The "Âm cuối mở rộng" switch in "Chính tả" on the "Dấu và tự động" page: `g`, `k`, `h`,
  `nk` stand for the finals `ng`, `c`, `nh`, so a tone lands the same typed before or
  after the final (`nhuwgx` → `nhữg`). Off by default — English words ending in these
  letters may change (`book` → `bôk`).
- The "Âm đầu mở rộng" switch in "Chính tả" beside it: `f`, `j`, `w` act as onset
  consonants and take tone marks (`fos` → `fó`). Off by default — no Vietnamese syllable
  starts with them, so English words (`fire`, `water`) keep their raw keys; the tooltip
  warns that switching on may compose English words (`fire` → `fỉe`).
- Experimental "Giữ từ khi gõ phím lạ" on the "Thử nghiệm" tab: after a complete word, a
  plain letter the word cannot extend joins the word instead of reverting it to the raw
  keys (`tùng` + `g` → `tùngg` instead of `tungfg`). Off by default; the tooltip states
  the trade — English words like `soft` stay `sòt` when on, because a kept word skips
  the word-end auto-restore.
- Experimental "Giữ phím lặp nguyên bản (Flow)" on the "Thử nghiệm" tab, for Flow mode:
  holding a key streams raw letters (`o` → `oooo…`) instead of freezing at the composed
  pair (`o` → `ô`) — the autorepeat passes through raw and never fires the injected
  rewrite that stops the system's repeat, and the stream survives the 32-character
  boundary. The other typing modes never had this freeze and need no toggle. Off by
  default; the tooltip states the trade — identical keys typed more than ~0.4 s apart
  stay raw (`tooi` instead of `tôi`).
- Experimental "Backend ưu tiên" on the "Thử nghiệm" tab: a combo picks the preferred
  injection backend (`uinput`, `XTest`, `wlroots virtual-keyboard`, `libei`) to lead the
  selection, with the automatic per-environment order as fallback when it cannot build.
  "Tự động" (default) keeps today's behavior exactly; the `libei` item carries a crash
  warning measured on GNOME/mutter 51. Behind the "Bật thử nghiệm" gate.
- Country flags in the emoji picker and shortcodes: all 259 flag sequences (Việt Nam leads
  the block), searchable by their official names, the alpha-3 codes (`usa`, `vnm`), the
  colloquial Vietnamese names (`nước mỹ`, `anh`, `nhật`) and their "nước <tên>" forms
  (`nước pháp`, `nước úc`), typed as `:flag_vietnam:` or the two-letter code `:vn:`. The
  search drops spaces and underscores: `nuocphap` finds `nước pháp` and `united states` finds
  the `flag_united_states` name.
- The picker's search speaks the phrases people type: animals answer "con chó"-style
  queries (`con cho` → 🐶, `con ca voi` → 🐋), flags answer `co phap` beside `nuoc phap`,
  and the audited gaps gained their words — `ham muốn`, `trời mưa`, `xe buýt`/`xe bus`,
  `tập gym`, `chia tay`, `kết hôn`, `con heo`/`con lợn`, `con cao cổ`; `radio`, `battery`
  and `television` gained the Vietnamese keywords they had none of (`đài radio`, `pin`,
  `tivi`).

### Changed

- The engine parses the prediction model once per file version instead of on every
  settings change: with a model installed, each config reload re-read and re-sorted the
  whole file (~1.1 s of CPU for a 125 MB model, measured) before suggestions could serve —
  the parse is now shared, so reloads land instantly. The model lookup also prefers the
  v1 name over a leftover v2 — the benchmark's winner.
- In the emoji menu the ↑↓ arrows scroll the highlighted row cyclically within the page —
  the last row wraps to the first and the top wraps to the last instead of jumping to the
  next/previous page; the `< >` keys still turn pages.
- The debug log stays lean and bounded: the per-keystroke `key` line moved behind a new
  "Log từng phím nhấn" switch on "Nâng cao" (off by default — it was 43% of the log's
  lines), the file rotates at 5 MB with the previous log kept as `debug.log.old`, and
  switching focus no longer builds a log string while logging is off.
- Navigation while a word is open graduates from the experimental tab: the first arrow key
  now moves the caret right away by default (ibus-bamboo's sequence; the old
  wait-for-commit behavior stays as "Nuốt phím đầu"), and the row lives on the
  "Dấu và tự động" page as "Điều hướng khi còn từ".
- The two Flow delay knobs on "Tinh chỉnh" take the pacing row's caption layout with
  shorter names ("Dấu từng bước (ms)", "Hoàn dấu sau Backspace (ms)"), and every numeric
  input in the settings window now renders at the same width.
- The emoji picker lists emoji only: 339 rows that are punctuation, math operators, plain
  text arrows or obsolete currency signs are gone (they never had the Unicode Emoji
  property), while the keycap digits and the other true emoji stay.

### Fixed

- The automatic display mode treated a client that reports no preedit capability (a real
  XIM context — Sublime and other XToolkit XWayland apps) as an inline-rewrite client
  whenever real-key injection was available, so its words erased with injected Backspace
  presses the client never showed. Those clients keep the forwarded Backspace transport
  now, which the client applies itself; injection still serves every client that shows
  the word inline. Not yet verified in a live XIM app.

- Apps needing the real-key path (Sublime, XWayland apps) could not type tone marks after
  a scripted install on distros that never autoload `uinput` (Arch): the installer loaded
  neither the module nor the boot-time autoload, so `/dev/uinput` stayed missing even after
  a reboot. The installer now runs `modprobe uinput` and writes
  `/etc/modules-load.d/uinput.conf`; the README guide adds the `sudo modprobe uinput` step.
- Moving the mouse inside a combo dropdown ("Kiểu gõ", "Bảng mã", "Chế độ gõ", "Định dạng
  giờ"/"Định dạng ngày", every other combo row) marked each row it crossed as picked —
  the accent background and the checkmark followed the pointer with no click. libadwaita's
  popup ships with GTK's "select on hover" mode; the builder turns it off and a click alone
  picks the row under the pointer again.
- Toggling a setting briefly froze the settings window: every toggle rewrote
  all four settings files, and the window's own file watch then reloaded
  every row — the panel-menu editor included — within half a second.
  Unchanged files are no longer rewritten, and the watch ignores the
  window's own writes.
- Typing a word longer than the engine's 32-transformation buffer (a long
  unbroken key run) erased everything already typed the moment the buffer
  filled — the word white-deleted mid-word in every display mode. The engine
  now commits the word at that boundary and starts a fresh one with the
  current key (bamboo-core 0.6.0's overflow signal).
- With "W thành ư" on "mọi vị trí", a word-start `w` stayed raw (`wo` instead of `ưo`):
  the auto-restore forced raw keys over every word starting with f/j/w, discarding the
  w2u composition. The restore now only handles invalid words.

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

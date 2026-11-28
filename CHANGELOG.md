# Changelog

All notable, user-visible changes to ibus-mangrs (MăngRS) are documented here, newest first.
The project versions independently of `bamboo-core`; each release gets a tag `ibus-mangrs-<version>`.
Every released version is kept: a bump never drops or rewrites an older section.
Detailed round-by-round debugging history lives in `DEVLOG.md` (internal).

## [Unreleased]

## [v1.2.9] - 28/11/2026

Surrounding mode now types Vietnamese in Google Docs on Chrome and in a Wayland terminal that the
compositor relays as its own context: the finished word waits 15 ms for the key press in a field
whose report does not describe it, the terminal gets the forwarded transport instead of raw letters
(`chaof`), and Backspace in a document reaches the document itself, one character per press. The
"Tinh chỉnh" tab lists every value the typing modes read in one table, "Nhịp gõ", with each shipped
default beside its value, a tooltip naming the `config.toml` key, a filter, and a reset for a row or
for the whole table; four values that were fixed in the code are adjustable now. The "Gỡ lỗi" log
keeps following new lines after a long session, and a held Backspace in a relayed terminal deletes
again behind an experimental switch ("Giữ Backspace ở terminal relay", off by default).

### Fixed

- Surrounding mode types Vietnamese in a terminal again: on GNOME the compositor relays the terminal
  as its own context, refuses the engine's synthetic keys there, and the terminal sends no text
  report either, so every mark key fell back to forwarding its raw letter (`chaof`). A client with
  neither a report nor a working key transport gets the forwarded-backspace transport now.
- In Google Docs, pressing Backspace after a word did nothing until the fourth or fifth press: the
  engine deleted with its own keys, which that editor never applies while our model shrank with every
  press, so the word stayed on screen. The key now reaches the document itself and every press deletes
  one character, as in any other app.
- The log in the "Gỡ lỗi" tab stops updating once it has filled its 5000-line window: the pane
  decided what to draw by comparing line counts, and a full window drops as many lines as it gains,
  so it drew nothing more until the window was reopened. It follows the newest lines by their own
  position now.
- Surrounding mode types correctly in Google Docs on Chrome: the browser reported only its tab-search
  box, so the mode's delete never reached the document and every word stacked
  (`Xin chaoào cacác caâuậ nheé`). Such a field is now deleted with real Backspace presses, the
  transport the X11 session has always used there; a field whose report does describe the committed
  word (the address bar) keeps the protocol delete. In that field the finished word waits 15 ms for
  the key press instead of the 60 ms a word end waits, so typing keeps up.

### Added

- An experimental switch, "Giữ Backspace ở terminal relay", sends the repeated presses of a held
  Backspace as key events for an app behind the compositor that reports no text: there the session's
  own pass-through drops those presses, so holding Backspace deleted nothing until the key was
  released. Off by default; the first press of a hold and every other app are untouched.
- ForwardBackspace mode deletes through the protocol in an app that reports its text, instead of
  pressing Backspace keys: on Ubuntu 26.04 an app whose input method discards those keys kept the
  raw word and lost the mark (GNOME Text Editor typed `tieêngs` for `tiếng`). Terminal and XIM
  windows, which report nothing, keep the keys, as do browsers and Electron apps, which drop the
  protocol delete.

### Changed

- The "Tinh chỉnh" tab lists every value the typing modes read in one table: thirteen rows over the
  four modes, the shipped default beside each value, a reset for the row and one for the whole table,
  and a filter that narrows the table to the timings or to the deleting behaviour. Each row's tooltip
  names the `config.toml` key it edits and what that key does. Four values were fixed in the code
  before and are adjustable now: the wait after a delete (60 ms), the same wait where the delete is a
  real key press (15 ms, Google Docs), the hold when a window flickers out of focus (100 ms) and the
  pause after the `·` marker (10 ms). The rows behind "Tính năng thử nghiệm" sit in the same table and
  grey out while that switch is off. "Sửa lỗi gõ trong ô địa chỉ" is one dropdown now — "Tắt", "Xoá
  thẳng", "Chèn dấu ·" — instead of a switch plus a second dropdown; switching it off keeps the
  previously picked style. The table's filter and its "Khôi phục mặc định" button sit in the group
  header, right of the title. Each row's tooltip names the `config.toml` key, says what it does, which
  modes it reaches, and what raising or lowering the number does in practice — in the window's own
  language, English included. Each row's description starts with the modes it reaches — `[P,S,F,FB]`,
  Preedit, Surrounding, Flow and ForwardBackspace, only the ones that apply — so the reach of a value
  is visible without opening the tooltip. Scrolling the mouse wheel over a value no longer changes it, and
  "Khôi phục mặc định" asks for confirmation before it rewrites all ten values.
- On X11 sessions XTest is tried before the kernel device, so typing works on a stock account without
  the `input` group; the kernel device stays as the fallback.
- On Hyprland and sway a rewritten word is typed through the compositor's own virtual keyboard
  instead of travelling as separate commit text after pressed keys, so the deletes and the word can
  no longer get out of order and typing there stops depending on the uinput permission. Not yet
  verified on those sessions.
- The debug tab is laid out again: a status card on top (engine state, PID, uptime, the average and
  worst delay with a small sparkline), the log as one card with a search field, a segmented kind
  filter and its own "Tạm dừng" switch, and a right column of three cards (typing test, four rows of
  facts, the two files). Two switches paused the log before — one paused the scrolling, one stopped
  the writing; there is one switch now and it stops the writing. The switches and the two buttons
  sit in an action bar across the bottom, and an empty or paused log says so instead of showing a
  blank card. Long log lines wrap instead of being cut mid-word at the pane's edge.
- On the experimental tab "Sửa lỗi gõ trong ô địa chỉ" is two rows now, like every other choice:
  the switch, and under it a "Cách sửa lỗi" dropdown drawn the way the window's other dropdowns are.
  Its switch also lines up with the ones above and below instead of sitting 46 px to their left.
- The trial row "Sửa lỗi gõ trong ô địa chỉ" now carries a mode dropdown on its left: `Hiện tại`
  keeps the shipped repair, `Dấu chấm (·)` types a dot before deleting so a browser drops its
  suggestion first. Only address-bar incidents are affected.
- On a Wayland compositor that offers only the desktop portal, the engine can borrow the
  compositor's input through it, so typing works there without the `input` group; the permission
  prompt appears the first time. Not yet verified on such a session.
- An app already seen swallowing the protocol delete is remembered for the session, so walking back
  into it does not wreck another word; a click, which resets the input context, forgets what was
  learned.

## [v1.2.8] - 26/11/2026

The "Gỡ lỗi" tab becomes a real tool: two columns and a status bar (engine running with its PID,
uptime and version, plus the average and worst delay of the last 200 keystrokes), a log that
follows the file as it is written, filters, colourises, decodes and clears without a restart, and
beside it a "Thử gõ" box, the environment rows and "Sao chép báo cáo", which writes a ready-made
Markdown issue. A fresh install starts with the settings most people settle on (Backspace deletes
the whole marked character, both compatibility switches on, `Shift+~` for the app rule and `Ctrl+~`
for emoji), App Rules show the application's own name and survive the app being named by another
source, the extension row says which of five situations it is in, `uow` gives `ươ` at once, and a
typed number no longer opens the suggestion strip. Fixed: a pick right after Backspace scrambling
the word, a dropdown needing two clicks, a settings change stuttering typing, Shift+~ reporting a
missing extension when the shell had only answered late, and the log pane needing a tab switch to
show new lines.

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
  X11", "Preedit app XIM") ship on (X11 itself is still untested, see below), "Chờ viết lại từ" is 5 ms, the Flow wait before restoring a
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

### Added

- The debug tab has a "Tạm dừng ghi log" checkbox beside "Khởi động lại IBus": it stops the engine
  writing the log while the log tiers themselves stay switched on, so a run can be frozen or cleared
  without the next keystroke filling the file again. Any change made in the window now reaches the
  engine in about a tenth of a second instead of up to a second.

### Changed

- On a desktop where nothing can name the focused window the mode menu now opens and sets the mode
  for every app instead of only saying "enable the extension": a per-app rule written against an app
  nobody can name would land on the wrong one.

### Fixed

- The settings window keeps its close button at every width, down to about 360 px. A title bar laid
  out at a page's own minimum width (623 px on the widest page) used to run past the window edge on a
  small screen or a tiled window, taking the button at its end out of reach; the pages now slide
  sideways instead of widening it, and the sidebar collapses at 900 px instead of a width the window
  could never shrink to.
- The sidebar no longer starts below an empty strip: its search button sits in the sidebar's own
  header bar, so both columns begin at the top edge, and pressing it opens the search box again.

- The debug tab's two footer switches open the way they were left: the copy switch now remembers
  whether it masks the typed text, like the log pause beside it.
- Shrinking the settings window no longer takes the close button away: the sidebar page had no
  header bar of its own, and a collapsed window shows that page on its own.
- The debug tab no longer tints the backend rows amber just because the automatic choice landed on a
  concrete backend (uinput on GNOME Wayland, xtest on X11); only a backend the user forced and the
  machine could not build is a warning.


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

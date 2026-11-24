# Changelog

All notable, user-visible changes to ibus-mangrs (MăngRS) are documented here, newest first.
The project versions independently of `bamboo-core`; each release gets a tag `ibus-mangrs-<version>`.
Only the two most recent released versions are kept here, each as a brief summary — older
releases live in the git tags and on the GitHub releases page. Detailed round-by-round
debugging history lives in `DEVLOG.md` (internal).

## [v1.2.8] - 24/11/2026

A settings-window and caret-menu release. The suggestion strip ranks candidates by how common
the model says they are, follows the word that just landed, learns from your picks, closes with
the word, and works with every input method; its experimental switches can take custom shortcuts.
The settings window drops what nobody used (mode visibility, per-word trigger lists, the rule
tester, the suggestion display picker), merges the debug switches and the time and date formats,
names every row and tooltip in plain Vietnamese, and gains modifier-only keycaps and one
right-aligned shortcut column. Both menus at the caret read in words and rank the closest match
first. Fixed: suggestion picks right after Backspace no longer glue or scramble words, the strip
no longer lingers past the word, the experimental gate keeps its values, and the "Độ trễ Flow"
row is no longer taller than its neighbour.

### Added

- The "Gõ tắt" tab keeps the time and the date format on one row, two dropdowns side by side
  with a live example under the title ("11:23 · 24.11.2026") instead of two separate rows.
- The installer places the prediction model for you — it joins the shipped parts with the script
  in `data/model/` and puts the file in `~/.config/ibus-mangrs/` (it used to skip the step
  silently, so the suggestion strip stayed emoji-only after a fresh install).
- Custom shortcuts can drive the experimental switches that are on (suggestion strip, the two
  word keeps, shorthand for valid words only, the two delays). They appear in the function picker
  only while the switch is on and the experimental master switch is open; with the master switch
  closed the key does nothing. They never join the panel menu.
- Every suggestion you pick is remembered and preferred next time, with no switch of its own:
  learning rides "Gợi ý từ (n-gram)". A pick bumps that word's count (and the word-after-word
  pair) in two 0600 files under the config folder, and picked words rank higher inside their own
  language band — never above the Vietnamese band. Password and PIN fields never learn (and keep
  the suggestion strip quiet). "Xoá dữ liệu đã học" moved to "Cài đặt khác" → "Nâng cao", and
  asks before deleting both files.
- Every suggestion you pick is remembered and preferred next time, with no switch of its
  own: learning rides "Gợi ý từ (n-gram)". A pick bumps that word's count (and the
  word-after-word pair) in two 0600 files under the config folder, and picked words rank
  higher inside their own language band — never above the Vietnamese band. Password and PIN
  fields never learn (and keep the suggestion strip quiet). "Xoá dữ liệu đã học" moved to
  "Cài đặt khác" → "Nâng cao", and asks before deleting both files.

### Changed

- The emoji menu at the caret now names rows in words instead of shortcodes (`😃 grinning face with
  big…`), ranks the closest match first (typing "meo" leads with the cat faces, "cuoi" with the
  plain "cười"), and its hint line shows the page, the result count, and a clear "no match" line
  instead of a bare counter.
- The mode menu at the caret hints its own keys (`firefox · Gạch chân · ↑↓ rồi Enter`) instead of a
  bare "app — mode" line.
- The two pacing rows in "Tinh chỉnh" both carry a title now ("Nhịp gõ phím ảo", "Độ trễ Flow"),
  the column labels are one short word each with the explanation as a tooltip, and "ms" moved into
  the group description instead of repeating on every column. Their caption columns share one
  width, so the knob pairs line up between the rows.
- The row ⋮ menus in "Menu panel" and "Luật theo app" now list their items left-aligned like every
  other popover list, and the menu's add-into item is called "Thêm" instead of "Thêm vào đây…".
- The panel menu's display-mode group lists all five modes; a file still carrying the old
  four-entry default is upgraded on load, a list you trimmed yourself stays as it is.
- The Hotkeys tab's values ("Chưa gán" or the keycaps) sit in one fixed, right-aligned column
  instead of each hugging its own text width, so no assigned shortcut jumps to the left of its row.
- The learned-data tooltips now read "gợi ý đã chọn" instead of "gợi ý anh chọn".
- "Khởi động lại IBus" is an ordinary amber button instead of a blue pill, and it now asks first:
  the dialog warns that unsent text in open windows is lost.
- The debug-mode confirmation button is red instead of accent-coloured, so switching logging on
  reads as a warning: the log can hold typed text and keystrokes.
- Sidebar icons: "Cài đặt nâng cao" now shows a gear, "Luật theo app" a pair of overlapping
  windows, and "Menu panel" a list, so the three tabs read apart at a glance.
- Tabs renamed: "Dấu và tự động" is now "Dấu & Chính tả", "Menu trên panel" is now "Menu panel",
  and the Tuning tab's first group reads "Nhịp gõ & độ trễ uinput". The Backspace-tone and caret
  navigation rows moved from the tone tab into Tuning, under "Dấu & điều hướng".
- The GNOME app-grid entry is now called just "MăngRS", matching the window title.
- Row titles and subtitles in the settings window now name what each feature does: the stray-typed
  "Tự viết động hoa" is fixed, the two copied "Chọn vị trí áp dụng" subtitles under W and [ ] became
  real examples, and jargon rows (n-gram, backend, echo, uinput) read as plain Vietnamese.
- Every tooltip in the settings window is now one or two short plain sentences, without the em
  dashes and drawn-out technical wording; the debug and extension dialogs and the row subtitles use
  the same tone.
- Switches on the experimental tab turn amber when on, like the tab's badge, instead of the
  theme's blue: the colour was attached to the row, so the merged rows' switches never got it.
- The experimental tab's badge now reads "[Thử nghiệm]" in front of the feature's title on the same
  line (amber, as before), instead of a second line under the description.
- Row descriptions under every switch are now one short line (at most 40 characters); the full
  instruction moved into the row's tooltip, so no setting wraps onto a second line and hides the
  switch below it. Rows that had no tooltip ("Phím tắt chọn luật theo app", "Phím tắt mở bảng
  emoji", "Thông báo nhanh", "Xoá dữ liệu đã học", "Xóa dấu bằng Backspace") got one.
- Every settings section now shows only its title; the line that explained it ("Kiểu đặt dấu trên
  nguyên âm" under "Dấu thanh", and so on) is a tooltip on the title instead, so the headers no
  longer eat a second line. Section titles containing "&" ("Sao lưu & khôi phục") were missed by
  the first pass; the title match now accepts the escaped form.
- The "Cài đặt khác" tab is now "Cài đặt nâng cao".
- The three debug switches are one "Chế độ gỡ lỗi" switch. Turning it on asks first, with two
  checkboxes for the finer tiers — "Log nội dung" (the text being typed) and "Keyloger" (every key
  press), both off unless picked and remembered for next time; the row then says what it is
  recording. Turning it off is immediate.
- "Thử luật" is gone from the "Luật theo app" tab: the app-name box and its verdict row were rarely
  useful, and the rule list above already shows the order that decides.
- "Chế độ gõ hiển thị" is gone from the settings: the five display modes always show in the mode
  picker, the panel menu, the mode hotkey and the per-app rules, so there is nothing left to hide.
- The experimental rows "Thêm ký tự giữ nguyên dấu" and "Viết hoa sau ký tự thêm" are gone, with the
  code behind them: a word keeps raw typing only after real URL evidence (`https://`, `www.`) and
  capitalizing stays after `. ! ?` and Enter, as shipped.
- "Kiểu hiển thị gợi ý" is gone from the settings: while word suggestions are on, the word you are
  typing now always shows inside the field (like the older engines) and the strip sits beside it,
  instead of a floating box that mirrored the word.
- The settings window stopped stuttering while you turn a knob or type a number: every change used
  to rewrite all four settings files on the spot, the personal dictionary included (~8 ms per step
  at 20 000 words, more as it grows). Changes are now saved once per burst, and a save rewrites
  only the list you actually edited.
- The suggestion strip now works with every input method: VNI, VNI France, Telex + VNI and the
  Microsoft layout used to keep it off because the selection digits fought their tone keys. Picks
  ride `Alt`+`1`-`5` and `` ` `` now, so a preset's own digit keys stay its own.
- "Điều hướng khi còn từ" offers "Chuyển ngay (mặc định)", "Nuốt phím đầu" and "Phát lại phím";
  "Backend ưu tiên" offers "Tự động", "Uinput", "Xtest", "Wlroots" and "Libei" — the choices'
  meanings sit in the row's tooltip instead of the labels.
- "Nhịp uinput (ms)" loses its first knob: "Nhịp gõ chữ" set a delay between typed characters that
  no code path ever used — the word reaches the app as one IBus commit, and only Backspace is a real
  key, so the pause never applied. The two knobs that do work ("Nhịp xoá lùi", "Độ trễ sau từ")
  stay, and the row's default caption now lists the two.

### Fixed

- The "Độ trễ Flow" row no longer renders taller than the "Nhịp gõ phím ảo" row above it; both are
  55px and their columns sit centred.
- Modifier-only shortcuts (Ctrl+Shift, Ctrl+Alt) show as keycaps with the "+" between them and the
  same padding and 6px gaps as a normal combo, so "Ctrl + Shift" lines up with "Ctrl + Alt + V"
  instead of the raw text "Shift+Control". The capture dialog shows them the same way.
- Picking a suggestion right after Backspace works again: with the word already on screen (Flow) the
  pick used to glue the candidate onto it (`xin chao`, space, Backspace, `Alt+1` gave `xin chaochào`)
  or do nothing at all. The strip and the pick now read the same word, so the candidate replaces it
  (`xin chào`).
- Picking a suggestion with `Alt`+1..5 while the word sits in the application (Flow) no longer
  scrambles the sentence (`xin chao` then `Alt+1` gave `xin chaochào`): the deletes the pick sends
  arrived with Alt still held, and the application dropped them as `Alt+Backspace`. The pick now
  waits for Alt to go up. The `` ` `` pick was never affected.
- Suggestion picks now really reorder the Vietnamese suggestions: the learning bonus was added to
  model counts in the hundreds of thousands, so 50 picks of `chị` moved it nowhere. Each pick now
  multiplies the word's score (+5%), so 3 picks lift it three places and 20 picks ten, while a word
  the model sees far more often keeps its lead.
- The suggestion strip no longer lingers past the word: a second space, a full stop or a comma used
  to leave the next-word list showing for a sentence the text had already moved on from. Only the
  space that ends a word keeps it, and the next typed letter brings it back.
- Picking a suggestion now closes the strip: after choosing the word offered for a landed one
  (`xin ` → `chào`), the list of what follows that word used to appear immediately under it. The
  next typed letter brings the strip back as usual.
- The suggestion strip no longer stays up with the word erased: deleting back to an empty input box
  used to leave the next-word list showing under nothing (`xin ch` then two Backspaces listed `lỗi`,
  `được`, `phép`). Erasing now closes the strip and the list comes back with the next letter.
- Turning the experimental tab's master switch off and on again no longer resets the three switches
  above the gate's value rows ("Gợi ý từ khi gõ", "Giữ từ khi gõ thêm phím lạ", "Giữ phím lặp nguyên
  bản"): the save that runs while the gate is off kept the file's values for the other experimental
  rows but overwrote these three with defaults.
- The dropdown lists under "Luật theo app" (apps seen so far) and under Menu panel's "Thêm mục" now
  read from the left edge; the stock button centered every name, so the list looked like a column of
  pills.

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

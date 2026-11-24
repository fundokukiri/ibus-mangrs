# Changelog

All notable, user-visible changes to ibus-mangrs (MăngRS) are documented here, newest first.
The project versions independently of `bamboo-core`; each release gets a tag `ibus-mangrs-<version>`.
Only the two most recent released versions are kept here, each as a brief summary — older
releases live in the git tags and on the GitHub releases page. Detailed round-by-round
debugging history lives in `DEVLOG.md` (internal).

## [v1.2.8] - 24/11/2026

A settings-window and caret-menu release. The suggestion strip ranks candidates by how common
the model says they are, follows the word that just landed, learns from your picks and works
with every input method; its experimental switches can take custom shortcuts. The settings
window drops the switches nobody used, merges the debug switches and the time and date formats,
names rows and tooltips in plain Vietnamese, and gains modifier-only keycaps and one right-aligned
shortcut column. Both caret menus read in words and rank the closest match first. Fixed: picks
right after Backspace no longer glue or scramble words, the strip no longer lingers past the
word, and the experimental gate keeps its values.

### Added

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

### Fixed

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

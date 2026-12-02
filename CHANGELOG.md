# Changelog

All notable, user-visible changes to ibus-mangrs (MăngRS) are documented here, newest first.
The project versions independently of `bamboo-core`; each release gets a tag `ibus-mangrs-<version>`.
Every released version is kept; a bump summarises the version it replaces and leaves the older ones untouched.
Detailed round-by-round debugging history lives in `DEVLOG.md` (internal).

## [Unreleased]

### Changed

- Ba công tắc thử nghiệm đổi tên cho dễ hiểu, chỉ đổi chữ hiển thị (khoá cấu hình và hành vi giữ nguyên):
  "Flow: vá trong một khung" thành "Đổi dấu không nháy (Flow)", "Giữ từ khi gõ thêm phím lạ" thành
  "Giữ từ khi gõ thêm phím", "Giữ phím lặp nguyên bản (Flow)" thành "Giữ phím lặp như bàn phím thường".
  Tooltip viết lại theo cái người dùng thấy: gửi một lượt nên không thấy chữ bị xoá dở, tùng + g ra
  tùngg, giữ o ra oooo. Nhãn trong menu IBus của công tắc giữ phím lặp cũng đổi theo.

### Fixed

- Tính năng thử nghiệm `keep_composed_words` ("Giữ từ khi gõ thêm phím lạ") biến từ tiếng Anh thành chữ
  Việt sai: gõ `sort` ra `sỏt`, `soft` ra `sòt`, `cart` ra `cảt`. Giờ phụ âm cuối hợp lệ của tiếng Việt
  (`c`, `m`, `n`, `p`, `t`) đứng sau nguyên âm thì từ được trả về đúng như đã gõ, còn các ca tính năng
  sinh ra để giữ (`tùng` + `g` → `tùngg`, `í` + `q` → `íq`) giữ nguyên. Tắt tính năng thì hành vi không đổi.

- Flow lặp chữ khi ứng dụng hiển thị chậm hơn nhịp gõ: gõ `hieenj` ra `hiêên`, `giaais` ra `giaaiss`.
  Engine gửi lại đúng đoạn vừa gửi vì báo cáo màn hình của ứng dụng còn cũ hơn cụm phím đang trên
  đường tới nó; giờ cụm vừa gửi được coi là đang bay nên không bị gửi lại.

- Flow có thể ăn mất một chữ khi đổi dấu: gõ `hieenj` ra `hện` thay vì `hiện`. Ngay sau khi engine gửi
  ký tự vừa gõ, lần xoá kế tiếp tính theo màn hình engine *tự cho là* đã có ký tự đó, trong khi ứng
  dụng chưa nhận, nên xoá quá một ký tự. Giờ số ký tự xoá lấy theo báo cáo của chính ứng dụng, nên
  mọi từ đều đúng dù cụm phím đã gửi hay chưa.

- Flow bật nút thử nghiệm `flow_atomic_rewrite` có thể ăn chữ rồi lặp chữ: gõ `các` ra `xin chào ácác`.
  Lượt gõ vừa gửi một cụm ký tự lại gửi luôn lệnh xoá, mà lệnh xoá đi đường khác và tới ứng dụng trước
  cụm ký tự kia; giờ lượt nào vừa gửi cụm ký tự thì lượt đó không gửi lệnh xoá, từ đó gõ lại bình thường.

- Cùng một từ, cùng phím, nhưng ra hai chữ khác nhau tuỳ nhịp gõ: gõ `cauj` lúc ra `cạu` lúc ra `cậu`,
  `tieengsj` lúc ra `tiệng` lúc ra `tiếng`. Gõ đôi phím dấu rồi gõ dấu cách còn có thể đè chữ mới lên
  chữ cũ (`câujaaujj`). Giờ từ có phím đôi giữ nguyên dạng đã bỏ dấu (`caaujj` → `câuj`, như
  `pussh` → `push`) và không bị viết lại ở cuối từ.

### Fixed

- With the experimental "Flow: vá trong một khung" switch on, a word typed in a Chrome page could come
  out with a letter doubled or left over (`các cậu` became `các cauậu`): the browser reports its own
  widget instead of the page, so the protocol delete never reached the text while the replacement was
  written anyway. A word now keeps one rewriting route from start to finish, and a client whose report
  does not hold our own word, or that already swallowed a delete, never gets the protocol route.

### Added

- An experimental switch "Flow: vá trong một khung" (tab "Thử nghiệm", off by default): in Flow, a mark
  typed, changed or restored reaches an application that reports the text around the caret in one step,
  so the screen no longer flashes through the half-deleted word (`chaof` goes straight to `chào`), and
  the Backspace restore no longer waits for the key to come up. Terminals and canvas editors, which
  report nothing, keep the old behaviour.

## [v1.3.1] - 02/12/2026

"Sửa dấu từ đã gõ" arrives as an experimental row in "Thử nghiệm": put the caret inside or after a word
already on screen and type a tone key to repair that word's mark in place, the same key again to take it
off, and an optional third choice that walks the caret to the end of the line afterwards. The two
restore switches merged into one, "Khôi phục từ không phải tiếng Việt"; "Xóa dấu bằng Backspace" gained a
fourth choice, "Xóa cả chữ, hoàn dấu"; every app rule can now carry its own copy of the whole "Tùy chỉnh
gõ" table; "Gõ tắt", "Bảng emoji riêng" and "Từ điển của tôi" were rebuilt as one shared editor; the
browser address-bar repair ships on; and Flow's Backspace now restores a removed mark and recomposes the
words the other modes recompose.

### Added

- "Sửa dấu từ đã gõ", an experimental row in "Thử nghiệm" with three choices: "Tắt", "Sửa dấu", and
  "Sửa dấu + về cuối dòng". Put the caret inside or right after a word already typed — with an arrow
  key or a click — and type the tone key to fix the whole word instead of starting a new one (`chao` +
  `f` gives `chào`, `chào` + `s` gives `cháo`), and the same tone key again takes the mark off. Only
  the mark changes, never the letters; the third choice then moves the caret to the end of the line so
  the sentence can be typed on. "Tắt" leaves typing exactly as before. It needs an application that
  reports the text around the caret; that leaves out canvas editors such as Google Docs (Chrome
  reports their whole document as a selection, or a lone `_`) and terminals, and the Microsoft layout
  and VNI-French presets keep plain typing.
- "Trả lại phím khi gõ sai" and "Khôi phục từ nước ngoài" are one switch now, named "Khôi phục từ
  không phải tiếng Việt": a stray syllable and
  a foreign word both come back as the keys typed, and the settings window writes both saved values
  together so a file can never hold one on and the other off. A word added to "Từ điển của tôi" keeps
  its composed form.
- Fixed: an English word whose mark bamboo dropped mid-word came out Vietnamese ("deepseek" gave
  "dépeek", "deep" then "see" gave "dêp sê"): the Backspace mark-restore added in this release marked
  the word as "the user undid a mark", which exempts it from the raw-key restore. Only a tone key undone
  on its own exempts a word again.
- A fourth choice for "Xóa dấu bằng Backspace": "Xóa cả chữ, hoàn dấu". It deletes a visible
  character per Backspace like "Xóa cả dấu và chữ", except right after a key took a mark off: then one
  Backspace brings the mark back, and the following ones delete a character at a time. That covers a
  tone (`chào` + `f` shows `chaof`, then `chào`, `chà`, `ch`, `c`), a tone under a modified letter
  (`cậu` + `j` shows `câuj`, then `cậu`, `cậ`), and a letter modifier (`ấm` + `a` shows `áma`, then
  `ấm`, `ấ`).
- The `Shift+~` app menu ends with a sixth row, "Tùy chỉnh", numbered like the others: the digits
  still pick the display modes, `6` opens that row, and so do a click and the arrows with Enter. It
  opens the app's timing window by itself — the settings window does not open with it.
- The emoji picker's shortcut is now `Ctrl+`` ` (grave) instead of `Ctrl+~`: the old default needed
  Shift on a US layout. The settings window and the debug dump show the new binding, and a config
  file still carrying the shipped `Ctrl+~` is moved over on the next start — a binding you picked
  yourself is left alone.
- "Chờ phím ảo quay về" and "Tự chốt từ khi ngừng gõ" no longer depend on the Thử nghiệm master
  switch: their rows in "Tùy chỉnh gõ" stayed greyed out and impossible to toggle while it was off.
  Each one's own switch is now the only thing that turns it on or off.
- "Chế độ thích ứng" left the Thử nghiệm tab for "Tùy chỉnh gõ" and is on by default: when an injected
  Backspace comes back late — a busy machine or a slow app — the wait before the word is delivered
  grows on its own in 5 ms steps up to 30 ms, and shrinks back after a run of calm typing. The number you set
  in "Tinh chỉnh" stays the minimum, whether it is the shared value or a per-app one. It only reacts
  to late echoes: an app that never echoes keys teaches it nothing. It learns per app, measures the
  round trip from the first key of a rewrite, ignores single-key rewrites as jitter, and never pushes
  a single wait past 200 ms. Turning the switch off returns every timing to exactly the configured
  value. With debug logging on, every change writes one `adapt` line, and the Debug tab shows the
  newest one as "Chờ thêm khi máy chậm".

- "Gõ tắt", "Bảng emoji riêng" and "Từ điển của tôi" were rebuilt as one shared editor: a section
  header with the real item count and an "Mở tệp" button, a "Bảng | Văn bản" switch, a search field,
  a "Trùng" filter for the two-column tables, an add row of `[khoá] [nội dung] [Thêm]` that takes
  Enter and keeps the caret, and rows shown as standard settings rows (monospace key, "Trùng" mark, a
  round delete button). An empty list now explains what to put there instead of showing a blank card,
  and the "Định dạng giờ & ngày" preview ticks with the clock. A row added or deleted from the table
  is saved at once — it never touches the text box, whose focus-leave used to be the only save
  trigger, so added rows vanished when the window was closed. Switching the window to English no longer
  leaves these tables in Vietnamese: their text keys sat inside the wrong table, so every lookup fell
  back to the Vietnamese default. The add fields on those tables now stay hidden behind a "Thêm" button in
  the toolbar and only appear when it is pressed, in a padded card of their own. Pressing the "+" button on those tables now opens the same kind of popup as "Khôi phục mặc định?" in
  "Nâng cao" — about a tenth wider than that one — with the key/value fields inside and "Huỷ" / "Thêm"
  along its bottom.
  inside the page. The "Trùng" filter button
  is gone: adding a key that is already in the list now shows a toast "Khoá này đã có rồi" and marks the
  field instead of appending a row the engine ignores.

- Each app rule's "Tùy chỉnh" window now holds more than timings, grouped and named exactly like the
  settings window it mirrors — Cách gõ, Dấu & Chính tả, Dấu & điều hướng, Nhịp gõ, plus Thử nghiệm
  for the trial features. Its menus read the same item lists as the settings window,
  word for word and in the same order (the item names used to be typed by hand, so they drifted). Every menu shows the answer in force, picking the shared
  value again drops the override, a "Modify" mark sits on rows that differ from the shared value, and
  "Bỏ riêng cho app này" at the bottom clears the whole block and the rows jump back to the shared
  answers on the spot (before, the window looked untouched until it was closed and reopened). The trial rows stay locked while the
  Thử nghiệm switch is off, since nothing they set could apply. "Áp dụng bộ cài này cho app khác" at
  the very bottom takes another app's block into this one.
- Each app rule now offers "Tùy chỉnh" in its ⋮ menu: the same ten timings as the
  "Tinh chỉnh" tab, but applied to that app alone, so a slow Chrome and a fast terminal no longer
  have to share one pacing. A switch left off means "use the shared value"; turning it on makes the
  number win for that app only. The values live in `config.toml` as `[app_tuning."chrome"]` with
  just the keys the app changes — two lines per tuned app, nothing at all for the rest, and clearing
  the last switch removes its block. Deleting a rule deletes its numbers with it (undo restores
  both). The window is titled "Tùy chỉnh riêng cho <app>", carries a normal header bar with the
  close button, and Esc closes it too. Verified by unit and GUI tests only; not yet tried in a live
  app session.
- A number typed in that per-app window is kept when the window is closed: it used to be lost if you
  edited it last and closed straight away, because the popup writes on a short delay and the
  standalone popup quits the moment it closes. The window now commits the box and writes before it
  closes, so reopening shows the number you typed.
- Turning every switch off in that window really does remove the app's numbers from
  `config.toml`: the save merges unknown keys into the file, so the emptied table used to be kept and
  the app stayed slow (a 5000 ms delay kept applying) even after the switch was off.
- A per-app answer for a trial feature (Gõ tắt thắng từ, Giữ từ, Giữ phím lặp, Gợi ý từ) now applies
  even while the Thử nghiệm switch is off: those rows looked settable but changed nothing, because the
  closed gate overwrote the shared value and the app's own answer with it.

### Changed

- The date & time format menus now list a concrete example instead of strftime codes like `%H:%M`,
  and the example is the current moment (`14:31`, `05/03/2026`, `2026-03-05`), rebuilt each time the
  window opens. The line under the menus still shows the real thing as you pick, and a format typed
  by hand keeps working and shows itself in the list.
- The "Tinh chỉnh" tab is now "Tùy chỉnh gõ" (EN "Typing tuning"), beside the per-app "Tùy chỉnh"
  window it mirrors.
- The "Luật theo app" tab is now simply "Ứng dụng": the page is where each app gets its input mode
  and its own timings, so the shorter name says what it holds.
- "Chờ sau dấu ·" is the one timing the per-app window does not offer: it belongs to a single
  address-bar style, so it stays a shared value in the "Nhịp gõ" table and cannot be overridden
  per app.
- "Tinh chỉnh" moved up the sidebar: it now sits right below "Dấu & Chính tả" instead of down with the
  advanced pages, so the timing table is next to the tone options it tunes. The `Alt+N` numbering
  follows the new order, and the emoji page's "Phím tắt mở bảng emoji" shortcut still lands on
  "Phím tắt".
- A fresh install now arrives with "Sửa lỗi gõ trong ô địa chỉ" on, style "Xoá thẳng", instead of
  "Tắt": typing in a browser's address bar no longer comes out as `oỏ` before anyone finds the
  setting. An existing `config.toml` keeps whatever it already says.
- Two combo labels lost their parenthetical: "Gạch chân (preedit)" is "Gạch chân" and "Chuyển ngay
  (mặc định)" is "Chuyển ngay", in the settings window and the panel menu alike.
- In the "Nhịp gõ" table, "Chờ phím ảo quay về" and "Tự chốt từ khi ngừng gõ" fade as a whole row while
their own switch is off, the way "Chờ sau dấu ·" fades when another address-bar style is picked; the
switch itself stays clickable, so the feature can still be turned back on.

### Fixed

- In Flow, with "Xóa cả chữ, hoàn dấu" chosen, a Backspace after a removed mark sometimes lost
  the mark for good (`cậu` gave `câu`, `đồng` gave `đông`): Flow's own rewrite forgets which key undid
  the mark, so the restore never ran. Preedit, Surrounding and ForwardBackspace were unaffected.
- In Flow a Backspace kept the letters it deleted while the other modes recomposed them: `push`
  plus Backspace now gives `pú` in Flow too, as Preedit, Surrounding and ForwardBackspace do.

- With the "Dấu chấm (·)" address-bar fix, the dot now clears the browser's inline suggestion before the letters are removed, and the removal then
  uses real key presses instead of the protocol delete: Chrome used to drop the suggestion together with one of the typed letters. "Xoá thẳng" and
  devices outside the browser family keep the old behaviour, and with the address-bar fix off nothing changes.

- The first letter of a word could disappear in Chrome's address bar when a mark was changed while
  its inline suggestion was showing: the suggestion went away together with the letters the engine
  asked to delete, and the engine kept counting the letter that was gone, so the rest of the word
  stayed one character short — in Flow, Surrounding and ForwardBackspace alike, with the
  "Dấu chấm (·)" and "Xoá thẳng" address-bar fixes, never with the fix off. The engine now adopts the
  text the application actually holds and keeps typing from it.

- The "Sửa lỗi gõ trong ô địa chỉ" picker in "Tinh chỉnh" could not be changed back after it was set
  to "Tắt" with "Tính năng thử nghiệm" off: the row still belonged to the closed gate, so it greyed
  out and stayed there. The address-bar fix is a shipped setting now, always selectable and saved
  whatever that master switch says.
- The row that sets the pause after the `·` marker dims as a whole row, like the gated rows of the
  same table, while the address-bar style is "Tắt" or "Xoá thẳng"; only the number used to grey out,
  which read as a broken row instead of one that does not apply.

- Holding Backspace in Firefox stopped deleting after one character, in Preedit, Surrounding and
  ForwardBackspace alike: the field was emptied, then each further press was handed to the session's
  own pass-through, which that window ignores while the key is held (`Xin chào các bạn` kept its
  text through 86 presses). The engine sends those repeat presses itself now, through the transport
  measured to reach the window, in a terminal and in Firefox. "Tinh chỉnh" ends with the switch
  "Gửi phím lặp khi giữ Backspace", on by default.

## [v1.2.9] - 28/11/2026

Surrounding mode learned to type Vietnamese in Google Docs on Chrome and in a Wayland terminal the
compositor relays as its own context (the finished word waits 15 ms for the key press, the terminal gets
the forwarded transport, and Backspace in a document deletes one character per press). "Tinh chỉnh"
listed every value the typing modes read in one table, "Nhịp gõ", with shipped defaults, per-row
tooltips, a filter and resets, and four values that were fixed in the code became adjustable. The
"Gỡ lỗi" log kept following new lines after a long session, and a held Backspace kept deleting in a
relayed window.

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

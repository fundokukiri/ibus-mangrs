# Changelog

All notable, user-visible changes to ibus-mangrs (MăngRS) are documented here, newest first.
The project versions independently of `bamboo-core`; each release gets a tag `ibus-mangrs-<version>`.
Only the two most recent released versions are kept here, each as a brief summary — older
releases live in the git tags and on the GitHub releases page. Detailed round-by-round
debugging history lives in `DEVLOG.md` (internal).

## [v1.2.7] - 23/11/2026

The suggestion strip arrives as an experimental feature: while a word is in flight a floating
box shows it with a five-slot page of candidates ranked by how common the model says they are,
single words and compounds together, a keyword emoji taking the last slot — picked with `` ` ``
or `Alt`+`1`-`5`, chained after a landed word with what most often follows it, and able to
learn from your picks. Spelling grows the
"Âm cuối mở rộng" and "Âm đầu mở rộng" switches, plus the experimental "Giữ từ khi gõ phím
lạ", "Giữ phím lặp nguyên bản (Flow)" and "Backend ưu tiên". The emoji picker gains all 259
country flags and phrase-shaped search, and lists emoji only. Fixed: a client without preedit
capability no longer loses tone marks (the automatic mode keeps the forwarded Backspace
transport), apps on the real-key path (Sublime, XWayland) type tone marks again after a
replugged keyboard, a dropdown no longer hovers the row under the cursor unprompted, toggling
a setting no longer freezes the settings window, words past 32 transformations keep composing,
and a word-start `w` types `ưo` with "W thành ư" on "mọi vị trí".

### Added

- The "Gõ tắt" tab keeps the time and the date format on one row, two dropdowns side by side
  with a live example under the title ("11:23 · 24.11.2026") instead of two separate rows.
- The installer places the prediction model for you — it joins the shipped parts with the
  script in `data/model/` and puts the file in `~/.config/ibus-mangrs/` (it used to skip the
  step silently, so the suggestion strip stayed emoji-only after a fresh install).
- Every suggestion you pick is remembered and preferred next time, with no switch of its
  own: learning rides "Gợi ý từ (n-gram)". A pick bumps that word's count (and the
  word-after-word pair) in two 0600 files under the config folder, and picked words rank
  higher inside their own language band — never above the Vietnamese band. Password and PIN
  fields never learn (and keep the suggestion strip quiet). "Xoá dữ liệu đã học" moved to
  "Cài đặt khác" → "Nâng cao", and asks before deleting both files.

- Experimental "Gợi ý từ (n-gram)" on the "Thử nghiệm" tab — the two suggestion switches are
  one now: while a word is in flight, a floating input box opens above the caret, the
  word-in-flight shows in the box's input line and in the app's own field, with the
  prediction model's suggestions under the box. The very first letter already
  opens the list; its first page holds the five most common candidates the model knows for
  what you typed, single words and compounds ranked on one scale, with a matching emoji
  always taking slot 5 (`sinh` leads with `sinh viên`; `h` shows `học`, `học sinh`,
  `học sinh giỏi`, `họ`, `họ là`); after a word lands with a
  space the strip stays open with the words that most often follow it (`xin ` offers
  `chào`), and the next letter rebuilds the list from both that letter and the word before —
  narrowed to what the model has actually seen after that word (`xin ` then `c` offers `cho`,
  `cảm`, `cấp`, `chào`, never an unrelated candidate).
  English words join on a plain-ASCII prefix (`hel` offers `hello`) and emoji arrive through
  their keywords (`meo` shows the cat faces, up to 3). The `` ` `` key takes the first slot
  (press it twice for a literal `` ` ``: the first press picks, the second types; `Shift` +
  `` ` `` with `~` behaves the same), `Alt`+`1`-`5` a chosen one, and a mouse click works too —
  a bare digit now types into the word instead of picking. The word lands followed by a space, ready for the next one (a Backspace takes the space
  back first) — the popup's prev/next buttons or `Ctrl+,`/`Ctrl+.` page the list, the arrows
  keep their caret role, `Escape` dismisses it for the word. A display combo on the row
  picks where the word shows — "Cả khung gợi ý và ô soạn" (shipped default, the word in
  both) or "Chỉ ô soạn" (the classic inline preedit beside the strip); the navigation keys
  are identical either way. It
  serves every mode with a working delete transport — Preedit plus Surrounding, Forward
  Backspace and Flow, where a pick erases the word the field already holds through that
  mode's own transport first; modes without a transport keep the strip off. Telex, Telex 2,
  Telex W and VIQR presets only (the other presets use the digits as tone keys). The
  dictionary answers only where the model is blind: a prefix no model word starts with is a
  mistyped word, and the built-in syllable table offers its one-letter neighbours (`sinhh`
  finds `sinh`). Needs the prediction model file installed; without one the syllable table
  and the emoji keywords still open the strip. Off by default behind "Bật thử nghiệm"; not yet verified in real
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

- The emoji menu at the caret now names rows in words instead of shortcodes
  (`😃 grinning face with big…`), ranks the closest match first (typing "meo" leads with the cat
  faces, "cuoi" with the plain "cười"), and its hint line shows the page, the result count, and a
  clear "no match" line instead of a bare counter.
- The mode menu at the caret hints its own keys (`firefox · Gạch chân · ↑↓ rồi Enter`) instead of a
  bare "app — mode" line.
- The two pacing rows in "Tinh chỉnh" both carry a title now ("Nhịp gõ phím ảo", "Độ trễ Flow"),
  the column labels are one short word each with the explanation as a tooltip, and "ms" moved into
  the group description instead of repeating on every column.
- The row ⋮ menus in "Menu panel" and "Luật theo app" now list their items left-aligned like every
  other popover list, and the menu's add-into item is called "Thêm" instead of "Thêm vào đây…".
- The panel menu's display-mode group now lists all five modes; a file still carrying the old
  four-entry default is upgraded on load, a list you trimmed yourself stays as it is.
- Custom shortcuts can now be assigned to the experimental switches that are on (suggestion strip,
  the two word keeps, shorthand for valid words only, the two delays). They appear in the function
  picker only while the switch is on and the experimental master switch is open; with the master
  switch closed the key does nothing. They never join the panel menu.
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
- Switches on the experimental tab turn amber when on, like the tab's badge, instead of the theme's
  blue: the colour was attached to the row, so the merged rows' switches never got it.
- The experimental tab's badge now reads "[Thử nghiệm]" in front of the feature's title on the same
  line (amber, as before), instead of a second line under the description.
- Row descriptions under every switch are now one short line (at most 40 characters); the full
  instruction moved into the row's tooltip, so no setting wraps onto a second line and hides the
  switch below it. Rows that had no tooltip ("Phím tắt chọn luật theo app", "Phím tắt mở bảng
  emoji", "Thông báo nhanh", "Xoá dữ liệu đã học", "Xóa dấu bằng Backspace") got one.
- Every settings section now shows only its title; the line that explained it ("Kiểu đặt dấu trên
  nguyên âm" under "Dấu thanh", and so on) is a tooltip on the title instead, so the headers no
  longer eat a second line. Section titles containing "&" ("Sao lưu & khôi phục") were missed by
  the first pass: their description stayed visible; the title match now accepts the escaped
  form.
- The "Cài đặt khác" tab is now "Cài đặt nâng cao".
- The three debug switches are one "Chế độ gỡ lỗi" switch. Turning it on asks first, with two
  checkboxes for the finer tiers — "Log nội dung" (the text being typed) and "Keyloger" (every
  key press), both off unless picked and remembered for next time; the row then says what it is
  recording. Turning it off is immediate.
- "Thử luật" is gone from the "Luật theo app" tab: the app-name box and its verdict row
  were rarely useful, and the rule list above already shows the order that decides.
- "Chế độ gõ hiển thị" is gone from the settings: the five display modes always show in the
  mode picker, the panel menu, the mode hotkey and the per-app rules, so there is nothing left
  to hide.
- The experimental rows "Thêm ký tự giữ nguyên dấu" and "Viết hoa sau ký tự thêm" are gone,
  with the code behind them: a word keeps raw typing only after real URL evidence (`https://`,
  `www.`) and capitalizing stays after `. ! ?` and Enter, as shipped.
- "Kiểu hiển thị gợi ý" is gone from the settings: while word suggestions are on, the word you
  are typing now always shows inside the field (like the older engines) and the strip sits beside
  it, instead of a floating box that mirrored the word.
- The settings window stopped stuttering while you turn a knob or type a number: every
  change used to rewrite all four settings files on the spot, the personal dictionary
  included (~8 ms per step at 20 000 words, more as it grows). Changes are now saved once per
  burst, and a save rewrites only the list you actually edited.
- The suggestion strip now works with every input method: VNI, VNI France, Telex + VNI and the
  Microsoft layout used to keep it off because the selection digits fought their tone keys.
  Picks ride `Alt`+`1`-`5` and `` ` `` now, so a preset's own digit keys stay its own.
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
- "Điều hướng khi còn từ" offers "Chuyển ngay (mặc định)", "Nuốt phím đầu" and "Phát lại
  phím"; "Backend ưu tiên" offers "Tự động", "Uinput", "Xtest", "Wlroots" and "Libei" — the
  choices' meanings sit in the row's tooltip instead of the labels.
- "Nhịp uinput (ms)" loses its first knob: "Nhịp gõ chữ" set a delay between typed
  characters that no code path ever used — the word reaches the app as one IBus commit, and
  only Backspace is a real key, so the pause never applied. The two knobs that do work
  ("Nhịp xoá lùi", "Độ trễ sau từ") stay, and the row's default caption now lists the two.
- The two merged knob rows on "Tinh chỉnh" ("Nhịp uinput (ms)" and the Flow delays) now
  share one column width, so the caption-plus-input pairs line up between the rows instead
  of each row starting at its own x.
- The two Flow delay knobs on "Tinh chỉnh" take the pacing row's caption layout with
  shorter names ("Dấu từng bước (ms)", "Hoàn dấu sau Backspace (ms)"), and every numeric
  input in the settings window now renders at the same width.
- The emoji picker lists emoji only: 339 rows that are punctuation, math operators, plain
  text arrows or obsolete currency signs are gone (they never had the Unicode Emoji
  property), while the keycap digits and the other true emoji stay.

### Fixed

- The "Độ trễ Flow" row no longer renders taller than the "Nhịp gõ phím ảo" row above it; both
  are 55px and their columns sit centred.
- Modifier-only shortcuts now use the same keycap padding and the same 6px gaps as a normal
  combo, so "Ctrl + Shift" lines up with "Ctrl + Alt + V" instead of looking cramped.
- Modifier-only shortcuts now show the "+" between their keycaps, like a normal combo
  (Ctrl + Shift instead of Ctrl Shift).
- Modifier-only shortcuts (Ctrl+Shift, Ctrl+Alt) really do show as keycaps now; the earlier attempt
  reused libadwaita's `keycap` class, which only styles the shortcuts dialog and left plain text.
- Modifier-only shortcuts (Ctrl+Shift, Ctrl+Alt) now show as keycaps like every other combo
  instead of the raw text "Shift+Control"; the capture dialog shows them the same way.
- An assigned shortcut no longer jumps to the left of its row: the keycaps sit at the right edge of
  the same column as "Chưa gán" instead of starting at the slot's left.
- The shortcut values on the Hotkeys tab ("Chưa gán" or the keycaps) now sit in one fixed,
  right-aligned column instead of each hugging its own text width.
- Turning the experimental tab's master switch off and on again no longer resets the three switches
  above the gate's value rows ("Gợi ý từ khi gõ", "Giữ từ khi gõ thêm phím lạ", "Giữ phím lặp nguyên
  bản"): the save that runs while the gate is off kept the file's values for the other experimental
  rows but overwrote these three with defaults.
- The dropdown lists under "Luật theo app" (apps seen so far) and under Menu panel's "Thêm mục"
  now read from the left edge; the stock button centered every name, so the list looked like a
  column of pills.
- Flow picking a suggestion after Backspace no longer glues the candidate onto the word
  (`xin chao`, space, Backspace, `Alt+1` gave `xin chaochào`): the word was still on screen but
  the pick read the display mode from a lock the Backspace had already released, fell back to the
  settings' Preedit display and committed without erasing. The per-key display now keeps its hold
  on the word it erased, so the candidate replaces it (`xin chào`).
- A pick right after Backspace (which takes back the space that ended a word) no longer does
  nothing: the strip goes back to the word's own candidates and the pick replaces the word, so
  `xin chao`, space, Backspace, `Alt+1` now gives `xin chào` instead of leaving `xin chao`
  untouched. The strip and the pick now read the same word off the screen: the word decision is
  shared instead of taken twice from an input buffer the per-key display has already emptied.
- Picking a suggestion right after erasing back to a word no longer glues the candidate to it
  (`xin` then a pick of `xinh đẹp` gave `xinxinh đẹp`): with the word already landed by Flow's
  per-key display the pick read "nothing in flight" and appended instead of replacing.
- Picking a suggestion with `Alt`+1..5 while the word sits in the application (Flow) no longer
  scrambles the sentence (`xin chao` then `Alt+1` gave `xin chaochào`): the deletes the pick
  sends arrived with Alt still held, and the application dropped them as `Alt+Backspace`. The
  pick now waits for Alt to go up. The `` ` `` pick was never affected.
- Suggestion picks now really reorder the Vietnamese suggestions: the learning bonus was
  added to model counts in the hundreds of thousands, so 50 picks of `chị` moved it nowhere.
  Each pick now multiplies the word's score (+5%), so 3 picks lift it three places and 20 picks
  ten, while a word the model sees far more often keeps its lead.
- The suggestion strip no longer lingers past the word: a second space, a full stop or a
  comma used to leave the next-word list showing for a sentence the text had already moved on
  from. Only the space that ends a word keeps it, and the next typed letter brings it back.
- Picking a suggestion now closes the strip: after choosing the word offered for a landed one
  (`xin ` → `chào`), the list of what follows that word used to appear immediately under it.
  The next typed letter brings the strip back as usual.
- The suggestion strip no longer stays up with the word erased: deleting back to an empty
  input box used to leave the next-word list showing under nothing (`xin ch` then two
  Backspaces listed `lỗi`, `được`, `phép`). Erasing now closes the strip and the list comes
  back with the next letter.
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

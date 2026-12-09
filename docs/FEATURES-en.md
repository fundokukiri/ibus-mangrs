# Features and usage — MăngRS

Installation, troubleshooting and bug reports: [README-en.md](README-en.md). Tiếng Việt:
[FEATURES-vi.md](FEATURES-vi.md). Each section below describes what a user sees, with examples.

## Contents

- [Typing](#typing): [display modes](#display-modes) · [input methods and charsets](#input-methods-and-charsets) ·
  [typing options](#typing-options) · [backspace and tone removal](#backspace-and-tone-removal) ·
  [fixing the mark of a typed word](#fix-the-mark-of-a-typed-word-trial) · [marks per key in Flow](#per-key-marks-in-flow)
- [Customisation](#customisation): [macros](#macros) · [emoji](#emoji) · [app rules](#app-rules-per-app-display-mode) ·
  [shortcuts](#shortcuts) · [panel menu and settings window](#panel-menu-and-settings-window)
- [Advanced](#advanced): [troubleshooting](#troubleshooting) · [prediction model and updates](#prediction-model-and-updates)

## Typing

### Display modes

Five modes, one contract each (config value in parentheses; the factory default first):

| Mode (config value) | How it works |
| ------------------- | ------------ |
| **Underline** (`preedit`, default) | the word shows inline with underline, commits at word end; a click or focus change never loses the half-typed word |
| **Surrounding text** (`surrounding`) | every key commits at once; the marked tail is deleted and rewritten via `DeleteSurroundingText`, verified against the app's own text report and repaired on drift |
| **Flow** (`flow`) | raw keys are forwarded as you type; every composition-changing key applies immediately as an inline mini-burst (per-key marks); the finished word commits at word end |
| **Forward Backspace** (`forwardbackspace`) | every key commits at once; the rewrite deletes by forwarding Backspace key events through IBus; never falls back to preedit |
| **OFF** (`off`) | Vietnamese processing off; macros and auto-capitalize still work |

Switch modes from the input-source menu, the settings window's _Display mode_ row, a cycle
hotkey, or per app with **App Rules**.

All five modes are always offered: input-source menu, mode row, App Rules and the cycle
hotkey. An old config file that still carries the `visible_modes` key loads normally and the
key is ignored.

- **Flow** needs one working injection backend (the kernel's `/dev/uinput` device by default,
  or the compositor's virtual-keyboard protocol on Hyprland/wlroots); without one,
  **Forward Backspace** serves the words and the engine re-requests a backend after a cooldown.
- **Forward Backspace** needs nothing beyond IBus: its deletes travel as forwarded key events,
  so it works on the GNOME Wayland relay (where injection is banned) and in XIM clients.
- A config or rule still carrying a removed value migrates automatically on load:
  `nonpreedit` → `surrounding`, `turbo`/`select`/`smoothforward` → `flow`, `forwardselect`
  and the old `forwardkeyevent` spelling → `forwardbackspace`, `defaulttyping` → `off`,
  `auto` → `preedit`. Old files keep loading; nothing is rewritten behind the user's back.

### Input methods and charsets

**9 input methods** — Telex (`tieengs` → `tiếng`), Telex 2, Telex W (`asz` → `a`),
Telex + VNI, Telex + VNI + VIQR, VNI (`tie6ng1`), VNI (French keyboard), VIQR and the
Microsoft layout (`ti3ng8` → `tiếng`).

**11 output charsets** — Unicode (default), VNI, VIQR, TCVN3, VISCII, VPS, CP1258, BKHCM,
Vietware X, Vietware Full, NFD. Only text sent to the app is encoded; legacy encodings change
the character count, so the whole word is rewritten with a correct delete count.

### Typing options

- Modern tone placement (`hòa`) or traditional (`hoà`).
- Free tone marking (`hoangf` → `hoàng`) — a mark placed on the "wrong" key still applies.
- Auto-correction of invalid syllables (they revert to raw keys; a still-open syllable like
  `đuo` keeps composing).
- Auto-restore of foreign words (`windowf` stays raw).
- Raw-key bypass for URLs/emails/paths (`example.tieeng` stays `example.tieeng`); only a real
  URL (`https://…`, `www.`, `word://`) arms the bypass, query and fragment included. Extra
  keep-raw characters on the _Experimental_ page.
- `w` → `ư`, `[` `]` → `ơ` `ư`, `--` → `—`, auto-capitalize after `. ! ?` and Enter,
  double space → period.

### Backspace and tone removal

The _Xóa dấu bằng Backspace_ dropdown (_Dấu & tự động_) decides how Backspace treats a
tone-marked word. Since v1.3.3 it is **one** row with six choices: the question "what about a
tone key typed last" moved into the same list instead of a second dropdown.

| Choice | Behavior | Example |
| --- | --- | --- |
| **Remove the mark** | the mark goes first, then the letters | `haj` + Backspace → `ha`; `tieengs` → `tiêng` |
| **Walk back a key** | undoes the last raw key | `hasf` + Backspace → `há` |
| **Delete one character** (default) | deletes the screen's last character, mark included | `haj` → `h`; `chaoff` → `chao` |
| **Delete & release the key** | as above, but a tone key typed last is handed back first | `haj` → `ha`; `tieengs` → `tiêng` |
| **Delete & restore the mark** | deletes the letter, then turns the mark just removed back on | `chaoff` → `chào`; `haj` → `h` |
| **Delete fully** | both of the above: release the tone key and restore the mark | as both rows above |

In **Flow**, erasing into a finished word is a plain delete — **one Backspace deletes exactly
one character**, nothing injected. Deleting the space after `chào ` brings the word back
unchanged, **tone included**, for further editing; the next Backspace drops the tone per the
dropdown. Erasing a mistyped word in front of a finished one no longer eats the finished
word's characters (`chịu t` + two Backspaces keeps `chịu`).

### Fix the mark of a typed word (trial)

Turn it on in the *Trials* page. Put the caret in or right after a finished word — with an arrow
key, a click, or **Backspace back to behind that word** (`Xin chao các bạn nhé`, Backspace to
`Xin chao|`) — then press a tone key: the whole word takes the mark in place (`chao` + `f` gives
`chào`). One row, five choices: *Off*, *Word end, in place* (the default), *Inside too, in place*,
*Word end, line end*, *Inside, line end* — "in place" keeps the caret where you typed, "line end"
moves it past the repaired word. The rule is the typing rule itself:
pressing the mark the word already has **drops the mark and keeps the letter** (`chào` + `f` gives
`chaof`), a different tone key changes the mark (`chào` + `s` gives `cháo`), and a mark comes off
without a letter with the remove-mark key — `z` for Telex, `0` for VNI/VIQR (`chào` + `z` gives
`chao`). Only the mark changes, never the letters, and only when the app reports the text around the
caret.

### Per-key marks in Flow

Always on (the switch is gone): `ee` shows `ê` the moment it lands instead of holding raw keys
until the word ends; the pacing field sits on the Tuning tab (default 20 ms). A click or a
focus change never loses the half-typed word — the preedit commits what it shows, including a
shorthand fix like `ddc` → `đc`.

## Customisation

### Macros

- **Macros** (`macros.toml`): one `key=expansion` per line, with `$TIME` / `$DATE` expansion
  and smart capitalization. A shorthand keyed like a real Vietnamese word only expands with
  _Gõ tắt nở cả trên từ hợp lệ_ (Experimental page).

### Emoji

- Typing `:name:` rewrites to the emoji (enable on the _Emoji_ page, off by default) — 1,940
  built-in emoji searchable in Vietnamese and English; only the closing `:` decides, so words
  typed after `:` keep their tones.
- The emoji picker at the caret on an assignable hotkey: recent picks first, type to search,
  digits pick, Enter commits the glyph.
- Your own table: `name = "glyph"` pairs in `~/.config/ibus-mangrs/emoji.toml`.

### App Rules (per-app display mode)

A rule forces one display mode for one application and overrides the global mode; the first
match wins, so put specific rules above general ones. Matching is a case-insensitive substring
of the app's name (`term` also matches `xterm`); the special pattern `none` targets apps that
never report a name. Set rules on the GUI _Per-app rules_ page, through the app-rule picker
hotkey, or by hand in `~/.config/ibus-mangrs/config.toml` (hot-reloaded within ~1 s):

```toml
[[app_rules]]
pattern = "chrome"
mode = "preedit"

[[app_rules]]
pattern = "sublime_text"
mode = "surrounding"
```

Mode values: `preedit` (default), `surrounding`, `flow`, `forwardbackspace`, `off` — old values
keep loading and migrate. A rule naming a hidden mode is kept in the file but ignored until
that mode is shown again.

No rules ship with the engine. It does carry a built-in safeguard for known delete-dropping
clients (Chrome, Chromium, Edge, Brave, Vivaldi and Electron apps such as VS Code, Slack,
Discord): if a rewriting mode is active there, the engine types them in preedit instead of
duplicating text. Give such an app a different mode by adding your own rule.

Chrome and Firefox on GNOME Wayland are reported to IBus only as an anonymous relay: matching
them by name needs the companion GNOME Shell extension
(`data/extension/README.md`), then a logout/login.

### Shortcuts

All four built-in hotkey slots (toggle Vietnamese, cycle display mode, app-rule picker, emoji
picker) ship unassigned — set them on the _Shortcuts_ page. Beyond them, **13 functions** are
assignable: input method switching, charset cycling, opening the settings window on a chosen
page, and the text switches (`--`, double space, auto-capitalize, ...). `Super+Space` is
GNOME's input-source switcher, not a MăngRS shortcut.

### Panel menu and settings window

- **The panel menu is editable** (_Menu panel_ page): folders (one level), functions, the three
  radio groups (charset / method / display), separators, reordering, renaming and a reset to
  the shipped menu; the design is saved in `config.toml` and reaches the panel within a second.
- **The GTK4 + libadwaita settings window** (13 pages, Vietnamese or English — a row on _Other
  settings_ switches the language): every change hot-reloads within about a second without an
  IBus restart, and all settings back up into one JSON file.

## Advanced

### Troubleshooting

- **The _Gỡ lỗi_ page** (it appears once one of the three switches under _Advanced settings_ is on)
  is one centred column split into two tabs: _Nhật ký trực tiếp_ and _Thông tin hệ thống_. The card
  across the top says whether the engine runs (PID, uptime, version), the average and worst delay of
  the last 200 keystrokes with a small bar chart, and carries the one button that restarts IBus.
- **The log**: a filter that matches any part of a line regardless of case, a list to show one kind
  of line (_Tất cả các loại_, _Phím gõ_, _Chèn chữ_, _Xoá chữ_, _Sự kiện bộ đệm_, _Dòng báo lỗi_),
  a _Tạm dừng ghi log_ button that stops the engine writing (it takes the accent colour while the
  log is paused, and the state is remembered in `config.toml`), and _Xoá log_ (it asks first). The
  pane keeps a fixed height and always shows the newest line; each line says how long after the line
  above it arrived, its kind, and the key decoded (`BackSpace (0xff08) thả`). Every line opens with a
  short tag (`st`, `ins`, `del`, `buf`, `key`, `ctx`, `cfg`, `ext`) followed by `k=v` fields; a
  failure carries `ok=0` and a run of identical lines is kept once with `rep=N`, so a question is one
  `grep`.
- **_Thử gõ_** is a text box that goes through IBus like any application, so the log and both delay
  numbers follow at once; the `Bộ đệm` line under it says what the box holds and whether the engine
  is composing a word. The eye beside _Sao chép báo cáo_ decides what the copied report carries: a
  crossed eye (the default) masks the typed text as `***` and keeps macros as counts, an open eye
  sends both.
- **The _Thông tin hệ thống_ tab** opens with _Kiểm tra nhanh_: five rows, each with a coloured dot,
  saying whether the engine runs, whether the extension answers, whether the session is Wayland or
  X11, whether the chosen insertion path could be built, and whether a newer build is installed. The
  copied report opens with the same findings as `[OK]` / `[CẦN CHÚ Ý]` lines.
- **Three fact groups** read like the rest of the window: _Hệ thống_ (IBus version, extension,
  operating system, kernel, DE/WM, session), _Cách chèn_ (global typing mode, configured backend,
  backend in use) and _Tệp_ (`config.toml`, `debug.log`). On a wide window _Hệ thống_ sits in one
  column with _Cách chèn_ and _Tệp_ in the other; below 720sp they fold into one column in that
  order. Values are monospace, right-aligned and clipped in the middle with `…`; the _Tệp_ rows can
  open the folder that holds the file.
- **_Sao chép báo cáo_** builds Markdown to paste into the GitHub bug report form: the _Kiểm tra
  nhanh_ findings, the environment rows (only the ones worth a look), the `config.toml` entries that
  differ from the default and the last 100 log lines. The eye beside it replaces the text you typed
  with `***` while it is crossed.
- The log file lives at `~/.cache/ibus-mangrs/debug.log` and is wiped to start over past 25 MB (no older copy is kept).

### Prediction model and updates

- **The prediction model** (~100 MB) downloads from the window itself: turning _Gợi ý từ khi gõ_ on
  with no model present asks first, then fetches it with a progress bar and a _Huỷ_ button (cancelling
  or answering _Để sau_ switches the row back off). The _Model gợi ý từ_ row on the _Gỡ lỗi_ page
  carries its own _Tải về_ button, shown only while no model is installed. The model lives in
  `~/.config/ibus-mangrs/model/`, needs no root, may keep several versions, and the engine uses the
  highest version number.
- **Suggestion language** sits right under the _Gợi ý từ khi gõ_ switch (and hides while it is off):
  _English and Vietnamese_ (default), _Vietnamese only_, _English only_. Pinned to one language, the
  strip draws on that one alone — the point of it in an English editor. The per-app dialog carries the
  same row, so one application can be English-only while everything else stays on both.
- **Update check**: the _Giới thiệu_ row in the sidebar shows a round cyan badge when a release is
  out; clicking it opens a _Đã có bản x.y.z_ dialog with _Huỷ_ and _Cập nhật ngay_. The _Chung_ tab
  adds a _Kiểm tra phiên bản mới_ row with a _Kiểm tra ngay_ button, which checks immediately instead
  of waiting for the daily look and answers with a toast when nothing is new. _Cập nhật ngay_ fetches
  the package for this machine, verifies its SHA-256 against the release's `SHA256SUMS` and only then
  installs it (Arch: `install.sh` under `pkexec`); a distro without a package gets the download page.

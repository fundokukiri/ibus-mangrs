# Features and usage of MăngRS

Installation, troubleshooting and bug reports: [README-en.md](README-en.md). Tiếng Việt:
[FEATURES-vi.md](FEATURES-vi.md). Each section below describes what a user sees, with examples.

## Contents

- [Typing](#typing): [display modes](#display-modes) · [input methods and
  charsets](#input-methods-and-charsets) · [typing options](#typing-options) · [backspace and tone
  removal](#backspace-and-tone-removal) · [fixing the mark of a typed
  word](#fix-the-mark-of-a-typed-word) · [marks per key in Flow](#per-key-marks-in-flow)
- [Customisation](#customisation): [macros](#macros) · [emoji](#emoji) · [app
  rules](#app-rules-per-app-display-mode) · [shortcuts](#shortcuts) · [panel menu and settings
  window](#panel-menu-and-settings-window)
- [Advanced](#advanced): [troubleshooting](#troubleshooting) · [prediction model and
  updates](#prediction-model-and-updates)

## Typing

### Display modes

Five modes, one contract each (config value in parentheses; the default is listed first):

| Mode (config value) | How it works |
| ------------------- | ------------ |
| **Underline** (preedit, default) | the word shows inline with underline, commits at word end; a click or focus change never loses the half-typed word |
| **Surrounding text** (surrounding) | every key commits at once; the marked tail is deleted and rewritten via DeleteSurroundingText, verified against the app's own text report and repaired on drift |
| **Flow** (flow) | raw keys are forwarded as you type; every composition-changing key applies immediately as an inline mini-burst (per-key marks); the finished word commits at word end |
| **Forward Backspace** (forwardbackspace) | every key commits at once; the rewrite deletes by forwarding Backspace key events through IBus; never falls back to preedit |
| **OFF** (off) | Vietnamese processing off; macros and auto-capitalize still work |

Switch modes from the input-source menu, the settings window's _Display mode_ row, a cycle hotkey,
or per app with **App Rules**.

All five modes are always offered: input-source menu, mode row, App Rules and the cycle hotkey. An
old config file that still carries the visible_modes key loads normally and the key is ignored.

- **Flow** needs one working injection backend (the kernel's /dev/uinput device by default, or the
  compositor's virtual-keyboard protocol on Hyprland/wlroots); without one, **Forward Backspace**
  types the words instead and the engine tries a backend again after a cooldown.
- **Forward Backspace** needs nothing beyond IBus: its deletes travel as forwarded key events, so it
  works on the GNOME Wayland relay (where key injection is not allowed) and in XIM clients.
- A config or rule still carrying a removed value migrates automatically on load: nonpreedit →
  surrounding, turbo/select/smoothforward → flow, forwardselect and the old forwardkeyevent spelling
  → forwardbackspace, defaulttyping → off, auto → preedit. Old files keep loading; no config value is changed silently.

### Input methods and charsets

**9 input methods:** Telex (tieengs → tiếng), Telex 2, Telex W (asz → a), Telex + VNI, Telex + VNI
+ VIQR, VNI (tie6ng1), VNI (French keyboard), VIQR and the Microsoft layout (ti3ng8 → tiếng).

**11 output charsets:** Unicode (default), VNI, VIQR, TCVN3, VISCII, VPS, CP1258, BKHCM, Vietware
X, Vietware Full, NFD. Only text sent to the app is encoded, preedit included; legacy encodings change the character
count, so the whole word is rewritten with the right number of deletes.

### Typing options

- Modern tone placement (hòa) or traditional (hoà).
- Free tone marking (hoangf → hoàng): a mark placed on the "wrong" key still applies.
- Restore non-Vietnamese words (invalid syllables return the keys as typed; a still-open syllable like đuo keeps composing).
- Auto-restore of foreign words (windowf stays unchanged).
- Keystrokes after URLs, email addresses and paths are kept raw (example.tieeng stays example.tieeng); only a real URL (https://…, www., word://) triggers this, including the query and fragment.
- w → ư, [ ] → ơ ư, -- → —, auto-capitalize after . ! ? and Enter, double space → period.

### Backspace and tone removal

The _Delete tones with Backspace_ dropdown (_Typing tuning_) decides how Backspace treats a tone-marked word. It is **one** row with five choices.

| Choice | Behavior | Example |
| --- | --- | --- |
| **Remove mark** | the mark goes first, then the letters | haj + Backspace → ha; tieengs → tiêng |
| **Step back** | undoes the last raw key | hasf + Backspace → há |
| **Per character** | deletes the screen's last character, mark included | haj → h; chaoff → chao |
| **Restore mark** (default) | deletes the letter, then turns the mark just removed back on | chaoff → chào; haj → h |
| **Restore key** | hands the last tone key back and restores the mark | haj → ha; tieengs → tiêng; chaoff → chào |

In **Flow**, erasing into a finished word is a plain delete. **One Backspace deletes exactly one character**, nothing injected. Deleting the space after chào brings the word back unchanged, **tone
included**, for further editing; the next Backspace drops the tone per the dropdown. Deleting a mistyped word before a finished one no longer deletes characters from the finished word (type chịu t, press Backspace twice, and chịu stays).

- **Reopen words from saved state** (on by default, in the *Compatibility & display* group on the *Typing tuning* page): when erasing a separator reopens a just-committed word, the engine uses the state bamboo-core saved at commit instead of re-deriving keys from the displayed text. It works in every input method and display mode; turn it off to re-derive keys as before.

### Fix the mark of a typed word

Choose it in the *Fix the mark of a typed word* row on the *Tones & spelling* page (off by default). Put the caret inside or right after a finished word, with an arrow key, a click, or **Backspace back to behind that word** (Xin chao các bạn nhé, Backspace to `Xin chao|`) then press a tone key: the whole word takes the mark (chao + f gives chào). The caret must not stand at the word's start (`|chao`). One row, four choices: *Off*, *Word end* (default, the caret ends at the word's end), *Line end* (the caret walks to the end of the line), and *Keep position* (the caret stays where you typed inside the word). The rule is the typing rule itself: pressing the mark the word already has
**drops the mark and keeps the letter** (chào + f gives chaof), a different tone key changes the
mark (chào + s gives cháo), and a mark comes off without a letter with the remove-mark key: z for Telex, 0 for VNI/VIQR (chào + z gives chao). Only the mark changes, never the letters, and only when the app sends the text around the caret.

### Per-key marks in Flow

Always on (the switch is gone): ee shows ê the moment it lands instead of holding raw keys until the
word ends; the pacing value is on the Typing tuning page (default 5 ms). A click or a focus change never
loses the half-typed word. The preedit commits what it shows, including a shorthand fix like ddc →
đc.

## Customisation

### Macros

- **Macros** (macros.toml): one key=expansion per line, with $TIME / $DATE expansion and smart
  capitalization. A shorthand key that matches a real Vietnamese word only expands with _Shorthand is used before real words_ on the _Shorthand & Suggestions_ page.
- **Shorthand display**: choose how the replacement appears while typing: _Preview then revert_ (default, a following key takes it back), _Preview again on backspace_ (Backspace back to the exact key reopens it), _Show and keep_ (typing continues after it), or _Wait for word end_ (expands only at the word end).

### Emoji

- Typing :name: rewrites to the emoji (enable on the _Emoji_ page, off by default): 1,860 built-in emoji searchable in Vietnamese and English; only the closing : decides, so words typed after :
  keep their tones.
- The emoji picker opens at the caret from an assignable hotkey: recent picks first, type to search, digits pick, Enter sends the character into the text.
- Your own table: name = "glyph" pairs in ~/.config/ibus-mangrs/emoji.toml.

### App Rules (per-app display mode)

A rule forces one display mode for one application and overrides the global mode; the first match is used, so put specific rules above general ones. Matching is a case-insensitive substring of the
app's name (term also matches xterm); the special pattern none is for apps that never send a name. Set rules on the GUI _Per-app rules_ page, through the app-rule picker hotkey, or by hand in
~/.config/ibus-mangrs/config.toml (hot-reloaded within ~1 s):

```toml
[[app_rules]]
pattern = "chrome"
mode = "preedit"

[[app_rules]]
pattern = "sublime_text"
mode = "surrounding"
```

Mode values: preedit (default), surrounding, flow, forwardbackspace, off. Old values keep loading
and migrate. A rule naming a hidden mode is kept in the file but ignored until that mode is shown
again.

No rules ship with the engine. It does carry a built-in safeguard for clients that drop deletes (Chrome, Chromium, Edge, Brave, Vivaldi and Electron apps such as VS Code, Slack, Discord): if a
rewriting mode is active there, the engine types for them in Preedit instead of repeating text. Give
such an app a different mode by adding your own rule.

Chrome and Firefox on GNOME Wayland reach IBus only as an unnamed relay: matching them by name needs the companion GNOME Shell extension (data/extension/README.md), then a logout and login.

### Shortcuts

Built-in hotkey slots (toggle Vietnamese, cycle display mode, app-rule picker, focused app's
tuning window, emoji picker) are set on the _Shortcuts_ page; the per-app tuning slot ships
unassigned. When the MăngRS Focus extension is missing or off, the two per-app shortcuts show a
small caret notice naming its state instead of opening the menu. Beyond them, **18 functions** are assignable: input method switching, charset cycling,
opening the settings window on a chosen page, and the text switches (--, double space,
auto-capitalize, ...). Super+Space is GNOME's input-source switcher, not a MăngRS shortcut.

### Panel menu and settings window

- **The panel menu is editable** (_Menu panel_ page): folders (one level), functions, the three
  radio groups (charset / method / display), separators, reordering, renaming and a reset to the default menu; the arrangement is saved in config.toml and reaches the panel within a second.
- **The GTK4 + libadwaita settings window** (12 pages, Vietnamese or English; a row on _Advanced settings_ switches the language): every change applies within about a second without an IBus restart, and all settings back up into one JSON file.

## Advanced

### Troubleshooting

- **The _Gỡ lỗi_ page** (it appears once one of the three switches under _Advanced settings_ is on)
  is one centred column split into two tabs: _Nhật ký trực tiếp_ and _Thông tin hệ thống_. The card
  across the top says whether the engine runs (PID, uptime, version), the average and worst delay of
  the last 200 keystrokes with a small bar chart, and carries the one button that restarts IBus.
- **The log**: a filter that matches any part of a line regardless of case, a list to show one kind
  of line (_Every kind_, _Key presses_, _Insert lines_, _Delete lines_, _Buffer events_, _Error lines_), a
  _Pause log_ button that stops the engine writing (it takes the accent colour while the log
  is paused, and the state is remembered in config.toml), and _Delete log_ (it asks first). The pane
  keeps a fixed height and always shows the newest line; each line says how long after the line
  above it arrived, its kind, and the key decoded (BackSpace (0xff08) thả). Every line opens with a
  short tag (st, ins, del, buf, key, ctx, cfg, ext) followed by k=v fields; a failure carries ok=0
  and a run of identical lines is kept once with rep=N, so a question is one grep.
- **_Try typing_** is a text box that goes through IBus like any application, so the log and both delay
  numbers follow at once; the Buffer line under it says what the box holds and whether the engine is
  composing a word. The eye beside _Sao chép báo cáo_ decides what the copied report carries: a
  crossed eye (the default) masks the typed text as *** and keeps shorthand as counts, an open eye sends both.
- **The _Thông tin hệ thống_ tab** opens with _Kiểm tra nhanh_: five rows, each with a coloured dot,
  saying whether the engine runs, whether the extension answers, whether the session is Wayland or
  X11, whether the chosen insertion path could be built, and whether a newer build is installed. The
  copied report opens with the same findings as [OK] / [CẦN CHÚ Ý] lines.
- **Three fact groups** read like the rest of the window: _Hệ thống_ (IBus version, extension,
  operating system, kernel, desktop environment, session), _Cách chèn_ (global typing mode, configured insertion, insertion in use) and _Tệp_ (prediction model, config.toml, debug.log). On a wide window _Hệ thống_ sits in one column
  with _Cách chèn_ and _Tệp_ in the other; below 720sp they fold into one column in that order.
  Values are monospace, right-aligned and clipped in the middle with …; the _Tệp_ rows can open the
  folder that holds the file.
- **_Sao chép báo cáo_** builds Markdown to paste into the GitHub bug report form: the _Kiểm tra
  nhanh_ findings, the environment rows (only the ones worth a look), the config.toml entries that
  differ from the default and the last 100 log lines. The eye beside it replaces the text you typed
  with *** while it is crossed.
- The log file lives at ~/.cache/ibus-mangrs/debug.log and is cleared and restarted past 25 MB (no older copy is kept).

### Prediction model and updates

- **The prediction model** (~100 MB) downloads from the window itself: turning _Gợi ý từ khi gõ_ on
  with no model present asks first, then fetches it with a progress bar and a _Huỷ_ button
  (cancelling or answering _Later_ switches the row back off). The _Prediction model_ row on the _Debug_ page carries its own _Download_ button, shown only while no model is installed. The model lives
  in ~/.config/ibus-mangrs/model/, needs no root, may keep several versions, and the engine uses the
  highest version number.
- **Suggestion language** is right under the _Word suggestions while typing_ switch (and hides while it is off):
  _English and Vietnamese_ (default), _Vietnamese only_, _English only_. Pinned to one language, the strip uses only that language. That is the point in an English editor. The per-app dialog carries
  the same row, so one application can be English-only while everything else stays on both.
- **Update check**: the _Giới thiệu_ row in the sidebar shows a round cyan badge when a release is
  out; clicking it opens a _Đã có bản x.y.z_ dialog with _Để sau_ and _Cập nhật ngay_. The _Chung_
  tab adds a _Kiểm tra phiên bản mới_ row with a _Kiểm tra ngay_ button, which checks immediately
  instead of waiting for the hourly look and answers with a toast when nothing is new. _Cập nhật
  ngay_ fetches the package for this machine, verifies its SHA-256 against the release's SHA256SUMS
  and only then installs it (Arch: install.sh under pkexec); the package stays in /tmp/mangrs-updater,
  so a second press installs it again instead of downloading it, and the folder is deleted once the
  install ends. A distro without a package gets the download page.

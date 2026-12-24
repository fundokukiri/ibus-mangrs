# Changelog

[Tiếng Việt](../CHANGELOG.md) | **English**

User-visible changes to typing and to the settings window, newest first. CHANGELOG.md at the root is
the Vietnamese source of the What's new tab and of the GitHub release body.

One section per release, grouped under Added, Changed, Fixed, with an empty group left out. Released
sections are never edited.

## [Unreleased]

### Added

- **Shortcut for the focused app's tuning window:** a new built-in slot on the
  Shortcuts page, unassigned by default; assign a combo to open that app's tuning window.

### Changed

- **Long words no longer split at 32 keys:** the local bamboo-core uses a dynamic stack, so
  words past 32 keys stay in one composition and Backspace and undo cross the old boundary.
- **Extension shortcuts report when MăngRS Focus is unavailable:** the per-app rule
  and tuning shortcuts show a caret notice naming the state (missing, off, outdated, logout).
- **Retone shrinks to four choices and gains Keep position:** the five old items
  become Off, Word end, Line end and Keep position; every active choice repairs a
  caret inside or at the end of the word (the word-end-only mode is gone). Keep
  position leaves the caret where you typed inside the word while the mark changes.
- **Backspace erasing a word terminator reopens the previous word for editing in
  every mode:** `tin0`, Backspace, `s` now gives `tín` in Preedit, Surrounding,
  Flow and Forward Backspace (only Flow did that before, the other modes gave
  `tins`); likewise `chao` Space Backspace `s` gives `cháo`.
- **Type the same bracket twice to get the literal bracket:** with "[ ] thành ơ
  ư" on, `[` gives `ơ` and a second `[` gives `[` (likewise `]]` -> `]`, `{{`
  -> `{`, `}}` -> `}`), instead of keeping both raw keys `[[`.
- **Shorthands land on the last key of the key, no space needed:** Backspace right after that
  returns the typed keys minus the last one, for example `tks` gives `thanks` and Backspace
  gives `tk`; a shorter key waits while a longer key starts with it.

### Fixed

- **Preedit commits a long word in the chosen legacy charset:** past 32 keys (VNI + VIQR, `dd` +
  31 `a`), the finished part now commits encoded instead of Unicode.
- **Double space after a VIQR hooked letter makes a period:** Telex, VIQR charset, double space
  on: `ar` then two spaces now gives `a?. ` in all four modes, not `a?  ` inline.
- **An unmatched emoji shortcode keeps its raw keys in a legacy charset:** Telex, VNI charset,
  Emoji on: `:aa:` now gives `:aa:` in all four modes, not `:aaa:` in Surrounding and Forward.
- **Text after a closed emoji shortcode stays literal:** Emoji on: `:ghost:smile:` now gives
  `👻smile:` in all four modes, not `😄` in the inline modes.
- **Telex keeps composing the remaining letter:** default config, `a`, space, `lists`, six
  Backspaces, `a` now gives `â` in all four modes, not `aa` in the inline modes.
- **An extra Backspace no longer resurrects the first letter:** legacy TCVN3: `lists`, space,
  seven Backspaces, `j` gives `j` in all four modes, not `lj`.
- **Flow matches after Backspacing an em-dash rewrite:** Telex 2/W with Em dash on: `w--0`, two
  Backspaces, `w` now gives `uw` in all four modes, not `ưư` in Flow.
- **Mark-first Backspace keeps the raw screen:** default Telex, `useo`, space, two Backspaces
  now gives `use` in all four modes, not `úe` in the inline modes.
- **Telex 2/W reopen the word after Backspace crosses words:** `hello world`, space, ten
  Backspaces, `s` now gives `hé` in all four modes, not `hes` in the inline modes.
- **Flow reopens the word after Backspace crosses several words:** `toi la nguoi viet`, space,
  twelve Backspaces, `a` now gives `toi lâ` in all four modes instead of `toi laa` in Flow.
- **Flow reopens the word after Backspace crosses several words:** `xin chao ban`, space, ten
  Backspaces, `s` now gives `xín` in all four modes instead of `xins` in Flow.
- **Backspace after `ddd ` removes one screen character in the VIQR charset:** `ddd`, space, two
  Backspaces, `o` now gives `do` in all four modes instead of `o` in Preedit and Flow.
- **Preedit keeps the chosen charset after Backspace:** VNI method and VNI charset: `ddd`,
  Backspace, space now gives `ñ ` in all four modes instead of `đ ` in Preedit.
- **Backspacing out of a released raw word keeps the remaining letter live:** after `owg` and
  two Backspaces, `n]` now gives `on]` in all four modes instead of `onư` in the inline modes.
- **Backspacing past a reopened word reopens the word before it:** `xin chao`, space, six
  Backspaces, `f` now gives `xìn` in all four modes instead of `xinf` in the inline modes.
- **Backspacing through a short untypeable word still reopens it:** `tool`, space, three
  Backspaces, `f` now gives `tò` in all four modes instead of `tof` in the inline modes.
- **Deleting back through a restored word keeps the remaining letter live:** `uwuw`, space, four
  Backspaces, `s` now gives `ú` in all four modes instead of `us` in the inline modes.
- **Flow Backspace in an emoji shortcode no longer over-deletes:** Emoji on, Remove the mark
  first or Walk back key by key: `:aa` Backspace gives `:a` in every mode, not `:` in Flow.
- **Auto-capitalize no longer capitalizes an earlier word after Backspace:** with it on, `a.b⌫⌫
  ` and `a.b⌫⌫5` give `a `/`a5` in every mode instead of `A `/`A5` in Flow.
- **Flow Backspace after a bracket restore keeps the composed letter:** Telex + VIQR, `[ ] as ơ
  ư` Everywhere: `]d⌫` gives `u+`, `[d⌫` gives `o+` in every mode, not raw brackets.
- **Flow keeps two spaces after Backspace erases a word:** with the double-space period on,
  space, `a`, Backspace, space now leaves two spaces in every mode instead of `. ` in Flow.
- **Preedit shows the chosen charset while typing:** a legacy charset now encodes the preedit on
  each key (`boy1` gives `boyù`, Telex 2 `]` gives `u+`), not only at word end.
- **Flow Backspace with Telex 2 + VIQR no longer leaves a stray `u`:** `]` or `w`, then
  Backspace under Walk back key by key or Remove the mark first gives empty in every mode.

- **Flow Backspace in a legacy charset follows the Backspace model:** Telex + VNI output:
  `boy1` Backspace gives `boy` with Delete & release the key, `bo` at once with Delete & restore the mark.
- **Fixing a mark inside a word on Chrome/Wayland no longer shifts spaces or duplicates text:**
  clicking inside a word on X.com and typing a tone key works with every caret option.
- **Flow + VIQR + "Remove the mark first" keeps the base letter on Backspace:** typing `os` then
  Backspace now gives `o` instead of erasing it.
- **Microsoft layout + "Delete & release the key" no longer takes a digit as a tone key:** `42`
  then Backspace now gives `4` instead of `ô`.
- **Backspace after a raw-key restore with brackets keeps the text:** Telex 2 `{a⌫` and Telex +
  VNI + VIQR `aaa[.⌫` keep the uppercase letter and delete only the key just typed.
- **Reopening a word after Backspace in a legacy charset no longer duplicates text:** VIQR
  `u?e⌫6⌫e` gives `u?e`; VNI/TCVN3 `ky2 ` Backspace `q` gives `ky2q` in every mode.
- **XIM and X11 Flow mark fixes no longer corrupt text:** `a ` Backspace `s` on XIM gives `á`
  instead of `as`; Flow on X11 no longer gives `caá` for `các` or `cạậ` for `cậu`.
- **X11 without surrounding reports keeps deletes and terminators in order:** Sublime Text on
  X11 no longer misplaces text, and `life ` no longer becomes ` life` after a mark fix.
- **Flow keeps earlier text in a fast burst:** `a1a1` no longer gives `a1`, `44z4z` no longer
  loses a digit, and `a b c ` keeps `a `.
- **Flow keeps the first word on Backspace after a raw-key restore:** `ddnaa⌫` gives `ddna`, and
  `d2a⌫g⌫e⌫⌫d` gives `đ` as in the other modes.
- **Flow "Walk back key by key" and "Remove the mark first" handle shape keys:** `foo⌫` gives
  `fo`, `4A6⌫` gives `4A`, `ccaya⌫` gives `ccay` as in the other modes.
- **Flow Backspace in a legacy charset erases the right encoded letter:** NFD/VNI/VIQR/Windows
  1258 `ef⌫` gives empty, `bats⌫e` gives `base`, and `ef ` no longer doubles the letter.
- **Legacy charsets keep raw keys mid-word:** typing `sure` with Telex and a legacy charset
  keeps `sure` as in Preedit instead of composing `sũe`/`suûe`.
- **Legacy charsets keep a literal bracket before the word:** `[aa ` with TCVN3 gives `[© `
  instead of losing the `[`.
- **Preedit no longer reopens an old word after another word has closed:** `g4ixfy` Backspace
  Backspace `g` gives `g4ixg` instead of `g4igg`.
- **Backspace after a terminator reopens the word even after a stray key or digit:** `chao ` `h`
  Backspace Backspace `s` gives `cháo`; `ma1 ` Backspace Backspace `r` gives `mả` in every mode.
- **Backspace inside a word after a literal bracket keeps the bracket:** `{ier⌫` gives `{ie`
  instead of `ie`.
- **Backspace erasing punctuation no longer capitalizes the next word:** VIQR with
  auto-capitalize on, `?` Backspace `chao` gives `chao` instead of `Chao`.
- **Backspace no longer eats the character before the word after a raw-key restore:** VNI with
  brackets, `"` `{` `8` Backspace `4` Backspace keeps the `"`.
- **Flow "Remove the mark first" on a non-syllable keeps the vowel:** `xuf{⌫` gives `xuƠ` as in
  the other modes instead of `xu`.
- **Flow with Backspace held no longer loses the letter just typed:** typing another letter
  while Backspace is down gives `câ` instead of `caâ`.
- **Fixing a typed word's mark works after Backspace empties the new word:** `chào` `a`
  Backspace `s` gives `cháo` instead of `chàos`; Flow keeps `cháq` on the next key.
- **Flow em dash and double-space period work after an arrow key:** `-` Right `-` gives `—`, and
  two spaces after Right still give `. `.
- **Telex emoji no longer leaves a stray `:`:** `:ghost:` gives `👻` in every mode instead of
  `:👻`.
- **Preedit updates sentence capitalization correctly:** `a!` Backspace ` o` gives `a o`;
  Microsoft + Flow `a ! d` gives `a ! D`.
- **Preedit with VNI and brackets no longer doubles a bracket:** `}6⌫} ` gives `}} ` instead of
  `}}} `.

- **Per-app retone works at once after returning to the window:** with the global
  choice Off, clicking a word then typing a tone key repairs it on the first try instead of
  inserting the raw key.
- **A choice picked in the settings window takes effect at once:** changing "Fix a
  typed word's mark" (or another dropdown) now writes the config immediately, so
  switching straight back to the app no longer keeps the previous option for the first word.
- **Fixing a mark no longer edits a word when the caret is at its start:** with "Fix a
  typed word's mark" on, placing the caret before the word (`|chao`) and typing a tone
  key now gives `schao` as plain typing; only a caret inside the word (with "Inside too")
  or at its end repairs it.
- **Backspace after a shown raw word in Preedit deletes the shown letters:** with
  Telex W and "[ ] thành ơ ư" on, `ifxj}` then Backspace now gives `ij` in every mode
  instead of `ifxj` in Preedit.
- **A bracket after Backspace reopens a word in Preedit too:** with "[ ] thành ơ ư" on,
  `e][`, Backspace, `]` now gives `e]]` in every mode instead of `e]ư` in Preedit.
- **Fixing a mark after an arrow at the end of a word works in every mode:** with
  "Fix a typed word's mark" on, `chao`, Right at the line end, then `s` now gives
  `cháo` in Preedit, Surrounding, Flow and Forward Backspace, instead of `chaos` in
  the other three.
- **Extended onsets no longer compose a word carrying digits:** with Microsoft
  layout and "All z, p, f, j & w" on, `ja)8` and `fa)8` now keep their raw keys
  in Preedit as in the other modes, instead of composing `jaĐ8` / `faĐ8`.
- **Extended onsets no longer keep a word whose tone landed on a foreign letter:**
  with "f, j & w only" or "All z, p, f, j & w" and the bracket option on,
  `f}of` now returns the raw keys `f}of` in Preedit as in the other modes,
  instead of composing `fỪo`.
- **An abbreviation keeps its `đ` when a bracket breaks its word:** with Telex +
  VNI and the bracket option on, `ddm}` and `ddm{` now give `đm}` / `đm{` in
  Preedit and Flow as in Surrounding, instead of losing the `đ`.
- **Extended onsets accept only one onset letter and one vowel group:** with "All
  z, p, f, j & w" on in Microsoft layout, `fdfa@h!` and `pd$iiespa` now keep
  their raw keys in Preedit as in the other modes, instead of composing
  `fdfaÂhĂ` / `pdÔiiespa`.
- **A bracket that breaks a word writes no extra character:** with "[ ] thành ơ ư"
  on "Everywhere" and Telex + VNI, `}}}` now gives `}}}` in Surrounding and
  Forward Backspace, instead of `}}}}`.
- **The long dash no longer drops the word before it in Preedit:** with VNI
  (French keyboard), `oy--` now gives `oy—` in every mode, instead of Preedit
  leaving only `—`.
- **Extended onsets keep only real Vietnamese syllables:** with "All z, p, f, j &
  w" on, `fire` and `fwjw` now return their raw keys in every mode as in
  Preedit, instead of composing `fỉe`/`fụw`; words like `zông`, `fưng`, `juán`
  still compose in every mode.
- **The long dash is consistent in every display mode:** with VNI (French keyboard)
  and the em-dash option on, `--` now gives `—` in Preedit, Flow, Surrounding and
  Forward Backspace, instead of Preedit leaving an extra hyphen (`—-`) or Flow
  keeping `--`.
- **Flow no longer repeats a kept word when a bracket breaks it:** `ija9[,b` with
  Telex + VNI and the bracket option on now gives `ịa9[,b`, not `ịa9[ịa9[,b`.
- **Microsoft layout after an abbreviation no longer differs between display modes:**
  `dd{@` and `dd{@x` now give the raw keys in every mode, instead of Preedit showing
  `đ{` while Surrounding/Forward Backspace gave `dd{Â` and then `dddd{Âx`.
- **The double-space period is no longer erased when the next word returns to its raw
  keys:** `a  life ` now keeps `a. life ` in every mode, instead of losing the period in
  Surrounding/Forward Backspace (`alife `).
- **The word before a bracket that breaks it mid-word is no longer erased:** typing
  `aior{x` (Not at word start) or `{h}x` (Everywhere) keeps the whole text in every mode
  instead of leaving only `x`.
- **A bracket typed at the start of a word under "Not at word start" no longer gets
  erased by the next letter:** `{r` keeps `{r` (and `{{` stays two) in every mode, instead
  of losing the `{` in Surrounding/Forward Backspace or gaining one in Preedit.
- **A closing bracket after a word returned to its raw keys no longer wipes the word:** with
  the bracket option on, typing `{h}` (or `a{r}`) keeps the typed keys, and Backspace
  deletes one character.
- **Per-app settings now apply to Delete tones with Backspace and Fix a typed word's mark:**
  picking "Delete & release the key" or "Inside too, in place" for one app now works
  instead of following the global value.
- **Shorthand keys match the word shown on screen:** the key `cofee` still expands to `coffee`
  when you type `coffee`, even though the IME shows `cofee`.
- **The settings window no longer freezes when the shorthand table's search box is clicked right
  after editing a key.**
- **Backspace right after a shorthand lands restores the typed keys:** typing `cofee` gives
  `coffee`, Backspace gives `cofe`, and typing or deleting further stays right; it used to give
  `còe` and desync the next word.
- **An app is no longer wrongly marked as dropping delete commands:** when the app's reported text
  window changes size, the next shorthand no longer falls back to deleting one character at a
  time on Backspace.
- **Backspace right after a shorthand lands works again on Google Docs:** in Surrounding and Flow
  the erase now waits for the key release, so it no longer appends extra text or leaves you
  deleting character by character.
- **Backspace restoring a mark works again on Google Docs in Surrounding:** after an extra tone key
  drops the mark (for example `tungf` then `f`), Backspace brings the mark back (`tùng`) instead of
  just deleting a character.
- **Holding Backspace deletes at full speed again on Google Docs:** repeats in Preedit, Surrounding
  and ForwardBackspace now go as forwarded key events instead of injected presses, so deletion
  keeps the Flow pace instead of roughly half of it.

## [v1.4.1] - 20/12/2026

A patch that raises several default waits to avoid lost or repeated text on slow machines.

### Changed

- **Default waits are slightly longer to avoid lost or repeated text on slow machines:** the
  Backspace grace, rewrite pause, Flow pacing, focus bounce and Backspace mark restore wait a
  little longer.

## [v1.4.0] - 20/12/2026

Fast typing in Flow is steadier, several experimental features are now official with shorter
default waits, and doubled tone keys and held keys are fixed.

### Added

- **New experimental Forward deletes by protocol option:** turn it on under Experimental so
  Forward Backspace uses the app's delete when it reports our word; off by default, and off is
  the old behaviour.
- **New experimental Wait for the app to delete (Flow) option:** turn it on under Experimental
  so a rewrite waits for the app to confirm deletes, avoiding chàao; off by default.

### Changed

- **No flicker when a mark changes (Flow) is now official and on by default:** Flow shows the
  finished word immediately instead of a half-deleted one; apps without a report keep the old way.
- **Suggest while typing, Suggest language and Shorthand wins valid words left Experimental:**
  they live on the Shorthand & Suggestions page without turning experiments on.
- **Fix a typed mark left Experimental:** it lives on the Typing tuning page without turning
  experiments on.
- **Shorter default waits:** Backspace pacing, mark and fake-key waits and the Flow timings are
  lower; rarely used controls are hidden from the settings window and saved values stay.
- **Adaptive mode and Held Backspace are hidden from the settings window:** both stay on by
  default as before.
- **Held keys repeat like a keyboard sits at the bottom of the Typing tuning page, off by default:**
  when on, a hold streams literal letters instead of composing marks, and clients that send no
  key-release events may keep a slow double literal.

### Fixed

- **A repeated tone key shows the raw keys at once while a mark remains:** tieengss gives
  tieengss, caaujj stays raw; Backspace restores the mark; push, tungf and pass stay.
- **Held keys repeat like a keyboard no longer stops repeating after tapping the same key:** o then
  a held o gives oooo, oo then a held o still repeats; a quick double o still gives ô.
- **Flow no longer duplicates or loses text on a fast mark change, Backspace or word end:** the
  one-dispatch rewrite refuses a delete when the surrounding report lacks enough characters.
- **Flow no longer loses the first word after focusing Chrome or a web app:** once the app
  reports the typed letter, marks use its delete route, so aa and as land from the first word.
- Flow no longer sometimes types chàao after a mark: chaoff followed by another f always gives
  chaof.
- Flow keeps the mark when Enter, Tab or a delete key follows Backspace immediately: typing chaoff,
  Backspace, then Enter quickly leaves chào instead of chao.
- Closing a Flow word with Enter or Tab no longer doubles the word: a.m. and tues appear once
  instead of a.m.a.m. or tuestues.

## [v1.3.9] - 16/12/2026

English typing no longer loses or mangles words in any mode, several mark and Flow Backspace bugs
are fixed, and the extended options now work as described.

### Fixed

- When a mark is cancelled by pressing its key again, the rest of the word stays literal:
  dooomday gives doomday instead of đoomay, booomsday gives boomsday, dooomx gives doomx,
  ddooomday gives đoomday.
- The Microsoft layout keeps a digit that ends a word, and the shifted keys type the capitals:
  typing 1. used to give ă., 3.14 gave ê.14, x1 gave xă and N!NG gave N!NG; digits now become
  letters only inside a word (ti3ng8, 0i, n1ng) and ! @ # $ ) give Ă Â Ê Ô Đ there (N!NG gives
  NĂNG).
- Pressing Update now a second time installs the package already on disk, verified against the
  release's checksum list, instead of downloading it again; the folder goes once the install ends.
- Narrowing the settings window and widening it again keeps the page you were on instead of
  returning to General.
- VNI typing no longer crashes the engine on a vowel that follows a digit marking nothing ("a7a" now
  lands as typed), in VNI, Telex VNI and Telex VNI VIQR.
- Flow keeps the whole word when a full stop and the key after it arrive too fast: typing chao, a
  full stop and a space leaves the whole word intact.
- Em dash works in Flow too: two hyphens used to stay as two hyphens in Flow; they now give one
  em dash, as in the other modes.
- An uppercase English word gives its keys back while typing it like a lowercase word: LIFE used to
  wait for a space and now returns at once; uppercase PẾT composes like pết.
- Auto-capitalize now capitalizes after Enter: the sentence after the newline used to start
  lowercase. In Flow the capital also shows while typing, a word closed by Enter included.
- Double space becomes a period in every typing mode now: Flow kept the two spaces and Preedit
  mangled `a  b  c`; three spaces now give one period and plain spaces.
- With extended finals on, g, k, nk and h take tones as ng, c and nh: turning it on used to leave
  the raw keys; now nhuwgx gives nhữg, khoks gives khók and minkf gives mìnk.
- Extended onsets is now a list of four: Off returns z, p, f, j and w to their keys as before,
  z & p lets zông, pún, pết and pắk compose, f, j & w lets fưng and juán compose, With both groups
  on, both sets can take marks.
- Off still composes words starting with z and p, but it does not touch an English word: zậy, zụng,
  ziết, zưng, pưởi, pước compose as typed, and pest, pens, zest, zoom, pết, pình stay as typed.
- Backspace in Flow deletes the letter just typed instead of the one beside it when the two keys
  arrive close together.
- English typing keeps every letter when a mark key comes back away from its twin: lists stays
  lists and a.m. stays a.m. instead of losing one character.
- A closed word that cannot be a Vietnamese syllable returns the keys as typed: yes stays yes, ask
  stays ask, died stays died, instead of landing as ýe, ák, đie.
- A word ending on a consonant no Vietnamese syllable closes with comes out right on that key, no
  space needed: ask, mask, task, dusk.
- An English word whose letters begin no Vietnamese word gives its keys back at once: guest stays
  guest, guru stays guru, peru stays peru, dyed stays dyed, perest stays perest, while typing and at
  the space, in Preedit too.
- An English word starting with y shows itself while typing: yes stays yes and myself stays myself,
  instead of holding ýe until a space.
- Enter, Tab and a caret key give a word its keys back too: yes then Enter stays yes instead of ýe,
  just like a space.
- An English word whose mark key a later one replaced still comes back as typed: girfriend stays
  girfriend instead of giriend.
- After one Backspace in Flow, the words that follow end right again: gủu, guét and pẻu return to
  guru, guest and peru at the space.
- A Backspace inside a word the doubled key put back on its keys keeps the text on screen at the
  word end: lists, Backspace, a space stays list instead of lít, in all four display modes.
- A word whose last key fell back to its raw keys comes back on Backspace: tùng, then g, gives
  tungfg, and Backspace gives tùng again. Holds for Xóa & nhả phím, Xóa & hoàn dấu and Xóa đầy đủ.
- Choosing "Lùi từng phím" for Backspace now works in Flow too: hasf then Backspace is
  há, tieengs gives tiêng, instead of ha or tiến as the restore choice did.
- "Delete one character" deletes one character on words like choác, buýt, yéu: the mark used to come
  off first and the letters stayed, and now the last character is deleted along with its mark. Flow
  included.

## [v1.3.8] - 12/12/2026

Backspace in Flow erases one character per press again, every mode shows a restored word as typed,
and English words stop repeating a character.

### Changed

- The update dialog shows download progress, read from the downloader's own meter.
- The settings window no longer waits on system probes while it builds; they load in the background.

### Fixed

- Backspace in Flow erases one character per press; the injected key never reached the document, so
  several presses were needed.
- A restored word shows the keys that were typed in all four modes, not a composed form until the
  next space.
- A restored word keeps every key when typing continues; a mark key no longer shortens it, and Flow
  no longer repeats a character mid-word.
- English words no longer repeat a character in Surrounding and Forward Backspace ("tired" came out
  as "tiired").
- A word no longer loses its first letter in an application that ignores protocol deletes.
- A corrupt prediction model no longer freezes the engine; the file is skipped and typing continues.
- The bug report hides typed text under every log field, not only the two it knew about.
- Pausing mid-word and typing on keeps the word instead of overwriting it ("viet", a pause, "n" gave
  "n" rather than "vietn").
- A mark key repairs a word typed with Caps Lock ("CHÀO" and "s" give "CHÁO", "z" gives "CHAO").
- VNI and VIQR repair a committed word without crashing the session; the delete stays inside the
  word.
- Picking a suggestion with the VIQR charset commits the right word instead of being refused as
  stale.
- A slow application no longer receives inserted text before its own deletes ("chaoào").
- A suggestion keeps the upper and lower case of the word being typed.
- The emoji menu no longer lands in the middle of a word in Flow.
- Flow with a legacy charset commits that charset at the end of a word, not Unicode.
- A model download is checked against its hash and never replaces a good model with a broken one.
- Update now works on a machine with no installer registered for the package; the window installs
  through the package manager under pkexec.
- An update through the system installer no longer reports success before it starts, and Cancel
  stops the download at once.
- Saving settings right after a hotkey change keeps both changes.

## [v1.3.7] - 09/12/2026

The window checks for a new version every hour and downloads the package into a temporary directory
deleted once the install ends.

## [v1.3.6] - 09/12/2026

Chrome's address bar no longer repeats characters, Backspace on the per-character setting erases one
character ("push" gives "pus"), and the model installs from the window.

## [v1.3.5] - 08/12/2026

The prediction model downloads from the settings window and needs no root, and the window can check
for and install a new release.

## [v1.3.4] - 07/12/2026

Releases ship .deb and .rpm packages next to the tarball, and the debug page names the typing
engine.

## [v1.3.3] - 07/12/2026

The model moved to its own repository, so a source download is about 1.6 MB instead of 96 MB.
English words show the keys as typed ("life" no longer becomes "lìe").

## [v1.3.2] - 05/12/2026

A held key streams raw characters instead of composing marks, Backspace right after a tone key takes
that key back ("ue", not "ú"), and typing no longer degrades until an IBus restart.

## [v1.3.1] - 02/12/2026

A tone key repairs the mark of a word already on screen, and every app rule carries its own copy of
the typing tuning table.

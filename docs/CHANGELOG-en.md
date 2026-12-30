# Changelog

[Tiếng Việt](../CHANGELOG.md) | **English**

User-visible changes to typing and to the settings window, newest first. CHANGELOG.md at the root is
the Vietnamese source of the What's new tab and of the GitHub release body.

One section per release, grouped under Added, Changed, Fixed, with an empty group left out. Released
sections are never edited.

## [Unreleased]

## [v1.5.3] - 30/12/2026

This release fixes Flow, Backspace, suggestion and shorthand bugs during fast typing,
after punctuation, with directly typed Vietnamese and with browser inline completion.

### Fixed

- **Shorthand with an invalid time or date format:** the engine no longer crashes when expanding
  a shorthand; the default format is used instead.
- **Chrome inline completion:** a completion after text already on the line is recognised; picking
  a suggestion, shorthand or emoji shortcode no longer eats or duplicates a character.
- **Marker delete style with inline completion:** the completion is paid for once per word, so a
  later rewrite does not delete another character.
- **Picking a suggestion after punctuation or a bracket:** the word is replaced correctly and the
  punctuation or bracket before it is kept, even at fast typing in Flow.
- **Shorthand after punctuation or a bracket:** expands in all four modes, at every typing pace
  and display choice, keeps the earlier text, and undoing it keeps that text too.
- **Flow at fast typing:** Backspace, mark restore, suggestion picks, shorthands, Enter, Tab, arrow
  keys and the next key no longer lose, repeat or join text before the word.
- **Flow after a digit:** Backspace on punctuation reopens the word after the digit without
  bringing back an older word or gluing the digit to the word.
- **Flow and Telex W, Telex 2 in legacy charsets:** two w keys after punctuation no longer become
  three w characters.
- **Reopening a directly typed word with precomposed Vietnamese:** the word keeps its precomposed
  letters after a word-end key or mark restore instead of turning into keys in Preedit and Flow.
- **Double space becomes a period:** erasing the word after the double-space period and typing a
  space still makes a period; a typed period and space is no longer treated as the rule.
- **Auto-capitalize:** deleting the space right after sentence punctuation still capitalizes the
  next word.
- **Suggestions after deleting the final space:** the strip reopens for the restored word in
  Surrounding, Flow and ForwardBackspace.
- **Backspace on a restored word composed further:** deleting punctuation reopens the word and the
  next mark key still composes it in all four modes.
- **Fast shorthand undo:** two quick Backspaces after a shorthand preview erase both the
  expansion and the key returned in its place.

## [v1.5.2] - 28/12/2026

This release adds saved-state reopening of words and shorthand display choices, and fixes many
shorthand, Backspace, Flow, legacy charset and settings window issues.

### Added

- **Reopen words from saved state:** new default-on option lets Backspace reopen a just-committed word
  from bamboo-core's saved state in every input method and display mode.
- **Shorthand display:** add the Preview again on backspace option to reopen the preview when
  Backspace returns the word to the exact key.
- **Shorthand display:** choose Preview then revert, Show and keep, or Wait for word end.

### Changed

- **Wait for virtual keys to return:** default 5 ms, adding 5 ms over the measured virtual-key round trip.
- **Commit on pause:** off by default at 0 ms, with no separate switch.
- **Delete tones with Backspace:** removed the Delete & release key choice.
- **Hide underline on new installs:** enabled by default.
- **Delete tones with Backspace:** Restore mark is the default.

### Fixed

- **Shorthand after Backspace:** a macro no longer expands on the word-end key right after Backspace edits the word; typing another key clears the block.
- **VIQR with a full stop:** a shorthand like `vn` followed by `.` expands in Underline like the other modes.
- **Microsoft layout letter keys:** a key like `!` after a shorthand no longer differs between Underline and the other modes.
- **VNI French with a hyphen:** a shorthand like `vn` followed by `-` expands in Underline like the other modes.
- **TelexVniViqr with Remove mark:** Backspace in a word with mark keys like `u?(` removes the mark in Flow like the other modes.
- **VIQR dot after a vowel:** the dot composes as a tone mark and cancels the shorthand preview in all four modes.
- **Commit on pause:** the saved value is no longer wiped to 0 while Experimental features is off.
- **Focus bounce:** keeps a word being typed across a quick loss and return of window focus.
- **Old Delete tones with Backspace config:** Per character now always deletes one character even when the old release-key flag is still saved.
- **Settings window would not open after the per-app tuning popup:** a second launch now opens the main window while the popup stays up.
- **A stray key then Backspace:** Backspace restores the composed word in the delete options that restore marks.
- **A stray key then Backspace in Underline mode:** the restored word no longer falls back to its raw keys at the word end.
- **An English word then Backspace:** an English word the suggestion dictionary knows is no longer put back as a marked word; Backspace deletes one character as usual.
- **Hide underline:** turning it off brings the preedit underline back in GTK apps.
- **A stray key on a reopened word:** Backspace returns the word in all four modes.
- **Uppercase reopened word in a legacy charset:** typing on after Backspace restores the raw keys with their capitals in Underline and Flow.
- **Deleting a newline after reopening a word:** the next mark key no longer composes into the old word.
- **Backspace after a stray key in a legacy charset:** a marked word (such as `chào`) recomposes in all four modes instead of staying raw.
- **Backspace on a single composed key:** a letter such as `ư` in Telex W and legacy charsets composes again even when the dictionary treats the raw word as English.
- **Tone removal on a retoned word:** Backspace removes only the mark and no longer drops a letter in Underline.
- **Returning the tone key after a doubled key:** Flow gives the tone key back on the second Backspace instead of erasing the whole letter.
- **Capitalization after punctuation then Tab:** with auto-capitalize on, the next letter after `!` and Tab is capitalized in Flow.
- **Retone to line end:** a word typed after a space no longer attaches to the just-retouched word in Surrounding.
- **Telex 2 in legacy charsets:** Backspace after a stray key recomposes the word in Underline like the other modes.
- **Per-app tuning hotkey:** pressing it again after closing the popup no longer opens the main settings window, and the popup opens again.

## [v1.5.1] - 24/12/2026

This release keeps key repeat raw off by default and fixes how the install dialogs are laid out.

### Changed

- **Keep key repeats raw (off by default):** Flow with surrounding reports still composes normal doubles, while other Flow defers without flashing the raw pair.

## [v1.5.0] - 24/12/2026

This release adds a shortcut for the focused app's tuning window, simplifies retone, and fixes Backspace, Flow, legacy charset, emoji and shorthand issues.

### Added

- **Shortcut for the focused app's tuning window:** a new built-in shortcut, unassigned by default, opens that app's tuning window.

### Changed

- **Retone now has four choices and Keep position:** Off, Word end, Line end and Keep position; every choice works with the caret inside or at the end of the word.
- **The two per-app shortcuts report MăngRS Focus extension status** when the extension is missing, off, outdated or needs a logout.
- **Long words no longer split at 32 keys:** long words stay in one composition, and Backspace and undo cross the old boundary.
- **Backspace reopens the previous word for editing in every mode:** `tin0`, Backspace, `s` gives `tín`; `chao`, space, Backspace, `s` gives `cháo`.
- **Type the same bracket twice for the literal bracket:** `[` gives `ơ`, a second `[` gives `[`; likewise `]`, `{`, `}`.
- **Shorthands land on their last key:** `tks` gives `thanks`, Backspace gives `tk`; a shorter key waits while a longer key starts with it.

### Fixed

- **Legacy charsets:** Preedit encodes text as you type, including long words and after Backspace; Backspace and shorthands match the encoded width.
- **Emoji:** matched and unmatched shortcodes work, and text after a closed shortcode stays literal.
- **Double space becomes a period:** works after VIQR text and survives a following auto-restore.
- **Backspace and word restore:** fixes lost, duplicated or wrongly marked text and words that would not compose after Backspace in all four modes.
- **Flow:** keeps text during fast typing, Backspace across words, after an em dash, caret moves, emoji and held keys; no more duplicated or lost words.
- **Per-app tuning and settings:** retone and Backspace choices apply immediately; changing a setting takes effect at once; the shorthand table no longer freezes.
- **X11/XIM:** marks, delete order and trailing punctuation are correct when the app sends no surrounding report.
- **Google Docs:** Backspace after a shorthand and mark restore work in Surrounding; holding Backspace deletes at the right pace.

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

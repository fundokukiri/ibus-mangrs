# Changelog

[Tiếng Việt](../CHANGELOG.md) | **English**

User-visible changes to typing and in the settings window, newest first. The Vietnamese original,
CHANGELOG.md at the repository root, is the source for the What's new tab on mangrs.site and for
the GitHub release body; the fuller English version for code readers is in
docs/internal/CHANGELOG.md in the private repository.

One section per release, grouped under Added, Changed, Fixed. Released sections are never edited.

## [Unreleased]

### Changed

- **Wording of the four update dialogs:** when there is no new release it reports **Không có cập
  nhật** with "Phiên bản hiện tại đang là phiên bản mới nhất vX.Y.Z"; the invitation dialog is
  titled **Phiên bản mới X.Y.Z** and says clearly to press Cập nhật ngay to install; after
  installing the title is **Cập nhật thành công** with "Hoàn tất cập nhật phiên bản X.Y.Z, khởi
  động lại ibus để tiếp tục sử dụng"; the error dialog now has the single sentence "Không thể cập
  nhật do lỗi bất định, vui lòng thử cài đặt từ mã nguồn MăngRS" instead of a separate technical
  message per case.

### Fixed

- **Resizing the window narrow then wide no longer returns to the General page:** while on the
  About page, pulling the window narrower than 900 px and wide again made the page list select its
  first row, dragging the window to the General page and unselecting the About row. The open page
  is now kept, and the list keeps exactly one selected row.
- **Pressing Update now a second time no longer downloads the package again:** every press
  downloaded the whole package again even after a completed download, because each press used a
  new temporary folder and deleted it after installing. The package now lives in its own folder,
  /tmp/mangrs-updater, and an existing file with a matching checksum is reused without downloading
  again. The folder is deleted after installing, so a reboot loses it and the next press downloads
  as usual.
- **Update dialogs now say what they are actually doing:** the new-release invitation said it would
  open the release page in a browser while Update now actually downloads and installs; the dialog
  after installing said to restart IBus while its own button is Khởi động lại MăngRS; the
  invitation's skip button read Hủy instead of Để sau; and the English window showed Vietnamese
  text because three sentences were missing. Each dialog now states the step actually in progress.

## [v1.3.8] - 12/12/2026

Backspace in Flow now deletes exactly one character per press, the four modes that return raw keys
now behave alike, and typing English no longer repeats characters. The update dialog shows download
progress and no longer stalls on machines without a package installer.

Core: bamboo-core 0.7.0

### Changed

- **Progress bar in the new-release download dialog:** the percentage is read from the meter of
  curl or wget while downloading, replacing a static line of text.
- **The settings window opens without waiting for system check commands:** machine and engine
  information is read on a background thread after the window appears, and each check command has
  its own timeout.

### Fixed

- **Backspace in Flow deletes on the very first press:** since raw-key return in the three direct
  typing modes, Backspace in Flow went through a delete key-injection command that applications
  receiving through the engine do not execute, so several presses were needed to lose one character
  ("user" then five presses losing only one character). Flow now forwards the key straight to the
  app as before, deleting exactly one character per press.
- **Words returned as raw keys display exactly as typed in every mode:** before, only Preedit
  displayed correctly, while Surrounding, Flow and Forward Backspace showed tone-composed text
  ("tues" came out "túe", "user" came out "ủe") until the spacebar. All four modes now behave
  alike. Backspace in such words deletes exactly the character seen ("ues" + Backspace gives "ue"),
  under both tone-deletion choices.
- **Words already returned as raw keys no longer lose characters when typing continues:** a tone
  key typed afterwards was applied onto the returned text, shortening the word ("tirer" came out
  "tier" in Preedit and Flow), and in Flow a character in the middle of the word repeated until the
  spacebar rewrote the whole word. All four modes now keep the typed keys intact.
- **No more repeated characters when typing English in Surrounding and Forward Backspace:** typing
  an English word that the engine must return as raw keys mid-word and then continuing produced a
  repeated character ("tired" became "tiired", "pixel" became "piixel"). The word now comes out
  exactly as typed.
- **Update now works on machines without an app to open install packages:** on a machine with no
  installer registered for .deb or .rpm packages, the previous build stopped at the error "No
  application is registered as handling this file" after downloading. MăngRS now tries the system
  installer first, and when the machine has none, installs the package itself via pkexec using
  apt-get, dnf, zypper or yum with the usual password prompt.
- **No more lost first character with applications that ignore delete commands:** after deleting a
  character in an app that does not execute the protocol delete command, the remaining text now
  displays correctly as in a normal app instead of losing its first character.
- **A corrupted model file no longer hangs the engine:** a prediction file that is corrupt on
  download is detected and skipped at once, and typing continues normally instead of freezing until
  restart.
- **Error reports mask all typed text:** the copy-report button now also masks log lines that record
  real text under other field names, not only the two old fields.
- **No more lost words after pausing then typing again:** pausing mid-word long enough silently
  committed the word and continued typing overwrote it ("viet", pause, "n" gave "n" instead of
  "vietn"). The word is now kept exactly as typed.
- **Tone repair on capitalized words works again:** words typed with Caps Lock used to silently
  ignore every tone-repair key, including the tone-removal key ("CHÀO" + "z" kept the tone),
  because the engine compared the lowercase key against the uppercase the app reported. Now
  "CHÀO" + "s" gives "CHÁO" and "CHÀO" + "z" gives "CHAO".
- **VNI and VIQR engines repair tones on committed words without crashing the session:** the tone
  keys of these two engines are digits and punctuation, the delete arithmetic underflowed by one
  character and sent an out-of-range delete, and mutter gave up and dragged the whole GNOME session
  with it. Now "hỏi" + "1" gives "hói" instead of "1hói" or a lost session.
- **Picking a candidate on the suggestion bar with the VIQR charset:** the encoded word length
  differs from the Unicode word ("víe" became "vi'e"), the anti-stale-text guard rejected every
  tone-marked word and digit keys fell straight into the text. Picking a candidate now commits the
  correct word.
- **No more "chaoào" in applications slow to apply delete keys:** inserted text overtook its own
  delete keys (GNOME Shell search, X11 terminal heads); insertion now waits for evidence that the
  delete keys reached the screen, and when a delete key is swallowed the word keeps its typed form
  instead of corrupting.
- **Picking a candidate on the suggestion bar keeps the typed case:** candidates come from a
  lowercase vocabulary, so picking one on a composing "CHÀO" or "Chào" committed "chào" and lost
  the case entirely. Picking now carries the composing word's case pattern.
- **Emoji no longer jumps into the middle of a word in Flow mode:** pressing the emoji menu right
  after typing, before the last text batch reached the app, inserted the emoji before the pending
  text ("😀cha"). The text batch now lands first and the emoji follows ("cha😀").
- **Flow mode with a legacy charset commits in the right charset:** while typing, the screen showed
  the encoded form ("®­îc") but the final spacebar dumped raw Unicode onto the screen. Now the
  finished word, macros and emoji shortcodes all go through the encoder like every other commit
  path.
- **Safer prediction-model downloads:** the downloaded file is checked against its checksum before
  being written, and the old model is not replaced if the download is corrupt; a hung download
  also stops itself instead of hanging forever.
- **Updating through the system installer no longer reports done early:** when opening a package
  with the system installer, MăngRS keeps the package until the installer has read it and states
  clearly that it has only opened the package; pressing Cancel during a new-release download now
  also stops the download at once instead of waiting for it to finish.
- **Saving settings no longer reverts a change made from a hotkey:** changing one setting in the
  window right after a hotkey changed another now keeps both changes instead of losing one.

## [v1.3.7] - 09/12/2026

The settings window checks for new releases itself every hour, downloads the package to a temporary
folder and deletes it right after installing, offers a **Khởi động lại MăngRS** button after
installing so the panel and engine use the new release at once, and the debug log is now a single
file.

## [v1.3.6] - 09/12/2026

The two windows that used to diverge now share one list: the panel-menu item dialog and the hotkey
dialog have the same search box, grouping and checkmark on the selected item; per-app custom
settings show every row just like the main window. Typing in the Chrome address bar no longer
repeats characters, _Xóa từng ký tự_ Backspace deletes exactly one character, and settings no
longer need the model downloaded by hand.

### Added

- **One shared list for two dialogs:** adding a panel-menu item and adding a hotkey now share a
  search box, grouped items and a checkmark on the selected item.
- **Full rows in per-app settings:** all three choices of _Sửa lỗi gõ trong ô địa chỉ_, the _W thành
  ư_ row and the _Ngôn ngữ gợi ý_ row; the _Nhịp gõ_ group has one row per timing with its own
  numeric field and app switch.

### Changed

- **Model and installer:** install.sh no longer downloads the model; the model downloads inside the
  settings window, so the system installer writes nothing to the user directory.

### Fixed

- **Chrome address bar no longer repeats characters:** newer Chrome treats its suggestions as a
  selected region, so delete commands ate into it and produced dđóc instead of đóc. Both _Xoá
  thẳng_ and _Chèn dấu ·_ now produce the right text without touching the user's selected region.
- **Delete one character means one character:** Backspace deletes exactly one character on screen,
  without restoring tones and without returning keys; typing push then Backspace gives pus (before
  it was pú).

## [v1.3.5] - 08/12/2026

The prediction model moved from hand-installed to downloaded by the window itself: turning on
_Gợi ý từ khi gõ_ without a model makes the window ask and download it for you, and the **Gỡ lỗi**
page has its own download button. The model lives in the user directory so no root is needed, and
the window gained an update-check button.

### Added

- **Model right inside the window:** turning on _Gợi ý từ khi gõ_ makes the window ask and download
  the model (~100 MB) for you, with a progress bar and a cancel button; the _Model gợi ý từ_ row
  on the **Gỡ lỗi** page has its own download button.
- **No root needed for the model:** the model moved to ~/.config/ibus-mangrs/model/ with the
  version number in the file name; the engine no longer reads /usr/share and picks the highest
  version when several exist.
- **Update check:** a round icon on the **Giới thiệu** row appears when a new release exists, and
  the **Chung** tab has a _Kiểm tra ngay_ button. Pressing it downloads the right package for the
  machine, verifies SHA-256, then installs (on Arch: via install.sh).

### Changed

- **Faster install:** install-online.sh takes the prebuilt package first and only builds when the
  distro has no package or when --source is given.

### Fixed

- The model download dialog no longer hangs at 1/96; cancelling the download turns the suggestion
  switch back off; the two columns of the **Thông tin hệ thống** page align at the top edge; the
  _Cách chèn_ group is merged into one _Backend_ row.

## [v1.3.4] - 07/12/2026

The **Gỡ lỗi** page was rebuilt to the GNOME standard and the settings window became resizable,
while releases gained ready-made .deb and .rpm packages. That page also now identifies the right
typing engine process instead of reading the wrong half-started build.

### Added

- **Quick check** in the info tab: five dotted rows report whether the engine is running (with PID),
  whether the extension answers, whether the session is Wayland or X11, whether the selected
  insertion path can be built, and whether a newer release than the running one exists. The copied
  report opens with exactly those results in [OK] / [CẦN CHÚ Ý] form.
- **One-button extension row:** _Cài đặt_ / _Cập nhật_ / _Bật_ / _Đăng xuất_, and no button at all
  while the extension is running; the _Tắt_ and _Gỡ_ buttons were removed because turning the
  extension off is the per-app rule stopping receiving app names.
- **Ready-made packages:** each release now adds .deb (Ubuntu 24.04 and later) and .rpm (Fedora 41
  and later) beside the tar.gz file, the same binary registered with IBus the same way.

### Changed

- **Resizable settings window:** the window used to stand at 885px so pulling it smaller cut rows
  off sideways; it now goes down to about 440px, and rows inside a page shrink with the window
  instead of sliding past the edge.
- **Debug page rebuilt:** one centered column split into two tabs, _Nhật ký trực tiếp_ and _Thông
  tin hệ thống_; the log frame has a fixed height and always sticks to the newest line; the log
  toolbar is merged into one row; the _Khởi động lại IBus_ button became an icon on the status
  card; the typed-text hide button became an eye icon next to _Sao chép báo cáo_.
- **Tidier system info:** two equal columns fold back to one column when the window is narrower
  than 720sp, values are shown right-aligned in monospace, and the _Tệp_ row opens its containing
  folder.
- **About tab:** the version sits under the logo, _Tác giả_ and _Trang chủ_ moved into the
  _Giới thiệu chi tiết_ box, _Giấy phép_ and _Báo cáo lỗi_ became links, and _Ghi công_ lists the
  four projects with their authors.

### Fixed

- The **Gỡ lỗi** page now identifies the right typing engine (before it sometimes took a stale
  process, giving a wrong PID and reporting "Có bản mới" right after installing) and re-reads
  information every few seconds instead of only when a new log line arrives.
- Two group-title rows in the per-app settings window are no longer empty on Ubuntu 24.04 and
  Fedora 41, where the text **Dấu & Chính tả** was interpreted as markup.

## [v1.3.3] - 07/12/2026

_Xóa dấu bằng Backspace_ is merged into one row of six choices instead of two dropdowns, the
per-app settings window carries every setting an app may change, and the prediction model moved to
its own repository so source downloads became much lighter.

### Changed

- **Delete tones with Backspace** is merged into **one** row of six choices (_Gỡ dấu trước_, _Lùi
  từng phím_, _Xóa từng ký tự_, _Xóa & nhả phím_, _Xóa & hoàn dấu_, _Xóa đầy đủ_), each with an
  example right under the row. Saved settings keep their behavior.
- **Per-app settings** now carry every setting an app may change: new tone style, free tone marking,
  raw-key return, hidden underline, underline for XIM apps, address-bar fix, repeated-key deletion,
  and the _Gõ tắt_ group. Items differing from the global setting show the word **Modify**, and rows
  without their own setting show the value currently in use.
- **Tidier settings:** the prediction model moved to its own repository, so a source download is
  now about 1.6 MB instead of nearly 96 MB; install.sh downloads the model itself, and the Arch
  package takes the model as a second source. The filter box in the _Nhịp gõ_ table is removed.

### Fixed

- **Typing English:** words show the right keys immediately after typing (life no longer becomes
  lìe), pressing a tone key back and forth leaves no meaningless string, and typing on after
  deleting a whole word with Backspace no longer sticks a tone (left no longer becomes lèt).
- **Flow, Surrounding, Forward Backspace:** a URL typed in one go had its letters reversed, words
  lost the part just retyped, dropped their first letter after a swallowed delete key, and the word
  being typed vanished when two keys landed too fast.

## [v1.3.2] - 05/12/2026

The experimental switches around key holding became one rule: holding a key produces the raw
character instead of a composed tone, and a tone key pressed right after a hold belongs to that
tone. _Sửa dấu từ đã gõ_ works after Backspace, keeps the caret in place and removes the tone only
when the key asks; Backspace after a tone key retrieves that key; typing no longer degrades to raw
text until the next ibus restart.

### Added

- **Key hold** (experimental switch _Giữ phím lặp như bàn phím thường_): a held key streams raw text
  instead of composed tones (o, o gives ô, the third o begins a hold into ooo), pressing space no
  longer rewrites the held text, and each Backspace deletes exactly one character; a hold is told
  apart from a double press by the release moment.
- **Emoji and macro tables** became an editable two-column table (KEY / VALUE): clicking a row shows
  both fields right on the old text, Enter saves, Esc restores; the _Thêm_ button shows text
  instead of a bare + sign.

### Changed

- **Repair tones on typed words:** merged into one row with 5 levels (_Tắt_, _Cuối từ, giữ chỗ_,
  _Trong từ, giữ chỗ_, _Cuối từ, về cuối_, _Trong từ, về cuối_); pressing the same tone key again no
  longer loses the tone; it works after Backspace too.
- **Two switches that never worked are removed:** _Giữ từ khi gõ thêm phím_ (only changed text while
  typing but broke English words: version became véion, sort became sỏt) and _Từ điển của tôi_
  (replaced by _Gõ tắt_).
- **Settings:** the settings file drops the ibus- prefix (component is mangrs.xml, icon mangrs.png)
  so the engine is not registered twice after an upgrade; the prediction model is installed once
  for the whole machine at /usr/share/ibus-mangrs/model/ and uninstall.sh cleans it up too.

### Fixed

- **Backspace after a tone key** retrieves that key instead of deleting a character you need: u e s
  (úe) then Backspace gives ue, no longer ú.
- **Flow:** no more repeated letters with slow apps (Xinn chào cácác bạn, tôii, yêuu), no more lost
  letters when changing tones (hieenj became hện or hiêên), the same word gives the same result
  whether typed fast or slow (cauj no longer sometimes cạu sometimes cậu), and tone changes without
  blinking in Chrome no longer eat letters then repeat them.
- **Typing no longer degrades until ibus restart:** after a settings change, every word once came
  out raw (tungf, chaof); the engine now only concludes an app swallows delete commands when it sees
  the same report twice in a row.

## [v1.3.1] - 02/12/2026

_Sửa dấu từ đã gõ_ goes straight into the **Thử nghiệm** page: place the caret in or after a word
already on screen, then press a tone key to repair tones in place, press again to remove the tone,
with an option to move the caret to the end of the line afterwards. The two restore switches became
one, and each app keeps its own copy of the whole _Tùy chỉnh gõ_ table.

### Added

- **Repair tones on typed words** (experimental row): repairs tones on typed words in place, without
  deleting and retyping.
- **One typing-settings table per app:** an app rule carries its own copy of the whole table.

### Changed

- **Two restore switches merged into one:** _Khôi phục từ không phải tiếng Việt_.
- **One shared editor:** _Gõ tắt_, _Bảng emoji riêng_ and _Từ điển của tôi_ share one editor.
- **Delete tones with Backspace** gains a fourth choice, _Xóa cả chữ, hoàn dấu_.

### Fixed

- **Flow:** Backspace restores the tone just removed and retypes the word like the other modes.
- **Browser address bar:** the address-bar typing fix is on by default.

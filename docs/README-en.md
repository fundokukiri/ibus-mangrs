<p align="center">
  <img src="../data/icons/logo.png" alt="MăngRS logo" width="360">
</p>

# MăngRS

[Tiếng Việt](../README.md) | **English**

A Vietnamese input method engine for **IBus**, written in **Rust** on top of
[`bamboo-core`](https://crates.io/crates/bamboo-core). 9 input methods, 11 output charsets,
5 display modes, a GTK4 settings window, macros, an emoji picker at the caret and per-app
rules.

> Developed and tested on **Arch Linux** (IBus 1.5.35, GNOME 51, Wayland). **X11 (Xorg) is
> untested** — if you run an X11 session, a report with the debug log is welcome. The only hard
> requirements are IBus ≥ 1.5 and GTK4 + libadwaita — it should work wherever IBus works. Reports
> from other distros are welcome.

The full feature list and the usage guide live in **[FEATURES-en.md](FEATURES-en.md)** — this
file focuses on installation and troubleshooting.

## Requirements

| Distro          | Packages (the one-line installer installs them)               |
| --------------- | ------------------------------------------------------------- |
| Arch            | `ibus` `gtk4` `libadwaita` `dbus` + `gcc` `make` `pkgconf`    |
| Debian / Ubuntu | `ibus` `libgtk-4-dev` `libadwaita-1-dev` `libdbus-1-dev` + build-essential |
| Fedora          | `ibus` `gtk4-devel` `libadwaita-devel` `dbus-devel` + `gcc` `make` |

The installer detects the distro (apt / pacman / dnf / zypper), installs only what is missing
and sets up Rust through rustup. GTK 4.10+ and libadwaita 1.5+ are required (Ubuntu 22.04
ships 4.6). Only Arch is tested. IBus must be the system's input-method framework (on GNOME
it is).

## Install

### One line (online)

Downloads the source, builds and installs; missing dependencies are installed too, so only
`curl` (or `wget`) and `sudo` are needed up front. The `/dev/uinput` udev rule is set up (the
session's user gets the device through logind, no group membership) and the `uinput` module is
loaded right away and at every boot, build-only packages
installed by the run are removed afterwards, and re-running installs nothing twice. `--demo`
previews the whole run without touching anything:

```sh
curl -fsSL https://raw.githubusercontent.com/fundokukiri/ibus-mangrs/master/scripts/install-online.sh | sh
# or, without curl:
wget -qO- https://raw.githubusercontent.com/fundokukiri/ibus-mangrs/master/scripts/install-online.sh | sh
```

(Piping a script from the network to `sh` runs code from the network — review it first.)

To remove everything again:

```sh
curl -fsSL https://raw.githubusercontent.com/fundokukiri/ibus-mangrs/master/scripts/uninstall.sh | sh
```

Add `PURGE_CONFIG=1` before the command to also delete `~/.config/ibus-mangrs`; the plain
run keeps your config. `--demo` previews the removal without deleting anything.

### From a checkout

```sh
# Arch / Manjaro / EndeavourOS
sudo pacman -S --needed gcc pkgconf ibus dbus gtk4 libadwaita desktop-file-utils

# Debian / Ubuntu / Mint / Pop!_OS
sudo apt install gcc libc6-dev pkg-config ibus libdbus-1-dev libgtk-4-dev \
    libadwaita-1-dev desktop-file-utils

# Fedora / RHEL / CentOS
sudo dnf install gcc pkgconf-pkg-config ibus dbus-devel gtk4-devel \
    libadwaita-devel desktop-file-utils

# openSUSE
sudo zypper install gcc pkg-config ibus dbus-1-devel gtk4-devel \
    libadwaita-devel desktop-file-utils

# Rust (all distros)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

cargo build --release --features gui
sudo ./scripts/install.sh
ibus restart
```

The install script copies the engine to `/usr/lib/ibus-mangrs/`, registers the IBus component,
installs the udev rule and removes your user from the `input` group if an older version added it
(effective at next login). Uninstall: `sudo ./scripts/uninstall.sh` (keeps your config); it also
removes the focus extension `mangrs-focus@fundokukiri` if you installed it from the settings
window. On Arch: `makepkg -si`.

### Prediction model (word suggestions)

The engine runs without the model: without it the suggestion strip only offers emoji by
keyword. Vietnamese and English word suggestions (the "Gợi ý từ (n-gram)" switch on the
"Thử nghiệm" tab) need a model file of about **100 MB**, placed in one of two directories:

```
~/.config/ibus-mangrs/mangrs-predict-v1.bin         # per user, takes precedence
/usr/share/ibus-mangrs/model/mangrs-predict-v1.bin  # shared by every account
```

`MANGRS_MODEL_PATH=/path/to/model.bin` forces a different file (handy for experiments).

The model is **not in the source repository**: it lives in its own repository,
[ibus-mangrs-model](https://github.com/fundokukiri/ibus-mangrs-model), split into 14 parts of
7 MB to stay under GitHub's file limit, with `merge_chunks.sh` beside them. The source
repository carries only a submodule pointing there, which keeps its source zips small.

- Cloning: `git clone --recurse-submodules` (or `git submodule update --init` afterwards).
- A source zip or tarball from GitHub carries **no** model: `sudo ./scripts/install.sh` fetches
  it, joins the parts and installs into `/usr/share/ibus-mangrs/model/`; with no network it skips
  that step and the engine still installs (word suggestions are the only thing lost). It writes
  nothing into the source tree, so a later build never trips over root-owned files.
- The model is **package data**, so `sudo ./scripts/uninstall.sh` removes it with the engine and
  every account shares one copy; re-running skips the join when the file already has the right
  size.
- For a private copy (experiments, or a newer model) place it in `~/.config/ibus-mangrs/` — that
  one takes precedence and `uninstall.sh` leaves it alone.

By hand, from the model repository:

```sh
git clone https://github.com/fundokukiri/ibus-mangrs-model
cp ibus-mangrs-model/mangrs-predict-v1.bin.part* /tmp/model/   # the script deletes the parts after joining
sh ibus-mangrs-model/merge_chunks.sh /tmp/model
sudo install -Dm644 /tmp/model/mangrs-predict-v1.bin /usr/share/ibus-mangrs/model/
```

The Arch package (`makepkg -si`) fetches the model from that repository
(`source=("…::git+https://…")`). The model is only re-read when the configuration reloads, so run
`ibus restart` after placing the file (or change any setting in the settings window).

### /dev/uinput permissions (manual fallback)

The engine presses **real Backspace keys** through `/dev/uinput` for apps that cannot delete
text over IBus; without write permission those apps cannot type tone marks. Access comes from
the active session's user through logind, not from group membership. Create
`/etc/udev/rules.d/70-uinput.rules` (shipped as `data/rules/70-uinput.rules`):

```
KERNEL=="uinput", SUBSYSTEM=="misc", OPTIONS+="static_node=uinput", TAG+="uaccess"
```

Then load the module, reload the rules and log out/in once (the ACL is granted when the
session becomes active):

```sh
sudo modprobe uinput    # load the module now — many distros do not autoload it; without it /dev/uinput is missing
sudo udevadm control --reload-rules && sudo udevadm trigger --name-match=/dev/uinput
echo uinput | sudo tee /etc/modules-load.d/uinput.conf   # load at every boot
getfacl -p /dev/uinput            # must list user:<you>:rw-
```

**If an older version told you to join the `input` group, leave it**
(`sudo gpasswd -d $USER input`, then log out and back in) — that group can read every keyboard
of the machine. **If an old `/etc/udev/rules.d/80-uinput.rules` is still around, remove it**:
udev reads every file in the directory, so the old rule stays effective. Details:
[SECURITY-en.md](SECURITY-en.md).

## Enable the input source

1. `ibus restart` (after installing or upgrading the binary).
2. **Settings → Keyboard → Input Sources → +** → _Vietnamese_ → **MăngRS**
   (or `ibus engine ibus-mangrs`).
3. `Super+Space` switches between input sources (GNOME's own shortcut); the gear next to the
   engine opens the settings window.

## Configuration files

```
~/.config/ibus-mangrs/config.toml     # all settings, hot-reloaded within ~1 s
~/.config/ibus-mangrs/macros.toml     # one key=expansion per line, $TIME / $DATE
~/.config/ibus-mangrs/emoji.toml      # name = "glyph" pairs
~/.cache/ibus-mangrs/debug.log        # the debug log (while debug mode is on), rotates at 5 MB
```

## Reporting a bug

A typing bug needs the log — nobody can reconstruct it from a description. Quickest path:

1. Open the settings window and go to the **_Gỡ lỗi_** page. If you do not see it, switch on one of
   the three switches under _Advanced settings_ first (that is what turns logging on).
2. Reproduce the bug a few times, then open the settings window **without closing that
   application**.
3. Press **_Sao chép báo cáo_**. The clipboard already holds Markdown for a GitHub issue: the
   _Kiểm tra nhanh_ findings first, then the environment rows, the `config.toml` entries that differ
   from the default and the last 100 log lines.
4. Paste it into the bug report form at <https://github.com/fundokukiri/ibus-mangrs/issues/new?template=issue-report.yml>.

When 100 lines are not enough, attach `~/.cache/ibus-mangrs/debug.log` (and `debug.log.old` if it
exists), plus `journalctl --user -b | grep -i mangrs`.

Not sure it is a bug, or want to discuss a proposal before opening an issue:
<https://github.com/fundokukiri/ibus-mangrs/discussions>.

Worth knowing before you send:

- By default the log holds **no typed text** — only decisions: cursors, lengths, delete counts. The
  _Ẩn nội dung gõ và macro khi sao chép_ switch (on by default) replaces the text you typed with
  `***` in the copied report.
- If you turned on the typed-text tier yourself (to reproduce a lost character), do **not paste
  anything sensitive** — that tier records what was typed in the focused field verbatim.
- Logging writes a line per keystroke, so switch it off when you are done: _Advanced settings_,
  _Chế độ gỡ lỗi_.
- To read the log yourself: every line opens with `<epoch_ms> <tag> <key>=<value>`, failures carry
  `ok=0`, so `grep ' ok=0'` lists every failure, `grep ' del '` the delete path and `grep 'ctx
  focus'` the focus changes. A run of identical lines is kept once with `rep=<n>`.

## Troubleshooting

- **Engine not listed in Input Sources**: run `ibus write-cache --system` then `ibus-daemon -drx`;
  make sure `/usr/share/ibus/component/mangrs.xml` exists.
- **Marks do not appear in some apps** (Sublime, XWayland clients): `/dev/uinput` is missing or
  not writable — see the permissions section above. Check the session ACL with
  `getfacl -p /dev/uinput`.
- **Just installed/upgraded but it still behaves like the old version**: the running engine is
  the old code — `ibus restart` after every binary replacement.
- **Mode changes seem ignored**: an App Rule for the app overrides the global mode (see
  FEATURES-en.md, _App Rules_).
- **X11/XIM apps (JetBrains) misbehave**: try the two _X11/XIM compatibility_ switches in the
  GUI _Tuning_ page.

## Other documents

- [FEATURES-en.md](FEATURES-en.md) — the full feature list, the five display modes, per-feature usage.
- [README.md](../README.md) — the Vietnamese readme (the repo's primary readme).
- [SECURITY-en.md](SECURITY-en.md) — the trust boundary, residual risks, verification and revocation.
- [ARCHITECTURE.md](internal/ARCHITECTURE.md) — engine architecture (for code changes).
- [CHANGELOG.md](internal/CHANGELOG.md) — changes per release.

## Credits

- [**IBus Bamboo:**](https://github.com/BambooEngine/ibus-bamboo) Copyright (C) 2018 Luong Thanh Lam, [GPL-3.0 License](https://github.com/bambooengine/ibus-bamboo?tab=GPL-3.0-1-ov-file).
- [**bamboo-core (Rust):**](https://github.com/bamboo-vi/bamboo-core) Vietnamese input algorithm library in Rust, [MIT License](https://github.com/bamboo-vi/bamboo-core?tab=MIT-1-ov-file).
- [**bamboo-core (Go):**](https://github.com/BambooEngine/bamboo-core) Copyright (C) 2018 Luong Thanh Lam, [MIT License](https://github.com/BambooEngine/bamboo-core?tab=MIT-1-ov-file).
- [**fcitx5-lotus:**](https://github.com/LotusInputMethod/fcitx5-lotus) Copyright (C) 2025 Võ Ngô Hoàng Thành, 2026 Nguyễn Hoàng Kỳ, [GPL-3.0 License](https://github.com/LotusInputMethod/fcitx5-lotus?tab=GPL-3.0-1-ov-file).

## License

MăngRS is distributed under the **GNU General Public License v3.0** — the full
text is in [LICENSE](../LICENSE):

```
MăngRS is free software: you can redistribute it and/or modify it under the terms
of the GNU General Public License as published by the Free Software Foundation,
either version 3 of the License, or (at your option) any later version.

MăngRS is distributed in the hope that it will be useful, but WITHOUT ANY
WARRANTY; without even the implied warranty of MERCHANTABILITY or FITNESS FOR A
PARTICULAR PURPOSE. See the GNU General Public License for more details.

You should have received a copy of the GNU General Public License along with
MăngRS. If not, see <https://www.gnu.org/licenses/>.
```

<p align="center">
  <img src="../data/icons/logo.png" alt="MăngRS logo" width="320">
</p>

<h1 align="center">MăngRS</h1>

<p align="center">
  <a href="https://github.com/fundokukiri/ibus-mangrs/releases/latest"><img src="https://img.shields.io/github/v/release/fundokukiri/ibus-mangrs?label=release&color=teal" alt="Latest release"></a>
  <a href="https://github.com/fundokukiri/ibus-mangrs/actions/workflows/test.yml"><img src="https://img.shields.io/github/actions/workflow/status/fundokukiri/ibus-mangrs/test.yml?label=CI" alt="CI"></a>
  <a href="../LICENSE"><img src="https://img.shields.io/github/license/fundokukiri/ibus-mangrs?color=blue" alt="GPL-3.0 license"></a>
  <img src="https://img.shields.io/badge/platform-GNOME%20%C2%B7%20Wayland-informational" alt="GNOME on Wayland">
</p>

[Tiếng Việt](../README.md) | **English**

A Vietnamese input method for **IBus**, written in **Rust** on top of
[`bamboo-core`](https://crates.io/crates/bamboo-core).

9 input methods · 11 charsets · 5 display modes · GTK4 settings window · macros · emoji picker at the
caret · per-application rules.

This file covers installation and troubleshooting. Every feature and how to use it lives in
**[FEATURES-en.md](FEATURES-en.md)**.

## Contents

- [Requirements](#requirements) · [Install](#install) · [After installing](#after-installing)
- [Turn it on](#turn-it-on) · [Configuration files](#configuration-files)
- [Troubleshooting](#troubleshooting) · [Reporting a bug](#reporting-a-bug)
- [Contributing](#contributing) · [Documentation](#documentation) · [Credits](#credits) · [License](#license)

## Requirements

| Component | Minimum | Note |
|---|---|---|
| IBus | 1.5 | Must be the desktop's input-method framework (the GNOME default) |
| GTK 4 | 4.10 | Only for the settings window; Ubuntu 22.04 ships 4.6 and cannot run it |
| libadwaita | 1.5 | As above |
| Kernel | `uinput` | To press real keys in the modes that insert directly |
| Rust | stable | Only when building from source |

The one-line installer detects the distribution (apt / pacman / dnf / zypper) and installs whatever
is missing.

**Actually tested on:** Arch Linux, IBus 1.5.35, GNOME, Wayland. **Never run on X11 (Xorg)** — an X11
report is news, not a regression. Reports from other distributions are read.

## Install

### One line

The fastest path, no Rust needed: the script downloads the prebuilt package of the latest release
(`.deb`, `.rpm`, or the Arch-shaped tarball), verifies its SHA-256 and installs it. Distributions
without a package fall back to building from source; add `--source` to force a build, `--demo` to walk
through the steps without touching the machine.

With `curl`:

```sh
curl -fsSL https://raw.githubusercontent.com/fundokukiri/ibus-mangrs/master/scripts/install-online.sh | sh
```

Without `curl`:

```sh
wget -qO- https://raw.githubusercontent.com/fundokukiri/ibus-mangrs/master/scripts/install-online.sh | sh
```

It needs `curl` (or `wget`) and `sudo`. It grants `/dev/uinput` through the login session's ACL
(nobody joins a group), loads the `uinput` module now and on every boot, and removes the packages it
only needed for building. Running it again does not install twice.

Piping a script from the network into `sh` runs someone else's code — read it first if that matters
to you.

Uninstall:

```sh
curl -fsSL https://raw.githubusercontent.com/fundokukiri/ibus-mangrs/master/scripts/uninstall.sh | sh
```

Prefix the command with `PURGE_CONFIG=1` to delete `~/.config/ibus-mangrs` as well; by default the
configuration is kept. `--demo` shows what would be removed without removing anything.

### Prebuilt packages

Every release ships x86_64 packages:

| Package | For |
|---|---|
| `ibus-mangrs_<version>_amd64.deb` | Ubuntu 24.04+, Debian 13+ |
| `ibus-mangrs_<version>.bookworm_amd64.deb` | Debian 12, **engine only** (no settings window) |
| `ibus-mangrs-<version>-1.x86_64.rpm` | Fedora 41+ |
| `ibus-mangrs-v<version>-x86_64-linux.tar.gz` | Anything else, installed with `scripts/install.sh` |

Ubuntu / Debian:

```sh
sudo apt install ./ibus-mangrs_1.3.6_amd64.deb
```

Fedora:

```sh
sudo dnf install ./ibus-mangrs-1.3.6-1.x86_64.rpm
```

Then, either way:

```sh
ibus restart
```

The packages declare the minimum glibc, GTK and libadwaita versions, so an older system refuses the
install instead of installing something that cannot run. IBus registration, icons, the desktop entry
and the `/dev/uinput` permission (udev rule plus module load) are all handled.

**Debian 12** gets the engine-only package: it keeps glibc 2.36 and libadwaita 1.2, which the GTK4
settings window cannot use, so that build has no GUI — configure it through
`~/.config/ibus-mangrs/config.toml`.

Packages **do not** carry the 96 MB prediction model. Typing works without it; for suggestions,
download the model from the settings window — see [After installing](#after-installing).

### From source

Install the dependencies for your distribution:

**Arch / Manjaro / EndeavourOS**

```sh
sudo pacman -S --needed gcc pkgconf ibus dbus gtk4 libadwaita desktop-file-utils
```

**Debian / Ubuntu / Mint / Pop!_OS**

```sh
sudo apt install gcc libc6-dev pkg-config ibus libdbus-1-dev libgtk-4-dev libadwaita-1-dev desktop-file-utils
```

**Fedora / RHEL / CentOS**

```sh
sudo dnf install gcc pkgconf-pkg-config ibus dbus-devel gtk4-devel libadwaita-devel desktop-file-utils
```

**openSUSE**

```sh
sudo zypper install gcc pkg-config ibus dbus-1-devel gtk4-devel libadwaita-devel desktop-file-utils
```

**Rust** (any distribution)

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

Then build and install:

```sh
git clone --recurse-submodules https://github.com/fundokukiri/ibus-mangrs.git
cd ibus-mangrs
cargo build --release --features gui
sudo ./scripts/install.sh
ibus restart
```

`install.sh` copies the engine to `/usr/lib/ibus-mangrs/`, registers the IBus component, installs the
udev rule and **removes you from the `input` group** if an older build added it (effective at the next
login). On Arch, `makepkg -si` is shorter. Remove it with `sudo ./scripts/uninstall.sh` (the
configuration is kept); the script also removes the focus-tracking extension
`mangrs-focus@fundokukiri` if you installed it from the settings window.

`data/model` is a submodule pointing at the separate model repository, hence
`--recurse-submodules`. Without it the build still works; only the word suggestions are missing.

## After installing

### Downloading the prediction model

The engine runs without the model; until then the suggestion panel only offers keyword emoji.
Vietnamese and English word suggestions need a ~100 MB model, and the settings window fetches it:

- Turn on **Suggest words while typing**: with no model, the window offers to download it, with a
  progress bar and a cancel button.
- Or press **Download** on the *Prediction model* row of the **Debug** page.

No root is needed and nothing is written to `/usr/share`: the model lives at
`~/.config/ibus-mangrs/model/mangrs-ngram-v1.1.bin`. The directory keeps several versions — the engine
picks the highest version number (`v1.10` beats `v1.9`) and never deletes an older one.
`MANGRS_MODEL_PATH=/path/to/model.bin` forces a different file, which is handy for experiments.

`uninstall.sh` leaves the model and `~/.config/ibus-mangrs` alone.

### Updating

The settings window checks once an hour while it is open: the **About** row in the sidebar shows a
cyan dot when a newer release exists, and the **General** tab has a **Check for updates** row with a
**Check now** button. **Update now** downloads the package that matches the machine, compares its
SHA-256 with the release's `SHA256SUMS` before installing, and opens the download page for
distributions without a package. When the install finishes, the window asks whether to restart MăngRS
now — saying yes runs `ibus restart` and reopens the window on the new version.

A source install updates with `git pull` and `sudo ./scripts/install.sh`.

### Granting `/dev/uinput`

The input method presses **real keys** through `/dev/uinput` for applications that cannot delete text
through IBus. Without write access, those applications lose tone marks. The permission comes from the
**login session's** ACL (logind), never from a group.

Create `/etc/udev/rules.d/70-uinput.rules` (a copy ships in `data/rules/70-uinput.rules`):

```
KERNEL=="uinput", SUBSYSTEM=="misc", OPTIONS+="static_node=uinput", TAG+="uaccess"
```

Load the module, reload the rules, and log in once more (the ACL is only granted to an active
session):

```sh
sudo modprobe uinput
sudo udevadm control --reload-rules && sudo udevadm trigger --name-match=/dev/uinput
echo uinput | sudo tee /etc/modules-load.d/uinput.conf
getfacl -p /dev/uinput
```

Many distributions do not load the `uinput` module, and without it there is no `/dev/uinput`; the
last line must list `user:<you>:rw-`.

If an older build told you to join the `input` group, leave it (`sudo gpasswd -d $USER input`, then
log in again): that group can read every keyboard on the machine. If
`/etc/udev/rules.d/80-uinput.rules` is still there from an older build, delete it — udev reads both
files, so the old one stays in force. Details: [SECURITY-en.md](SECURITY-en.md).

## Turn it on

1. `ibus restart` after installing or upgrading the binary.
2. **Settings → Keyboard → Input Sources → +** → *Vietnamese* → **MăngRS**, or run
   `ibus engine ibus-mangrs`.
3. `Super+Space` switches input sources (a GNOME shortcut); the gear next to the input method opens
   the settings window.

## Configuration files

| File | Content |
|---|---|
| `~/.config/ibus-mangrs/config.toml` | Every setting; an edit applies within about a second |
| `~/.config/ibus-mangrs/macros.toml` | Macros, one `key=expansion` per line, `$TIME` / `$DATE` supported |
| `~/.config/ibus-mangrs/emoji.toml` | Custom emoji, `name = "character"` |
| `~/.cache/ibus-mangrs/debug.log` | Debug log (with *Debug mode* on), wiped at 25 MB |
| `~/.cache/ibus-mangrs/updater.toml` | When the last update check ran |

## Troubleshooting

| Symptom | What to do |
|---|---|
| The input method is missing from Input Sources | `ibus write-cache --system`, then `ibus-daemon -drx`; check `/usr/share/ibus/component/mangrs.xml` |
| Just installed or upgraded, behaviour unchanged | The running engine is still the old binary: `ibus restart` |
| No tone marks in some applications (Sublime, XWayland apps) | Missing `/dev/uinput` permission — see [above](#granting-devuinput); check with `getfacl -p /dev/uinput` |
| Changing the display mode does nothing | That application has its own rule overriding the global mode — see [FEATURES-en.md](FEATURES-en.md) |
| XIM applications (JetBrains) or awkward X11 clients | Try the two *X11/XIM compatibility* switches on the *Tuning* page |

## Reporting a bug

A typing bug needs the log; a written description is rarely enough to reproduce it. The quick path:

1. Open the settings window and go to the **Debug** page. If it is hidden, turn on one of the three
   logging switches on the **Advanced settings** page first.
2. Retype the failing text a few times, **keep that application in focus**, then open the settings
   window.
3. Press **Copy report** on the **Live log** tab. The text is already Markdown for a GitHub issue: the
   **Quick check** results (`[OK]` / `[NEEDS ATTENTION]` for the engine, the extension, the session,
   the insertion path and the newest release), the environment rows, the `config.toml` entries that
   differ from the defaults, and the last 100 log lines.
4. Paste it into the form at
   <https://github.com/fundokukiri/ibus-mangrs/issues/new?template=issue-report.yml>.

For more than 100 lines, attach `~/.cache/ibus-mangrs/debug.log` and add
`journalctl --user -b | grep -i mangrs`.

Unsure whether it is a bug, or want to discuss a proposal first:
<https://github.com/fundokukiri/ibus-mangrs/discussions>.

Worth knowing before you send:

- By default the log records **no typed text**, only decisions: caret, length, delete style. The
  *Hide typed text and macros when copying* switch (on by default) replaces typed text with `***`.
- If you enable the typed-text level to reproduce a lost character, do not paste anything sensitive:
  at that level the log keeps what was typed into the focused field verbatim.
- Logging records every keystroke, so turn it off when you are done (**Advanced settings**, *Debug
  mode*).
- Reading the log yourself: every line starts with `<milliseconds> <tag> <field>=<value>`; failures
  carry `ok=0`, so `grep ' ok=0'` lists every failure, `grep ' del '` the delete path and
  `grep 'ctx focus'` window switches. Consecutive identical lines are kept once with `rep=<count>`.

## Contributing

Bug reports, feature ideas and pull requests are welcome:

- How to report, build and run the gate before sending a PR: [CONTRIBUTING.md](../CONTRIBUTING.md) (Vietnamese).
- How people talk here and what the maintainer does about it: [CODE_OF_CONDUCT.md](../CODE_OF_CONDUCT.md) (Vietnamese).
- Security vulnerabilities: [SECURITY-en.md](SECURITY-en.md) — do not open a public issue.

## Documentation

- [FEATURES-en.md](FEATURES-en.md) — every feature, the five display modes, usage per area.
- [README.md](../README.md) — Vietnamese readme.
- [SECURITY-en.md](SECURITY-en.md) — trust boundary, remaining risks, checking and revoking access.
- [Releases](https://github.com/fundokukiri/ibus-mangrs/releases) — what changed in each version,
  with the packages and `SHA256SUMS`.
- Chrome/Firefox rules on GNOME Wayland need the bundled GNOME Shell extension — see
  `data/extension/README.md`.

## Credits

- [**IBus Bamboo**](https://github.com/BambooEngine/ibus-bamboo) — Copyright (C) 2018 Luong Thanh Lam, [GPL-3.0](https://github.com/bambooengine/ibus-bamboo?tab=GPL-3.0-1-ov-file).
- [**bamboo-core (Rust)**](https://github.com/bamboo-vi/bamboo-core) — the Vietnamese typing algorithm, [MIT](https://github.com/bamboo-vi/bamboo-core?tab=MIT-1-ov-file).
- [**bamboo-core (Go)**](https://github.com/BambooEngine/bamboo-core) — Copyright (C) 2018 Luong Thanh Lam, [MIT](https://github.com/BambooEngine/bamboo-core?tab=MIT-1-ov-file).
- [**fcitx5-lotus**](https://github.com/LotusInputMethod/fcitx5-lotus) — Copyright (C) 2025 Võ Ngô Hoàng Thành, 2026 Nguyễn Hoàng Kỳ, [GPL-3.0](https://github.com/LotusInputMethod/fcitx5-lotus?tab=GPL-3.0-1-ov-file).

## License

MăngRS is released under the **GNU General Public License v3.0** — the full text is in
[LICENSE](../LICENSE).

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

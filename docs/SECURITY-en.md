# Security

[Tiếng Việt](../SECURITY.md) | **English**

MăngRS is an input engine: it sees every keystroke going into applications and can put text and key
events into the focused window. This file states what it does with that position, what it refuses to
do, and where the trust boundary lies.

| Question | Answer |
|---|---|
| Where do I report a vulnerability | [Private security advisory](https://github.com/fundokukiri/ibus-mangrs/security/advisories/new), never a public issue — details [below](#reporting-a-vulnerability) |
| What does it run as | The logged-in account's privileges; no root, no setuid |
| Does it talk to the network | The engine does not. The settings window makes three HTTPS requests, only when you use it |
| Does it send what I type anywhere | No. The default log records no typed text |
| Which keys can it inject | Backspace and Delete only; text always goes through IBus |

## Trust boundary

The boundary is **the user account**. `ibus-daemon` starts the engine as the user; it never runs as
root and is never setuid. It does not defend against code running as the same user, because that code
already has channels no input engine can block: registering an IBus engine and switching to it
(`RegisterComponent`, `SetGlobalEngine`), `XTEST`/`XRecord` on X11, `AT-SPI` on Wayland, or editing
`~/.config/ibus-mangrs/*.toml` — which the engine reloads within about a second.

## What the engine can do

| Action | Mechanism | Limit |
|---|---|---|
| Inject key events | `/dev/uinput`, XTest (X11), the wlroots virtual-keyboard protocol, or libei — through `org.gnome.Mutter.RemoteDesktop` on GNOME, through `org.freedesktop.portal.RemoteDesktop` (`ConnectToEIS`) on portal-only compositors | One whitelist for every backend: **Backspace and Delete only**. Text never goes through key injection, and no backend call can type a character |
| Put text into the document | IBus `CommitText` | The focused input context only |
| Write files | `~/.config/ibus-mangrs/`, `~/.cache/ibus-mangrs/`, exports from the settings window | Never `/usr`, `/etc`, or another user's home |

**libei on GNOME:** the EI backend is registered but never selected automatically on GNOME Wayland
(mutter's API keeps the "screen is being shared" indicator lit and crashed the shell twice); the real
path is the portal, which asks for permission the first time. `libei.so.1` is loaded at runtime;
without it the engine still builds and runs, and only the libei backend stays inactive.

**The settings window** is the only place that opens a network connection, for exactly three jobs,
and only when you use them:

| Job | Sends | Receives |
|---|---|---|
| Downloading the prediction model | `GET` of 96 parts from `raw.githubusercontent.com/fundokukiri/ibus-mangrs-model` | The model file, checked to be exactly 99,999,854 bytes before it is written to `~/.config/ibus-mangrs/model/` |
| Checking for a release | `GET https://mangrs.fundoku.io.vn/version.json`, at most once an hour while the window is open (and whenever you press **Kiểm tra ngay**) | A version number; nothing beyond the request is sent |
| Installing a release | `GET` of the package plus the release's `SHA256SUMS` | The package, with its SHA-256 **verified before installing**; a mismatch deletes it |

No machine identifier, no telemetry, no typed text. The debug log (`debug_log = true`) is off by
default and created with mode `0600`; only the richer level (`debug_log_text`) can hold what you typed.

## `/dev/uinput` access

The udev rule `70-uinput.rules` tags the device `uaccess`, and `systemd-logind` grants an ACL to the
user of the **active session**, revoking it when the session ends. No group is involved.

Older builds added the user to the `input` group — that group can read every `/dev/input/event*`,
which is a system-wide keylogger surviving the lock screen. The installer now removes that membership
and deletes a leftover `80-uinput.rules` (udev reads every file in `rules.d`, so the old rule would keep
the group access alive next to the new one). The `uinput` module is loaded at install time and on every
boot through `/etc/modules-load.d/uinput.conf`; the uninstaller only removes that file when it still
holds exactly `uinput`.

`/dev/uinput` is opened lazily and retried every two seconds while unavailable (logind may grant the
ACL after the engine starts). Without it, Surrounding falls back to protocol deletes or forwarded
Backspace keys — never a silent failure. On X11, XTest is tried first, so the ACL is not a
requirement there.

## Remaining risks (accepted)

1. **The ACL is a per-user capability, not a per-process one**: any process under the same account can
   open `/dev/uinput` and create its own virtual keyboard, mouse included.
2. **The ACL survives a locked session**, so injected keys can reach the lock screen or a password
   field. The engine does nothing when no composition needs rewriting, but the capability exists.
3. **Injection follows focus**: rewrites are paced over a few milliseconds; if focus changes in
   between, the remaining keys land in the new window. The engine therefore confirms the client before
   rewriting and drops the rewrite when it cannot.
4. **A compromised account means a compromised engine**: its configuration, binary and log are all
   writable by the user, by design.
5. **X11 has no per-client isolation** (`XTEST`, `XRecord`); the hardening here only means something on
   Wayland.

## Checking your own machine

```sh
id -nG | tr ' ' '\n' | grep -x input; echo "exit=$?"      # 1 is good: not in the input group
head -c 1 /dev/input/event0                               # Permission denied
getfacl -p /dev/uinput | grep -E 'user:'                   # must list user:<you>
for f in /sys/class/input/event*/device/name; do
    n=$(cat "$f" 2>/dev/null)
    case "$n" in *mangrs*) cat "${f%name}capabilities/key";; esac
done
# expected: 800000000000 4000 — bits 14 and 111 only, i.e. Backspace and Delete
```

## Revoking access

```sh
sudo rm /etc/udev/rules.d/70-uinput.rules
sudo rm /etc/modules-load.d/uinput.conf
sudo udevadm control --reload-rules && sudo udevadm trigger --name-match=/dev/uinput
ibus restart
```

Preedit and Forward Backspace never touch the device; without it, Surrounding falls back to protocol
deletes or forwarded Backspace keys and Flow falls back to Forward Backspace — typing still works.

## Reporting a vulnerability

Open a [private security advisory](https://github.com/fundokukiri/ibus-mangrs/security/advisories/new)
on the GitHub repository instead of a public issue. Include the version, the distribution and desktop,
the mode in use, and a log with `debug_log = true` (leave `debug_log_text` off unless the report needs
the typed text).

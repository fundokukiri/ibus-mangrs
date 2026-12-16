# Security Policy

[Tiếng Việt](../SECURITY.md) | **English**

MăngRS is an input engine for IBus. By design, the engine observes every key typed in applications
and can insert text and key events into the active window. This file describes the trust model that
applies to that position: what the engine is allowed to do, where its limits are, and which channel
users should use to report a vulnerability.

| Question | Answer |
|---|---|
| Where do I report a vulnerability | [Private security advisory](https://github.com/fundokukiri/ibus-mangrs/security/advisories/new), never a public issue; see [Reporting a vulnerability](#reporting-a-vulnerability) |
| What does it run as | The logged-in account's privileges; no root, no setuid |
| Does it talk to the network | The engine does not. The settings window performs three HTTPS operations, only when you use them |
| Does it send what I type anywhere | No. The default log records no typed text |
| Which keys can it inject | Backspace and Delete only; text always goes through IBus |

## Trust model

The trust boundary is **the user account**. ibus-daemon starts the engine with the user's
privileges; it never runs as root and never uses a setuid binary. The engine does not defend
against code running as the same user, because such code already has channels no input engine can
block: registering another IBus engine and switching to it, XTEST/XRecord on X11, AT-SPI on
Wayland, or editing the configuration files in ~/.config/ibus-mangrs/, which the engine reloads
within about a second.

## Capabilities and limits

| Action | Mechanism | Limit |
|---|---|---|
| Inject key events | /dev/uinput, XTest on X11, the wlroots virtual-keyboard protocol, libei, the RemoteDesktop portal, Mutter RemoteDesktop on GNOME | One shared whitelist for every backend: **Backspace and Delete only**. No backend can inject a character |
| Insert text into a document | IBus CommitText | The focused input context only |
| Write files | ~/.config/ibus-mangrs/, ~/.cache/ibus-mangrs/, /tmp/mangrs-updater (the waiting package, mode 0700, deleted right after the install), files exported from the settings window | No writes outside these locations |

The libei path on GNOME is present in the code but is never selected automatically, because it keeps the screen-sharing indicator on and has crashed the shell. The path used in
practice is the portal, which requests permission on first use. Without libei.so.1 the engine
still builds and runs normally; only the libei path stays inactive.

## Network, logs, and user data

The settings window is the only component that connects to the network, and only for these three
operations, triggered by you:

| Operation | Sends | Receives |
|---|---|---|
| Download the prediction model | An HTTPS request in 96 parts to the model repository on GitHub | The model file, verified for exact size of 99,999,854 bytes and SHA-256 before being written to ~/.config/ibus-mangrs/model/ |
| Check for a new release | GET https://mangrs.fundoku.io.vn/version.json, at most once an hour while the window is open and on each **Kiểm tra ngay** press | A version number; nothing beyond the request is sent |
| Install a new release | GET of the package and the SHA256SUMS of the corresponding release (the sums are fetched every time) | The package in /tmp/mangrs-updater, with its SHA-256 verified **before installing**; a mismatch aborts the install, and a file whose hash matches is installed again instead of downloaded again |

There is no machine identifier, no telemetry, and no transmission of typed text. The debug log is
off by default and created with mode 0600. Only the typed-text level can contain what the user
typed.

## /dev/uinput access

Rule 70-uinput.rules marks the device with uaccess so that systemd-logind grants an ACL to the **active
session's** account and revokes it when the session ends. Access does not go through any user
group.

Older installs added the user to the input group, which can read every device in /dev/input/event*,
including while the screen is locked. Current installs remove the user from that group and delete
any leftover 80-uinput.rules (udev reads every file in rules.d, so the old rule would keep group access in place alongside the new rule). The uinput module is loaded at install time and again
on every boot through /etc/modules-load.d/uinput.conf.

The device is opened on demand and retried every two seconds while unavailable, because logind may
grant the ACL after the engine has started. Without access, Surrounding falls back to protocol
deletes or forwarded Backspace keys and Flow falls back to Forward Backspace; it never fails without telling you. On X11, XTest is tried first, so typing does not require the ACL there.

## Accepted residual risks

1. **The ACL is a per-account capability, not a per-process one.** Any process under the same
   account can open /dev/uinput and create its own virtual keyboard, including a virtual pointer.
2. **The ACL remains valid while the session is locked.** Injected keys can reach the lock screen
   or a password field. The engine does nothing when no rewrite is required, but the access
   capability exists.
3. **Rewrites follow the selected window.** Keys are paced with a gap of a few milliseconds; if the selected window changes in between, the remaining keys can reach the new window. The engine confirms the correct application
   before rewriting and aborts the rewrite when it cannot be sure.
4. **A compromised account means a compromised engine.** Configuration, executable and log are all
   user-writable by design.
5. **X11 has no per-client isolation.** XTEST and XRecord have no client boundary, so the measures
   in this file only have meaning on Wayland.

## Self-check

```sh
id -nG | tr ' ' '\n' | grep -x input; echo "exit=$?"
head -c 1 /dev/input/event0
getfacl -p /dev/uinput | grep -E 'user:'
for f in /sys/class/input/event*/device/name; do
    n=$(cat "$f" 2>/dev/null)
    case "$n" in *mangrs*) cat "${f%name}capabilities/key";; esac
done
```

Expected results: the first command prints `exit=1` (not in the input group), the second is
denied permission, the third lists `user:<username>`, and the capabilities contain only bits 14
and 111, i.e. Backspace and Delete (800000000000 4000).

## Revoking access

```sh
sudo rm /etc/udev/rules.d/70-uinput.rules
sudo rm /etc/modules-load.d/uinput.conf
sudo udevadm control --reload-rules && sudo udevadm trigger --name-match=/dev/uinput
ibus restart
```

Without the device, Preedit and Forward Backspace still type normally.

## Reporting a vulnerability

Open a [private security advisory](https://github.com/fundokukiri/ibus-mangrs/security/advisories/new)
instead of a public issue. Reports should include: the MăngRS version, distribution and desktop,
the display mode in use, and a log with debug_log = true, keeping debug_log_text off unless the
report requires the typed text. Please keep vulnerability details private until a fix is released
or the maintainers agree to publish them.

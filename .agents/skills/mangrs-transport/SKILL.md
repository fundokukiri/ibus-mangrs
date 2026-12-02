---
name: mangrs-transport
description: Injection-transport rules for MăngRS — the BackendOps whitelist, the four backends and how one is selected, the libei ban on GNOME, the mutter-relay injection ban versus relay-safe backends, and the autorepeat interaction. Use when touching src/transport or src/uinput, adding or changing an injection operation, debugging which backend a session picked, or investigating held-key/deleted-text behaviour.
---

# MăngRS injection transports

Modes that rewrite text outside the IM channel press real keys through a backend behind
`BackendOps` (`src/transport/`). Committed text always rides the IM channel, so no backend can
type text.

## The whitelist is a security boundary

`BackendOps` has exactly Backspace and Delete (plus `type_text` on the compositor backends, used
only to rewrite a word through a keymap holding just those codepoints). Adding an operation is a
security-relevant change: it must come with its call site and a test update, because an
injection bug can type text desktop-wide. The uinput device registers only those keycodes, so
the kernel enforces the same limit. Never widen this silently.

## The four backends

| Kind | Reaches | Selected when |
| --- | --- | --- |
| `Uinput` | every Linux session (kernel `/dev/uinput`) | preferred on GNOME Wayland; fallback elsewhere |
| `XTest` | X11 sessions | X11 first choice; needs no device node |
| `WlrVirtualKeyboard` | Hyprland, wlroots (`zwp_virtual_keyboard_v1`) | Wayland, non-mutter |
| `Libei` | mutter 51+ direct RemoteDesktop API, and portal-only compositors | last rung; **never auto-selected on GNOME** |

## Selection

`preference_order()` reads the session at startup and walks it through `constructors`. A kind
whose construction fails is **denied** so it is not re-attempted every keystroke. Denials clear
on the FocusIn re-select (`re_request`, the only config-apply path that re-selects) and, paced by
`RE_REQUEST_COOLDOWN`, from the key path. A healthy held backend is kept wherever the walk
reaches its kind, so focus changes and config saves cannot churn the acquisition.

The uinput denial is retried per keystroke (logind's ACL can land minutes after spawn); the
other denials stay sticky until the next FocusIn, because their constructors are expensive or
environment-fixed.

## The libei rule

Never auto-select libei on GNOME. The engine-held session shows the screen-sharing indicator
for its whole lifetime, and mutter 51 segfaults when an EI client vanishes — measured live,
twice logging the session out. Re-enable only after an indicator-free acquisition and the
upstream crash are resolved. `libei.so.1` is dlopen'd, so the engine builds and runs where it
is absent.

## Relay ban versus relay-safe

`injection_forbidden` applies at the engine layer to every backend whose keys the engine itself
injects on a mutter relay. The compositor-routed backends (`Libei`, `WlrVirtualKeyboard`) are
exempt (`injection_relay_safe`): the compositor routes their events, so the relay race cannot
arise.

## Autorepeat interaction (do not "fix" by fabricating keys)

Every injected press+release resets the compositor's keyboard-repeat state machine, so a held
vowel freezes at the composed pair in injection-based modes. Not fixable engine-side: IBus
carries no repeat flag and the first repeat is indistinguishable from a deliberate press.
Fabricating keystrokes is forbidden by the safety rules. The workaround is per-app mode
selection (Surrounding honours the protocol delete and repeats normally) or the experimental
`keep_repeats_raw` guard, which streams raw letters during a detected hold so no injection
fires.

## Verify

- The transport choice is logged; read it back with `grep 'ctx backend='` (see
  `mangrs-debug-log`).
- The e2e suites really resolve the injection branches because `/dev/uinput` is writable in the
  agent's container; they assert on the signal stream and never press keys.

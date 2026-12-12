# Contributing to MăngRS

[Tiếng Việt](../CONTRIBUTING.md) | **English**

This file explains what to send where, what to run before sending, and what may be asked during
review.

## Branches

The **dev** branch is where development happens; master only receives finished work and is used for
releases. Open pull requests against **dev**, and rebase onto the latest dev before sending.

The steps: fork the repository, create a branch from dev (fix/ten-loi or feat/ten-tinh-nang), make
your changes and commit, then open a pull request against dev. Branches do not need to be perfectly
clean; reviewers may ask for a squash.

## Where to send what

| What you have | Where it goes |
|---|---|
| Wrong tone marks, lost characters, repeated characters, or text that cannot be inserted in an app | **Issue**, using the [Báo lỗi gõ](https://github.com/fundokukiri/ibus-mangrs/issues/new/choose) form |
| You want a new feature, or want to discuss an approach | **[Discussions](https://github.com/fundokukiri/ibus-mangrs/discussions)**, the [Ý tưởng] template |
| A question about installation, configuration, or how to type a word | **Discussions**, the [Hỏi] template |
| A security vulnerability | **Do not open an issue**; see [SECURITY.md](../SECURITY.md) |
| Finished code | **Pull request** (see below) |

Typing bug reports should include the report from the **Gỡ lỗi** page (how to get it is described
in [README.md](../README.md)); without a log, a round of questions is needed before the bug can be
reproduced.

## Building and trying it

Requirements: stable Rust, GTK4 and libadwaita (development packages), libdbus-1. On Arch:

```sh
sudo pacman -S --needed base-devel rust gtk4 libadwaita dbus
```

Build:

```sh
cargo build --release --features gui
```

Open the settings window on its own:

```sh
./target/release/ibus-engine-mangrs -gui
```

Installing into the system needs root: sudo ./scripts/install.sh. This script does not download the
prediction model; the settings window downloads it when you turn that feature on.

Actually tested on **GNOME Wayland**. The X11 path is in the code but has never been run, so a bug
report on X11 is new information, not a regression.

## Before you open a pull request

Run these three commands before sending; a pull request is only approved when all three pass:

```sh
./scripts/gui-test.sh
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

./scripts/gui-test.sh runs a real GTK window, so it uses a virtual (broadway) display instead of
your current screen. Record the results in the pull request description.

Code structure: [ARCHITECTURE-en.md](ARCHITECTURE-en.md).

## Code principles

- **A bug fix ships with a test that reproduces the bug first.** Write the failing test first, fix
  until it passes, and say in the PR that you reverted the fix to confirm the test goes red.
- **One logical change per commit.** Conventional Commits, subject line at most 72 characters, body
  says what users will see change and why.
- **Code and comments in English**; user documentation in Vietnamese (the -en version where a pair
  exists).
- **No panic in the typing path**: one panic in the engine breaks typing across the whole desktop.
- **The engine knows nothing about D-Bus**: the engine layer must be testable without a daemon;
  only the server touches IBus.
- **Never log what the user types** in the default log.
- **Adding a new option needs discussion first**: every switch is a combination of behaviors that
  must be tested.
- **Keep changes small**: fix exactly what is broken, no bundled refactors.

## What a pull request contains

The template is ready when you open a PR; sections to note:

- One job per PR, description under 800 characters, problem first then the fix; every number says
  how it was measured.
- Choose a **change type**, and write Fixes #... if this PR is tied to an issue.
- State clearly **what was not tested**: which apps, which desktop, X11 or Wayland. For interface
  changes, attach before and after screenshots.
- If AI helped write part of it, keep the final line Assisted-by: AI. Do not add odd trailers or
  automatic signatures.

## License

The project is released under **GNU GPL-3.0** ([LICENSE](../LICENSE)). Opening a pull request means
you agree that your contribution is released under the same license, and that you have the right to
submit it.

Code from other engines is for **behavior reference only**; many engines use different licenses, so
copying code from them must be asked about first.

# ibus-client-sim

[Tiếng Việt](README.md) | **English**

A headless IBus client. It types keys into the **real engine over D-Bus** and keeps the text the
engine commits, so a bug can be reproduced without a window, without the owner's keyboard seat and
without touching `~/.config/ibus-mangrs`.

It exists because the interesting bugs live in the gap between the engine and the application: a
client applies our writes *after* the engine sent them, and the surrounding-text report it sends back
can be older still. `--lag` delays that report by the given milliseconds.

## Run

`ibus-client-sim` is committed next to this file, so a clone needs no Rust toolchain:

```sh
./run.sh --text "hieenj tieengs quas "            # 60 ms per key, no report lag
./run.sh --text "hieenj " --speed 40 --lag 15     # a client whose report lags 15 ms
./run.sh --file ../typing-test/text.txt --speed 40 --lag 30
MANGRS_SIM_MODE=preedit ./run.sh --text "hieenj "
MANGRS_SIM_ATOMIC=1 ./run.sh --text "hieenj "     # the experimental rewrite switch
```

Inside a distrobox container `/usr/lib/ibus-mangrs/` is the **container's** copy; the engine the real
desktop runs lives at `/run/host/usr/lib/ibus-mangrs/` and can be tested as is:

```sh
MANGRS_SIM_ENGINE=/run/host/usr/lib/ibus-mangrs/ibus-engine-mangrs \
    ./run.sh --text "hieenj " --speed 40 --lag 30
```

Rebuild it after changing `src/main.rs` (this replaces the committed binary):

```sh
cargo build --release && cp target/release/ibus-client-sim ibus-client-sim && strip ibus-client-sim
```

The committed binary was built on Arch Linux and links glibc dynamically: on another distro, in a
container or on a different libc, rebuild it there instead of trusting the copy.

Each run types the keys twice: once at `--reference` (150 ms, no lag) and once at `--speed` with
`--lag`, then prints both strings and exits non-zero when they differ.

## What it does

- Starts a private `dbus-run-session`, a fresh config in a temp dir and the engine binary, then talks
  to `org.freedesktop.IBus.mangrs` directly at `/org/freedesktop/IBus/Engine/1` (the daemon this
  machine ships exports no objects, so there is nothing to talk to in the middle).
- Sends both the press and the release of every key (`ProcessKeyEvent`).
- Does what an application does: a key the engine returns `false` for is typed by the client itself.
- Applies `CommitText` and `DeleteSurroundingText` to its own buffer, and reports that buffer back
  through `SetSurroundingText` — late by `--lag`.

## What it needs

- `dbus-run-session` and `dbus-send` (they come with `dbus`).
- An engine binary: `target/release`, then `target/debug`, then `/usr/lib/ibus-mangrs/`, then
  whatever `ibus-engine-mangrs` is on `PATH`. `MANGRS_SIM_ENGINE=/path/to/binary` overrides.
- `MANGRS_SIM_BIN=/path/to/binary` overrides the client binary itself.
- `bwrap` (bubblewrap) when the machine has `/dev/uinput`. Without it the tool refuses to run
  rather than risk pressing keys on the real desktop. On a machine with no `/dev/uinput` it runs
  bare and needs nothing.

## Safety

- The engine runs under `no-uinput.sh` (`bwrap --bind / / --dev /dev`), so `/dev/uinput` does not
  exist inside: the tests can never press a real key on the owner's desktop.
- `WAYLAND_DISPLAY` and `DISPLAY` are cleared for the engine: no injection backend can be built.
- Private session bus, private `XDG_CONFIG_HOME`/`XDG_CACHE_HOME`, nothing written outside the temp
  dir. The engine is killed when the run ends.
- `unshare -rm` instead of `bwrap` does not work: inside a user namespace the engine's D-Bus calls
  get no reply (`NoReply`), so it never registers.

## Debugging a run

- `MANGRS_SIM_DEBUG=1` — every call, every key, every signal the engine sends.
- `MANGRS_SIM_LOG=true` — the engine's own debug log (`debug_log`/`debug_log_keys`).
- `MANGRS_SIM_KEEP=1` — keep the temp dir (config, engine log, `debug.log`) and print its path.
- `MANGRS_SIM_MONITOR=1` — also run `dbus-monitor` into `monitor.txt` (this is how the
  "arguments sent as one struct" bug in the tool itself was found).

## Known limits

- No uinput and no compositor, so the routes that press real keys cannot run: the engine answers
  `del mode=forward why=no_backend` and asks the client to press `Backspace` itself
  (`ForwardKeyEvent`), which the client here does. This covers the protocol and last-mile text
  handling, not the key transport — a word whose rewrite needs typed commits (the uinput path) is
  still only covered by the in-process tests.
- The client is one text buffer at the caret; apps that report late, drop deletes or force a mode
  through app rules are modelled only by `--lag` and the config the run writes.

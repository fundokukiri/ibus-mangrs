---
name: mangrs-round-gate
description: The gate a MăngRS code-change round must pass, plus cargo resource discipline, GUI tests on a virtual display, the e2e suites against the real binary, and installing/testing from a distrobox container. Use when running or reporting a round's verification, running GUI or e2e tests, deciding how to invoke cargo, or installing the built engine on the host.
---

# MăngRS round gate

## Round structure (RAM/CPU discipline)

Details in `docs/internal/ARCHITECTURE.md` § Testing, "Resource-aware verification".

- Iterate with targeted `cargo test --lib <filter>` (one test binary, not ~20) plus `cargo check`
  for a fast pass.
- Run the full gate once per round, right before the commit.
- Every cargo invocation is capped and niced. Never run cargo while the owner is building a release
  (LTO).

## The gate (exit condition of a round)

Run all of these and report the results in the completion summary:

```sh
cargo test                 # the whole suite, never a filtered subset
cargo clippy --all-targets
cargo fmt --check
./scripts/gui-test.sh      # only when GUI code changed
```

Never a bare `cargo test --features gui` — that presents real windows on the owner's desktop.
Targeted `--lib` runs during iteration never substitute for the gate. A round reported complete
without the gate is a process error: run it immediately and report, do not wait for the owner to
notice.

## Cost checkpoints (measured on the owner's 16-core host)

| Step | Cost |
| ---- | ---- |
| `cargo test` | about 6 s |
| `./scripts/gui-test.sh` | about 30 s |
| `cargo clippy --all-targets` | 0 to 2 s once the crates are built |
| `cargo fmt --check` | instant |
| `cargo build --release --features gui` (LTO) | about 46 s — once per round, after the commit |

The gate costs seconds; never skip it to save time. The one heavy step is the release build.

`[profile.dev]` ships `debug = 1` — gdb keeps backtraces and stepping but not variable inspection;
override a session with `--config 'profile.dev.debug=true'`.

## Cargo invocation rules

- **Never run a bare cargo command.** cargo's default `-j` equals the core count, so an uncapped
  compile pegs all 16 threads for the whole compile+link phase and the owner experiences the
  machine as frozen (measured 22/11).
- Every invocation is `nice -n 19 env -u RUSTC_WRAPPER cargo ... -j 8`, or `-j 4`/`-j 2` when the
  owner is actively using the machine, or `taskset -c 0-3` in front of it when the machine still
  stutters at 8 jobs.
- Rustup shims break under this harness (`unknown proxy name: 'zcode'`): run
  `env -u RUSTC_WRAPPER cargo ...` or prepend `~/.rustup/toolchains/stable-*/bin` to PATH.

## GUI tests

`cargo test --features gui` builds `src/gui/tests.rs` scenarios that call `win.present()`, so
windows flash over whatever workspace the owner is working in — they have asked for this to stop.

Run them through `scripts/gui-test.sh`, which starts GTK's own virtual display (a throwaway
`gtk4-broadwayd`, already shipped with gtk4 on this host) and stops it afterwards:

```sh
./scripts/gui-test.sh                  # the whole GUI gate
./scripts/gui-test.sh --lib gui::tests # extra arguments go to cargo
```

Plain `cargo test` compiles no GTK code and opens nothing, so iteration stays silent.

The suite enforces this itself: `gtk_widget_scenarios` panics with "refusing to open windows on the
real desktop" unless the display is broadway, and with "GTK could not start" when no display
exists, so a bare `cargo test --features gui` fails instead of drawing on the owner's screen
(`MANGRS_GUI_TESTS=1` is the deliberate escape hatch).

**Always `-- --test-threads=1`**: several `server::tests::*` count lines in one process-wide debug
log, so a parallel full-suite run goes red on real races (measured on HEAD too, ~1 to 3 runs in 5) —
single threaded costs ~30 s instead of ~13 s and is stable.

Broadway is a virtual display, not the owner's compositor: it proves the widgets, never how they
look on Wayland.

## target/ discipline

`target/` never garbage-collects itself: every gate, clippy pass, feature variant and revert cycle
leaves artifacts behind. At round start check `du -sh target`; above ~4 GB run
`cargo clean -p ibus-mangrs` and `rm -rf target/debug/incremental` without asking — standing
approved, both only touch regenerable build cache and dependencies stay warm (this crate recompiles
in seconds). A full `cargo clean` requires the owner's approval: it recompiles every dependency.

## Distrobox

The agent may run inside a distrobox container. Then `/usr` is the container's, the host root is at
`/run/host`, and the two session buses are separate, so nothing here can disturb the desktop.

- `sudo ./scripts/install.sh` from inside installs into the **container's** `/usr`: the owner's
  desktop keeps the old binary. Install on the host with
  `distrobox-host-exec sudo ./scripts/install.sh`, and state which binary the desktop got in the
  round summary.
- The owner still runs `ibus restart` themselves.
- Binaries built in the container do run on the host (both Arch, glibc 2.44), and the engine the
  desktop actually runs can be tested from inside with
  `MANGRS_SIM_ENGINE=/run/host/usr/lib/ibus-mangrs/ibus-engine-mangrs` (see
  `tests/ibus-client-sim/README-en.md`).
- `~/.local/bin/cargo` may be a distrobox wrapper, so `cargo test` / `clippy` / `fmt` from the host
  run inside the container and their binaries still work on the host. The GUI gate cannot be split
  that way — the tests would run in the container while the broadway display stayed outside — so
  `scripts/gui-test.sh` detects the shim and re-runs itself inside the container; run it as usual
  from either side.

## The e2e suites (not part of the gate)

The 14 `tests/e2e_*.rs` suites (55 cases) drive the real release binary over a private D-Bus
session. They are `#[ignore]`d by design, so plain `cargo test` never fires an engine at the
owner's bus. Run them when a change reaches the wire — protocol deletes, preedit shapes, modes,
charsets, input methods — then report the result separately from the gate.

```sh
nice -n 19 env -u RUSTC_WRAPPER cargo build --release --features gui -j 8   # run.sh only builds when the binary is MISSING
nice -n 19 env CARGO_BUILD_JOBS=8 tests/e2e/run.sh              # all 14 targets, ~2.5 min
nice -n 19 env CARGO_BUILD_JOBS=8 tests/e2e/run.sh modes        # one feature file
MANGRS_E2E_FILTER=xim tests/e2e/run.sh modes                    # one case substring
```

`run.sh` builds only when the release binary is missing, so a stale `target/release/` silently
tests old code — build explicitly first. `cargo test` stops at the first red target, so after a
failure re-run the later features individually to learn their real state. Read a run back with
`grep -E '^\[(PASS|FAIL)\]' <log>`.

Because `/dev/uinput` is writable in the container, the injection branches really resolve, but the
cases never press keys — they assert on the signal stream. What they cannot prove: behaviour inside
real desktop applications, or the engine under the host's live `ibus-daemon`.

## No leftover processes

Anything we spawn (background commands, probes, test daemons, watchers, `dbus-run-session`
sessions) is killed the moment its result is collected. Before reporting a round complete, check
for still-running background tasks and stop them. Never touch the owner's session (`ibus-daemon`,
the desktop). Kill the engine with `pkill -x ibus-engine-man` — comm truncates at 15 chars, and
`-f` also matches your own shell.

Live-daemon testing, gdbus driving, and debug-log recipes: `docs/internal/ARCHITECTURE.md` § Testing.

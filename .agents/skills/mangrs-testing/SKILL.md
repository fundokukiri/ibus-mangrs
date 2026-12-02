---
name: mangrs-testing
description: What a MăngRS test change must cover — the fix-fails-without-the-fix proof, the display-mode matrix, the 912-case golden table, uinput auto-skip, the keys-test fixture format, when the 14 e2e suites apply, and the manual typing tool with its measured speed limits. Use when adding or updating tests, deciding coverage for a behavior change, proving that a bug fix actually fixes the bug, choosing between a unit test and an e2e case, or reproducing a bug that only shows while typing fast in a real app.
---

# MăngRS testing

## Prove the fix

A bug fix comes with a test that fails without the fix. Verify by reverting the fix and watching
the test go red, then restore it.

## Golden cases

The 912-case golden table must never regress. It runs as part of `cargo test` with no
D-Bus/daemon.

## Mode matrix

A behavior change gets tests in the **three core display modes** (Preedit, Surrounding, Flow), plus
ForwardBackspace and OFF when the change reaches their arms. Cover:

- mark undoing
- digits adjacent to words
- `uo/ươ`
- `qu`
- `gi`
- tone placement

The five display modes live in `ModeConfig::ALL`: Preedit (default), Surrounding, Flow,
ForwardBackspace, OFF.

## uinput

The uinput test auto-skips without `/dev/uinput`; set `MANGRS_REQUIRE_UINPUT=1` to enforce it.

## Fixtures

`tests/keys-test` is one line of keystrokes with `{token}` keys, replayed by
`src/engine/keys_workload_probe.rs` through the real `Engine` in the way the server drives it. The
contract that test asserts: the lone `x` from the `{home}x{end}` stretch must reach the application
**exactly once** per round in each mode. Real-app runs showed 0..3 over the project's history, so
the count is the point of the fixture, not the surrounding words.

- Tokens the probe accepts: `{backspace}`, `{home}`, `{end}`, `{delete}`, `{left}`, `{right}`,
  `{space}` (a bare `{ }` means a space too). Every nav/edit token replays as `reset()`, so they
  all exercise the same engine path. An unknown token panics — extend the match in the probe before
  you use a new one. The committed file currently uses only the first five.
- Keep it one line. The probe reads the whole file as one token stream; a newline would be typed
  as a literal character.
- It is a committed fixture, not generated: edit it by hand and run
  `cargo test --lib keys_workload` to see the probe's own message.

## The manual typing tool

`tests/typing-test/` is the third layer: a binary that presses real keys through `/dev/uinput` into
whatever window has focus, then reads the text back through the clipboard and compares. `cargo test`
never runs it, and neither does the gate — it needs a desktop and an active MăngRS input source.

```sh
cd tests/typing-test
./run.sh                  # text.txt at 60 ms per key
./run.sh 120              # slower
./run.sh 120,60,20        # replay at three speeds, labelled [[120]] in the text
./run.sh 60 --expect text.expect.txt
```

`run.sh` always passes `--file text.txt`; for `cases.txt` or a file of your own, call the binary
directly (`./typing-test --file cases.txt --speed 60`) and note that `run.sh` rebuilds it when
missing.

Reach for it when the user reports a bug **only while typing fast** or only in a real application —
the two things no automated layer can reproduce. Its measured limits are part of the tool's
contract, so quote them instead of re-deriving:

- 60, 90, 120 and 150 ms per key produce identical text.
- **30 ms is the boundary**: two runs gave one pass and one failure, and the failure was always a
  word needing three Backspaces to fix a mark (`tieengs` → `tiêng`, `dduwowngf` → `đương`). One
  measured pumping round trip is 30-33 ms, so the next key arrives before the delete cluster lands.
- 20 ms loses characters at random.
- **Only trust runs at 60 ms or slower.** A real typist at 80-200 ms is outside the risky range.
- Shift does not reach the app on this desktop (`Xin` arrives as `xin`), so write lowercase keys and
  use plain-character labels.
- The tool sets no mode and does not check which one is on; an app rule pinned to another mode
  silently overrides the one the user picked.

The binary in that directory is `.gitignore`d and `run.sh` rebuilds it when missing, so never commit
it. `text.expect.txt` is committed: regenerate it with `./run.sh 200 --save-expect text.expect.txt`
after changing `text.txt`, at a speed the tool is known to be correct at.

## Reporting

Report `cargo test` results. Never call a task done with failing tests unless the user is told why.
When reporting completion, distinguish between changes made, automated tests run, and behavior
verified in real applications or the desktop environment, and explicitly report skipped tests and
environmental limitations.

## Iteration vs gate

Iterate with targeted `cargo test --lib <filter>` plus `cargo check`. The full gate
(`cargo test`, `cargo clippy --all-targets`, `cargo fmt --check`, plus `./scripts/gui-test.sh` when
GUI code changed) is the round's exit condition — see `mangrs-round-gate`.

## The e2e suites are outside the gate

The 14 `tests/e2e_*.rs` suites (55 cases) drive the real release binary over a private D-Bus
session. They are `#[ignore]`d, so plain `cargo test` never runs them, and they are not part of the
gate. Reach for them when a change reaches the wire — protocol deletes, preedit shapes, display
modes, charsets, input methods — because `cargo test` never touches D-Bus and cannot see those.

```sh
nice -n 19 env -u RUSTC_WRAPPER cargo build --release --features gui -j 8
nice -n 19 env CARGO_BUILD_JOBS=8 tests/e2e/run.sh modes    # one feature file
MANGRS_E2E_FILTER=xim tests/e2e/run.sh modes                # one case substring
```

`run.sh` builds only when the release binary is missing, so a stale `target/release/` silently
tests old code — build explicitly first. A new wire case is a `Case { name, cfg, macros, raw, dict,
f }` entry in the owning `tests/e2e_<feature>.rs`, whose `f` asserts on the signal stream
(`commits`, `deletes`, `preedits`) rather than on screen text. Both `MANGRS_E2E` and
`MANGRS_E2E_BIN` gate the suite, so it can never fire an engine at the owner's session bus.

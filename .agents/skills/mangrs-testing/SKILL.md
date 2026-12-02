---
name: mangrs-testing
description: What a MăngRS test change must cover — the fix-fails-without-the-fix proof, the display-mode matrix, the 912-case golden table, uinput auto-skip, the probe fixture, and when the 14 e2e suites apply. Use when adding or updating tests, deciding coverage for a behavior change, proving that a bug fix actually fixes the bug, or choosing between a unit test and an e2e case.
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

One probe test reads the `tests/keys-test` fixture — keep it in the repo.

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

---
name: mangrs-testing
description: What a MăngRS test change must cover — the fix-fails-without-the-fix proof, the display-mode matrix, the 894-case golden table, uinput auto-skip, and the probe fixture. Use when adding or updating tests, deciding coverage for a behavior change, or proving that a bug fix actually fixes the bug.
---

# MăngRS testing

## Prove the fix

A bug fix comes with a test that fails without the fix. Verify by reverting the fix and watching
the test go red, then restore it.

## Golden cases

The 894-case golden table must never regress. It runs as part of `cargo test` with no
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

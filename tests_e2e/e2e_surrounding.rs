// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! End-to-end cases for the Surrounding display mode: report-verified typing
//! and the stale-report tolerance.

mod common;

use common::{deletes, run_suite, Buffer, Case, CAPS_BOTH};

const CASES: &[Case] = &[
    Case {
        name: "verified typing with reports",
        cfg: &[("mode", "\"surrounding\"")],
        macros: &[],
        raw: "",
        dict: "",
        f: verify,
    },
    Case {
        name: "a stale report never tears down the word",
        cfg: &[("mode", "\"surrounding\"")],
        macros: &[],
        raw: "",
        dict: "",
        f: stale_report,
    },
];

fn verify(s: &mut common::Sess) {
    s.focus(CAPS_BOTH, "gtk4-im:test");
    s.drain();
    // "aas": â composes first, then the sac mark rewrites it — the surround
    // verification must not disturb either step.
    let (buf, _) = s.type_reported("aas ");
    assert_eq!(buf, "ấ ", "buffer");
}

fn stale_report(s: &mut common::Sess) {
    s.focus(CAPS_BOTH, "gtk4-im:test");
    s.drain();
    let mut buf = Buffer::default();
    for ch in "tie".chars() {
        let consumed = s.key(ch as u32, 0);
        s.pump(common::PUMP_MS);
        for sig in s.drain() {
            buf.apply(&sig);
        }
        if !consumed {
            buf.insert(&ch.to_string());
        }
        s.report(&buf.text());
        s.pump(common::PUMP_MS);
        for sig in s.drain() {
            buf.apply(&sig);
        }
    }
    assert_eq!(buf.text(), "tie", "buffer");
    // The tone key deletes 1 + commits ê; the report sent afterwards is STALE
    // (it predates the commit). The engine must ignore it, not resync to it.
    let consumed = s.key('e' as u32, 0);
    s.pump(common::PUMP_MS);
    for sig in s.drain() {
        buf.apply(&sig);
    }
    if !consumed {
        buf.insert("e");
    }
    s.report("tie");
    s.pump(common::PUMP_MS);
    for sig in s.drain() {
        buf.apply(&sig);
    }
    s.drain();
    let consumed = s.key('n' as u32, 0);
    s.pump(common::PUMP_MS);
    let sigs = s.drain();
    for sig in &sigs {
        buf.apply(sig);
    }
    if !consumed {
        buf.insert("n");
    }
    s.report(&buf.text());
    s.pump(common::PUMP_MS);
    for sig in s.drain() {
        buf.apply(&sig);
    }
    assert!(
        deletes(&sigs).is_empty(),
        "stale report must not trigger a delete: {sigs:?}"
    );
    assert_eq!(buf.text(), "tiên", "composition must survive");
}

/// A client that reports its buffer but never applies `DeleteSurroundingText`:
/// in Surrounding the engine keeps asking for protocol deletes, so the screen
/// only grows (`toool` + Backspace + space leaves `toôool ` instead of `too `).
/// Measured on the real engine over D-Bus (the same shape as the headless
/// client with `DeleteSurroundingText` ignored).
///
/// The engine-side overlap behind this case is fixed and pinned in
/// `engine::mode_audit::surrounding_swallower_repair_keeps_the_word`; this
/// wire harness still cannot observe the injected Backspaces the repair
/// needs (they never become signals), so the case stays ignored here.
#[test]
#[ignore = "harness cannot observe injected presses; see mode_audit swallower test"]
fn e2e_surrounding_swallowing_client() {
    let Some(bin) = std::env::var_os("MANGRS_E2E_BIN").map(std::path::PathBuf::from) else {
        println!("skip: MANGRS_E2E_BIN not set — run through tests_e2e/e2e/run.sh");
        return;
    };
    if std::env::var_os("MANGRS_E2E").is_none() {
        println!("skip: MANGRS_E2E not set — refusing to fire engines at the real session bus");
        return;
    }
    // A red case must not ride in the gate: it runs only when asked for.
    if std::env::var_os("MANGRS_E2E_KNOWN_BUG").is_none() {
        println!(
            "skip: MANGRS_E2E_KNOWN_BUG not set — the harness cannot observe injected presses"
        );
        return;
    }
    let case = Case {
        name: "swallowing client",
        cfg: &[("mode", "\"surrounding\"")],
        macros: &[],
        raw: "",
        dict: "",
        f: |_| {},
    };
    let mut s = common::Sess::spawn(&bin, &case, 0);
    s.focus(CAPS_BOTH, "gtk4-im:test");
    s.drain();
    let (buf, _) = s.type_reported_swallowing("toool\u{8} ");
    s.stop();
    assert_eq!(
        buf, "too ",
        "a client that swallows protocol deletes must still lose the letters the user deleted"
    );
}

#[test]
#[ignore]
fn e2e_surrounding() {
    run_suite(CASES);
}

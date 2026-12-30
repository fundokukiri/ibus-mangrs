// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! End-to-end cases for output charsets: commit and preedit are both encoded.

mod common;

use common::{commits, preedits, run_suite, Case, CAPS_BOTH};

const CASES: &[Case] = &[Case {
    name: "charset tcvn3: commit and preedit are encoded",
    cfg: &[("charset", "\"tcvn3\"")],
    macros: &[],
    raw: "",
    dict: "",
    f: tcvn3,
}];

// Pinned from a verified run of this suite (the encoding is deterministic).
const EXPECTED_TCVN3_VIET: &str = "viÖt";

fn tcvn3(s: &mut common::Sess) {
    s.focus(CAPS_BOTH, "gtk4-im:test");
    s.drain();
    let sigs = s.type_plain("vieejt");
    let pre = preedits(&sigs);
    assert!(
        !pre.is_empty() && pre.last().unwrap().0 == EXPECTED_TCVN3_VIET,
        "preedit must use the encoded charset: {pre:?}"
    );
    let sigs = s.type_plain(" ");
    assert_eq!(commits(&sigs), [EXPECTED_TCVN3_VIET], "commit");
}

#[test]
#[ignore]
fn e2e_charsets() {
    run_suite(CASES);
}

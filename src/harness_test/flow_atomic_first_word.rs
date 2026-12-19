// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Flow's first word before the first surrounding report arrives.
//!
//! A Chrome client starts the focus session without a report, so the engine
//! must not reject the atomic route for the whole word before a report has
//! had a chance to prove the client holds our text. Once the first key's
//! report describes the word, a mark key must take the protocol route.

use super::*;

fn chrome_flow_app(report_wait: bool) -> App {
    let mut app = new_app_method(
        Method::Telex,
        Mode::Flow,
        Client::Direct,
        BackspaceToneConfig::WholeCharRestore,
        false,
    );
    app.e.set_client(Some("wayland:google-chrome".into()));
    let _ = app.e.apply_config(&Config {
        method: crate::config::MethodConfig::Telex,
        mode: crate::config::ModeConfig::Flow,
        experimental_features: true,
        flow_atomic_rewrite: true,
        flow_report_wait: report_wait,
        ..Config::default()
    });
    app
}

#[test]
fn flow_first_word_uses_the_protocol_route_after_the_report() {
    for report_wait in [false, true] {
        let mut app = chrome_flow_app(report_wait);
        // The first key arrives before any report: no report yet is not a
        // verdict that this word must use injected Backspaces.
        app.key(script_key('a'));
        after_key(&mut app, Pace::Slow, 'a');
        assert_eq!(app.screen(), "a", "report_wait={report_wait}");

        // The report now proves the client holds `a`; the second key rewrites
        // the same first word to `â` and must use the protocol route.
        app.key(script_key('a'));
        assert!(
            app.e.per_key_park.is_none(),
            "first word parked a commit for injected Backspaces (report_wait={report_wait})"
        );
        after_key(&mut app, Pace::Slow, 'a');
        assert_eq!(app.screen(), "â", "report_wait={report_wait}");
    }
}

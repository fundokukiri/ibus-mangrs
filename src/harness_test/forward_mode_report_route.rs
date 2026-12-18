// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! ForwardBackspace when the client's report proves the word is on screen.
//!
//! Chrome on Wayland (relay context) reports the text it holds after every
//! key. Once that report describes our word, the protocol delete is safe and
//! its paired CommitText lands; forwarded Backspaces followed by CommitText
//! lose the commit in the same app. The mode must use the protocol delete
//! instead of forcing forwarded keys for every browser client.

use super::*;

fn chrome_relay_forward() -> App {
    let mut app = new_app_method(
        Method::Telex,
        Mode::ForwardBackspace,
        Client::Relay,
        BackspaceToneConfig::WholeCharRestore,
        false,
    );
    app.e.set_app_name(Some("wayland:google-chrome".into()));
    app
}

#[test]
fn a_reporting_chrome_uses_protocol_delete_in_forward_mode() {
    for (keys, want) in [("as", "á"), ("aa", "â")] {
        let mut app = chrome_relay_forward();
        let mut chars = keys.chars();
        let first = chars.next().expect("first key");
        app.key(script_key(first));
        after_key(&mut app, Pace::Slow, first);
        assert_eq!(app.screen(), "a", "{keys:?}: first key");

        let second = chars.next().expect("second key");
        app.key(script_key(second));
        assert_eq!(
            app.forwarded_backspaces, 0,
            "{keys:?}: a truthful report must keep ForwardBackspace on the protocol delete"
        );
        after_key(&mut app, Pace::Slow, second);
        assert_eq!(app.screen(), want, "{keys:?}: the marked word lands");
    }
}

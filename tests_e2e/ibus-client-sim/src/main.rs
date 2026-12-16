// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! A headless IBus client: the counterpart to `tests_e2e/typing-test`.
//!
//! The typing tool needs a real window and the owner's keyboard seat. This one
//! is instead a plain D-Bus peer: it asks the running ibus-daemon for an input
//! context, sends `ProcessKeyEvent` for each key and collects the `CommitText`
//! signals the engine answers with. Nothing is drawn and no key is injected,
//! so it runs while the owner works.
//!
//! The point of it: a real client applies our writes *after* the engine sent
//! them, and the surrounding-text report it sends back can be older still.
//! `--lag` delays that report, which is how the duplicated letters in Flow
//! (`hieenj` -> `hiêên`) were reproduced from the owner's log.

use dbus::ffidisp::Connection;
use std::time::{Duration, Instant};

const RELEASE_MASK: u32 = 1 << 30;
/// The engine registers this name itself (`src/server/mod.rs`), so the client
/// talks to it directly: the daemon this machine ships exports no objects.
const ENGINE_BUS: &str = "org.freedesktop.IBus.mangrs";
const ENGINE_IFACE: &str = "org.freedesktop.IBus.Engine";
const ENGINE_PATH: &str = "/org/freedesktop/IBus/Engine/1";

/// Keysym and US-layout keycode for one character.
fn keysym_for(c: char) -> (u32, u32) {
    match c {
        ' ' => (0x20, 57),
        '\n' => (0xff0d, 28),
        '\t' => (0xff09, 15),
        '\u{8}' => (0xff08, 14),
        'A'..='Z' => (c.to_ascii_lowercase() as u32, evdev(c)),
        _ => (c as u32, evdev(c)),
    }
}

fn evdev(c: char) -> u32 {
    let c = c.to_ascii_lowercase();
    for (row, base) in [("1234567890", 2u32), ("qwertyuiop", 16), ("asdfghjkl;", 30)] {
        if let Some(i) = row.find(c) {
            return base + i as u32;
        }
    }
    if let Some(i) = "zxcvbnm,./".find(c) {
        return 44 + i as u32;
    }
    0
}

type Props = std::collections::HashMap<String, dbus::arg::Variant<Box<dyn dbus::arg::RefArg>>>;

/// The same `IBusText` encoding `src/ibus_text.rs` sends, with no attributes.
fn plain_text(s: &str) -> dbus::arg::Variant<Box<dyn dbus::arg::RefArg>> {
    let list = (
        "IBusAttrList".to_string(),
        Props::new(),
        Vec::<dbus::arg::Variant<Box<dyn dbus::arg::RefArg>>>::new(),
    );
    dbus::arg::Variant(Box::new((
        "IBusText".to_string(),
        Props::new(),
        s.to_string(),
        dbus::arg::Variant(Box::new(list) as Box<dyn dbus::arg::RefArg>),
    )) as Box<dyn dbus::arg::RefArg>)
}

fn text_of(v: &dbus::arg::Variant<Box<dyn dbus::arg::RefArg>>) -> Option<String> {
    let mut iter = v.0.as_iter()?;
    iter.nth(2)?.as_str().map(str::to_string)
}

struct Client {
    conn: Connection,
    ctx: String,
    /// What the application holds: commits and protocol deletes.
    text: String,
    preedit: String,
    /// Delay before the client reports its screen back to the engine.
    lag: Duration,
    /// (moment, text) of each change, so a report can be sent late.
    history: Vec<(Instant, String)>,
}

impl Client {
    fn connect() -> Result<Self, String> {
        let conn = Connection::new_session().map_err(|e| format!("session bus: {e}"))?;
        let client = Client {
            conn,
            ctx: ENGINE_PATH.to_string(),
            text: String::new(),
            preedit: String::new(),
            lag: Duration::ZERO,
            history: Vec::new(),
        };
        client
            .conn
            .add_match(&format!("type='signal',interface='{ENGINE_IFACE}'"))
            .map_err(|e| format!("add_match: {e}"))?;
        // PREEDIT_TEXT | PREEDIT_CURSOR | FOCUS | SURROUNDING_TEXT |
        // SURROUNDING_CURSOR: a plain editor that shows a preedit and reports
        // its text, so the engine may use the protocol instead of keys.
        let debug = std::env::var_os("MANGRS_SIM_DEBUG").is_some();
        for (m, r) in [
            ("SetCapabilities", call(&client.conn, &client.ctx, ENGINE_IFACE, "SetCapabilities", 31u32)),
            ("Enable", call0(&client.conn, &client.ctx, ENGINE_IFACE, "Enable")),
            ("FocusIn", call0(&client.conn, &client.ctx, ENGINE_IFACE, "FocusIn")),
        ] {
            if debug {
                match &r {
                    Ok(_) => eprintln!("{m}: ok"),
                    Err(e) => eprintln!("{m}: {e}"),
                }
            }
        }
        let _ = call4(
            &client.conn,
            &client.ctx,
            ENGINE_IFACE,
            "SetCursorLocation",
            0i32,
            0i32,
            0i32,
            0i32,
        );
        Ok(client)
    }

    fn press(&mut self, c: char) {
        let (keysym, keycode) = keysym_for(c);
        let mut consumed = false;
        for state in [0u32, RELEASE_MASK] {
            let r = call3(
                &self.conn,
                &self.ctx,
                ENGINE_IFACE,
                "ProcessKeyEvent",
                keysym,
                keycode + 8,
                state,
            );
            let took = matches!(r, Ok(ref m) if m.get1::<bool>() == Some(true));
            if std::env::var_os("MANGRS_SIM_DEBUG").is_some() {
                eprintln!("key {c:?} state={state} took={took}");
            }
            if state == 0 {
                consumed = took;
            }
        }
        self.drain();
        // What a real application does with a key the engine did not take.
        if !consumed {
            self.text.push(c);
            self.snapshot();
        }
        self.report();
    }

    fn drain(&mut self) {
        let deadline = Instant::now() + Duration::from_millis(20);
        loop {
            let Some(left) = deadline.checked_duration_since(Instant::now()) else {
                break;
            };
            let mut batch: Vec<dbus::Message> = Vec::new();
            {
                let mut it = self.conn.incoming(left.as_millis().max(1) as u32);
                while let Some(item) = it.next() {
                    batch.push(item);
                }
            }
            let any = !batch.is_empty();
            for m in &batch {
                self.on_signal(m);
            }
            if !any {
                break;
            }
        }
    }

    fn on_signal(&mut self, s: &dbus::Message) {
        let name = s.member().map(|m| m.to_string()).unwrap_or_default();
        if std::env::var_os("MANGRS_SIM_DEBUG").is_some() {
            eprintln!("signal {name} iface={:?}", s.interface().map(|i| i.to_string()));
        }
        match name.as_str() {
            "CommitText" => {
                if let Some(t) = s.get1::<dbus::arg::Variant<Box<dyn dbus::arg::RefArg>>>() {
                    if let Some(text) = text_of(&t) {
                        self.text.push_str(&text);
                        self.snapshot();
                    }
                }
            }
            "UpdatePreeditText" => {
                if let Some(t) = s.get1::<dbus::arg::Variant<Box<dyn dbus::arg::RefArg>>>() {
                    if let Some(text) = text_of(&t) {
                        self.preedit = text;
                    }
                }
            }
            "HidePreeditText" => self.preedit.clear(),
            // The engine asking the application to press a key itself: a real
            // client's normal path when it forwards Backspace to a fix the
            // word. Only the press matters (the release types nothing).
            "ForwardKeyEvent" => {
                if let (Some(keyval), _, Some(state)) = s.get3::<u32, u32, u32>() {
                    if state & RELEASE_MASK == 0 {
                        if keyval == 0xff08 {
                            self.text.pop();
                            self.snapshot();
                        } else if let Some(c) = char::from_u32(keyval).filter(|c| c.is_ascii_graphic() || *c == ' ') {
                            self.text.push(c);
                            self.snapshot();
                        }
                    }
                }
            }
            "DeleteSurroundingText" => {
                if let (Some(offset), Some(n)) = s.get2::<i32, u32>() {
                    let len = self.text.chars().count() as i32;
                    let from = (len + offset).clamp(0, len) as usize;
                    let to = (from + n as usize).min(len as usize);
                    self.text = self
                        .text
                        .chars()
                        .enumerate()
                        .filter(|(i, _)| *i < from || *i >= to)
                        .map(|(_, c)| c)
                        .collect();
                    self.snapshot();
                }
            }
            _ => {}
        }
    }

    fn snapshot(&mut self) {
        self.history.push((Instant::now(), self.text.clone()));
    }

    /// Report the screen as it was `lag` ago, the way a client that draws late
    /// would.
    fn report(&mut self) {
        let now = Instant::now();
        let screen = self
            .history
            .iter()
            .rev()
            .find(|(at, _)| now.duration_since(*at) >= self.lag)
            .map(|(_, t)| t.clone())
            .unwrap_or_else(|| self.text.clone());
        // An empty report at cursor 0 is what a client sends when it loses its
        // caret; the engine resets on it, so only report real text.
        if screen.is_empty() {
            return;
        }
        let cursor = screen.chars().count() as u32;
        let mut m = match dbus::Message::new_method_call(
            ENGINE_BUS,
            &self.ctx,
            ENGINE_IFACE,
            "SetSurroundingText",
        ) {
            Ok(m) => m,
            Err(_) => return,
        };
        m = m.append1(plain_text(&screen)).append2(cursor, cursor);
        let _ = self
            .conn
            .send_with_reply_and_block(m, 200);
    }
}

/// A method call with no arguments.
fn call0(conn: &Connection, path: &str, iface: &str, member: &str) -> Result<dbus::Message, String> {
    let m = dbus::Message::new_method_call(ENGINE_BUS, path, iface, member)
        .map_err(|e| e.to_string())?;
    conn.send_with_reply_and_block(m, 2000)
        .map_err(|e| format!("{member}: {e}"))
}

/// Three or four separate arguments: a tuple would be marshalled as one
/// struct, which the engine refuses (`read3` sees a struct, not three u32s).
fn call3<A: dbus::arg::Append, B: dbus::arg::Append, C: dbus::arg::Append>(
    conn: &Connection,
    path: &str,
    iface: &str,
    member: &str,
    a: A,
    b: B,
    c: C,
) -> Result<dbus::Message, String> {
    let m = dbus::Message::new_method_call(ENGINE_BUS, path, iface, member)
        .map_err(|e| e.to_string())?
        .append3(a, b, c);
    conn.send_with_reply_and_block(m, 2000)
        .map_err(|e| format!("{member}: {e}"))
}

fn call4<A: dbus::arg::Append, B: dbus::arg::Append, C: dbus::arg::Append, D: dbus::arg::Append>(
    conn: &Connection,
    path: &str,
    iface: &str,
    member: &str,
    a: A,
    b: B,
    c: C,
    d: D,
) -> Result<dbus::Message, String> {
    let m = dbus::Message::new_method_call(ENGINE_BUS, path, iface, member)
        .map_err(|e| e.to_string())?
        .append3(a, b, c)
        .append1(d);
    conn.send_with_reply_and_block(m, 2000)
        .map_err(|e| format!("{member}: {e}"))
}

/// One method call on a static path; the caller decodes the reply.
fn call<A: dbus::arg::Append>(
    conn: &Connection,
    path: &str,
    iface: &str,
    member: &str,
    args: A,
) -> Result<dbus::Message, String> {
    let m = dbus::Message::new_method_call(ENGINE_BUS, path, iface, member)
        .map_err(|e| e.to_string())?
        .append1(args);
    if std::env::var_os("MANGRS_SIM_DEBUG").is_some() {
        eprintln!("call {member} path={path}");
    }
    conn.send_with_reply_and_block(m, 2000)
        .map_err(|e| format!("{member}: {e}"))
}

fn type_at(keys: &str, speed: Duration, lag: Duration) -> Result<String, String> {
    let mut client = Client::connect()?;
    client.lag = lag;
    // Let the daemon hand the context to the engine before the first key.
    std::thread::sleep(Duration::from_millis(250));
    for c in keys.chars() {
        client.press(c);
        std::thread::sleep(speed);
    }
    // A late report still has to arrive before the text is read.
    std::thread::sleep(lag + Duration::from_millis(50));
    client.drain();
    let text = client.text.clone();
    // Leave the engine as we found it for the next pass.
    let _ = call0(&client.conn, &client.ctx, ENGINE_IFACE, "Reset");
    Ok(text)
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mut keys = String::new();
    let mut speed = 60u64;
    let mut reference = 150u64;
    let mut lag = 0u64;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--file" => {
                let path = args.next().unwrap_or_default();
                keys = std::fs::read_to_string(&path).unwrap_or_else(|e| {
                    eprintln!("cannot read {path}: {e}");
                    std::process::exit(2);
                });
            }
            "--text" => keys = args.next().unwrap_or_default(),
            "--speed" => speed = args.next().and_then(|v| v.parse().ok()).unwrap_or(60),
            "--reference" => reference = args.next().and_then(|v| v.parse().ok()).unwrap_or(150),
            "--lag" => lag = args.next().and_then(|v| v.parse().ok()).unwrap_or(0),
            "--help" | "-h" => {
                println!(
                    "ibus-client-sim --text <keys>|--file <path> [--speed ms] [--reference ms] [--lag ms]\n\
                     Types the keys over D-Bus into the running engine and compares the text with\n\
                     the same keys typed at the reference speed. --lag delays the surrounding-text\n\
                     report, which is how a client that draws late looks to the engine."
                );
                return;
            }
            other => {
                eprintln!("unknown argument: {other}");
                std::process::exit(2);
            }
        }
    }
    if keys.is_empty() {
        eprintln!("nothing to type: pass --text or --file");
        std::process::exit(2);
    }
    let speed = Duration::from_millis(speed);
    let lag = Duration::from_millis(lag);
    let slow = match type_at(&keys, Duration::from_millis(reference), Duration::ZERO) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    let typed = match type_at(&keys, speed, lag) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    println!("reference ({} ms, no lag): {slow:?}", reference);
    println!("this run ({} ms, lag {} ms): {typed:?}", speed.as_millis(), lag.as_millis());
    if slow == typed {
        println!("identical");
    } else {
        let mut shown = 0;
        for (i, (a, b)) in slow.chars().zip(typed.chars()).enumerate() {
            if a != b && shown < 8 {
                let from = i.saturating_sub(12);
                let ctx = |s: &str| s.chars().skip(from).take(28).collect::<String>();
                println!("first difference at {i}: expected {:?} got {:?}", ctx(&slow), ctx(&typed));
                shown += 1;
            }
        }
        println!("different ({} vs {} chars)", slow.chars().count(), typed.chars().count());
        std::process::exit(1);
    }
}

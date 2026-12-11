// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Run a short-lived helper program with a hard deadline.
//!
//! `Command::output` waits forever: a hung `ibus`, `gnome-shell` or
//! `xprop` on a synchronous path (window build, focus-in naming) froze
//! the caller with it — measured 20 s for two 10 s sleeps inside one
//! window build. This runs the child with stdout piped (stderr to null:
//! every caller reads stdout only), polls `try_wait`, and kills the
//! child past the deadline, returning `None` exactly like a spawn
//! failure so callers keep their existing fallbacks.

use std::io::Read;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

/// Run `command` to completion or `timeout`, whichever comes first.
/// `None` on spawn failure, wait failure, or timeout (the child is
/// killed and reaped before returning).
pub fn output_with_timeout(command: &mut Command, timeout: Duration) -> Option<Output> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = command.spawn().ok()?;
    let mut stdout_pipe = child.stdout.take()?;
    // The pipe is drained on its own thread so a chatty child cannot
    // block on a full pipe while we poll; the channel timeout below
    // keeps a grandchild holding the pipe from trapping us either.
    let (tx, rx) = std::sync::mpsc::channel::<Vec<u8>>();
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stdout_pipe.read_to_end(&mut buf);
        let _ = tx.send(buf);
    });
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let stdout = rx
                    .recv_timeout(Duration::from_millis(500))
                    .unwrap_or_default();
                return Some(Output {
                    status,
                    stdout,
                    stderr: Vec::new(),
                });
            }
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(_) => return None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fast_command_returns_its_output() {
        let out = output_with_timeout(Command::new("printf").arg("hello"), Duration::from_secs(5))
            .expect("printf runs");
        assert!(out.status.success());
        assert_eq!(out.stdout, b"hello");
    }

    #[test]
    fn a_stalled_command_is_killed_at_the_deadline() {
        let t0 = Instant::now();
        let out = output_with_timeout(Command::new("sleep").arg("30"), Duration::from_millis(200));
        assert!(out.is_none(), "a timed-out command reads as no answer");
        assert!(
            t0.elapsed() < Duration::from_secs(5),
            "the deadline must bound the wait: {:?}",
            t0.elapsed()
        );
    }

    #[test]
    fn a_missing_program_is_none() {
        let mut cmd = Command::new("mangrs-no-such-program-xyz");
        let out = output_with_timeout(&mut cmd, Duration::from_secs(1));
        assert!(out.is_none());
    }
}

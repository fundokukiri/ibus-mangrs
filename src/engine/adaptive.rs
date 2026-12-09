// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Adaptive wait (experimental): when an injected key's echo comes back late,
//! every parked commit waits a little longer, so a busy machine or a slow app
//! stops losing characters. It only ever adds to the value the user set, is
//! capped, and decays after a run of calm rewrites.

/// One step: six of them reach the cap, so a slow machine gets helped part of
/// the way instead of all at once.
pub(crate) const STEP_MS: u32 = 5;
/// Never add more than this on top of the user's value.
pub const MAX_MS: u32 = 30;
/// A round trip under this is normal jitter, not lag.
const LAG_THRESHOLD_MS: u64 = 15;
/// Calm rewrites needed before one step is given back.
const STABLE_TO_DECAY: u8 = 5;

#[derive(Debug, Default)]
pub(crate) struct AdaptiveWait {
    extra_ms: u32,
    stable: u8,
    lag_seen: bool,
}

impl AdaptiveWait {
    pub fn extra_ms(&self) -> u32 {
        self.extra_ms
    }

    /// Start of a rewrite: whether lag appears in it decides if it counts as
    /// calm (a late echo inside one rewrite must not immediately decay).
    pub fn begin(&mut self) {
        self.lag_seen = false;
    }

    /// Lag that must not teach anything (too few keys in the rewrite to trust
    /// the measurement) still marks the rewrite as not calm.
    pub fn note_lag(&mut self) {
        self.lag_seen = true;
        self.stable = 0;
    }

    /// An injected Backspace's echo came back after `ms`.
    pub fn observe_roundtrip(&mut self, ms: u64) {
        if ms < LAG_THRESHOLD_MS {
            return;
        }
        self.note_lag();
        let rounded = ms.min(MAX_MS as u64).div_ceil(STEP_MS as u64) * STEP_MS as u64;
        self.extra_ms = (self.extra_ms + STEP_MS)
            .min(MAX_MS)
            .max(rounded.min(MAX_MS as u64) as u32);
    }

    /// A rewrite finished. Calm ones add up; enough of them give back a step.
    pub fn settle(&mut self) {
        if self.lag_seen {
            self.lag_seen = false;
            return;
        }
        if self.extra_ms == 0 {
            self.stable = 0;
            return;
        }
        self.stable += 1;
        if self.stable >= STABLE_TO_DECAY {
            self.stable = 0;
            self.extra_ms = self.extra_ms.saturating_sub(STEP_MS);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_normal_roundtrip_adds_nothing() {
        let mut a = AdaptiveWait::default();
        a.begin();
        a.observe_roundtrip(8);
        a.settle();
        assert_eq!(a.extra_ms(), 0);
    }

    #[test]
    fn a_late_echo_adds_a_step_rounded_to_the_measured_lag() {
        let mut a = AdaptiveWait::default();
        a.begin();
        // 16 ms is the first round trip the threshold calls lag; it rounds up
        // to one 10 ms step... the step is the floor, the measurement wins.
        a.observe_roundtrip(16);
        assert_eq!(a.extra_ms(), 20);
        // A bigger lag jumps straight to its rounded value.
        a.observe_roundtrip(24);
        assert_eq!(a.extra_ms(), 25);
        // The cap holds no matter what is measured.
        a.observe_roundtrip(900);
        assert_eq!(a.extra_ms(), MAX_MS);
    }

    #[test]
    fn lag_restarts_the_calm_count() {
        let mut a = AdaptiveWait::default();
        a.begin();
        a.observe_roundtrip(30);
        a.settle();
        for _ in 0..STABLE_TO_DECAY - 1 {
            a.begin();
            a.settle();
        }
        a.begin();
        a.observe_roundtrip(30);
        a.settle();
        for _ in 0..STABLE_TO_DECAY - 1 {
            a.begin();
            a.settle();
        }
        assert_eq!(a.extra_ms(), 30, "a lagged rewrite restarts the count");
        a.begin();
        a.settle();
        assert_eq!(a.extra_ms(), 25);
    }

    #[test]
    fn calm_rewrites_give_a_step_back() {
        let mut a = AdaptiveWait::default();
        a.begin();
        a.observe_roundtrip(30);
        a.settle(); // the lagged rewrite: absorbed, gives nothing back
        assert_eq!(a.extra_ms(), 30);
        for _ in 0..STABLE_TO_DECAY - 1 {
            a.begin();
            a.settle();
        }
        assert_eq!(a.extra_ms(), 30, "four calm rewrites are not enough");
        a.begin();
        a.settle();
        assert_eq!(a.extra_ms(), 25, "the fifth gives a step back");
        for _ in 0..100 {
            a.begin();
            a.settle();
        }
        assert_eq!(a.extra_ms(), 0, "it decays all the way back to the base");
    }
}

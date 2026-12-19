// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Engine unit tests, grouped by topic. support.rs holds the shared builders; each other
//! file covers one area of the engine.

use super::*;
use crate::config::{Config, MethodConfig, ModeConfig, RetoneMode};

mod support;
pub(crate) use support::sample_model;
use support::*;

mod adaptive_wait;
mod auto_restore;
mod backspace_tone;
mod client_reset;
mod client_rules;
mod dd_undo;
mod emoji;
mod fallbacks;
mod flow_atomic;
mod flow_backspace_atomic;
mod flow_per_key;
mod flow_per_key_commit_wait;
mod forward_mode;
mod keep_repeats_raw;
mod macros;
mod misc;
mod mode_resolution;
mod overflow;
mod prediction;
mod preedit_backspace;
mod probes;
mod retone;
mod suggestion_strip;
mod surrounding_text;
mod transport;
mod typed_text;
mod url_bypass;
mod vni_kept;

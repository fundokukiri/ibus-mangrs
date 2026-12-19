// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Server unit tests, grouped by topic. support.rs holds the shared message helpers
//! and test doubles; each other file holds one group of tests.
use super::hotkey::*;
use super::x11::*;
use super::*;
use crate::bamboo_wrapper::Method;
use crate::engine::Mode;
use crate::transport::{BackendOps, Injection, Kind};
use dbus::arg::{RefArg, Variant};

mod support;
use support::*;

mod burst_replay;
mod commit_now_guard;
mod emoji_picker;
mod focus_bounce;
mod hotkeys;
mod injection;
mod messages;
mod nav_key;
mod suggestion_strip;
mod transport;

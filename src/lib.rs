// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! Vietnamese input engine for IBus, built on `bamboo-core`.
//!
//! Layering, from the outside in:
//!
//! * [`server`] — D-Bus. Owns the connection, answers IBus calls, emits signals.
//! * [`engine`] — key events to [`engine::Action`]s. No D-Bus types.
//! * [`bamboo_wrapper`] — the only code that touches `bamboo-core`.
//! * [`keymap`] — X11 keysyms to `char`.
//! * [`ibus_text`] — `GVariant` encoding of `IBusText`.
//! * [`config`] — TOML settings shared with the GTK4 GUI.

pub mod app_tuning;
pub mod appname;
pub mod backup;
pub mod bamboo_wrapper;
pub mod config;
pub mod debug_log;
pub mod emoji;
pub mod engine;
pub mod focus_extension;
#[cfg(test)]
mod golden;
#[cfg(feature = "gui")]
pub mod gui;
#[cfg(test)]
mod harness_test;
pub mod ibus_prop;
pub mod ibus_text;
pub mod keymap;
pub mod learn;
pub mod macros;
mod predict;
pub mod run_command;
pub mod server;
mod suggest;
#[cfg(test)]
mod test_support;
pub mod transport;
pub mod uinput;
mod user_dirs;

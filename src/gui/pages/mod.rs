// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Fundoku
//! One file per settings page. Every builder composes adw preference
//! groups into an `adw::PreferencesPage`, which handles scrolling and the
//! centered column natively.

// Re-export the gui module's namespace (Ui, adw, widget helpers) so each
// page file can `use super::*;` and stay focused on its own widgets.
use super::*;

pub(super) mod about;
pub(super) mod app_tuning_dialog;
pub(super) mod debug;
pub(super) mod debug_checks;
pub(super) mod debug_tools;
pub(super) mod emoji;
pub(super) mod experimental;
pub(super) mod hotkeys;
pub(super) mod import_dialog;
pub(super) mod key_value_editor;
pub(super) mod macros;
pub(super) mod model_install;
pub(super) mod nhip;
pub(super) mod other;
pub(super) mod panel;
pub(super) mod rules;
pub(super) mod tone;
pub(super) mod tune;
pub(super) mod typing;

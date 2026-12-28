// Copyright (C) 2026 Christos A. Daggas
// SPDX-License-Identifier: MIT

mod controls;
mod header;
mod help_page;
pub(crate) mod history_page;
mod main_window;
mod mini_panel;
mod result_controls;
pub(crate) mod result_state;
mod sidebar;
mod status_bar;
mod transcript_view;
mod welcome_wizard;

pub(crate) mod settings;
pub(crate) mod widgets;

pub(crate) use controls::{ControlAction, Controls};
pub(crate) use header::HeaderControls;
pub(crate) use help_page::HelpPage;
pub(crate) use history_page::HistoryPage;
pub(crate) use main_window::MainWindow;
pub(crate) use mini_panel::{MiniPanel, MiniPanelAction};
pub(crate) use status_bar::StatusBar;
pub(crate) use transcript_view::TranscriptView;
pub(crate) use welcome_wizard::WelcomeWizard;

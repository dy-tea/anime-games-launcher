// SPDX-License-Identifier: GPL-3.0-or-later
//
// anime-games-launcher
// Copyright (C) 2025 - 2026  Nikita Podvirnyi <krypt0nn@dawn.wine>
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <https://www.gnu.org/licenses/>.

//! Events sent by the application controller to the UI.

use std::path::PathBuf;

use crate::games::GameSandboxLock;

use super::state;

#[derive(Debug, Clone)]
pub enum AppEvent {
    /// Startup loading status. `None` means loading is finished.
    LoadingStatus(Option<String>),

    StoreGameAdded(Box<state::StoreGame>),

    StoreGameStatus {
        name: String,
        status: state::StoreGameStatus
    },

    LibraryGameAdded(Box<state::LibraryGame>),

    LibraryGameRemoved {
        name: String
    },

    LibraryGameUpdated(Box<state::LibraryGame>),

    ComponentsPanel(Option<Box<state::ComponentsPanelData>>),

    SettingsPanel(Option<Box<state::SettingsPanelData>>),

    SandboxPanel(Option<Box<state::SandboxPanelData>>),

    OperationUpdated(Box<state::OperationState>),

    SandboxUpdated {
        name: String,
        sandbox: GameSandboxLock
    },

    RunningGameUpdated(Box<state::RunningState>),

    MoveProgress {
        text: String,
        fraction: f64
    },

    MoveFinished(Result<PathBuf, String>),

    Toast(state::ToastState),

    Error {
        title: String,
        body: String
    },

    CriticalError {
        title: String,
        body: String
    },

    PortalDialog(state::PortalDialogState)
}

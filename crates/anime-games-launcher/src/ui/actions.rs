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

//! User intents sent by UI components to the root view.

use std::path::PathBuf;

use agl_games::api::GameSettingsEntryReactivity;

use crate::app::state::Page;
use crate::utils::FileConflictPolicy;

#[derive(Debug, Clone)]
pub enum UiAction {
    SwitchPage(Page),

    ShowAbout,
    CloseModal,

    OpenStoreGame(String),
    AddStoreGame(String),
    DeclineAgreement,
    CarouselPrev,
    CarouselNext,

    SelectLibraryGame {
        name: String,
        edition: Option<String>
    },

    LibraryBack,

    PlayGame,
    RunPipeline,
    OpenComponents,
    OpenSettings,
    OpenSandbox,
    CallToolButton(usize),

    CloseComponents,
    ToggleComponent {
        name: String,
        enabled: bool
    },
    ApplyComponents,
    AskUninstallAll,
    ConfirmUninstallAll,

    CloseSettings,
    SetBoolSetting {
        key: String,
        value: bool,
        reactivity: GameSettingsEntryReactivity
    },
    SetStringSetting {
        key: String,
        value: String,
        reactivity: GameSettingsEntryReactivity
    },
    SetNumberSetting {
        key: String,
        value: f64,
        reactivity: GameSettingsEntryReactivity
    },
    ApplyTextSetting {
        key: String,
        numeric: bool,
        reactivity: GameSettingsEntryReactivity
    },

    CloseSandbox,
    SaveSandbox,
    AddSandboxEnv,
    RemoveSandboxEnv(String),
    PickSandboxDir,
    PickMoveDestination,

    KeepMoveSource(bool),
    SetMoveConflict(FileConflictPolicy),
    StartMoveFiles,
    CloseMoveFiles,

    FolderPickerConfirm,
    FolderPickerCancel,

    StopOperation,
    CloseOperation,

    KillGameProcess,

    DismissToast,
    ToastAction,

    PortalDialogButton(usize),
    PortalDialogClose,

    DismissError,
    ShowBacktrace,
    CloseBacktrace
}

pub type UiActionHandler = std::rc::Rc<dyn Fn(UiAction, &mut gpui::App)>;

pub fn image_path_str(path: &std::path::Path) -> PathBuf {
    path.to_path_buf()
}

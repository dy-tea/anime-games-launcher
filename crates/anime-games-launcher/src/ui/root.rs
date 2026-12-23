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

//! Root GPUI view. Holds UI state snapshots, translates user intents into
//! `AppController` calls and renders stateless components.

use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    Context, Div, Entity, Render, SharedString, Task, Window, div, prelude::*, px, rgb
};


use crate::app::controller::{AppController, RefreshFlags, SettingValue};
use crate::app::events::AppEvent;
use crate::app::images;
use crate::app::state::{
    ComponentsPanelData, LibraryGame, OperationState, Page, PortalDialogState,
    RunningState, SandboxPanelData, SettingsEntryKind, SettingsEntryView,
    SettingsPanelData, StoreGame, StoreGameStatus, ToastState
};
use crate::ui::actions::{UiAction, UiActionHandler};
use crate::ui::assets::{APRIL_FOOLS, MISSING_BACKGROUND, MISSING_CARD};
use crate::ui::components::card::CardModel;
use crate::ui::components::dialogs::{
    self, ErrorState, about_dialog, agreement_dialog, backtrace_dialog,
    confirm_uninstall_dialog, error_dialog, loading_view, modal_backdrop,
    portal_dialog, toast_view
};
use crate::ui::components::folder_picker::folder_picker;
use crate::ui::components::header::header;
use crate::ui::components::library_details::{
    LibraryDetailsModel, library_details, library_no_selection
};
use crate::ui::components::library_page::{LibraryListItem, library_empty, library_sidebar};
use crate::ui::components::operation::operation_dialog;
use crate::ui::components::panels::{
    MoveFilesState, components_panel, move_files_dialog, sandbox_panel, settings_panel
};
use crate::ui::components::running::running_dialog;
use crate::ui::components::store_details::{StoreDetailsModel, store_details};
use crate::ui::components::store_page::store_page;
use crate::ui::theme;
use crate::ui::widgets::image::ImageRef;
use crate::ui::widgets::text_input::{TextInput, text_input};
use crate::utils::{FileConflictPolicy, MoveOptions};

#[derive(Debug, Clone)]
enum Modal {
    None,
    Agreement { game_name: String },
    UninstallAll { game_name: String, game_title: String },
    Components(ComponentsPanelData),
    Settings(SettingsPanelData),
    Sandbox(SandboxPanelData),
    Operation(OperationState),
    About,
    Portal(PortalDialogState)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FolderTarget {
    SandboxDir,
    MoveDestination
}

#[derive(Debug, Clone)]
enum ImageState {
    Loading,
    Ready(Option<PathBuf>)
}

pub struct LauncherView {
    controller: Arc<AppController>,

    page: Page,
    loading_status: Option<String>,
    loading_done: bool,

    store_games: Vec<StoreGame>,
    store_details: Option<String>,
    slide_index: usize,

    library_games: Vec<LibraryGame>,
    selected_library: Option<String>,
    expanded_library: Option<String>,

    modal: Modal,
    error: Option<ErrorState>,
    backtrace: Option<String>,
    running: Option<RunningState>,
    toast: Option<ToastState>,
    toast_generation: u64,

    images: HashMap<String, ImageState>,

    settings_inputs: HashMap<String, Entity<TextInput>>,
    sandbox_env_key: Entity<TextInput>,
    sandbox_env_value: Entity<TextInput>,
    folder_input: Entity<TextInput>,
    folder_picker: Option<FolderTarget>,
    move_state: Option<MoveFilesState>,

    _event_task: Option<Task<()>>
}

impl LauncherView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let (controller, mut receiver) = AppController::new();

        let sandbox_env_key = text_input("Key", "", cx);
        let sandbox_env_value = text_input("Value", "", cx);
        let folder_input = text_input("Folder path", "", cx);

        controller.start_startup();

        let event_task = cx.spawn(async move |this, cx| {
            while let Some(event) = receiver.recv().await {
                let result = this.update(cx, |view, cx| {
                    view.handle_event(event, cx);
                    cx.notify();
                });

                if result.is_err() {
                    break;
                }
            }
        });

        Self {
            controller,
            page: Page::Store,
            loading_status: None,
            loading_done: false,
            store_games: Vec::new(),
            store_details: None,
            slide_index: 0,
            library_games: Vec::new(),
            selected_library: None,
            expanded_library: None,
            modal: Modal::None,
            error: None,
            backtrace: None,
            running: None,
            toast: None,
            toast_generation: 0,
            images: HashMap::new(),
            settings_inputs: HashMap::new(),
            sandbox_env_key,
            sandbox_env_value,
            folder_input,
            folder_picker: None,
            move_state: None,
            _event_task: Some(event_task)
        }
    }

    // ---------------------------------------------------------------------
    // Event handling
    // ---------------------------------------------------------------------

    fn handle_event(&mut self, event: AppEvent, cx: &mut Context<Self>) {
        match event {
            AppEvent::LoadingStatus(status) => {
                match status {
                    Some(status) => {
                        self.loading_status = Some(status);
                    }
                    None => {
                        self.loading_status = None;
                        self.loading_done = true;
                    }
                }
            }

            AppEvent::StoreGameAdded(game) => {
                let mut game = *game;

                if self.library_games.iter().any(|value| value.name == game.name) {
                    game.status = StoreGameStatus::Added;
                }

                self.store_games.retain(|value| value.name != game.name);
                self.store_games.push(game);

                self.store_games.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
            }

            AppEvent::StoreGameStatus { name, status } => {
                if let Some(game) = self.store_games.iter_mut().find(|game| game.name == name) {
                    game.status = status;
                }
            }

            AppEvent::LibraryGameAdded(game) => {
                let game = *game;

                if let Some(store_game) = self.store_games.iter_mut()
                    .find(|value| value.name == game.name)
                {
                    store_game.status = StoreGameStatus::Added;
                }

                let name = game.name.clone();

                self.library_games.retain(|value| value.name != name);
                self.library_games.push(game);

                if self.selected_library.is_none() {
                    self.selected_library = Some(name.clone());
                    self.expanded_library = Some(name.clone());

                    self.controller.select_library_game(&name, None);
                }
            }

            AppEvent::LibraryGameRemoved { name } => {
                self.library_games.retain(|game| game.name != name);

                if self.selected_library.as_deref() == Some(name.as_str()) {
                    self.selected_library = None;
                }

                if self.expanded_library.as_deref() == Some(name.as_str()) {
                    self.expanded_library = None;
                }

                if let Some(store_game) = self.store_games.iter_mut()
                    .find(|game| game.name == name)
                {
                    store_game.status = StoreGameStatus::NotAdded;
                }

                if self.selected_library.is_none()
                    && let Some(next) = self.library_games.first()
                {
                    let next_name = next.name.clone();

                    self.selected_library = Some(next_name.clone());
                    self.expanded_library = Some(next_name.clone());

                    self.controller.select_library_game(&next_name, None);
                }
            }

            AppEvent::LibraryGameUpdated(game) => {
                let game = *game;
                let name = game.name.clone();

                if let Some(existing) = self.library_games.iter_mut()
                    .find(|value| value.name == name)
                {
                    *existing = game;
                } else {
                    self.library_games.push(game);
                }
            }

            AppEvent::ComponentsPanel(panel) => {
                match panel {
                    Some(panel) => {
                        self.modal = Modal::Components(*panel);
                    }
                    None => {
                        if matches!(self.modal, Modal::Components(_)) {
                            self.modal = Modal::None;
                        }
                    }
                }
            }

            AppEvent::SettingsPanel(panel) => {
                match panel {
                    Some(panel) => {
                        let panel = *panel;

                        let mut keys = Vec::new();
                        for group in &panel.groups {
                            collect_setting_inputs(&group.entries, &mut keys);
                        }

                        for (key, initial, _numeric) in keys {
                            if let Some(input) = self.settings_inputs.get(&key) {
                                input.update(cx, |input, cx| {
                                    input.set_text(initial, cx);
                                });
                            } else {
                                let initial_clone = initial.clone();
                                let input = cx.new(|cx| TextInput::new("", initial_clone, cx));

                                self.settings_inputs.insert(key, input);
                            }
                        }

                        self.modal = Modal::Settings(panel);
                    }
                    None => {
                        if matches!(self.modal, Modal::Settings(_)) {
                            self.modal = Modal::None;
                        }
                    }
                }
            }

            AppEvent::SandboxPanel(panel) => {
                match panel {
                    Some(panel) => {
                        self.modal = Modal::Sandbox(*panel);
                    }
                    None => {
                        if matches!(self.modal, Modal::Sandbox(_)) {
                            self.modal = Modal::None;
                        }
                        self.move_state = None;
                    }
                }
            }

            AppEvent::OperationUpdated(state) => {
                self.modal = Modal::Operation(*state);
                self.running = None;
            }

            AppEvent::SandboxUpdated { name, sandbox } => {
                if let Some(game) = self.library_games.iter_mut()
                    .find(|game| game.name == name)
                {
                    game.sandbox = sandbox;
                }
            }

            AppEvent::RunningGameUpdated(state) => {
                if state.alive {
                    self.running = Some(*state);
                } else {
                    self.running = None;
                }
            }

            AppEvent::MoveProgress { text, fraction } => {
                if let Some(state) = self.move_state.as_mut() {
                    state.progress = Some((text, fraction));
                }
            }

            AppEvent::MoveFinished(result) => {
                self.move_state = None;

                match result {
                    Ok(to) => {
                        let game_name = self.current_sandbox_game();

                        self.controller.set_sandbox_data_dir(to);
                        self.controller.save_sandbox(&game_name);
                        self.controller.refresh_game_details(&game_name, RefreshFlags::ALL);
                        self.controller.open_sandbox(&game_name);
                    }

                    Err(err) => {
                        self.error = Some(ErrorState {
                            title: String::from("Failed to move game data"),
                            body: err,
                            critical: false
                        });
                    }
                }
            }

            AppEvent::Toast(toast) => {
                self.toast_generation = self.toast_generation.wrapping_add(1);
                let generation = self.toast_generation;

                self.toast = Some(toast);

                let timer = cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(Duration::from_secs(6)).await;

                    let _ = this.update(cx, |view, cx| {
                        if view.toast_generation == generation {
                            view.toast = None;
                            cx.notify();
                        }
                    });
                });

                timer.detach();
            }

            AppEvent::Error { title, body } => {
                self.error = Some(ErrorState {
                    title,
                    body,
                    critical: false
                });
            }

            AppEvent::CriticalError { title, body } => {
                self.error = Some(ErrorState {
                    title,
                    body,
                    critical: true
                });
            }

            AppEvent::PortalDialog(dialog) => {
                self.modal = Modal::Portal(dialog);
            }
        }
    }

    // ---------------------------------------------------------------------
    // Action handling
    // ---------------------------------------------------------------------

    fn selected_game(&self) -> Option<&LibraryGame> {
        let name = self.selected_library.as_ref()?;

        self.library_games.iter().find(|game| &game.name == name)
    }

    fn current_sandbox_game(&self) -> String {
        if let Modal::Sandbox(data) = &self.modal {
            return data.game_name.clone();
        }

        self.selected_library.clone().unwrap_or_default()
    }

    fn handle_action(&mut self, action: UiAction, cx: &mut Context<Self>) {
        match action {
            UiAction::SwitchPage(page) => {
                self.page = page;
                self.store_details = None;
            }

            UiAction::ShowAbout => {
                self.modal = Modal::About;
            }

            UiAction::CloseModal | UiAction::DeclineAgreement => {
                let close_modal = matches!(action, UiAction::CloseModal);

                match &self.modal {
                    Modal::Components(_) => self.controller.close_components(),
                    Modal::Settings(_) => self.controller.close_settings(),
                    Modal::Sandbox(_) => self.controller.close_sandbox(),
                    Modal::Portal(dialog) if close_modal => {
                        self.controller.respond_dialog(dialog.id, None);
                    }
                    _ => {}
                }

                self.modal = Modal::None;
            }

            UiAction::OpenStoreGame(name) => {
                self.store_details = Some(name);
                self.slide_index = 0;
            }

            UiAction::AddStoreGame(name) => {
                let has_agreement = self.store_games.iter()
                    .find(|game| game.name == name)
                    .and_then(|game| game.agreement.as_ref())
                    .map(|text| !text.trim().is_empty())
                    .unwrap_or(false);

                if has_agreement && !matches!(&self.modal, Modal::Agreement { game_name } if game_name == &name) {
                    self.modal = Modal::Agreement { game_name: name };
                } else {
                    self.controller.add_store_game(&name);
                    self.modal = Modal::None;
                }
            }

            UiAction::CarouselPrev => {
                self.slide_index = self.slide_index.saturating_sub(1);
            }

            UiAction::CarouselNext => {
                self.slide_index = self.slide_index.saturating_add(1);
            }

            UiAction::SelectLibraryGame { name, edition } => {
                let name = if name.is_empty() {
                    match self.selected_library.clone() {
                        Some(name) => name,
                        None => return
                    }
                } else {
                    name
                };

                self.page = Page::Library;
                self.store_details = None;
                self.selected_library = Some(name.clone());
                self.expanded_library = Some(name.clone());

                self.controller.select_library_game(&name, edition);
            }

            UiAction::LibraryBack => {
                self.store_details = None;
                self.slide_index = 0;
            }

            UiAction::PlayGame => {
                if let Some(name) = self.selected_library.clone() {
                    self.controller.launch_game(&name);
                }
            }

            UiAction::RunPipeline => {
                if let Some(game) = self.selected_game().cloned() {
                    self.controller.start_actions_pipeline(&game.name, &game.title);
                }
            }

            UiAction::OpenComponents => {
                if let Some(name) = self.selected_library.clone() {
                    self.controller.open_components(&name);
                }
            }

            UiAction::OpenSettings => {
                if let Some(name) = self.selected_library.clone() {
                    self.controller.open_settings(&name);
                }
            }

            UiAction::OpenSandbox => {
                if let Some(name) = self.selected_library.clone() {
                    self.controller.open_sandbox(&name);
                }
            }

            UiAction::CallToolButton(index) => {
                if let Some(name) = self.selected_library.clone() {
                    self.controller.call_tool_button(&name, index);
                }
            }

            UiAction::CloseComponents => {
                self.controller.close_components();
                self.modal = Modal::None;
            }

            UiAction::ToggleComponent { name, enabled } => {
                if let Some(game) = self.selected_library.clone() {
                    self.controller.set_component_enabled(&game, &name, enabled);
                }
            }

            UiAction::ApplyComponents => {
                if let Modal::Components(data) = &self.modal {
                    let game_name = data.game_name.clone();
                    self.controller.apply_components(&game_name, false);
                }
            }

            UiAction::AskUninstallAll => {
                if let Modal::Components(data) = &self.modal {
                    self.modal = Modal::UninstallAll {
                        game_name: data.game_name.clone(),
                        game_title: data.game_title.clone()
                    };
                }
            }

            UiAction::ConfirmUninstallAll => {
                if let Modal::UninstallAll { game_name, .. } = &self.modal {
                    let game_name = game_name.clone();
                    self.controller.apply_components(&game_name, true);
                }

                self.modal = Modal::None;
            }

            UiAction::CloseSettings => {
                self.controller.close_settings();
                self.modal = Modal::None;
            }

            UiAction::SetBoolSetting { key, value, reactivity } => {
                if let Modal::Settings(data) = &self.modal {
                    let game_name = data.game_name.clone();

                    self.controller.set_setting(
                        &game_name,
                        &key,
                        SettingValue::Bool(value),
                        reactivity
                    );
                }
            }

            UiAction::SetStringSetting { key, value, reactivity } => {
                if let Modal::Settings(data) = &self.modal {
                    let game_name = data.game_name.clone();

                    self.controller.set_setting(
                        &game_name,
                        &key,
                        SettingValue::String(value),
                        reactivity
                    );
                }
            }

            UiAction::SetNumberSetting { key, value, reactivity } => {
                if let Modal::Settings(data) = &self.modal {
                    let game_name = data.game_name.clone();

                    self.controller.set_setting(
                        &game_name,
                        &key,
                        SettingValue::Number(value),
                        reactivity
                    );
                }
            }

            UiAction::ApplyTextSetting { key, numeric, reactivity } => {
                let text = self.settings_inputs.get(&key)
                    .map(|input| input.read(cx).content(cx))
                    .unwrap_or_default();

                let Some(game_name) = (match &self.modal {
                    Modal::Settings(data) => Some(data.game_name.clone()),
                    _ => None
                }) else {
                    return;
                };

                if numeric {
                    match text.trim().parse::<f64>() {
                        Ok(value) => {
                            self.controller.set_setting(
                                &game_name,
                                &key,
                                SettingValue::Number(value),
                                reactivity
                            );
                        }

                        Err(_) => {
                            self.toast = Some(ToastState {
                                id: None,
                                message: String::from("Invalid number"),
                                action_label: None
                            });
                        }
                    }
                } else {
                    self.controller.set_setting(
                        &game_name,
                        &key,
                        SettingValue::String(text),
                        reactivity
                    );
                }
            }

            UiAction::CloseSandbox => {
                self.controller.close_sandbox();
                self.modal = Modal::None;
                self.move_state = None;
            }

            UiAction::SaveSandbox => {
                let game_name = self.current_sandbox_game();

                self.controller.save_sandbox(&game_name);
            }

            UiAction::AddSandboxEnv => {
                let key = self.sandbox_env_key.read(cx).content(cx).trim().to_string();
                let value = self.sandbox_env_value.read(cx).content(cx);

                if !key.is_empty() {
                    self.controller.add_sandbox_env(key, value);

                    self.sandbox_env_key.update(cx, |input, cx| input.set_text("", cx));
                    self.sandbox_env_value.update(cx, |input, cx| input.set_text("", cx));
                }
            }

            UiAction::RemoveSandboxEnv(key) => {
                self.controller.remove_sandbox_env(&key);
            }

            UiAction::PickSandboxDir => {
                let current = match &self.modal {
                    Modal::Sandbox(data) => data.data_dir.to_string_lossy().to_string(),
                    _ => String::new()
                };

                self.folder_input.update(cx, |input, cx| input.set_text(current, cx));
                self.folder_picker = Some(FolderTarget::SandboxDir);
            }

            UiAction::PickMoveDestination => {
                let current = match &self.modal {
                    Modal::Sandbox(data) => data.data_dir.to_string_lossy().to_string(),
                    _ => String::new()
                };

                self.folder_input.update(cx, |input, cx| input.set_text(current, cx));
                self.folder_picker = Some(FolderTarget::MoveDestination);
            }

            UiAction::FolderPickerCancel => {
                self.folder_picker = None;
            }

            UiAction::FolderPickerConfirm => {
                let path = self.folder_input.read(cx).content(cx).trim().to_string();

                if path.is_empty() {
                    self.folder_picker = None;
                    return;
                }

                let path = PathBuf::from(path);

                match self.folder_picker.take() {
                    Some(FolderTarget::SandboxDir) => {
                        self.controller.set_sandbox_data_dir(path);
                    }

                    Some(FolderTarget::MoveDestination) => {
                        let from = match &self.modal {
                            Modal::Sandbox(data) => data.data_dir.clone(),
                            _ => self.selected_game()
                                .map(|game| game.sandbox.data_dir.clone())
                                .unwrap_or_default()
                        };

                        self.move_state = Some(MoveFilesState {
                            from,
                            to: path,
                            keep_source: None,
                            conflict: None,
                            progress: None,
                            running: false
                        });
                    }

                    None => {}
                }
            }

            UiAction::KeepMoveSource(keep) => {
                if let Some(state) = self.move_state.as_mut() {
                    state.keep_source = Some(keep);
                }
            }

            UiAction::SetMoveConflict(policy) => {
                if let Some(state) = self.move_state.as_mut() {
                    state.conflict = Some(policy);
                }
            }

            UiAction::StartMoveFiles => {
                let Some(state) = self.move_state.as_mut() else {
                    return;
                };

                let options = MoveOptions {
                    keep_source: state.keep_source.unwrap_or(false),
                    conflict: state.conflict.unwrap_or(FileConflictPolicy::Skip)
                };

                state.running = true;
                state.progress = None;

                let from = state.from.clone();
                let to = state.to.clone();

                self.controller.move_sandbox_files(from, to, options);
            }

            UiAction::CloseMoveFiles => {
                if let Some(state) = self.move_state.as_ref()
                    && !state.running
                {
                    self.move_state = None;
                }
            }

            UiAction::StopOperation => {
                self.controller.stop_operation();
            }

            UiAction::CloseOperation => {
                self.controller.close_operation();
                self.modal = Modal::None;
            }

            UiAction::KillGameProcess => {
                self.controller.kill_running_game();
            }

            UiAction::DismissToast => {
                self.toast = None;
            }

            UiAction::ToastAction => {
                if let Some(id) = self.toast.take().and_then(|toast| toast.id) {
                    self.controller.call_toast_action(id);
                }
            }

            UiAction::PortalDialogButton(index) => {
                if let Modal::Portal(dialog) = &self.modal {
                    let id = dialog.id;
                    self.controller.respond_dialog(id, Some(index));
                    self.modal = Modal::None;
                }
            }

            UiAction::PortalDialogClose => {
                if let Modal::Portal(dialog) = &self.modal {
                    let id = dialog.id;
                    self.controller.respond_dialog(id, None);
                    self.modal = Modal::None;
                }
            }

            UiAction::DismissError => {
                self.error = None;
            }

            UiAction::ShowBacktrace => {
                self.backtrace = Some(
                    std::backtrace::Backtrace::force_capture().to_string()
                );
            }

            UiAction::CloseBacktrace => {
                self.backtrace = None;
            }
        }

        cx.notify();
    }

    // ---------------------------------------------------------------------
    // Image loading
    // ---------------------------------------------------------------------

    fn fallback(kind: Fallback) -> ImageRef {
        match kind {
            Fallback::Card => ImageRef::Asset(SharedString::from(MISSING_CARD)),
            Fallback::Background => ImageRef::Asset(SharedString::from(MISSING_BACKGROUND))
        }
    }

    fn resolve_image(
        &mut self,
        url: &str,
        kind: Fallback,
        cx: &mut Context<Self>
    ) -> ImageRef {
        if url.is_empty() {
            return Self::fallback(kind);
        }

        if url == "__april_fools__" {
            return ImageRef::Asset(SharedString::from(APRIL_FOOLS));
        }

        match self.images.get(url) {
            Some(ImageState::Ready(Some(path))) => return ImageRef::Path(path.clone()),
            Some(ImageState::Ready(None)) | Some(ImageState::Loading) => {
                return Self::fallback(kind);
            }
            None => {}
        }

        self.images.insert(url.to_string(), ImageState::Loading);

        let url_owned = url.to_string();
        let url_for_view = url_owned.clone();

        // Image downloading uses tokio I/O, so run it on the tokio runtime and
        // deliver the result back to the GPUI foreground task.
        let (sender, receiver) = agl_core::tasks::sync::oneshot::channel();

        agl_core::tasks::spawn(async move {
            let result = images::ensure_image(&url_owned).await;
            let _ = sender.send(result);
        });

        let task = cx.spawn(async move |this, cx| {
            let result = receiver.await.ok().flatten();

            let _ = this.update(cx, |view, cx| {
                view.images.insert(url_for_view.clone(), ImageState::Ready(result));
                cx.notify();
            });
        });

        task.detach();

        Self::fallback(kind)
    }

    // ---------------------------------------------------------------------
    // Page builders
    // ---------------------------------------------------------------------

    fn render_store(&mut self, on_action: &UiActionHandler, cx: &mut Context<Self>) -> Div {
        if let Some(name) = self.store_details.clone()
            && let Some(game) = self.store_games.iter().find(|game| game.name == name).cloned()
        {
            let poster = self.resolve_image(&game.manifest.game.images.poster, Fallback::Card, cx);

            let slide_urls = if game.manifest.game.images.slides.is_empty() {
                vec![game.manifest.game.images.poster.clone()]
            } else {
                game.manifest.game.images.slides.clone()
            };

            let slide_index = self.slide_index.min(slide_urls.len().saturating_sub(1));

            let slides = slide_urls.iter()
                .map(|url| self.resolve_image(url, Fallback::Background, cx))
                .collect();

            let model = StoreDetailsModel {
                game,
                poster,
                slides,
                slide_index
            };

            return div()
                .size_full()
                .min_h(px(0.))
                .child(store_details(model, on_action.clone()));
        }

        let games = self.store_games.clone();

        let mut cards = Vec::with_capacity(games.len());

        for game in games {
            let image = self.resolve_image(&game.manifest.game.images.poster, Fallback::Card, cx);

            cards.push(CardModel {
                title: game.title.clone(),
                image,
                width: 180.,
                height: 252.,
                action: Some(UiAction::OpenStoreGame(game.name.clone()))
            });
        }

        div()
            .size_full()
            .min_h(px(0.))
            .child(store_page(cards, on_action.clone()))
    }

    fn render_library(&mut self, on_action: &UiActionHandler, cx: &mut Context<Self>) -> Div {
        let games = self.library_games.clone();

        if games.is_empty() {
            return div()
                .size_full()
                .min_h(px(0.))
                .child(library_empty());
        }

        let mut items = Vec::with_capacity(games.len());

        for game in &games {
            let image = self.resolve_image(&game.manifest.game.images.poster, Fallback::Card, cx);

            items.push(LibraryListItem {
                name: game.name.clone(),
                title: game.title.clone(),
                image,
                variants: game.editions.iter()
                    .map(|edition| (edition.name.clone(), edition.title.clone()))
                    .collect(),
                selected_variant: game.selected_edition_index(),
                show_variants: self.expanded_library.as_deref() == Some(game.name.as_str()),
                selected: self.selected_library.as_deref() == Some(game.name.as_str())
            });
        }

        let mut row = div()
            .flex()
            .size_full()
            .min_h(px(0.))
            .min_w(px(0.))
            .child(library_sidebar(items, on_action.clone()));

        let selected = self.selected_library.as_ref()
            .and_then(|name| games.iter().find(|game| &game.name == name))
            .cloned();

        if let Some(game) = selected {
            let background_url = game.background_url();
            let background = self.resolve_image(&background_url, Fallback::Background, cx);

            row = row.child(library_details(
                LibraryDetailsModel { game, background },
                on_action.clone()
            ));
        } else {
            row = row.child(library_no_selection());
        }

        row
    }

    fn render_modal(&mut self, on_action: &UiActionHandler, cx: &mut Context<Self>) -> Option<Div> {
        let modal = self.modal.clone();

        let content: Option<Div> = match modal {
            Modal::None => None,

            Modal::Agreement { game_name } => {
                self.store_games.iter()
                    .find(|game| game.name == game_name)
                    .map(|game| agreement_dialog(game, on_action.clone()))
            }

            Modal::UninstallAll { game_name, game_title } => {
                let _ = game_name;
                Some(confirm_uninstall_dialog(game_title, on_action.clone()))
            }

            Modal::Components(data) => Some(components_panel(data, on_action.clone())),

            Modal::Settings(data) => Some(settings_panel(
                data,
                &self.settings_inputs,
                on_action.clone()
            )),

            Modal::Sandbox(data) => Some(sandbox_panel(
                data,
                self.sandbox_env_key.clone(),
                self.sandbox_env_value.clone(),
                on_action.clone()
            )),

            Modal::Operation(state) => Some(operation_dialog(state, on_action.clone())),

            Modal::About => Some(about_dialog(on_action.clone())),

            Modal::Portal(dialog) => Some(portal_dialog(dialog, on_action.clone()))
        };

        let _ = cx;

        content
    }
}

#[derive(Debug, Clone, Copy)]
enum Fallback {
    Card,
    Background
}

fn collect_setting_inputs(
    entries: &[SettingsEntryView],
    out: &mut Vec<(String, String, bool)>
) {
    for entry in entries {
        let Some(name) = entry.name.clone() else {
            if let SettingsEntryKind::Expandable { entries } = &entry.kind {
                collect_setting_inputs(entries, out);
            }

            continue;
        };

        match &entry.kind {
            SettingsEntryKind::Text { value, .. } => {
                out.push((name, value.clone(), false));
            }

            SettingsEntryKind::Number { value, .. } => {
                out.push((name, value.to_string(), true));
            }

            SettingsEntryKind::Expandable { entries } => {
                collect_setting_inputs(entries, out);
            }

            _ => {}
        }
    }
}

impl Render for LauncherView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();

        let on_action: UiActionHandler = Rc::new(move |action, cx| {
            let _ = entity.update(cx, |view, cx| {
                view.handle_action(action, cx);
            });
        });

        let mut root = div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .font_family("DejaVu Sans")
            .bg(rgb(theme::BG))
            .text_color(rgb(theme::TEXT));

        if !self.loading_done {
            let status = self.loading_status.clone()
                .unwrap_or_else(|| String::from("Starting..."));

            return root.child(loading_view(status));
        }

        let show_back = self.page == Page::Store && self.store_details.is_some();

        root = root.child(header(
            self.page,
            show_back,
            crate::i18n!("games_store").unwrap_or(String::from("Store")),
            crate::i18n!("games_library").unwrap_or(String::from("Library")),
            on_action.clone()
        ));

        let page = match self.page {
            Page::Store => self.render_store(&on_action, cx),
            Page::Library => self.render_library(&on_action, cx)
        };

        root = root.child(
            div()
                .flex()
                .flex_1()
                .min_h(px(0.))
                .w_full()
                .min_w(px(0.))
                .overflow_hidden()
                .child(page)
        );

        // Modal dialog.
        if let Some(modal) = self.render_modal(&on_action, cx) {
            root = root.child(modal_backdrop(modal));
        }

        // Folder picker.
        if let Some(target) = self.folder_picker {
            let title = match target {
                FolderTarget::SandboxDir => String::from("Select data directory"),
                FolderTarget::MoveDestination => String::from("Select destination directory")
            };

            root = root.child(modal_backdrop(folder_picker(
                title,
                self.folder_input.clone(),
                on_action.clone()
            )));
        }

        // Move files dialog.
        if let Some(state) = self.move_state.clone() {
            root = root.child(modal_backdrop(move_files_dialog(state, on_action.clone())));
        }

        // Running game dialog.
        if let Some(running) = self.running.clone() {
            root = root.child(modal_backdrop(running_dialog(running, on_action.clone())));
        }

        // Errors.
        if let Some(error) = self.error.clone() {
            root = root.child(modal_backdrop(error_dialog(error, on_action.clone())));
        }

        if let Some(backtrace) = self.backtrace.clone() {
            root = root.child(modal_backdrop(backtrace_dialog(backtrace, on_action.clone())));
        }

        // Toast.
        if let Some(toast) = self.toast.clone() {
            root = root.child(
                div()
                    .absolute()
                    .bottom(px(20.))
                    .left(px(0.))
                    .right(px(0.))
                    .flex()
                    .justify_center()
                    .child(toast_view(toast, on_action.clone()))
            );
        }

        root
    }
}

// Keep imports referenced for upstream API compatibility checks.
#[allow(dead_code)]
fn _unused(_: &dialogs::ErrorState, _: gpui::Window, _: gpui::App) {}

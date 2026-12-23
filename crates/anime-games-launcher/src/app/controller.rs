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

//! Application controller.
//!
//! Owns the runtime, packages storage and all loaded games. The UI only calls
//! methods on this struct and listens to `AppEvent`s. No GPUI types are used
//! here.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering as AtomicOrdering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use anyhow::Context;
use serde_json::Value as Json;

use agl_core::tasks;
use agl_core::network::downloader::{Downloader, DownloadOptions};
use agl_locale::string::LocalizableString;
use agl_packages::hash::Hash;
use agl_packages::storage::Storage;
use agl_runtime::mlua::prelude::*;
use agl_runtime::scopes_list::ScopesList;
use agl_runtime::api::{ApiOptions, ApiContext};
use agl_runtime::api::bytes::Bytes;
use agl_runtime::runtime::{Runtime, ModulePaths};

#[cfg(feature = "torrent-api")]
use agl_runtime::api::torrent_api::{TorrentServer, TorrentServerOptions};

#[cfg(feature = "portal-api")]
use agl_runtime::api::portal_api::{
    ToastOptions, NotificationOptions, DialogOptions, DialogButtonStatus
};

use agl_games::manifest::{GamesRegistryManifest, GameManifest, GameTag};
use agl_games::api::{
    GameVariant, GameIntegration, ActionsPipeline, GameLaunchInfo,
    GameComponentsGroup, GameSettingsGroup,
    GameSettingsEntry, GameSettingsEntryFormat, GameSettingsEntryReactivity,
    ProgressReport, ToolButton
};
use agl_games::sandbox::{SandboxOptions, SandboxMountOption};

use crate::{consts, config, cache, games, i18n};
use crate::games::{GameLock, GameSandboxLock};
use crate::utils::{move_dir, MoveOptions};
use crate::app::events::AppEvent;
use crate::app::l10n;
use crate::app::operations::{SpeedGraph, GRAPH_POINTS};
use crate::app::state::{
    self, ComponentEntryView, ComponentValueView, ComponentsGroupView,
    ComponentsPanelData, EditionView, LibraryDetails, LibraryGame, MaintainerView,
    OperationRow, OperationRowState, OperationState, PortalButtonStatus, PortalDialogButton,
    PortalDialogState, SandboxPanelData, SettingsEntryKind, SettingsEntryView, SettingsGroupView,
    SettingsPanelData, StoreGame, StoreGameStatus, TagView, ToastState, ToolView
};

/// Setting value change intent coming from the UI.
#[derive(Debug, Clone)]
pub enum SettingValue {
    Bool(bool),
    String(String),
    Number(f64)
}

/// Flags selecting what game details to reload.
#[derive(Debug, Clone, Copy, Default)]
pub struct RefreshFlags {
    pub launch_info: bool,
    pub actions_pipeline: bool,
    pub components_layout: bool,
    pub tools_layout: bool,
    pub settings_layout: bool
}

impl RefreshFlags {
    pub const ALL: Self = Self {
        launch_info: true,
        actions_pipeline: true,
        components_layout: true,
        tools_layout: true,
        settings_layout: true
    };
}

struct StoreGameEntry {
    manifest_url: String,
    #[allow(dead_code)]
    manifest: GameManifest,
    status: StoreGameStatus
}

struct LoadedGame {
    name: String,
    lock: GameLock,
    integration: Arc<GameIntegration>,
    outdated: bool,

    editions: Option<Box<[agl_games::api::GameEdition]>>,
    selected_edition: Option<String>,

    launch_info: Option<GameLaunchInfo>,
    pipeline: Option<Arc<ActionsPipeline>>,
    components_layout: Option<Box<[GameComponentsGroup]>>,
    tools: Vec<ToolButton>,
    settings_layout: Option<Box<[GameSettingsGroup]>>,

    details: LibraryDetails
}

struct ComponentsWorking {
    data: ComponentsPanelData
}

struct SettingsWorking {
    game_name: String,
    #[allow(dead_code)]
    game_title: String,
    layout: Box<[GameSettingsGroup]>,
    data: SettingsPanelData
}

struct SandboxWorking {
    data: SandboxPanelData
}

struct OperationRuntime {
    state: OperationState,
    graph: SpeedGraph
}

struct RunningGame {
    title: String,
    child: Child,
    pid: u32,
    started: Instant
}

struct ControllerState {
    scopes_list: ScopesList,
    store_games: HashMap<String, StoreGameEntry>,
    store_order: Vec<String>,
    library_games: HashMap<String, LoadedGame>,
    library_order: Vec<String>,
    game_modules: HashMap<String, Vec<String>>,

    components: Option<ComponentsWorking>,
    settings: Option<SettingsWorking>,
    sandbox: Option<SandboxWorking>,

    operation: Option<OperationRuntime>,
    operation_cancel: Option<Arc<AtomicBool>>,

    running: Option<RunningGame>
}

/// Mutex wrapper for controller state and runtime.
///
/// Lua runtime values are not `Send`, but every access is serialized through
/// the mutex.
struct SendMutex<T>(Mutex<T>);

unsafe impl<T> Send for SendMutex<T> {}
unsafe impl<T> Sync for SendMutex<T> {}

impl<T> SendMutex<T> {
    fn new(value: T) -> Self {
        Self(Mutex::new(value))
    }

    fn lock(&self) -> std::sync::LockResult<std::sync::MutexGuard<'_, T>> {
        self.0.lock()
    }
}

pub struct AppController {
    sender: tasks::sync::mpsc::UnboundedSender<AppEvent>,

    /// Current UI state is not stored here; this struct is the logic layer.
    state: SendMutex<ControllerState>,

    storage: Mutex<Storage>,
    runtime: SendMutex<Runtime>,

    next_id: Arc<AtomicU64>,

    #[cfg(feature = "portal-api")]
    pending_toasts: Arc<Mutex<HashMap<u64, ToastOptions>>>,

    #[cfg(feature = "portal-api")]
    pending_dialogs: Arc<Mutex<HashMap<u64, DialogOptions>>>
}

fn translate(str: LocalizableString) -> String {
    l10n::tr(&str)
}

impl AppController {
    pub fn new() -> (Arc<Self>, tasks::sync::mpsc::UnboundedReceiver<AppEvent>) {
        let (sender, receiver) = tasks::sync::mpsc::unbounded_channel();

        let config = config::startup();

        let lua = Lua::new();

        if config.runtime_memory_limit > 0 {
            lua.set_memory_limit(config.runtime_memory_limit)
                .expect("failed to set packages runtime memory limit");
        }

        let reqwest_client = config.client_builder()
            .and_then(|client| {
                client.build()
                    .map_err(|err| anyhow::anyhow!(err))
            })
            .expect("failed to build network client");

        let storage = Storage::open(&config.packages_resources_path)
            .expect("failed to open packages storage");

        #[cfg(feature = "torrent-api")]
        let torrent_server = config.runtime_torrent_enable.then(|| {
            TorrentServer::start(TorrentServerOptions {
                default_folder: config.packages_temporary_path.clone(),

                socks_proxy: match config.general_network_proxy.clone() {
                    Some(proxy) if proxy.starts_with("socks") => Some(proxy),
                    _ => None
                },

                trackers: config.runtime_torrent_trackers.iter()
                    .cloned()
                    .collect(),

                blocklist_url: config.runtime_torrent_blocklist_url.clone(),
                enable_dht: config.runtime_torrent_enable_dht
            })
        });

        let next_id = Arc::new(AtomicU64::new(1));

        #[cfg(feature = "portal-api")]
        let pending_toasts: Arc<Mutex<HashMap<u64, ToastOptions>>> = Arc::new(Mutex::new(HashMap::new()));

        #[cfg(feature = "portal-api")]
        let pending_dialogs: Arc<Mutex<HashMap<u64, DialogOptions>>> = Arc::new(Mutex::new(HashMap::new()));

        let options = ApiOptions {
            lua,
            reqwest_client,

            #[cfg(feature = "torrent-api")]
            torrent_server,

            #[cfg(feature = "portal-api")]
            show_toast: {
                let sender = sender.clone();
                let pending_toasts = pending_toasts.clone();
                let next_id = next_id.clone();

                Box::new(move |options: ToastOptions| {
                    match &options {
                        ToastOptions::Simple(message) => {
                            let _ = sender.send(AppEvent::Toast(ToastState {
                                id: None,
                                message: l10n::tr(message),
                                action_label: None
                            }));
                        }

                        ToastOptions::Activatable { message, label, .. } => {
                            let id = next_id.fetch_add(1, AtomicOrdering::Relaxed);
                            let message = l10n::tr(message);
                            let label = l10n::tr(label);

                            if let Ok(mut lock) = pending_toasts.lock() {
                                lock.insert(id, options);
                            }

                            let _ = sender.send(AppEvent::Toast(ToastState {
                                id: Some(id),
                                message,
                                action_label: Some(label)
                            }));
                        }
                    }
                })
            },

            #[cfg(feature = "portal-api")]
            show_notification: {
                Box::new(move |options: NotificationOptions| {
                    let title = l10n::tr(&options.title);
                    let mut notification = notify_rust::Notification::new();
                    let mut notification = notification.summary(&title);

                    if let Some(message) = options.message {
                        notification = notification.body(&l10n::tr(&message));
                    }

                    if let Some(icon) = options.icon {
                        notification = notification.icon(&icon);
                    }

                    if let Err(err) = notification.show() {
                        tracing::error!(?err, "failed to show system notification");
                    }
                })
            },

            #[cfg(feature = "portal-api")]
            show_dialog: {
                let sender = sender.clone();
                let pending_dialogs = pending_dialogs.clone();
                let next_id = next_id.clone();

                Box::new(move |options: DialogOptions| {
                    let id = next_id.fetch_add(1, AtomicOrdering::Relaxed);

                    let state = PortalDialogState {
                        id,
                        title: l10n::tr(&options.title),
                        message: l10n::tr(&options.message),
                        can_close: options.can_close,
                        buttons: options.buttons.iter()
                            .map(|button| {
                                PortalDialogButton {
                                    label: l10n::tr(&button.label),
                                    status: match button.status {
                                        DialogButtonStatus::Normal    => PortalButtonStatus::Normal,
                                        DialogButtonStatus::Suggested => PortalButtonStatus::Suggested,
                                        DialogButtonStatus::Dangerous => PortalButtonStatus::Dangerous
                                    }
                                }
                            })
                            .collect()
                    };

                    let sender = sender.clone();
                    let pending_dialogs = pending_dialogs.clone();

                    // Store callbacks; the dialog state itself is UI data only.
                    if let Ok(mut lock) = pending_dialogs.lock() {
                        lock.insert(id, options);
                    }

                    let _ = sender.send(AppEvent::PortalDialog(state));
                })
            },

            #[cfg(feature = "secrets-api")]
            secrets_file: config.runtime_secrets_path.clone(),

            translate
        };

        let context = ApiContext::default();

        if let Ok(mut private_paths) = context.private_paths.write() {
            private_paths.extend(config.runtime_private_paths.clone());
        }

        let runtime = Runtime::new(options, context)
            .expect("failed to initialize packages runtime");

        let controller = Arc::new(Self {
            sender,
            state: SendMutex::new(ControllerState {
                scopes_list: ScopesList::default(),
                store_games: HashMap::new(),
                store_order: Vec::new(),
                library_games: HashMap::new(),
                library_order: Vec::new(),
                game_modules: HashMap::new(),
                components: None,
                settings: None,
                sandbox: None,
                operation: None,
                operation_cancel: None,
                running: None
            }),
            storage: Mutex::new(storage),
            runtime: SendMutex::new(runtime),
            next_id,

            #[cfg(feature = "portal-api")]
            pending_toasts,

            #[cfg(feature = "portal-api")]
            pending_dialogs
        });

        (controller, receiver)
    }

    fn emit(&self, event: AppEvent) {
        let _ = self.sender.send(event);
    }

    fn emit_error(&self, title: impl ToString, body: impl ToString) {
        self.emit(AppEvent::Error {
            title: title.to_string(),
            body: body.to_string()
        });
    }

    // ---------------------------------------------------------------------
    // Startup
    // ---------------------------------------------------------------------

    /// Start the background loading process.
    pub fn start_startup(self: &Arc<Self>) {
        let controller = self.clone();

        tasks::spawn(async move {
            if let Err(err) = controller.run_startup().await {
                tracing::error!(?err, "failed to execute startup task");

                controller.emit(AppEvent::CriticalError {
                    title: i18n!("failed_execute_startup_task")
                        .unwrap_or(String::from("Failed to execute startup task")),
                    body: err.to_string()
                });
            }
        });
    }

    async fn run_startup(self: &Arc<Self>) -> anyhow::Result<()> {
        // Check sandboxing engine availability.
        if agl_games::sandbox::BWRAP_BINARY.is_none() {
            tracing::warn!("bubblewrap binary is not available; games will be launched without sandboxing");
        }

        // Create default folders.
        tracing::debug!("creating default folders");

        self.emit(AppEvent::LoadingStatus(Some(
            i18n!("creating_default_folders")
                .unwrap_or(String::from("Creating default folders"))
        )));

        tasks::fs::create_dir_all(consts::DATA_DIR.as_path()).await?;
        tasks::fs::create_dir_all(consts::CONFIG_DIR.as_path()).await?;
        tasks::fs::create_dir_all(consts::CACHE_DIR.as_path()).await?;

        tasks::fs::create_dir_all(&config::startup().packages_resources_path).await?;
        tasks::fs::create_dir_all(&config::startup().packages_modules_path).await?;
        tasks::fs::create_dir_all(&config::startup().packages_persistent_path).await?;
        tasks::fs::create_dir_all(&config::startup().packages_temporary_path).await?;
        tasks::fs::create_dir_all(&config::startup().games_path).await?;

        config::set(config::startup()).await?;

        let config = config::startup();
        let lang = config.language();

        let client = config::startup()
            .client_builder()
            .context("failed to create network client from the config values")?
            .build()
            .context("failed to build network client")?;

        let downloader = Downloader::from_client(client);

        // Fetch modules scopes lists.
        tracing::debug!(
            scopes_lists = ?config.packages_scopes_lists,
            "fetching modules scopes lists"
        );

        self.emit(AppEvent::LoadingStatus(Some(
            i18n!("fetching_modules_scopes_lists")
                .unwrap_or(String::from("Fetching modules scopes lists"))
        )));

        let mut download_tasks = Vec::with_capacity(config.packages_scopes_lists.len());
        let mut paths = Vec::with_capacity(config.packages_scopes_lists.len());
        let mut cache_hits = HashSet::new();

        for url in &config.packages_scopes_lists {
            let cache_path = cache::get_path(url);

            cache_hits.insert(cache_path.clone());

            if cache::is_expired(
                &cache_path,
                config.cache_modules_scopes_lists_duration
            ).await? {
                let task = downloader.download_with_options(
                    url,
                    &cache_path,
                    DownloadOptions {
                        continue_download: false,
                        on_update: None,
                        on_finish: None
                    }
                );

                download_tasks.push((url, cache_path, task));
            } else {
                paths.push(cache_path);
            }
        }

        for (url, path, task) in download_tasks {
            match task.wait().await {
                Ok(_) => paths.push(path),
                Err(err) => {
                    tracing::error!(?url, ?err, "failed to download modules scopes list");
                    let _ = tasks::fs::remove_file(path).await;
                }
            }
        }

        for path in paths {
            let scopes_list = tasks::fs::read(path).await?;
            let scopes_list = serde_json::from_slice::<Json>(&scopes_list)
                .context("failed to decode json file with modules scopes list")?;
            let scopes_list = ScopesList::from_json(&scopes_list)
                .context("failed to deserialize modules scopes list")?;

            if let Ok(mut state) = self.state.lock() {
                state.scopes_list.merge_with(scopes_list);
            }
        }

        // Fetch game registries.
        tracing::debug!(
            registries = ?config.games_registries,
            "fetching games registries"
        );

        self.emit(AppEvent::LoadingStatus(Some(
            i18n!("fetching_games_registries")
                .unwrap_or(String::from("Fetching games registries"))
        )));

        let mut download_tasks = Vec::with_capacity(config.games_registries.len());
        let mut paths = Vec::with_capacity(config.games_registries.len());

        for (i, url) in config.games_registries.iter().enumerate() {
            let cache_path = cache::get_path(url);

            cache_hits.insert(cache_path.clone());

            if cache::is_expired(
                &cache_path,
                config.cache_game_registries_duration
            ).await? {
                let task = downloader.download_with_options(
                    url,
                    &cache_path,
                    DownloadOptions {
                        continue_download: false,
                        on_update: None,
                        on_finish: None
                    }
                );

                download_tasks.push((url, cache_path, task, i));
            } else {
                paths.push((i, cache_path));
            }
        }

        for (url, path, task, i) in download_tasks {
            match task.wait().await {
                Ok(_) => paths.push((i, path)),
                Err(err) => {
                    tracing::error!(?url, ?err, "failed to download games registries");
                    let _ = tasks::fs::remove_file(path).await;
                }
            }
        }

        paths.sort_by_key(|(i, _)| *i);

        let mut games_manifests = Vec::with_capacity(paths.len());

        for (_, path) in paths {
            let registry = tasks::fs::read(path).await?;
            let registry = serde_json::from_slice::<Json>(&registry)
                .context("failed to decode json file with games registry")?;
            let registry = GamesRegistryManifest::from_json(&registry)
                .context("failed to deserialize games registry")?;

            for game in registry.games {
                match games_manifests.iter_mut().find(|(url, _): &&mut (String, bool)| url == &game.url) {
                    Some((_, featured)) => *featured |= game.featured,
                    None => games_manifests.push((game.url, game.featured))
                }
            }
        }

        // Fetch game manifests.
        tracing::debug!(
            manifests = ?games_manifests,
            "fetching games manifests"
        );

        self.emit(AppEvent::LoadingStatus(Some(
            i18n!("fetching_games_manifests")
                .unwrap_or(String::from("Fetching games manifests"))
        )));

        let mut download_tasks = Vec::with_capacity(games_manifests.len());
        let mut paths = Vec::with_capacity(games_manifests.len());

        for (url, is_featured) in games_manifests {
            let cache_path = cache::get_path(&url);

            cache_hits.insert(cache_path.clone());

            if cache::is_expired(
                &cache_path,
                config.cache_game_manifests_duration
            ).await? {
                let task = downloader.download_with_options(
                    &url,
                    &cache_path,
                    DownloadOptions {
                        continue_download: false,
                        on_update: None,
                        on_finish: None
                    }
                );

                download_tasks.push((url, is_featured, cache_path, task));
            } else {
                paths.push((url, cache_path, is_featured));
            }
        }

        for (url, is_featured, path, task) in download_tasks {
            match task.wait().await {
                Ok(_) => paths.push((url, path, is_featured)),
                Err(err) => {
                    tracing::error!(?url, ?err, "failed to download game manifest");
                    let _ = tasks::fs::remove_file(path).await;
                }
            }
        }

        // Clear cache.
        tracing::debug!("clear cache");

        self.emit(AppEvent::LoadingStatus(Some(
            i18n!("clearing_cache")
                .unwrap_or(String::from("Clearing cache"))
        )));

        let mut entries = tasks::fs::read_dir(consts::CACHE_DIR.as_path()).await?;

        while let Some(entry) = entries.next_entry().await? {
            let path = entry.path();

            if cache_hits.contains(&path) {
                continue;
            }

            let metadata = entry.metadata().await?;

            if let Ok(timestamp) = metadata.modified()
                .or_else(|_| metadata.created())
                && timestamp.elapsed()
                    .map(|elapsed| elapsed > config.cache_collect_garbage_after)
                    .unwrap_or(true)
            {
                tracing::trace!(?path, "remove expired cache entry");

                if metadata.is_dir() {
                    tasks::fs::remove_dir_all(path).await?;
                } else {
                    tasks::fs::remove_file(path).await?;
                }
            }
        }

        // Load added game packages locks.
        tracing::debug!("loading added game packages locks");

        self.emit(AppEvent::LoadingStatus(Some(
            i18n!("loading_added_games")
                .unwrap_or(String::from("Loading added games"))
        )));

        let mut resources = HashSet::new();

        for entry in config.games_path.read_dir()? {
            let entry = entry?;

            tracing::trace!(
                path = ?entry.path(),
                "loading added game package lock"
            );

            let lock = tasks::fs::read(entry.path()).await?;

            let value = serde_json::from_slice::<Json>(&lock)
                .context("failed to decode json file with game package lock")?;

            let mut lock = GameLock::from_json(
                &value,
                &config.packages_persistent_path
            ).context("failed to deserialize game package lock")?;

            let title = match &lang {
                Ok(lang) => lock.manifest.game.title.translate(lang),
                Err(_) => lock.manifest.game.title.default_translation()
            };

            self.emit(AppEvent::LoadingStatus(Some(
                i18n!("loading_game_package", { title => title })
                    .unwrap_or_else(|| format!("Loading {title} game package"))
            )));

            let name = lock.name();
            let expected_path = config.games_path.join(&name);

            if expected_path != entry.path() {
                tracing::warn!(
                    actual_path = ?entry.path(),
                    ?expected_path,
                    "added game is stored under invalid file name; renaming it"
                );

                tasks::fs::rename(
                    entry.path(),
                    &expected_path
                ).await?;
            }

            let mut outdated = false;

            if cache::is_expired(
                &entry.path(),
                config.cache_game_packages_duration
            ).await? {
                tracing::trace!(
                    path = ?entry.path(),
                    ?name,
                    ?title,
                    "updating added game package lock, cache is expired"
                );

                self.emit(AppEvent::LoadingStatus(Some(
                    i18n!("updating_game_package", { title => title })
                        .unwrap_or_else(|| format!("Updating {title} game package"))
                )));

                let prev_scope = lock.scope.clone();
                let prev_sandbox = lock.sandbox.clone();

                let storage = Storage::open(&config.packages_resources_path)
                    .context("failed to open packages storage")?;

                match GameLock::download(&lock.url, &storage).await {
                    Ok(mut new_lock) => {
                        new_lock.scope = prev_scope;
                        new_lock.sandbox = prev_sandbox;

                        tasks::fs::write(
                            expected_path,
                            serde_json::to_vec_pretty(&new_lock.to_json())?
                        ).await?;

                        lock = new_lock;
                    }

                    Err(err) => {
                        tracing::error!(?err, ?name, ?title, "failed to update game package lock");

                        outdated = true;
                    }
                }
            }

            resources.extend(lock.lock.resources.keys().copied());

            // Game package loading runs Lua and must not run inside a tokio
            // worker thread, because the runtime API blocks on spawned tasks.
            let controller = self.clone();
            let load_name = name.clone();

            if let Err(panic) = std::thread::Builder::new()
                .name(String::from("agl-package-loader"))
                .spawn(move || controller.load_library_game(load_name, lock, outdated))
                .map(|handle| handle.join())
            {
                tracing::error!(?panic, ?name, "failed to spawn game package loader thread");
            }
        }

        // Collect garbage.
        tracing::debug!("collecting garbage");

        self.emit(AppEvent::LoadingStatus(Some(
            i18n!("collecting_garbage")
                .unwrap_or(String::from("Collecting garbage"))
        )));

        async fn gc_packages_dir(path: &Path, resources: &HashSet<Hash>) -> std::io::Result<()> {
            let mut entries = tasks::fs::read_dir(path).await?;

            while let Some(entry) = entries.next_entry().await? {
                let path = entry.path();

                let Some(hash) = Hash::from_base32(entry.file_name().to_string_lossy()) else {
                    tracing::trace!(?path, "remove resource with invalid hash format");

                    if path.is_dir() {
                        tasks::fs::remove_dir_all(path).await?;
                    } else {
                        tasks::fs::remove_file(path).await?;
                    }

                    continue;
                };

                if !resources.contains(&hash) {
                    tracing::trace!(?path, "remove unused resource");

                    if path.is_dir() {
                        tasks::fs::remove_dir_all(path).await?;
                    } else {
                        tasks::fs::remove_file(path).await?;
                    }
                }
            }

            Ok(())
        }

        if config.packages_resources_collect_garbage {
            gc_packages_dir(&config.packages_resources_path, &resources).await?;
        }

        if config.packages_modules_collect_garbage {
            gc_packages_dir(&config.packages_modules_path, &resources).await?;
        }

        if config.packages_temporary_collect_garbage
            && config.packages_temporary_path.is_dir()
        {
            tasks::fs::remove_dir_all(&config.packages_temporary_path).await?;
            tasks::fs::create_dir_all(&config.packages_temporary_path).await?;
        }

        // Add store page games.
        tracing::debug!(?paths, "adding store page games");

        self.emit(AppEvent::LoadingStatus(Some(
            i18n!("adding_store_page_games")
                .unwrap_or(String::from("Adding store page games"))
        )));

        let mut store_games = Vec::with_capacity(paths.len());

        for (url, path, is_featured) in paths {
            let manifest = tasks::fs::read(path).await?;

            let manifest = serde_json::from_slice::<Json>(&manifest)
                .context("failed to decode json file with game manifest")?;

            let manifest = GameManifest::from_json(&manifest)
                .context("failed to deserialize game manifest")?;

            let name = games::get_name(
                manifest.game.name.as_deref(),
                url.as_str()
            );

            if !store_games.iter().any(|(game_name, _, _, _): &(String, String, bool, GameManifest)| game_name == &name) {
                store_games.push((name, url, is_featured, manifest));
            } else {
                tracing::warn!(
                    ?url,
                    ?name,
                    title = manifest.game.title.default_translation(),
                    "a game with the same name has already been added to the store page"
                );
            }
        }

        #[allow(clippy::unnecessary_sort_by)]
        store_games.sort_by(|a, b| b.2.cmp(&a.2));

        for (name, manifest_url, _, manifest) in store_games {
            self.add_store_game_entry(name, manifest_url, manifest);
        }

        tracing::info!("loading finished");

        self.emit(AppEvent::LoadingStatus(None));

        Ok(())
    }

    fn add_store_game_entry(&self, name: String, manifest_url: String, manifest: GameManifest) {
        let status = if config::startup().games_path.join(&name).is_file() {
            StoreGameStatus::Added
        } else {
            StoreGameStatus::NotAdded
        };

        let view = self.make_store_game_view(
            &name,
            &manifest_url,
            &manifest,
            status
        );

        if let Ok(mut state) = self.state.lock() {
            if state.store_games.contains_key(&name) {
                return;
            }

            state.store_order.push(name.clone());
            state.store_games.insert(name, StoreGameEntry {
                manifest_url,
                manifest,
                status
            });
        }

        self.emit(AppEvent::StoreGameAdded(Box::new(view)));
    }

    fn make_store_game_view(
        &self,
        name: &str,
        manifest_url: &str,
        manifest: &GameManifest,
        status: StoreGameStatus
    ) -> StoreGame {
        let game = &manifest.game;

        let mut tags = game.tags.iter()
            .cloned()
            .collect::<Vec<_>>();

        tags.sort_by(|a, b| {
            match (a, b) {
                (GameTag::Other(_), GameTag::Other(_)) => Ordering::Equal,
                (GameTag::Other(_), _) => Ordering::Greater,
                (_, GameTag::Other(_)) => Ordering::Less,
                (_, _) => a.cmp(b)
            }
        });

        StoreGame {
            name: name.to_string(),
            manifest_url: manifest_url.to_string(),
            manifest: manifest.clone(),

            title: l10n::tr(&game.title),
            description: l10n::tr(&game.description),
            developer: l10n::tr(&game.developer),
            publisher: l10n::tr(&game.publisher),
            agreement: game.agreement.as_ref().map(|value| l10n::tr(value)),

            tags: tags.iter().map(tag_view).collect(),

            maintainers: manifest.maintainers.iter()
                .map(|value| {
                    let value = l10n::tr(value);
                    parse_maintainer(&value)
                })
                .collect(),

            status
        }
    }

    // ---------------------------------------------------------------------
    // Library game loading
    // ---------------------------------------------------------------------

    fn load_library_game(self: &Arc<Self>, name: String, lock: GameLock, outdated: bool) {
        let config = config::startup();

        let title = l10n::tr(&lock.manifest.game.title);

        let paths = ModulePaths {
            temp_dir: config.packages_temporary_path.clone(),
            modules_dir: config.packages_modules_path.clone(),
            persistent_dir: config.packages_persistent_path.clone()
        };

        let mut game_scope = lock.scope.clone()
            .unwrap_or_default();

        game_scope.sandbox_read_paths.push(lock.sandbox.data_dir.clone());
        game_scope.sandbox_write_paths.push(lock.sandbox.data_dir.clone());

        let game_integration_outer;

        {
            let storage = match self.storage.lock() {
                Ok(storage) => storage,
                Err(err) => {
                    tracing::error!(?err, ?name, "failed to lock packages storage");
                    return;
                }
            };

            let runtime = match self.runtime.lock() {
                Ok(runtime) => runtime,
                Err(err) => {
                    tracing::error!(?err, ?name, "failed to lock packages runtime");
                    return;
                }
            };

            let mut state = match self.state.lock() {
                Ok(state) => state,
                Err(err) => {
                    tracing::error!(?err, ?name, "failed to lock controller state");
                    return;
                }
            };

            for hash in lock.lock.resources.keys() {
                state.scopes_list.add_module_scope(*hash, game_scope.clone());
            }

            let result = runtime.load_packages(
                &lock.lock,
                &storage,
                &paths,
                &state.scopes_list
            );

            if let Err(err) = result {
                drop(state);
                drop(runtime);
                drop(storage);

                tracing::error!(
                    ?err,
                    url = lock.url,
                    ?name,
                    "failed to load game package"
                );

                self.emit_error(
                    i18n!("failed_load_game_package", { title => title })
                        .unwrap_or_else(|| format!("Failed to load {title} game package")),
                    err.to_string()
                );

                return;
            }

            fn find_module_key(lock: &GameLock) -> Option<String> {
                for hash in &lock.lock.root {
                    #[allow(clippy::collapsible_if)]
                    if let Some(package) = lock.lock.packages.get(hash) {
                        if let Some(output) = package.outputs.get(&lock.manifest.package.output) {
                            let module_key = format!("{}#module", output.hash.to_base32());
                            return Some(module_key);
                        }
                    }
                }

                None
            }

            let Some(module_key) = find_module_key(&lock) else {
                drop(state);
                drop(runtime);
                drop(storage);

                tracing::error!(
                    url = lock.url,
                    ?name,
                    "failed to find game integration module in package lock"
                );

                self.emit_error(
                    i18n!("failed_find_locked_game_integration_title")
                        .unwrap_or(String::from("Failed to find game integration module in package lock")),

                    i18n!("failed_find_locked_game_integration_description", { title => title })
                        .unwrap_or_else(|| format!("Attempted to find {title} game integration module, but it's missing in the package lock. Perhaps the lock file is broken"))
                );

                return;
            };

            let mut module_keys = lock.lock.resources.keys()
                .map(|hash| format!("{}#module", hash.to_base32()))
                .collect::<Vec<_>>();

            module_keys.push(module_key.clone());
            module_keys.sort();
            module_keys.dedup();

            let game_integration = runtime.get_value::<LuaTable>(module_key)
                .transpose()
                .map(|game_integration| {
                    game_integration.and_then(|game_integration| {
                        game_integration.raw_get::<LuaValue>("value")
                    })
                });

            let game_integration = match game_integration {
                Some(Ok(game_integration)) => game_integration,

                Some(Err(err)) => {
                    drop(state);
                    drop(runtime);
                    drop(storage);

                    tracing::error!(?err, url = lock.url, ?name, "failed to read game integration from the runtime");

                    self.emit_error(
                        i18n!("failed_read_runtime_game_integration", { title => title })
                            .unwrap_or_else(|| format!("Failed to read {title} game integration from the runtime")),
                        err.to_string()
                    );

                    return;
                }

                None => {
                    drop(state);
                    drop(runtime);
                    drop(storage);

                    tracing::error!(url = lock.url, ?name, "game integration module is missing in the runtime");

                    self.emit_error(
                        i18n!("game_integration_module_missing_title")
                            .unwrap_or(String::from("Game integration module is missing in the runtime")),

                        i18n!("game_integration_module_missing_description", { title => title })
                            .unwrap_or_else(|| format!("Attempted to load {title} game integration, but integration module is missing in the packages runtime"))
                    );

                    return;
                }
            };

            let game_integration = GameIntegration::load(
                runtime.lua().clone(),
                &game_integration
            );

            let game_integration = match game_integration {
                Ok(game_integration) => Arc::new(game_integration),

                Err(err) => {
                    drop(state);
                    drop(runtime);
                    drop(storage);

                    tracing::error!(?err, url = lock.url, ?name, "failed to build game integration");

                    self.emit_error(
                        i18n!("failed_build_game_integration", { title => title })
                            .unwrap_or_else(|| format!("Failed to build {title} game integration")),
                        err.to_string()
                    );

                    return;
                }
            };

            let sandbox = lock.sandbox.clone();

            if let Err(err) = game_integration.set_sandbox_info(&sandbox.into()) {
                tracing::error!(?err, url = lock.url, ?name, "failed to set game sandbox info");

                self.emit_error(
                    i18n!("failed_set_game_sandbox_info", { title => title })
                        .unwrap_or_else(|| format!("Failed to set {title} game sandbox info")),
                    err.to_string()
                );
            }

            state.game_modules.insert(name.clone(), module_keys);

            game_integration_outer = game_integration;
        }

        // Query editions from the integration.
        let editions = match game_integration_outer.get_editions(&consts::CURRENT_PLATFORM) {
            Ok(Some(editions)) if editions.is_empty() => None,
            Ok(Some(editions)) => Some(editions),
            Ok(None) => None,

            Err(err) => {
                tracing::error!(?err, url = lock.url, ?name, "failed to request game integration editions");

                self.emit_error(
                    i18n!("failed_build_game_integration", { title => title })
                        .unwrap_or_else(|| format!("Failed to build {title} game integration")),
                    err.to_string()
                );

                None
            }
        };

        let game = LoadedGame {
            name: name.clone(),
            lock: lock.clone(),
            integration: game_integration_outer,
            outdated,

            selected_edition: None,
            editions,

            launch_info: None,
            pipeline: None,
            components_layout: None,
            tools: Vec::new(),
            settings_layout: None,

            details: LibraryDetails {
                selected_edition: None,
                ..Default::default()
            }
        };

        {
            let mut state = match self.state.lock() {
                Ok(state) => state,
                Err(err) => {
                    tracing::error!(?err, ?name, "failed to lock controller state");
                    return;
                }
            };

            if state.library_games.contains_key(&name) {
                tracing::warn!(?name, "attempted to load a game package for a game that is already registered");
                return;
            }

            state.library_order.push(name.clone());
            state.library_games.insert(name.clone(), game);

            if let Some(store_game) = state.store_games.get_mut(&name) {
                store_game.status = StoreGameStatus::Added;
            }
        }

        self.refresh_game_details(&name, RefreshFlags::ALL);

        if let Ok(state) = self.state.lock()
            && let Some(game) = state.library_games.get(&name)
        {
            let view = self.build_library_game_view(game);

            drop(state);

            tracing::debug!(?name, title = view.title, "loaded game package");

            self.emit(AppEvent::LibraryGameAdded(Box::new(view)));
        }

        self.emit(AppEvent::StoreGameStatus {
            name,
            status: StoreGameStatus::Added
        });
    }

    fn build_library_game_view(&self, game: &LoadedGame) -> LibraryGame {
        let manifest = &game.lock.manifest.game;

        LibraryGame {
            name: game.name.clone(),
            url: game.lock.url.clone(),
            manifest: game.lock.manifest.clone(),

            title: l10n::tr(&manifest.title),
            developer: l10n::tr(&manifest.developer),
            publisher: l10n::tr(&manifest.publisher),

            outdated: game.outdated,

            editions: game.editions.as_ref()
                .map(|editions| {
                    editions.iter()
                        .map(|edition| EditionView {
                            name: edition.name.clone(),
                            title: l10n::tr(&edition.title)
                        })
                        .collect()
                })
                .unwrap_or_default(),

            details: game.details.clone(),
            sandbox: game.lock.sandbox.clone()
        }
    }

    /// Reload requested runtime information for a loaded game.
    pub fn refresh_game_details(&self, name: &str, flags: RefreshFlags) {
        let mut errors: Vec<(String, String)> = Vec::new();

        let view = {
            let mut state = match self.state.lock() {
                Ok(state) => state,
                Err(err) => {
                    tracing::error!(?err, "failed to lock controller state");
                    return;
                }
            };

            let Some(game) = state.library_games.get_mut(name) else {
                return;
            };

            let variant = GameVariant {
                platform: *consts::CURRENT_PLATFORM,
                edition: game.selected_edition.clone()
            };

            if flags.launch_info {
                match game.integration.get_launch_info(&variant) {
                    Ok(launch_info) => game.launch_info = launch_info,

                    Err(err) => {
                        game.launch_info = None;

                        errors.push((
                            i18n!("failed_request_game_launch_info")
                                .unwrap_or(String::from("Failed to request game launch info")),
                            err.to_string()
                        ));
                    }
                }
            }

            if flags.actions_pipeline {
                match game.integration.get_actions_pipeline(&variant) {
                    Ok(pipeline) => game.pipeline = pipeline.map(Arc::from),

                    Err(err) => {
                        game.pipeline = None;

                        errors.push((
                            i18n!("failed_request_game_actions_pipeline")
                                .unwrap_or(String::from("Failed to request game actions pipeline")),
                            err.to_string()
                        ));
                    }
                }
            }

            if flags.components_layout {
                match game.integration.get_components_layout(&variant) {
                    Ok(layout) => game.components_layout = layout,

                    Err(err) => {
                        game.components_layout = None;

                        errors.push((
                            i18n!("failed_request_game_components_layout")
                                .unwrap_or(String::from("Failed to request game components layout")),
                            err.to_string()
                        ));
                    }
                }
            }

            if flags.tools_layout {
                match game.integration.get_tools_buttons(&variant) {
                    Ok(Some(buttons)) => game.tools = buttons.into_vec(),

                    Ok(None) => game.tools = Vec::new(),

                    Err(err) => {
                        game.tools = Vec::new();

                        errors.push((
                            i18n!("failed_request_game_tools_buttons")
                                .unwrap_or(String::from("Failed to request game tools buttons")),
                            err.to_string()
                        ));
                    }
                }
            }

            if flags.settings_layout {
                match game.integration.get_settings_layout(&variant) {
                    Ok(layout) => game.settings_layout = layout,

                    Err(err) => {
                        game.settings_layout = None;

                        errors.push((
                            i18n!("failed_request_game_settings_layout")
                                .unwrap_or(String::from("Failed to request game settings layout")),
                            err.to_string()
                        ));
                    }
                }
            }

            game.details = LibraryDetails {
                launch_status: game.launch_info.as_ref().map(|info| info.status),
                launch_hint: game.launch_info.as_ref()
                    .and_then(|info| info.hint.as_ref())
                    .map(|hint| l10n::tr(hint)),

                pipeline_title: game.pipeline.as_ref()
                    .map(|pipeline| l10n::tr(pipeline.title())),
                pipeline_description: game.pipeline.as_ref()
                    .and_then(|pipeline| pipeline.description())
                    .map(|description| l10n::tr(description)),

                has_components: game.components_layout.is_some(),
                has_settings: game.settings_layout.is_some(),

                tools: game.tools.iter()
                    .map(|button| ToolView {
                        title: l10n::tr(button.title()),
                        description: button.description().map(|value| l10n::tr(value))
                    })
                    .collect(),

                selected_edition: game.selected_edition.clone()
            };

            self.build_library_game_view(game)
        };

        for (title, body) in errors {
            self.emit_error(title, body);
        }

        self.emit(AppEvent::LibraryGameUpdated(Box::new(view)));
    }

    // ---------------------------------------------------------------------
    // Store page intents
    // ---------------------------------------------------------------------

    /// Add a store game to the library (download its package).
    pub fn add_store_game(self: &Arc<Self>, name: &str) {
        let (manifest_url, status) = {
            let mut state = match self.state.lock() {
                Ok(state) => state,
                Err(_) => return
            };

            let Some(store_game) = state.store_games.get_mut(name) else {
                return;
            };

            if store_game.status != StoreGameStatus::NotAdded {
                return;
            }

            store_game.status = StoreGameStatus::Adding;

            (store_game.manifest_url.clone(), StoreGameStatus::Adding)
        };

        let name = name.to_string();

        self.emit(AppEvent::StoreGameStatus {
            name: name.clone(),
            status
        });

        let controller = self.clone();

        tasks::spawn(async move {
            tracing::info!(?manifest_url, "adding game to library");

            let result: anyhow::Result<GameLock> = async {
                let config = config::get().await;

                let storage = Storage::open(&config.packages_resources_path)
                    .context("failed to open packages storage")?;

                let lock = GameLock::download(&manifest_url, &storage).await?;

                let path = config.games_path.join(&name);

                tasks::fs::write(
                    &path,
                    serde_json::to_vec_pretty(&lock.to_json())?
                ).await.with_context(|| {
                    format!("failed to save game package lock to {}", path.display())
                })?;

                Ok(lock)
            }.await;

            match result {
                Ok(lock) => {
                    controller.emit(AppEvent::StoreGameStatus {
                        name: name.clone(),
                        status: StoreGameStatus::Added
                    });

                    // Run Lua package loading outside of the tokio runtime.
                    let load_controller = controller.clone();

                    if let Err(err) = std::thread::Builder::new()
                        .name(String::from("agl-package-loader"))
                        .spawn(move || load_controller.load_library_game(name, lock, false))
                    {
                        tracing::error!(?err, "failed to spawn game package loader thread");
                    }
                }

                Err(err) => {
                    tracing::error!(?err, ?manifest_url, "failed to download game package");

                    if let Ok(mut state) = controller.state.lock()
                        && let Some(store_game) = state.store_games.get_mut(&name)
                    {
                        store_game.status = StoreGameStatus::NotAdded;
                    }

                    controller.emit(AppEvent::StoreGameStatus {
                        name,
                        status: StoreGameStatus::NotAdded
                    });

                    controller.emit_error(
                        i18n!("failed_download_game_package")
                            .unwrap_or(String::from("Failed to download game package")),
                        format!("{err:#}")
                    );
                }
            }
        });
    }

    // ---------------------------------------------------------------------
    // Library page intents
    // ---------------------------------------------------------------------

    /// Select a game in the library and optionally an edition.
    pub fn select_library_game(&self, name: &str, edition: Option<String>) {
        {
            let mut state = match self.state.lock() {
                Ok(state) => state,
                Err(_) => return
            };

            let Some(game) = state.library_games.get_mut(name) else {
                return;
            };

            if let Some(edition) = edition
                && game.editions.as_ref()
                    .is_some_and(|editions| editions.iter().any(|value| value.name == edition))
            {
                game.selected_edition = Some(edition);
            }

            // Editions behave like a radio group: always keep one valid
            // edition selected when the game provides editions.
            if let Some(editions) = game.editions.as_ref()
                && !game.selected_edition.as_ref()
                    .is_some_and(|selected| editions.iter().any(|value| &value.name == selected))
            {
                game.selected_edition = editions.first()
                    .map(|edition| edition.name.clone());
            }
        }

        self.refresh_game_details(name, RefreshFlags::ALL);
    }

    /// Call a game tool button.
    pub fn call_tool_button(&self, game_name: &str, index: usize) {
        let result = {
            let state = match self.state.lock() {
                Ok(state) => state,
                Err(_) => return
            };

            state.library_games.get(game_name)
                .and_then(|game| game.tools.get(index))
                .map(|button| button.call())
        };

        if let Some(Err(err)) = result {
            tracing::error!(?err, "failed to call game tool button");

            self.emit_error(
                i18n!("failed_call_game_tool_button")
                    .unwrap_or(String::from("Failed to call game tool button")),
                err.to_string()
            );
        }

        self.refresh_game_details(game_name, RefreshFlags::ALL);
    }

    /// Delete game package from library and disk.
    pub fn delete_game(self: &Arc<Self>, name: &str) {
        let removed = {
            let mut state = match self.state.lock() {
                Ok(state) => state,
                Err(_) => return
            };

            state.game_modules.remove(name);
            state.library_order.retain(|value| value != name);
            state.library_games.remove(name).is_some()
        };

        if !removed {
            return;
        }

        let config = config::startup();
        let path = config.games_path.join(name);

        let name = name.to_string();
        let event_name = name.clone();

        let controller = self.clone();

        tasks::spawn(async move {
            if path.exists()
                && let Err(err) = tasks::fs::remove_file(&path).await
            {
                tracing::error!(?err, ?name, "failed to delete game package");

                controller.emit_error(
                    i18n!("failed_delete_game_package", { title => name.clone() })
                        .unwrap_or_else(|| format!("Failed to delete {name} game package")),
                    err.to_string()
                );
            }

            let _ = controller;

            tracing::info!(?name, "deleted game package");
        });

        self.emit(AppEvent::LibraryGameRemoved {
            name: event_name
        });
    }

    /// Launch a library game.
    pub fn launch_game(self: &Arc<Self>, name: &str) {
        let (game_title, launch_info, sandbox) = {
            let state = match self.state.lock() {
                Ok(state) => state,
                Err(_) => return
            };

            let Some(game) = state.library_games.get(name) else {
                return;
            };

            let Some(launch_info) = game.launch_info.clone() else {
                return;
            };

            (
                l10n::tr(&game.lock.manifest.game.title),
                launch_info,
                game.lock.sandbox.clone()
            )
        };

        let mut command = Command::new(&launch_info.binary);

        if let Some(args) = &launch_info.args {
            command.args(args);
        }

        if let Some(env) = &launch_info.env {
            command.envs(env);
        }

        let config = config::startup();

        let mut mounts = vec![
            SandboxMountOption::Bind {
                host_path: config.packages_persistent_path.clone(),
                sandbox_path: config.packages_persistent_path.clone(),
                read_only: false
            },

            SandboxMountOption::Bind {
                host_path: config.packages_modules_path.clone(),
                sandbox_path: config.packages_modules_path.clone(),
                read_only: true
            },

            SandboxMountOption::Bind {
                host_path: config.packages_temporary_path.clone(),
                sandbox_path: config.packages_temporary_path.clone(),
                read_only: false
            },

            SandboxMountOption::Bind {
                host_path: sandbox.data_dir.clone(),
                sandbox_path: sandbox.data_dir.clone(),
                read_only: false
            }
        ];

        for path in &config.runtime_private_paths {
            let Ok(path) = path.canonicalize() else {
                continue;
            };

            if path.is_dir()
                && !path.starts_with("/tmp")
                && !path.starts_with("/dev")
                && !path.starts_with("/proc")
            {
                mounts.push(SandboxMountOption::Tmpfs {
                    sandbox_path: path
                });
            }
        }

        let sandbox_options = SandboxOptions {
            mounts,
            env: sandbox.env
        };

        let mut command = match agl_games::sandbox::wrap(&command, &sandbox_options) {
            Ok(command) => command,
            Err(_) => {
                tracing::warn!("failed to build sandboxed command; game will launch without sandboxing");
                command
            }
        };

        if let Some(parent_folder) = launch_info.binary.parent()
            && parent_folder.is_dir()
        {
            command.current_dir(parent_folder);
        }

        if launch_info.stdout.is_some() {
            command.stdout(Stdio::piped());
        } else {
            command.stdout(Stdio::inherit());
        }

        if launch_info.stderr.is_some() {
            command.stderr(Stdio::piped());
        } else {
            command.stderr(Stdio::inherit());
        }

        tracing::info!(?command, "launching game");

        match command.spawn() {
            Ok(mut child) => {
                if let Some(handler) = launch_info.stdout
                    && let Some(mut stdout) = child.stdout.take()
                {
                    tasks::spawn_blocking(move || {
                        let mut buf = [0; 1024];

                        while let Ok(n) = stdout.read(&mut buf) {
                            if n == 0 {
                                break;
                            }

                            let bytes = Bytes::new(
                                buf[..n].to_vec().into_boxed_slice()
                            );

                            let _ = handler.call::<()>(bytes);
                        }
                    });
                }

                if let Some(handler) = launch_info.stderr
                    && let Some(mut stderr) = child.stderr.take()
                {
                    tasks::spawn_blocking(move || {
                        let mut buf = [0; 1024];

                        while let Ok(n) = stderr.read(&mut buf) {
                            if n == 0 {
                                break;
                            }

                            let bytes = Bytes::new(
                                buf[..n].to_vec().into_boxed_slice()
                            );

                            let _ = handler.call::<()>(bytes);
                        }
                    });
                }

                let pid = child.id();
                let started = Instant::now();

                if let Ok(mut state) = self.state.lock() {
                    state.running = Some(RunningGame {
                        title: game_title.clone(),
                        child,
                        pid,
                        started
                    });
                }

                self.emit(AppEvent::RunningGameUpdated(Box::new(state::RunningState {
                    title: game_title,
                    pid,
                    running_seconds: 0,
                    alive: true
                })));

                let controller = self.clone();

                tasks::spawn(async move {
                    loop {
                        tasks::sleep(std::time::Duration::from_secs(1)).await;

                        let event = {
                            let mut state = match controller.state.lock() {
                                Ok(state) => state,
                                Err(_) => break
                            };

                            let Some(running) = state.running.as_mut() else {
                                break;
                            };

                            let exited = matches!(running.child.try_wait(), Ok(Some(_)));

                            let event = state::RunningState {
                                title: running.title.clone(),
                                pid: running.pid,
                                running_seconds: running.started.elapsed().as_secs(),
                                alive: !exited
                            };

                            if exited {
                                state.running = None;
                            }

                            event
                        };

                        let alive = event.alive;

                        controller.emit(AppEvent::RunningGameUpdated(Box::new(event)));

                        if !alive {
                            break;
                        }
                    }
                });
            }

            Err(err) => {
                tracing::error!(?err, "failed to launch game");

                self.emit_error(
                    i18n!("failed_launch_game")
                        .unwrap_or(String::from("Failed to launch game")),
                    err.to_string()
                );
            }
        }
    }

    /// Kill the running game process.
    pub fn kill_running_game(&self) {
        let event = {
            let mut state = match self.state.lock() {
                Ok(state) => state,
                Err(_) => return
            };

            let Some(mut running) = state.running.take() else {
                return;
            };

            if let Err(err) = running.child.kill() {
                tracing::error!(?err, "failed to kill running game process");
            }

            state::RunningState {
                title: running.title,
                pid: running.pid,
                running_seconds: running.started.elapsed().as_secs(),
                alive: false
            }
        };

        self.emit(AppEvent::RunningGameUpdated(Box::new(event)));
    }

    // ---------------------------------------------------------------------
    // Components panel
    // ---------------------------------------------------------------------

    pub fn open_components(&self, game_name: &str) {
        let panel = {
            let state = match self.state.lock() {
                Ok(state) => state,
                Err(_) => return
            };

            let Some(game) = state.library_games.get(game_name) else {
                return;
            };

            let Some(layout) = game.components_layout.clone() else {
                return;
            };

            let variant = GameVariant {
                platform: *consts::CURRENT_PLATFORM,
                edition: game.selected_edition.clone()
            };

            let game_title = l10n::tr(&game.lock.manifest.game.title);

            build_components_panel(game, &game_title, &variant, &layout)
        };

        let Some(panel) = panel else {
            self.emit_error(
                i18n!("failed_render_game_components")
                    .unwrap_or(String::from("Failed to render game components")),
                String::new()
            );

            return;
        };

        if let Ok(mut state) = self.state.lock() {
            state.components = Some(ComponentsWorking {
                data: panel.clone()
            });
        }

        self.emit(AppEvent::ComponentsPanel(Some(Box::new(panel))));
    }

    pub fn close_components(&self) {
        if let Ok(mut state) = self.state.lock() {
            state.components = None;
        }

        self.emit(AppEvent::ComponentsPanel(None));
    }

    pub fn set_component_enabled(&self, game_name: &str, component: &str, enabled: bool) {
        let panel = {
            let mut state = match self.state.lock() {
                Ok(state) => state,
                Err(_) => return
            };

            let Some(components) = state.components.as_mut() else {
                return;
            };

            if components.data.game_name != game_name {
                return;
            }

            let mut changed = false;

            for group in &mut components.data.groups {
                for entry in &mut group.entries {
                    if entry.name == component && !entry.locked {
                        entry.enabled = enabled;
                        changed = true;
                    }
                }
            }

            changed.then(|| components.data.clone())
        };

        if let Some(panel) = panel {
            self.emit(AppEvent::ComponentsPanel(Some(Box::new(panel))));
        }
    }

    /// Apply component changes (or uninstall everything).
    pub fn apply_components(self: &Arc<Self>, game_name: &str, uninstall_all: bool) {
        let (integration, variant, layout, actions, game_title) = {
            let mut state = match self.state.lock() {
                Ok(state) => state,
                Err(_) => return
            };

            let Some(game) = state.library_games.get(game_name) else {
                return;
            };

            let integration = game.integration.clone();

            let variant = GameVariant {
                platform: *consts::CURRENT_PLATFORM,
                edition: game.selected_edition.clone()
            };

            let game_title = l10n::tr(&game.lock.manifest.game.title);
            let layout = game.components_layout.clone().unwrap_or_default();

            let Some(components) = state.components.as_ref() else {
                return;
            };

            let mut actions: Vec<(String, String, bool)> = Vec::new();

            if uninstall_all {
                for entry in components.data.all_entries() {
                    actions.push((entry.name.clone(), entry.title.clone(), false));
                }
            } else {
                for entry in components.data.all_entries() {
                    if entry.previously_enabled && !entry.enabled {
                        actions.push((entry.name.clone(), entry.title.clone(), false));
                    }
                }

                for entry in components.data.all_entries() {
                    if !entry.previously_enabled && entry.enabled {
                        actions.push((entry.name.clone(), entry.title.clone(), true));
                    }
                }
            }

            if !uninstall_all {
                state.components = None;
            }

            (integration, variant, layout, actions, game_title)
        };

        let _ = layout;

        let title = if uninstall_all {
            i18n!("game_components_uninstall_all_title")
                .unwrap_or(String::from("Uninstall game components"))
        } else {
            i18n!("game_components_apply_changes_title")
                .unwrap_or(String::from("Apply components changes"))
        };

        let rows = actions.iter()
            .map(|(name, component_title, is_install)| {
                let title = if *is_install {
                    i18n!("game_component_install_title", { component => component_title })
                        .unwrap_or_else(|| format!("Install {component_title}"))
                } else {
                    i18n!("game_component_uninstall_title", { component => component_title })
                        .unwrap_or_else(|| format!("Uninstall {component_title}"))
                };

                OperationRow {
                    name: name.clone(),
                    title,
                    description: None,
                    state: OperationRowState::None,
                    progress_text: None,
                    fraction: 0.0
                }
            })
            .collect();

        self.begin_operation(OperationState {
            title,
            description: None,
            game_name: game_name.to_string(),
            game_title: game_title.clone(),
            rows,
            graph: vec![0; GRAPH_POINTS],
            finished: false,
            stoppable: false,
            stopping: false,
            delete_game_package: uninstall_all
        });

        let controller = self.clone();
        let game_name = game_name.to_string();

        tasks::spawn_blocking(move || {
            for (name, _title, is_install) in actions {
                controller.operation_row_started(&name);

                let updater = {
                    let controller = controller.clone();
                    let name = name.clone();

                    move |progress: ProgressReport| {
                        let fraction = progress.fraction();

                        let text = progress.format().ok()
                            .flatten()
                            .map(|text| l10n::tr(&text))
                            .unwrap_or_else(|| format!("{:.2}%", fraction * 100.0));

                        controller.operation_row_progress(&name, fraction, Some(text));
                    }
                };

                let mut result = if is_install {
                    integration.install_component(&variant, &name, updater)
                } else {
                    integration.uninstall_component(&variant, &name, updater)
                };

                if result.is_ok() {
                    result = integration.set_component_enabled(&variant, &name, is_install);
                }

                if let Err(err) = result {
                    tracing::error!(?err, component = ?name, "failed to apply game component");

                    controller.emit_error(
                        i18n!("failed_apply_game_component")
                            .unwrap_or(String::from("Failed to apply game component")),
                        err.to_string()
                    );

                    break;
                }

                controller.operation_row_progress(&name, 1.0, None);
                controller.operation_row_finished(&name);
            }

            if uninstall_all {
                controller.delete_game(&game_name);
            } else {
                controller.refresh_game_details(&game_name, RefreshFlags::ALL);
            }

            controller.finish_operation();
        });
    }

    // ---------------------------------------------------------------------
    // Settings panel
    // ---------------------------------------------------------------------

    pub fn open_settings(&self, game_name: &str) {
        let panel = {
            let state = match self.state.lock() {
                Ok(state) => state,
                Err(_) => return
            };

            let Some(game) = state.library_games.get(game_name) else {
                return;
            };

            let Some(layout) = game.settings_layout.clone() else {
                return;
            };

            let game_title = l10n::tr(&game.lock.manifest.game.title);

            Some(SettingsPanelData {
                game_name: game.name.clone(),
                game_title,
                groups: layout.iter()
                    .map(|group| settings_group_view(group))
                    .collect()
            })
        };

        let Some(panel) = panel else {
            return;
        };

        if let Ok(mut state) = self.state.lock()
            && let Some(game) = state.library_games.get(game_name)
            && let Some(layout) = game.settings_layout.clone()
        {
            state.settings = Some(SettingsWorking {
                game_name: game_name.to_string(),
                game_title: panel.game_title.clone(),
                layout,
                data: panel.clone()
            });
        }

        self.emit(AppEvent::SettingsPanel(Some(Box::new(panel))));
    }

    pub fn close_settings(&self) {
        if let Ok(mut state) = self.state.lock() {
            state.settings = None;
        }

        self.emit(AppEvent::SettingsPanel(None));
    }

    /// Change a game setting property.
    pub fn set_setting(
        &self,
        game_name: &str,
        key: &str,
        value: SettingValue,
        reactivity: GameSettingsEntryReactivity
    ) {
        let integration = {
            let state = match self.state.lock() {
                Ok(state) => state,
                Err(_) => return
            };

            match state.library_games.get(game_name) {
                Some(game) => game.integration.clone(),
                None => return
            }
        };

        let result = match &value {
            SettingValue::Bool(value) => integration.set_property(key, *value),
            SettingValue::String(value) => integration.set_property(key, value.as_str()),
            SettingValue::Number(value) => integration.set_property(key, *value)
        };

        if let Err(err) = result {
            tracing::error!(?err, "failed to set game property value");

            self.emit_error(
                i18n!("failed_set_game_property")
                    .unwrap_or(String::from("Failed to set game property value")),
                err.to_string()
            );

            return;
        }

        // Update local settings panel data.
        let updated_panel = {
            let mut state = match self.state.lock() {
                Ok(state) => state,
                Err(_) => return
            };

            let reload_layout = reactivity == GameSettingsEntryReactivity::Release;

            let layout = if reload_layout {
                state.library_games.get(game_name).map(|game| {
                    let variant = GameVariant {
                        platform: *consts::CURRENT_PLATFORM,
                        edition: game.selected_edition.clone()
                    };

                    game.integration.get_settings_layout(&variant)
                })
            } else {
                None
            };

            let Some(settings) = state.settings.as_mut() else {
                return;
            };

            if settings.game_name != game_name {
                return;
            }

            match layout {
                Some(Ok(Some(new_layout))) => {
                    settings.layout = new_layout.clone();
                    settings.data.groups = new_layout.iter()
                        .map(settings_group_view)
                        .collect();
                }

                Some(Ok(None)) => {
                    state.settings = None;

                    drop(state);
                    self.emit(AppEvent::SettingsPanel(None));

                    return;
                }

                Some(Err(err)) => {
                    tracing::error!(?err, "failed to update game settings layout");

                    drop(state);

                    self.emit_error(
                        i18n!("failed_update_game_settings_layout")
                            .unwrap_or(String::from("Failed to update game settings layout")),
                        err.to_string()
                    );

                    return;
                }

                None => {
                    apply_setting_to_view(&mut settings.data, key, &value);
                }
            }

            Some(settings.data.clone())
        };

        if let Some(panel) = updated_panel {
            self.emit(AppEvent::SettingsPanel(Some(Box::new(panel))));
        }

        self.refresh_game_details(game_name, RefreshFlags::ALL);
    }

    // ---------------------------------------------------------------------
    // Sandbox panel
    // ---------------------------------------------------------------------

    pub fn open_sandbox(&self, game_name: &str) {
        let panel = {
            let state = match self.state.lock() {
                Ok(state) => state,
                Err(_) => return
            };

            let Some(game) = state.library_games.get(game_name) else {
                return;
            };

            let mut env = game.lock.sandbox.env.iter()
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect::<Vec<_>>();

            env.sort_by(|a, b| a.0.cmp(&b.0));

            SandboxPanelData {
                game_name: game.name.clone(),
                game_title: l10n::tr(&game.lock.manifest.game.title),
                description: i18n!("game_sandbox_description")
                    .unwrap_or(String::from("Configure sandbox settings for this game")),
                data_dir: game.lock.sandbox.data_dir.clone(),
                env
            }
        };

        if let Ok(mut state) = self.state.lock() {
            state.sandbox = Some(SandboxWorking {
                data: panel.clone()
            });
        }

        self.emit(AppEvent::SandboxPanel(Some(Box::new(panel))));
    }

    pub fn close_sandbox(&self) {
        if let Ok(mut state) = self.state.lock() {
            state.sandbox = None;
        }

        self.emit(AppEvent::SandboxPanel(None));
    }

    pub fn set_sandbox_data_dir(&self, path: PathBuf) {
        let panel = {
            let mut state = match self.state.lock() {
                Ok(state) => state,
                Err(_) => return
            };

            let Some(sandbox) = state.sandbox.as_mut() else {
                return;
            };

            sandbox.data.data_dir = path;

            sandbox.data.clone()
        };

        self.emit(AppEvent::SandboxPanel(Some(Box::new(panel))));
    }

    pub fn add_sandbox_env(&self, key: String, value: String) {
        if key.is_empty() || value.is_empty() {
            return;
        }

        let panel = {
            let mut state = match self.state.lock() {
                Ok(state) => state,
                Err(_) => return
            };

            let Some(sandbox) = state.sandbox.as_mut() else {
                return;
            };

            sandbox.data.env.retain(|(name, _)| name != &key);
            sandbox.data.env.push((key, value));
            sandbox.data.env.sort_by(|a, b| a.0.cmp(&b.0));

            sandbox.data.clone()
        };

        self.emit(AppEvent::SandboxPanel(Some(Box::new(panel))));
    }

    pub fn remove_sandbox_env(&self, key: &str) {
        let panel = {
            let mut state = match self.state.lock() {
                Ok(state) => state,
                Err(_) => return
            };

            let Some(sandbox) = state.sandbox.as_mut() else {
                return;
            };

            sandbox.data.env.retain(|(name, _)| name != key);

            sandbox.data.clone()
        };

        self.emit(AppEvent::SandboxPanel(Some(Box::new(panel))));
    }

    /// Save sandbox panel changes to the game lock file.
    pub fn save_sandbox(&self, game_name: &str) {
        let (data_dir, env) = {
            let state = match self.state.lock() {
                Ok(state) => state,
                Err(_) => return
            };

            let Some(sandbox) = state.sandbox.as_ref() else {
                return;
            };

            (sandbox.data.data_dir.clone(), sandbox.data.env.clone())
        };

        let result: anyhow::Result<()> = (|| -> anyhow::Result<()> {
            let mut lock = tasks::block_on(GameLock::load(game_name))?;

            let prev_data_dir = lock.sandbox.data_dir.clone();

            lock.sandbox = GameSandboxLock {
                data_dir: data_dir.clone(),
                env: env.into_iter().collect()
            };

            tasks::block_on(lock.save(game_name))?;

            if prev_data_dir != data_dir {
                let module_keys = self.state.lock().ok()
                    .and_then(|state| state.game_modules.get(game_name).cloned())
                    .unwrap_or_default();

                let runtime = self.runtime.lock().ok();

                if let Some(runtime) = runtime {
                    for module_key in module_keys {
                        runtime.update_module_scope(&module_key, |scope| {
                            scope.sandbox_read_paths.retain(|path| path != &prev_data_dir);
                            scope.sandbox_write_paths.retain(|path| path != &prev_data_dir);

                            scope.sandbox_read_paths.push(data_dir.clone());
                            scope.sandbox_write_paths.push(data_dir.clone());
                        });
                    }
                }
            }

            if let Ok(mut state) = self.state.lock()
                && let Some(game) = state.library_games.get_mut(game_name)
            {
                game.lock.sandbox = lock.sandbox.clone();

                if let Err(err) = game.integration.set_sandbox_info(&game.lock.sandbox.clone().into()) {
                    tracing::error!(?err, "failed to set game sandbox info");
                }
            }

            Ok(())
        })();

        if let Err(err) = result {
            tracing::error!(?err, ?game_name, "failed to save game sandbox settings");

            self.emit_error(
                i18n!("failed_save_game_sandbox")
                    .unwrap_or(String::from("Failed to save game sandbox settings")),
                err.to_string()
            );

            return;
        }

        if let Ok(state) = self.state.lock()
            && let Some(game) = state.library_games.get(game_name)
        {
            let sandbox = game.lock.sandbox.clone();

            drop(state);

            self.emit(AppEvent::SandboxUpdated {
                name: game_name.to_string(),
                sandbox
            });
        }

        self.refresh_game_details(game_name, RefreshFlags::ALL);
    }

    /// Move/copy game data directory in background.
    pub fn move_sandbox_files(
        self: &Arc<Self>,
        from: PathBuf,
        to: PathBuf,
        options: MoveOptions
    ) {
        let controller = self.clone();

        tasks::spawn_blocking(move || {
            let result = move_dir(&from, &to, options, |progress| {
                controller.emit(AppEvent::MoveProgress {
                    text: progress.current_file.to_string_lossy().to_string(),
                    fraction: progress.fraction()
                });
            });

            controller.emit(AppEvent::MoveFinished(
                match result {
                    Ok(_) => Ok(to),
                    Err(err) => Err(err.to_string())
                }
            ));
        });
    }

    // ---------------------------------------------------------------------
    // Operations (actions pipeline and components apply)
    // ---------------------------------------------------------------------

    fn begin_operation(&self, state: OperationState) {
        if let Ok(mut inner) = self.state.lock() {
            inner.operation = Some(OperationRuntime {
                state,
                graph: SpeedGraph::default()
            });

            let snapshot = inner.operation.as_ref().map(|op| op.state.clone());

            drop(inner);

            if let Some(snapshot) = snapshot {
                self.emit(AppEvent::OperationUpdated(Box::new(snapshot)));
            }
        }
    }

    fn update_operation_state(&self, update: impl FnOnce(&mut OperationRuntime)) {
        let snapshot = {
            let mut state = match self.state.lock() {
                Ok(state) => state,
                Err(_) => return
            };

            let Some(operation) = state.operation.as_mut() else {
                return;
            };

            update(operation);
            operation.state.clone()
        };

        self.emit(AppEvent::OperationUpdated(Box::new(snapshot)));
    }

    fn operation_row_started(&self, name: &str) {
        self.update_operation_state(|operation| {
            if let Some(row) = operation.state.rows.iter_mut().find(|row| row.name == name) {
                row.state = OperationRowState::Running;
            }
        });
    }

    fn operation_row_progress(&self, name: &str, fraction: f64, text: Option<String>) {
        self.update_operation_state(|operation| {
            let mut graph = None;

            if let Some(row) = operation.state.rows.iter_mut().find(|row| row.name == name) {
                row.state = OperationRowState::Running;
                row.fraction = fraction.clamp(0.0, 1.0);
                row.progress_text = text;
            }

            if operation.graph.report(fraction) {
                graph = Some(operation.graph.points());
            }

            if let Some(points) = graph {
                operation.state.graph = points;
            }
        });
    }

    fn operation_row_finished(&self, name: &str) {
        self.update_operation_state(|operation| {
            if let Some(row) = operation.state.rows.iter_mut().find(|row| row.name == name) {
                row.state = OperationRowState::Finished;
                row.fraction = 1.0;
                row.progress_text = None;
            }
        });
    }

    fn finish_operation(&self) {
        self.update_operation_state(|operation| {
            operation.state.finished = true;
            operation.state.stopping = false;
            operation.state.stoppable = false;
        });
    }

    pub fn close_operation(&self) {
        if let Ok(mut state) = self.state.lock() {
            state.operation = None;
            state.operation_cancel = None;
        }

        self.emit(AppEvent::OperationUpdated(Box::new(OperationState {
            title: String::new(),
            description: None,
            game_name: String::new(),
            game_title: String::new(),
            rows: Vec::new(),
            graph: vec![0; GRAPH_POINTS],
            finished: true,
            stoppable: false,
            stopping: false,
            delete_game_package: false
        })));
    }

    /// Start the selected game actions pipeline.
    pub fn start_actions_pipeline(self: &Arc<Self>, game_name: &str, game_title: &str) {
        let (pipeline, title, description, actions) = {
            let state = match self.state.lock() {
                Ok(state) => state,
                Err(_) => return
            };

            let Some(game) = state.library_games.get(game_name) else {
                return;
            };

            let Some(pipeline) = game.pipeline.clone() else {
                return;
            };

            let title = l10n::tr(pipeline.title());
            let description = pipeline.description().map(|value| l10n::tr(value));

            let actions = pipeline.actions().iter()
                .enumerate()
                .map(|(i, action)| {
                    let name = i.to_string();

                    let title = l10n::tr(action.title());
                    let description = action.description().map(|value| l10n::tr(value));

                    (name, title, description, action.clone())
                })
                .collect::<Vec<_>>();

            (pipeline, title, description, actions)
        };

        let rows = actions.iter()
            .map(|(name, row_title, row_description, _)| {
                OperationRow {
                    name: name.clone(),
                    title: row_title.clone(),
                    description: row_description.clone(),
                    state: OperationRowState::None,
                    progress_text: None,
                    fraction: 0.0
                }
            })
            .collect();

        let cancellation_flag = Arc::new(AtomicBool::new(false));

        pipeline.set_interrupt(cancellation_flag.clone());

        if let Ok(mut state) = self.state.lock() {
            state.operation_cancel = Some(cancellation_flag.clone());
        }

        self.begin_operation(OperationState {
            title,
            description,
            game_name: game_name.to_string(),
            game_title: game_title.to_string(),
            rows,
            graph: vec![0; GRAPH_POINTS],
            finished: false,
            stoppable: true,
            stopping: false,
            delete_game_package: false
        });

        let controller = self.clone();
        let game_name = game_name.to_string();

        tasks::spawn_blocking(move || {
            for (name, _, _, action) in actions {
                if cancellation_flag.load(AtomicOrdering::Relaxed) {
                    break;
                }

                controller.operation_row_started(&name);

                let progress = {
                    let controller = controller.clone();
                    let name = name.clone();

                    move |report: ProgressReport| {
                        let fraction = report.fraction();

                        let text = report.format().ok()
                            .flatten()
                            .map(|text| l10n::tr(&text))
                            .unwrap_or_else(|| format!("{:.2}%", fraction * 100.0));

                        controller.operation_row_progress(&name, fraction, Some(text));
                    }
                };

                let result = action.before(cancellation_flag.clone(), progress.clone());

                match result {
                    Ok(Some(true)) | Ok(None) => {
                        let result = action.perform(cancellation_flag.clone(), progress);

                        if let Err(err) = result {
                            if cancellation_flag.load(AtomicOrdering::Relaxed) {
                                tracing::info!("pipeline action was interrupted by user");
                                break;
                            }

                            tracing::error!(?err, "failed to perform pipeline action");

                            controller.emit_error(
                                i18n!("failed_perform_pipeline_action")
                                    .unwrap_or(String::from("Failed to perform pipeline action")),
                                err.to_string()
                            );

                            break;
                        }
                    }

                    Ok(Some(false)) => (),

                    Err(err) => {
                        if cancellation_flag.load(AtomicOrdering::Relaxed) {
                            tracing::info!("pipeline action was interrupted by user");
                            break;
                        }

                        tracing::error!(?err, "failed to perform pipeline action");

                        controller.emit_error(
                            i18n!("failed_perform_pipeline_action")
                                .unwrap_or(String::from("Failed to perform pipeline action")),
                            err.to_string()
                        );

                        break;
                    }
                }

                controller.operation_row_progress(&name, 1.0, None);
                controller.operation_row_finished(&name);
            }

            pipeline.remove_interrupt();

            controller.refresh_game_details(&game_name, RefreshFlags::ALL);
            controller.finish_operation();
        });
    }

    /// Request the running operation to stop.
    pub fn stop_operation(&self) {
        let flag = {
            let mut state = match self.state.lock() {
                Ok(state) => state,
                Err(_) => return
            };

            let flag = state.operation_cancel.clone();

            if let Some(flag) = &flag {
                flag.store(true, AtomicOrdering::Relaxed);
            }

            if let Some(operation) = state.operation.as_mut() {
                operation.state.stopping = true;
            }

            flag
        };

        if flag.is_some() {
            self.update_operation_state(|_| {});
        }
    }

    // ---------------------------------------------------------------------
    // Portal API callbacks
    // ---------------------------------------------------------------------

    pub fn call_toast_action(&self, id: u64) {
        #[cfg(feature = "portal-api")]
        {
            let options = self.pending_toasts.lock().ok()
                .and_then(|mut lock| lock.remove(&id));

            if let Some(ToastOptions::Activatable { callback, .. }) = options
                && let Err(err) = callback.call::<()>(())
            {
                tracing::error!(?err, "failed to execute toast action");

                self.emit_error(
                    i18n!("failed_execute_toast_action")
                        .unwrap_or(String::from("Failed to execute toast action")),
                    err.to_string()
                );
            }
        }

        #[cfg(not(feature = "portal-api"))]
        let _ = id;
    }

    pub fn respond_dialog(&self, id: u64, button_index: Option<usize>) {
        #[cfg(feature = "portal-api")]
        {
            let options = self.pending_dialogs.lock().ok()
                .and_then(|mut lock| lock.remove(&id));

            if let Some(options) = options
                && let Some(index) = button_index
                && let Some(button) = options.buttons.get(index)
                && let Err(err) = button.callback.call::<()>(())
            {
                tracing::error!(?err, "failed to execute dialog action");

                self.emit_error(
                    i18n!("failed_execute_dialog_action")
                        .unwrap_or(String::from("Failed to execute dialog action")),
                    err.to_string()
                );
            }
        }

        #[cfg(not(feature = "portal-api"))]
        let _ = (id, button_index);
    }

    pub fn next_id(&self) -> u64 {
        self.next_id.fetch_add(1, AtomicOrdering::Relaxed)
    }
}

fn parse_maintainer(value: &str) -> MaintainerView {
    let name = value.trim();

    if let Some(name) = name.strip_suffix('>') {
        let (name, link) = name.split_once('<')
            .unwrap_or((name, ""));

        MaintainerView {
            name: name.trim().to_string(),
            link: Some(link.trim().to_string())
        }
    } else {
        MaintainerView {
            name: name.to_string(),
            link: None
        }
    }
}

fn tag_view(tag: &GameTag) -> TagView {
    let (title_key, description_key, icon) = match tag {
        GameTag::FreeToPlay        => ("game_tag_free_to_play_title", "game_tag_free_to_play_description", Some("social-network-symbolic")),
        GameTag::Cooperative       => ("game_tag_cooperative_title", "game_tag_cooperative_description", Some("system-users-symbolic")),
        GameTag::SocialFeatures    => ("game_tag_social_features_title", "game_tag_social_features_description", Some("mail-unread-symbolic")),
        GameTag::ControllerSupport => ("game_tag_controller_support_title", "game_tag_controller_support_description", Some("input-gaming-symbolic")),
        GameTag::Gambling          => ("game_tag_gambling_title", "game_tag_gambling_description", Some("dice3-symbolic")),
        GameTag::InGamePurchases   => ("game_tag_in_game_purchases_title", "game_tag_in_game_purchases_description", Some("money-symbolic")),
        GameTag::GraphicViolence   => ("game_tag_graphic_violence_title", "game_tag_graphic_violence_description", Some("violence-symbolic")),
        GameTag::AdultContent      => ("game_tag_adult_content_title", "game_tag_adult_content_description", Some("nudity-symbolic")),
        GameTag::Other(tag)        => {
            return TagView {
                title: tag.replace(['-', '_'], " "),
                description: None,
                icon: None
            };
        }
    };

    TagView {
        title: i18n!(title_key).unwrap_or_else(|| title_key.to_string()),
        description: i18n!(description_key),
        icon
    }
}

fn build_components_panel(
    game: &LoadedGame,
    game_title: &str,
    variant: &GameVariant,
    layout: &[GameComponentsGroup]
) -> Option<ComponentsPanelData> {
    let mut groups = Vec::with_capacity(layout.len());

    for group in layout {
        let mut entries = Vec::with_capacity(group.entries().len());

        for entry in group.entries() {
            let enabled = match game.integration.get_component_enabled(variant, entry.name()) {
                Ok(value) => value.unwrap_or(true),

                Err(err) => {
                    tracing::error!(?err, component = entry.name(), "failed to read component state");
                    return None;
                }
            };

            entries.push(ComponentEntryView {
                name: entry.name().to_string(),
                title: l10n::tr(entry.title()),
                description: entry.description().map(|value| l10n::tr(value)),
                locked: entry.is_locked(),
                enabled,
                previously_enabled: enabled,
                values: entry.values().iter()
                    .map(|value| ComponentValueView {
                        title: l10n::tr(value.title()),
                        description: value.description().map(|value| l10n::tr(value)),
                        value: l10n::tr(value.value()),
                        status: *value.status()
                    })
                    .collect()
            });
        }

        groups.push(ComponentsGroupView {
            title: group.title().map(|value| l10n::tr(value)),
            description: group.description().map(|value| l10n::tr(value)),
            entries
        });
    }

    Some(ComponentsPanelData {
        game_name: game.name.clone(),
        game_title: game_title.to_string(),
        description: i18n!("game_components_description").unwrap_or_default(),
        groups
    })
}

fn settings_group_view(group: &GameSettingsGroup) -> SettingsGroupView {
    SettingsGroupView {
        title: group.title().map(|value| l10n::tr(value)),
        description: group.description().map(|value| l10n::tr(value)),
        entries: group.entries().iter().map(settings_entry_view).collect()
    }
}

fn settings_entry_view(entry: &GameSettingsEntry) -> SettingsEntryView {
    let kind = match entry.entry() {
        GameSettingsEntryFormat::Switch { value } => {
            SettingsEntryKind::Switch { value: *value }
        }

        GameSettingsEntryFormat::Text { value } => {
            SettingsEntryKind::Text {
                value: value.clone(),
                secret: false
            }
        }

        GameSettingsEntryFormat::SecretText { value } => {
            SettingsEntryKind::Text {
                value: value.clone(),
                secret: true
            }
        }

        GameSettingsEntryFormat::Number { min, max, step, value } => {
            let min = *min;
            let max = *max;
            let step = step.unwrap_or_else(|| {
                if max.unwrap_or(f64::MAX) < 1.0 {
                    max.unwrap_or(f64::MAX) / 10.0
                } else {
                    1.0
                }
            });

            SettingsEntryKind::Number {
                value: *value,
                min,
                max,
                step
            }
        }

        GameSettingsEntryFormat::Enum { values, selected } => {
            SettingsEntryKind::Enum {
                values: values.iter()
                    .map(|(key, title)| (key.clone(), l10n::tr(title)))
                    .collect(),
                selected: selected.clone()
            }
        }

        GameSettingsEntryFormat::Selector { values, selected } => {
            SettingsEntryKind::Selector {
                values: values.iter()
                    .map(|(key, title)| (key.clone(), l10n::tr(title)))
                    .collect(),
                selected: selected.clone()
            }
        }

        GameSettingsEntryFormat::Expandable { entries } => {
            SettingsEntryKind::Expandable {
                entries: entries.iter().map(settings_entry_view).collect()
            }
        }
    };

    SettingsEntryView {
        name: entry.name().cloned(),
        title: l10n::tr(entry.title()),
        description: entry.description().map(|value| l10n::tr(value)),
        reactivity: entry.reactivity().copied().unwrap_or_default(),
        kind
    }
}

fn apply_setting_to_view(data: &mut SettingsPanelData, key: &str, value: &SettingValue) {
    fn visit(entries: &mut [SettingsEntryView], key: &str, value: &SettingValue) {
        for entry in entries {
            if entry.name.as_deref() == Some(key) {
                match (&mut entry.kind, value) {
                    (SettingsEntryKind::Switch { value: current }, SettingValue::Bool(new)) => {
                        *current = *new;
                    }

                    (SettingsEntryKind::Text { value: current, .. }, SettingValue::String(new)) => {
                        *current = new.clone();
                    }

                    (SettingsEntryKind::Number { value: current, .. }, SettingValue::Number(new)) => {
                        *current = *new;
                    }

                    (SettingsEntryKind::Enum { selected, .. }, SettingValue::String(new)) => {
                        *selected = new.clone();
                    }

                    (SettingsEntryKind::Selector { selected, .. }, SettingValue::String(new)) => {
                        *selected = new.clone();
                    }

                    _ => ()
                }
            }

            if let SettingsEntryKind::Expandable { entries } = &mut entry.kind {
                visit(entries, key, value);
            }
        }
    }

    for group in &mut data.groups {
        visit(&mut group.entries, key, value);
    }
}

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

//! Plain data structures shared between the application logic and the UI.

use std::path::PathBuf;

use agl_games::manifest::GameManifest;
use agl_games::api::{
    GameLaunchStatus,
    GameSettingsEntryReactivity,
    GameComponentEntryValueStatus
};
use agl_locale::unic_langid::LanguageIdentifier;

use crate::games::GameSandboxLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Store,
    Library
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreGameStatus {
    NotAdded,
    Adding,
    Added
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagView {
    pub title: String,
    pub description: Option<String>,
    /// SVG icon name without the `.svg` suffix.
    pub icon: Option<&'static str>
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaintainerView {
    pub name: String,
    pub link: Option<String>
}

/// Static information about a game in the store page.
#[derive(Debug, Clone)]
pub struct StoreGame {
    pub name: String,
    pub manifest_url: String,
    pub manifest: GameManifest,

    pub title: String,
    pub description: String,
    pub developer: String,
    pub publisher: String,
    pub agreement: Option<String>,

    pub tags: Vec<TagView>,
    pub maintainers: Vec<MaintainerView>,

    pub status: StoreGameStatus
}

impl StoreGame {
    pub fn language(&self) -> &LanguageIdentifier {
        crate::app::l10n::language()
    }
}

/// Game edition with already translated title.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditionView {
    pub name: String,
    pub title: String
}

/// Tool button with already translated strings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolView {
    pub title: String,
    pub description: Option<String>
}

/// Runtime-dependent information about a library game.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LibraryDetails {
    pub launch_status: Option<GameLaunchStatus>,
    pub launch_hint: Option<String>,

    pub pipeline_title: Option<String>,
    pub pipeline_description: Option<String>,

    pub has_components: bool,
    pub has_settings: bool,

    pub tools: Vec<ToolView>,

    /// Current game variant edition name.
    pub selected_edition: Option<String>
}

/// Game installed into the library.
#[derive(Debug, Clone)]
pub struct LibraryGame {
    pub name: String,
    pub url: String,
    pub manifest: GameManifest,

    pub title: String,
    pub developer: String,
    pub publisher: String,

    pub outdated: bool,
    pub editions: Vec<EditionView>,
    pub details: LibraryDetails,
    pub sandbox: GameSandboxLock
}

impl LibraryGame {
    pub fn selected_edition_index(&self) -> Option<usize> {
        let edition = self.details.selected_edition.as_ref()?;

        self.editions.iter().position(|value| &value.name == edition)
    }

    /// Poster URL of the game.
    pub fn poster_url(&self) -> &str {
        &self.manifest.game.images.poster
    }

    /// Background URL of the game, with the April Fools replacement.
    pub fn background_url(&self) -> String {
        let date = time::OffsetDateTime::now_utc();

        if date.month() == time::Month::April && date.day() == 1 {
            String::from("__april_fools__")
        } else {
            self.manifest.game.images.background.clone()
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComponentValueView {
    pub title: String,
    pub description: Option<String>,
    pub value: String,
    pub status: GameComponentEntryValueStatus
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComponentEntryView {
    pub name: String,
    pub title: String,
    pub description: Option<String>,
    pub locked: bool,
    pub enabled: bool,
    pub previously_enabled: bool,
    pub values: Vec<ComponentValueView>
}

impl ComponentEntryView {
    pub fn is_changed(&self) -> bool {
        self.enabled != self.previously_enabled
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComponentsGroupView {
    pub title: Option<String>,
    pub description: Option<String>,
    pub entries: Vec<ComponentEntryView>
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComponentsPanelData {
    pub game_name: String,
    pub game_title: String,
    pub description: String,
    pub groups: Vec<ComponentsGroupView>
}

impl ComponentsPanelData {
    pub fn has_changes(&self) -> bool {
        self.groups.iter()
            .flat_map(|group| group.entries.iter())
            .any(ComponentEntryView::is_changed)
    }

    pub fn all_entries(&self) -> impl Iterator<Item = &ComponentEntryView> {
        self.groups.iter()
            .flat_map(|group| group.entries.iter())
    }

    pub fn find_entry(&self, name: &str) -> Option<&ComponentEntryView> {
        self.all_entries().find(|entry| entry.name == name)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum SettingsEntryKind {
    Switch {
        value: bool
    },

    Text {
        value: String,
        secret: bool
    },

    Number {
        value: f64,
        min: Option<f64>,
        max: Option<f64>,
        step: f64
    },

    Enum {
        values: Vec<(String, String)>,
        selected: String
    },

    Selector {
        values: Vec<(String, String)>,
        selected: String
    },

    Expandable {
        entries: Vec<SettingsEntryView>
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SettingsEntryView {
    pub name: Option<String>,
    pub title: String,
    pub description: Option<String>,
    pub reactivity: GameSettingsEntryReactivity,
    pub kind: SettingsEntryKind
}

#[derive(Debug, Clone, PartialEq)]
pub struct SettingsGroupView {
    pub title: Option<String>,
    pub description: Option<String>,
    pub entries: Vec<SettingsEntryView>
}

#[derive(Debug, Clone, PartialEq)]
pub struct SettingsPanelData {
    pub game_name: String,
    pub game_title: String,
    pub groups: Vec<SettingsGroupView>
}

impl SettingsPanelData {
    pub fn find_entry(&self, name: &str) -> Option<&SettingsEntryView> {
        fn find<'a>(entries: &'a [SettingsEntryView], name: &str) -> Option<&'a SettingsEntryView> {
            for entry in entries {
                if entry.name.as_deref() == Some(name) {
                    return Some(entry);
                }

                if let SettingsEntryKind::Expandable { entries } = &entry.kind
                    && let Some(found) = find(entries, name)
                {
                    return Some(found);
                }
            }

            None
        }

        self.groups.iter()
            .find_map(|group| find(&group.entries, name))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SandboxPanelData {
    pub game_name: String,
    pub game_title: String,
    pub description: String,
    pub data_dir: PathBuf,
    pub env: Vec<(String, String)>
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationRowState {
    None,
    Running,
    Finished
}

#[derive(Debug, Clone, PartialEq)]
pub struct OperationRow {
    pub name: String,
    pub title: String,
    pub description: Option<String>,
    pub state: OperationRowState,
    pub progress_text: Option<String>,
    pub fraction: f64
}

#[derive(Debug, Clone, PartialEq)]
pub struct OperationState {
    pub title: String,
    pub description: Option<String>,
    pub game_name: String,
    pub game_title: String,
    pub rows: Vec<OperationRow>,
    /// Points of the speed graph, oldest first.
    pub graph: Vec<u64>,
    pub finished: bool,
    pub stoppable: bool,
    pub stopping: bool,
    pub delete_game_package: bool
}

impl OperationState {
    pub fn row_fraction(&self) -> f64 {
        if self.rows.is_empty() {
            return 1.0;
        }

        self.rows.iter()
            .map(|row| {
                match row.state {
                    OperationRowState::Finished => 1.0,
                    OperationRowState::Running  => row.fraction.clamp(0.0, 1.0),
                    OperationRowState::None     => 0.0
                }
            })
            .sum::<f64>() / self.rows.len() as f64
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunningState {
    pub title: String,
    pub pid: u32,
    pub running_seconds: u64,
    pub alive: bool
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortalButtonStatus {
    Normal,
    Suggested,
    Dangerous
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortalDialogButton {
    pub label: String,
    pub status: PortalButtonStatus
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortalDialogState {
    pub id: u64,
    pub title: String,
    pub message: String,
    pub can_close: bool,
    pub buttons: Vec<PortalDialogButton>
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToastState {
    pub id: Option<u64>,
    pub message: String,
    pub action_label: Option<String>
}

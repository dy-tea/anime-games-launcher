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

//! Components, settings, sandbox panels and files move dialog.

use std::collections::HashMap;

use gpui::{
    CursorStyle, Div, Entity, SharedString, Stateful, div, prelude::*, px, rgb
};

use agl_games::api::GameComponentEntryValueStatus;
use agl_games::api::GameSettingsEntryReactivity;

use crate::app::state::{
    ComponentEntryView, ComponentsPanelData, SandboxPanelData, SettingsEntryKind,
    SettingsEntryView, SettingsPanelData
};
use crate::ui::actions::{UiAction, UiActionHandler};
use crate::ui::components::dialogs::{modal_card, modal_header};
use crate::ui::theme;
use crate::ui::widgets::button::{ButtonKind, button, icon_only, pill};
use crate::ui::widgets::text_input::TextInput;
use crate::utils::FileConflictPolicy;

fn switch(
    id: String,
    selected: bool,
    action: UiAction,
    on_action: UiActionHandler
) -> Stateful<Div> {
    let track_bg = if selected { theme::ACCENT } else { theme::SURFACE_HOVER };
    let knob_left = if selected { 18. } else { 2. };

    div()
        .id(SharedString::from(id))
        .relative()
        .flex()
        .flex_none()
        .w(px(38.))
        .h(px(22.))
        .rounded(px(999.))
        .bg(rgb(track_bg))
        .cursor(CursorStyle::PointingHand)
        .on_click(move |_, _, cx| on_action(action.clone(), cx))
        .child(
            div()
                .absolute()
                .left(px(knob_left))
                .top(px(3.))
                .w(px(16.))
                .h(px(16.))
                .rounded(px(999.))
                .bg(rgb(theme::TEXT))
        )
}

/// Row container matching the boxed preferences style of the launcher.
fn row() -> Div {
    div()
        .flex()
        .flex_col()
        .w_full()
        .min_w(px(0.))
        .gap(px(8.))
        .px(px(16.))
        .py(px(12.))
}

/// Preferences group: optional title and description followed by a boxed
/// list of rows separated by thin dividers.
fn preferences_group(
    title: Option<String>,
    description: Option<String>,
    rows: Vec<Div>
) -> Div {
    let mut group = div()
        .flex()
        .flex_col()
        .w_full()
        .min_w(px(0.))
        .gap(px(6.));

    if let Some(title) = title
        && !title.trim().is_empty()
    {
        group = group.child(
            div()
                .text_sm()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(rgb(theme::TEXT))
                .child(SharedString::from(title))
        );
    }

    if let Some(description) = description
        && !description.trim().is_empty()
    {
        group = group.child(
            div()
                .min_w(px(0.))
                .text_xs()
                .text_color(rgb(theme::TEXT_DIM))
                .line_height(px(18.))
                .child(SharedString::from(description))
        );
    }

    if !rows.is_empty() {
        let count = rows.len();

        let mut card = div()
            .flex()
            .flex_col()
            .w_full()
            .min_w(px(0.))
            .rounded(theme::RADIUS)
            .border_1()
            .border_color(rgb(theme::BORDER))
            .bg(rgb(theme::SURFACE_ALT))
            .overflow_hidden();

        for (index, mut child) in rows.into_iter().enumerate() {
            if index + 1 < count {
                child = child
                    .border_b_1()
                    .border_color(rgb(theme::BORDER));
            }

            card = card.child(child);
        }

        group = group.child(card);
    }

    group
}

fn panel_body(id: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.))
        .w_full()
        .min_w(px(0.))
        .gap(px(18.))
        .p(px(20.))
        .overflow_y_scroll()
}

fn panel_footer() -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_end()
        .w_full()
        .min_w(px(0.))
        .gap(px(8.))
        .px(px(20.))
        .py(px(14.))
        .border_t_1()
        .border_color(rgb(theme::BORDER))
}

/// Render the game components panel.
pub fn components_panel(
    data: ComponentsPanelData,
    on_action: UiActionHandler
) -> Div {
    let mut body = panel_body("components-scroll");

    if !data.description.trim().is_empty() {
        body = body.child(
            div()
                .min_w(px(0.))
                .text_xs()
                .text_color(rgb(theme::TEXT_DIM))
                .line_height(px(18.))
                .child(SharedString::from(data.description.clone()))
        );
    }

    for (group_index, group) in data.groups.iter().enumerate() {
        let rows = group.entries.iter()
            .enumerate()
            .map(|(entry_index, entry)| {
                component_entry(
                    entry,
                    format!("component-{group_index}-{entry_index}"),
                    on_action.clone()
                )
            })
            .collect();

        body = body.child(preferences_group(
            group.title.clone(),
            group.description.clone(),
            rows
        ));
    }

    let has_changes = data.has_changes();
    let mut footer = panel_footer();

    if has_changes {
        let apply_action = on_action.clone();

        footer = footer.child(
            button(
                "components-apply",
                crate::i18n!("game_components_apply_changes_button_title")
                    .unwrap_or(String::from("Apply changes")),
                ButtonKind::Primary
            )
            .on_click(move |_, _, cx| {
                apply_action(UiAction::ApplyComponents, cx);
            })
        );
    } else {
        let uninstall_action = on_action.clone();

        footer = footer.child(
            button(
                "components-uninstall-all",
                crate::i18n!("game_components_uninstall_all_button_title")
                    .unwrap_or(String::from("Uninstall all")),
                ButtonKind::Danger
            )
            .on_click(move |_, _, cx| {
                uninstall_action(UiAction::AskUninstallAll, cx);
            })
        );
    }

    modal_card(
        720.,
        modal_header(
            crate::i18n!("game_components_title")
                .unwrap_or(String::from("Game components")),
            Some(on_action)
        )
        .child(body)
        .child(footer)
    )
}

fn component_entry(
    entry: &ComponentEntryView,
    id_prefix: String,
    on_action: UiActionHandler
) -> Div {
    let mut info = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w(px(0.))
        .gap(px(2.))
        .child(
            div()
                .min_w(px(0.))
                .text_sm()
                .text_color(rgb(if entry.locked { theme::TEXT_DIM } else { theme::TEXT }))
                .child(SharedString::from(entry.title.clone()))
        );

    if let Some(description) = &entry.description {
        info = info.child(
            div()
                .min_w(px(0.))
                .text_xs()
                .text_color(rgb(theme::TEXT_DIM))
                .line_height(px(18.))
                .child(SharedString::from(description.clone()))
        );
    }

    for value in &entry.values {
        let color = match value.status {
            GameComponentEntryValueStatus::Normal => theme::TEXT_DIM,
            GameComponentEntryValueStatus::Warning => theme::WARNING,
            GameComponentEntryValueStatus::Danger => theme::DANGER,
            GameComponentEntryValueStatus::Success => theme::SUCCESS
        };

        info = info.child(
            div()
                .min_w(px(0.))
                .text_xs()
                .text_color(rgb(color))
                .child(SharedString::from(format!("{}: {}", value.title, value.value)))
        );
    }

    let mut row_view = row()
        .flex_row()
        .items_start()
        .justify_between()
        .gap(px(12.))
        .child(info);

    if entry.locked {
        row_view = row_view.child(
            div()
                .flex_none()
                .text_xs()
                .text_color(rgb(theme::TEXT_DIM))
                .child(SharedString::from("Locked"))
        );
    } else {
        row_view = row_view.child(switch(
            format!("{id_prefix}-switch"),
            entry.enabled,
            UiAction::ToggleComponent {
                name: entry.name.clone(),
                enabled: !entry.enabled
            },
            on_action
        ));
    }

    row_view
}

fn setting_inputs_row(
    key: String,
    numeric: bool,
    reactivity: GameSettingsEntryReactivity,
    input: Option<Entity<TextInput>>,
    on_action: UiActionHandler
) -> Div {
    let mut row_view = div()
        .flex()
        .w_full()
        .min_w(px(0.))
        .items_center()
        .gap(px(8.));

    if let Some(input) = input {
        row_view = row_view.child(
            div()
                .flex_1()
                .min_w(px(0.))
                .child(input)
        );
    }

    row_view = row_view.child(
        button(
            SharedString::from(format!("settings-apply-{key}")),
            crate::i18n!("apply").unwrap_or(String::from("Apply")),
            ButtonKind::Secondary
        )
        .on_click(move |_, _, cx| {
            on_action(UiAction::ApplyTextSetting {
                key: key.clone(),
                numeric,
                reactivity
            }, cx);
        })
    );

    row_view
}

fn settings_entry(
    entry: &SettingsEntryView,
    index: usize,
    inputs: &HashMap<String, Entity<TextInput>>,
    on_action: UiActionHandler
) -> Div {
    let mut container = row();

    let mut header = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w(px(0.))
        .gap(px(2.))
        .child(
            div()
                .min_w(px(0.))
                .text_sm()
                .text_color(rgb(theme::TEXT))
                .child(SharedString::from(entry.title.clone()))
        );

    if let Some(description) = &entry.description {
        header = header.child(
            div()
                .min_w(px(0.))
                .text_xs()
                .text_color(rgb(theme::TEXT_DIM))
                .line_height(px(18.))
                .child(SharedString::from(description.clone()))
        );
    }

    let key = entry.name.clone().unwrap_or_else(|| format!("entry-{index}"));

    match &entry.kind {
        SettingsEntryKind::Switch { value } => {
            container = container
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .child(header)
                .child(switch(
                    format!("settings-switch-{index}"),
                    *value,
                    UiAction::SetBoolSetting {
                        key: entry.name.clone().unwrap_or_default(),
                        value: !*value,
                        reactivity: entry.reactivity
                    },
                    on_action
                ));
        }

        SettingsEntryKind::Text { .. } => {
            container = container.child(header).child(setting_inputs_row(
                key.clone(),
                false,
                entry.reactivity,
                inputs.get(&key).cloned(),
                on_action
            ));
        }

        SettingsEntryKind::Number { .. } => {
            container = container.child(header).child(setting_inputs_row(
                key.clone(),
                true,
                entry.reactivity,
                inputs.get(&key).cloned(),
                on_action
            ));
        }

        SettingsEntryKind::Enum { values, selected }
        | SettingsEntryKind::Selector { values, selected } => {
            let mut choices = div()
                .flex()
                .flex_wrap()
                .w_full()
                .min_w(px(0.))
                .gap(px(6.));

            for (value, title) in values {
                let action = UiAction::SetStringSetting {
                    key: key.clone(),
                    value: value.clone(),
                    reactivity: entry.reactivity
                };

                let on_action = on_action.clone();

                choices = choices.child(
                    pill(
                        SharedString::from(format!("settings-choice-{index}-{value}")),
                        title.clone(),
                        value == selected
                    )
                    .on_click(move |_, _, cx| on_action(action.clone(), cx))
                );
            }

            container = container.child(header).child(choices);
        }

        SettingsEntryKind::Expandable { entries } => {
            let mut nested = div()
                .flex()
                .flex_col()
                .w_full()
                .min_w(px(0.))
                .gap(px(8.))
                .ml(px(12.))
                .pl(px(10.))
                .border_l_1()
                .border_color(rgb(theme::BORDER));

            for (nested_index, nested_entry) in entries.iter().enumerate() {
                // Nested entries are rendered flat inside the expandable row.
                let inner = settings_entry(
                    nested_entry,
                    index * 100 + nested_index,
                    inputs,
                    on_action.clone()
                )
                .px(px(0.))
                .py(px(6.));

                nested = nested.child(inner);
            }

            container = container.child(header).child(nested);
        }
    }

    container
}

/// Render the game settings panel.
pub fn settings_panel(
    data: SettingsPanelData,
    inputs: &HashMap<String, Entity<TextInput>>,
    on_action: UiActionHandler
) -> Div {
    let mut body = panel_body("settings-scroll");

    let mut index = 0usize;

    for group in &data.groups {
        let mut rows = Vec::with_capacity(group.entries.len());

        for entry in &group.entries {
            rows.push(settings_entry(
                entry,
                index,
                inputs,
                on_action.clone()
            ));

            index += 1;
        }

        body = body.child(preferences_group(
            group.title.clone(),
            group.description.clone(),
            rows
        ));
    }

    modal_card(
        720.,
        modal_header(
            crate::i18n!("settings").unwrap_or(String::from("Settings")),
            Some(on_action)
        )
        .child(body)
    )
}

/// Render the game sandbox panel.
pub fn sandbox_panel(
    data: SandboxPanelData,
    env_key: Entity<TextInput>,
    env_value: Entity<TextInput>,
    on_action: UiActionHandler
) -> Div {
    let mut body = panel_body("sandbox-scroll");

    if !data.description.trim().is_empty() {
        body = body.child(
            div()
                .min_w(px(0.))
                .text_xs()
                .text_color(rgb(theme::TEXT_DIM))
                .line_height(px(18.))
                .child(SharedString::from(data.description.clone()))
        );
    }

    // Data directory.
    let dir_action = on_action.clone();
    let move_action = on_action.clone();

    let dir_row = row()
        .child(
            div()
                .text_sm()
                .text_color(rgb(theme::TEXT))
                .child(SharedString::from(
                    crate::i18n!("game_sandbox_data_dir_title")
                        .unwrap_or(String::from("Data directory"))
                ))
        )
        .child(
            div()
                .w_full()
                .min_w(px(0.))
                .text_xs()
                .text_color(rgb(theme::TEXT_DIM))
                .truncate()
                .child(SharedString::from(data.data_dir.to_string_lossy().to_string()))
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(8.))
                .child(
                    button(
                        "sandbox-pick-dir",
                        crate::i18n!("select_folder").unwrap_or(String::from("Select folder")),
                        ButtonKind::Secondary
                    )
                    .on_click(move |_, _, cx| {
                        dir_action(UiAction::PickSandboxDir, cx);
                    })
                )
                .child(
                    button(
                        "sandbox-move-files",
                        crate::i18n!("game_sandbox_move_files")
                            .unwrap_or(String::from("Move files")),
                        ButtonKind::Secondary
                    )
                    .on_click(move |_, _, cx| {
                        move_action(UiAction::PickMoveDestination, cx);
                    })
                )
        );

    body = body.child(preferences_group(
        None,
        None,
        vec![dir_row]
    ));

    // Environment variables.
    let mut env_rows = Vec::with_capacity(data.env.len() + 1);

    for (key, value) in &data.env {
        let remove_action = on_action.clone();
        let key_owned = key.clone();

        env_rows.push(
            row()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w(px(0.))
                        .gap(px(2.))
                        .child(
                            div()
                                .min_w(px(0.))
                                .text_sm()
                                .text_color(rgb(theme::TEXT))
                                .truncate()
                                .child(SharedString::from(key.clone()))
                        )
                        .child(
                            div()
                                .min_w(px(0.))
                                .text_xs()
                                .text_color(rgb(theme::TEXT_DIM))
                                .truncate()
                                .child(SharedString::from(value.clone()))
                        )
                )
                .child(
                    icon_only(
                        SharedString::from(format!("sandbox-env-remove-{key}")),
                        "window-close-symbolic",
                        ButtonKind::Ghost
                    )
                    .on_click(move |_, _, cx| {
                        remove_action(UiAction::RemoveSandboxEnv(key_owned.clone()), cx);
                    })
                )
        );
    }

    let add_action = on_action.clone();

    env_rows.push(
        row().child(
            div()
                .flex()
                .w_full()
                .min_w(px(0.))
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .child(env_key)
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .child(env_value)
                )
                .child(
                    button(
                        "sandbox-env-add",
                        crate::i18n!("game_sandbox_env_add")
                            .unwrap_or(String::from("Add")),
                        ButtonKind::Secondary
                    )
                    .on_click(move |_, _, cx| {
                        add_action(UiAction::AddSandboxEnv, cx);
                    })
                )
        )
    );

    body = body.child(preferences_group(
        Some(crate::i18n!("game_sandbox_env_title")
            .unwrap_or(String::from("Environment variables"))),
        None,
        env_rows
    ));

    let save_action = on_action.clone();

    let footer = panel_footer().child(
        button(
            "sandbox-save",
            crate::i18n!("save").unwrap_or(String::from("Save")),
            ButtonKind::Primary
        )
        .on_click(move |_, _, cx| {
            save_action(UiAction::SaveSandbox, cx);
        })
    );

    modal_card(
        720.,
        modal_header(
            crate::i18n!("game_sandbox_title").unwrap_or(String::from("Game sandbox")),
            Some(on_action)
        )
        .child(body)
        .child(footer)
    )
}

#[derive(Debug, Clone)]
pub struct MoveFilesState {
    pub from: std::path::PathBuf,
    pub to: std::path::PathBuf,
    pub keep_source: Option<bool>,
    pub conflict: Option<FileConflictPolicy>,
    pub progress: Option<(String, f64)>,
    pub running: bool
}

/// Render the sandbox files move dialog.
pub fn move_files_dialog(
    state: MoveFilesState,
    on_action: UiActionHandler
) -> Div {
    let mut body = div()
        .id("move-files-body")
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.))
        .w_full()
        .min_w(px(0.))
        .gap(px(14.))
        .p(px(20.))
        .overflow_y_scroll()
        .child(
            div()
                .flex()
                .flex_col()
                .min_w(px(0.))
                .gap(px(4.))
                .child(
                    div()
                        .min_w(px(0.))
                        .text_xs()
                        .text_color(rgb(theme::TEXT_DIM))
                        .truncate()
                        .child(SharedString::from(format!("From: {}", state.from.display())))
                )
                .child(
                    div()
                        .min_w(px(0.))
                        .text_xs()
                        .text_color(rgb(theme::TEXT_DIM))
                        .truncate()
                        .child(SharedString::from(format!("To: {}", state.to.display())))
                )
        );

    if state.running {
        if let Some((file, fraction)) = &state.progress {
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .min_w(px(0.))
                    .gap(px(6.))
                    .child(
                        div()
                            .min_w(px(0.))
                            .text_xs()
                            .text_color(rgb(theme::TEXT_DIM))
                            .truncate()
                            .child(SharedString::from(file.clone()))
                    )
                    .child(crate::ui::widgets::progress::progress_bar(*fraction))
            );
        } else {
            body = body.child(SharedString::from("Moving files..."));
        }
    } else {
        // keep_source choice
        let mut keep_row = div()
            .flex()
            .flex_wrap()
            .gap(px(6.))
            .items_center()
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(theme::TEXT))
                    .flex_1()
                    .min_w(px(120.))
                    .child(SharedString::from("Keep source files"))
            );

        for (value, label) in [(false, "Move"), (true, "Copy")] {
            let action = on_action.clone();
            let selected = state.keep_source == Some(value);

            keep_row = keep_row.child(
                pill(
                    SharedString::from(format!("move-keep-{value}")),
                    label,
                    selected
                )
                .on_click(move |_, _, cx| {
                    action(UiAction::KeepMoveSource(value), cx);
                })
            );
        }

        body = body.child(keep_row);

        let mut conflict_row = div()
            .flex()
            .flex_wrap()
            .gap(px(6.))
            .items_center()
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(theme::TEXT))
                    .flex_1()
                    .min_w(px(120.))
                    .child(SharedString::from("File conflict policy"))
            );

        for policy in FileConflictPolicy::ALL {
            let action = on_action.clone();
            let selected = state.conflict == Some(policy);
            let label = match policy {
                FileConflictPolicy::Skip => "Skip",
                FileConflictPolicy::UseNewer => "Use newer",
                FileConflictPolicy::Replace => "Replace"
            };

            conflict_row = conflict_row.child(
                pill(
                    SharedString::from(format!("move-conflict-{}", policy.index())),
                    label,
                    selected
                )
                .on_click(move |_, _, cx| {
                    action(UiAction::SetMoveConflict(policy), cx);
                })
            );
        }

        body = body.child(conflict_row);
    }

    let mut footer = panel_footer();

    let close_action = on_action.clone();
    let close_disabled = state.running;

    let mut close_button = button(
        "move-close",
        crate::i18n!("cancel").unwrap_or(String::from("Cancel")),
        ButtonKind::Secondary
    );

    if !close_disabled {
        close_button = close_button.on_click(move |_, _, cx| {
            close_action(UiAction::CloseMoveFiles, cx);
        });
    }

    footer = footer.child(close_button);

    if !state.running && state.keep_source.is_some() && state.conflict.is_some() {
        let start_action = on_action;

        footer = footer.child(
            button(
                "move-start",
                crate::i18n!("continue").unwrap_or(String::from("Continue")),
                ButtonKind::Primary
            )
            .on_click(move |_, _, cx| {
                start_action(UiAction::StartMoveFiles, cx);
            })
        );
    }

    modal_card(
        620.,
        modal_header(String::from("Move game data"), None)
            .child(body)
            .child(footer)
    )
}

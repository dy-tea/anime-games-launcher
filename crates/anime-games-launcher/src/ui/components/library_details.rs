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

//! Library game details panel.

use gpui::{Div, SharedString, Stateful, div, prelude::*, px, rgb};

use agl_games::api::GameLaunchStatus;

use crate::app::state::LibraryGame;
use crate::ui::actions::{UiAction, UiActionHandler};
use crate::ui::theme;
use crate::ui::widgets::button::{ButtonKind, button, icon_button};
use crate::ui::widgets::image::{ImageRef, image_full};

#[derive(Debug, Clone)]
pub struct LibraryDetailsModel {
    pub game: LibraryGame,
    pub background: ImageRef
}

/// Render the selected library game details.
pub fn library_details(
    model: LibraryDetailsModel,
    on_action: UiActionHandler
) -> Stateful<Div> {
    let LibraryDetailsModel { game, background } = model;

    let mut container = div()
        .id("library-details-scroll")
        .flex()
        .flex_col()
        .flex_1()
        .min_w(px(0.))
        .h_full()
        .overflow_y_scroll()
        .p(px(24.))
        .gap(px(16.));

    if game.outdated {
        container = container.child(
            div()
                .w_full()
                .px(px(12.))
                .py(px(10.))
                .rounded(theme::RADIUS)
                .bg(rgb(theme::WARNING))
                .text_sm()
                .text_color(rgb(0x1b1b1f))
                .child(SharedString::from(
                    crate::i18n!("game_outdated_package_loaded_title")
                        .unwrap_or(String::from("Outdated game package was loaded"))
                ))
        );
    }

    container = container.child(
        div()
            .text_2xl()
            .font_weight(gpui::FontWeight::BOLD)
            .text_color(rgb(theme::TEXT))
            .child(SharedString::from(game.title.clone()))
    );

    // Background images are 16:9. Keep that ratio instead of a fixed
    // height so the picture is not cropped vertically.
    container = container.child(
        div()
            .w_full()
            .max_w(px(800.))
            .min_w(px(0.))
            .aspect_ratio(16. / 9.)
            .rounded(theme::RADIUS)
            .overflow_hidden()
            .border_1()
            .border_color(rgb(theme::BORDER))
            .child(image_full(background))
    );

    let mut buttons = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(8.));

    // Play button.
    if game.details.launch_status.is_some() {
        let kind = match game.details.launch_status {
            Some(GameLaunchStatus::Normal) => ButtonKind::Primary,
            Some(GameLaunchStatus::Warning) => ButtonKind::Warning,
            Some(GameLaunchStatus::Danger) => ButtonKind::Danger,
            None => ButtonKind::Ghost
        };

        let play_action = on_action.clone();

        buttons = buttons.child(
            icon_button(
                "library-play",
                "media-playback-start-symbolic",
                crate::i18n!("game_play").unwrap_or(String::from("Play")),
                kind
            )
            .on_click(move |_, _, cx| play_action(UiAction::PlayGame, cx))
        );
    }

    // Pipeline button.
    if let Some(pipeline_title) = &game.details.pipeline_title {
        let kind = if game.details.launch_status.is_some() {
            ButtonKind::Secondary
        } else {
            ButtonKind::Primary
        };

        let pipeline_action = on_action.clone();

        buttons = buttons.child(
            icon_button(
                "library-pipeline",
                "document-save-symbolic",
                pipeline_title.clone(),
                kind
            )
            .on_click(move |_, _, cx| pipeline_action(UiAction::RunPipeline, cx))
        );
    }

    if game.details.has_components {
        let components_action = on_action.clone();

        buttons = buttons.child(
            icon_button(
                "library-components",
                "application-x-addon-symbolic",
                crate::i18n!("components").unwrap_or(String::from("Components")),
                ButtonKind::Secondary
            )
            .on_click(move |_, _, cx| components_action(UiAction::OpenComponents, cx))
        );
    }

    if game.details.has_settings {
        let settings_action = on_action.clone();

        buttons = buttons.child(
            icon_button(
                "library-settings",
                "settings-symbolic",
                crate::i18n!("settings").unwrap_or(String::from("Settings")),
                ButtonKind::Secondary
            )
            .on_click(move |_, _, cx| settings_action(UiAction::OpenSettings, cx))
        );
    }

    if agl_games::sandbox::BWRAP_BINARY.is_some() {
        let sandbox_action = on_action.clone();

        buttons = buttons.child(
            icon_button(
                "library-sandbox",
                "flatpak-symbolic",
                crate::i18n!("sandbox").unwrap_or(String::from("Sandbox")),
                ButtonKind::Secondary
            )
            .on_click(move |_, _, cx| sandbox_action(UiAction::OpenSandbox, cx))
        );
    }

    container = container.child(buttons);

    if let Some(hint) = &game.details.launch_hint {
        container = container.child(
            div()
                .text_xs()
                .text_color(rgb(theme::TEXT_DIM))
                .child(SharedString::from(hint.clone()))
        );
    }

    // Tools.
    if !game.details.tools.is_empty() {
        let mut tools = div()
            .flex()
            .flex_wrap()
            .gap(px(8.));

        for (index, tool) in game.details.tools.iter().enumerate() {
            let tool_action = on_action.clone();

            tools = tools.child(
                button(
                    SharedString::from(format!("library-tool-{index}")),
                    tool.title.clone(),
                    ButtonKind::Ghost
                )
                .on_click(move |_, _, cx| {
                    tool_action(UiAction::CallToolButton(index), cx);
                })
            );
        }

        container = container.child(tools);
    }

    container = container.child(
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(theme::TEXT_DIM))
                    .child(SharedString::from(
                        crate::i18n!("game_developer", { name => game.developer.clone() })
                            .unwrap_or_else(|| format!("Developer: {}", game.developer))
                    ))
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(theme::TEXT_DIM))
                    .child(SharedString::from(
                        crate::i18n!("game_publisher", { name => game.publisher.clone() })
                            .unwrap_or_else(|| format!("Publisher: {}", game.publisher))
                    ))
            )
    );

    container
}

/// Render the "no game selected" placeholder.
pub fn library_no_selection() -> Div {
    div()
        .flex()
        .flex_1()
        .size_full()
        .items_center()
        .justify_center()
        .text_color(rgb(theme::TEXT_DIM))
        .child(SharedString::from(
            crate::i18n!("no_library_game_selected")
                .unwrap_or(String::from("No game selected"))
        ))
}

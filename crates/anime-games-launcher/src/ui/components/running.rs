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

//! Running game modal.

use gpui::{Div, SharedString, div, prelude::*, px, rgb};

use crate::app::operations::pretty_seconds;
use crate::app::state::RunningState;
use crate::ui::actions::{UiAction, UiActionHandler};
use crate::ui::components::dialogs::{modal_card, modal_header};
use crate::ui::theme;
use crate::ui::widgets::button::{ButtonKind, icon_button};

pub fn running_dialog(state: RunningState, on_action: UiActionHandler) -> Div {
    let kill_action = on_action;

    let row = |label: String, value: String| {
        div()
            .flex()
            .items_center()
            .justify_between()
            .py(px(8.))
            .border_b_1()
            .border_color(rgb(theme::BORDER))
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(theme::TEXT_DIM))
                    .child(SharedString::from(label))
            )
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(theme::TEXT))
                    .child(SharedString::from(value))
            )
    };

    let content = div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .p(px(20.))
        .child(row(
            crate::i18n!("game_process_id").unwrap_or(String::from("Game process")),
            state.pid.to_string()
        ))
        .child(row(
            crate::i18n!("game_running_for").unwrap_or(String::from("Running for")),
            pretty_seconds(state.running_seconds)
        ))
        .child(
            div()
                .flex()
                .justify_end()
                .child(
                    icon_button(
                        "running-kill",
                        "violence-symbolic",
                        crate::i18n!("kill_game_process").unwrap_or(String::from("Kill")),
                        ButtonKind::Danger
                    )
                    .on_click(move |_, _, cx| kill_action(UiAction::KillGameProcess, cx))
                )
        );

    modal_card(
        420.,
        modal_header(state.title, None).child(content)
    )
}

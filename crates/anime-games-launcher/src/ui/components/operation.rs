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

//! Operation progress dialog.

use gpui::{Div, SharedString, div, prelude::*, px, rgb};

use crate::app::state::{OperationRowState, OperationState};
use crate::ui::actions::{UiAction, UiActionHandler};
use crate::ui::components::dialogs::{modal_card, modal_header};
use crate::ui::theme;
use crate::ui::widgets::button::{ButtonKind, button};
use crate::ui::widgets::progress::{progress_bar, speed_graph};

pub fn operation_dialog(state: OperationState, on_action: UiActionHandler) -> Div {
    let mut rows = div()
        .flex()
        .flex_col()
        .gap(px(10.));

    for row in &state.rows {
        let color = match row.state {
            OperationRowState::None => theme::TEXT_DIM,
            OperationRowState::Running => theme::TEXT,
            OperationRowState::Finished => theme::SUCCESS
        };

        let mut row_view = div()
            .flex()
            .flex_col()
            .w_full()
            .min_w(px(0.))
            .gap(px(4.))
            .child(
                div()
                    .flex()
                    .w_full()
                    .min_w(px(0.))
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .text_sm()
                            .text_color(rgb(color))
                            .truncate()
                            .child(SharedString::from(row.title.clone()))
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_xs()
                            .text_color(rgb(theme::TEXT_DIM))
                            .child(SharedString::from(row.progress_text.clone().unwrap_or_default()))
                    )
            );

        if row.state == OperationRowState::Running {
            row_view = row_view.child(progress_bar(row.fraction));
        }

        if let Some(description) = &row.description {
            row_view = row_view.child(
                div()
                    .min_w(px(0.))
                    .text_xs()
                    .text_color(rgb(theme::TEXT_DIM))
                    .line_height(px(18.))
                    .child(SharedString::from(description.clone()))
            );
        }

        rows = rows.child(row_view);
    }

    let mut body = div()
        .id("operation-body")
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.))
        .w_full()
        .min_w(px(0.))
        .gap(px(14.))
        .p(px(20.))
        .overflow_y_scroll()
        .child(rows);

    if !state.graph.is_empty() {
        body = body.child(
            div()
                .flex()
                .flex_col()
                .w_full()
                .min_w(px(0.))
                .gap(px(4.))
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::TEXT_DIM))
                        .child(SharedString::from("Speed"))
                )
                .child(speed_graph(state.graph.clone(), 560., 100.))
        );
    }

    if !state.finished {
        body = body.child(progress_bar(state.row_fraction()));
    }

    let mut footer = div()
        .flex()
        .flex_none()
        .justify_end()
        .w_full()
        .gap(px(8.))
        .px(px(20.))
        .py(px(14.))
        .border_t_1()
        .border_color(rgb(theme::BORDER));

    if state.finished {
        let close_action = on_action;

        footer = footer.child(
            button(
                "operation-close",
                crate::i18n!("close").unwrap_or(String::from("Close")),
                ButtonKind::Primary
            )
            .on_click(move |_, _, cx| close_action(UiAction::CloseOperation, cx))
        );
    } else if state.stoppable {
        let stop_action = on_action.clone();
        let stopping = state.stopping;

        let mut stop_button = button(
            "operation-stop",
            if stopping {
                String::from("Stopping...")
            } else {
                crate::i18n!("stop").unwrap_or(String::from("Stop"))
            },
            ButtonKind::Danger
        );

        if !stopping {
            stop_button = stop_button.on_click(move |_, _, cx| {
                stop_action(UiAction::StopOperation, cx);
            });
        }

        footer = footer.child(stop_button);
    }

    let description = state.description.clone();

    let mut card = modal_header(state.title, None);

    if let Some(description) = description {
        card = card.child(
            div()
                .min_w(px(0.))
                .px(px(20.))
                .pt(px(14.))
                .text_sm()
                .text_color(rgb(theme::TEXT_DIM))
                .line_height(px(20.))
                .child(SharedString::from(description))
        );
    }

    let card = card.child(body).child(footer);

    modal_card(640., card)
}

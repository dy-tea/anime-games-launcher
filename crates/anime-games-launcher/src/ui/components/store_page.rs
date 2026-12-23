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

//! Store page grid.

use gpui::{Div, SharedString, Stateful, div, prelude::*, px, rgb};

use crate::i18n;
use crate::ui::actions::UiActionHandler;
use crate::ui::components::card::{CardModel, card};
use crate::ui::theme;

/// Render the store games grid.
pub fn store_page(cards: Vec<CardModel>, on_action: UiActionHandler) -> Stateful<Div> {
    let title = i18n!("games_store").unwrap_or(String::from("Store"));
    let count = i18n!("loaded_games_number", { number => cards.len() })
        .unwrap_or_else(|| format!("Loaded {} games", cards.len()));

    let mut container = div()
        .id("store-scroll")
        .flex()
        .flex_col()
        .size_full()
        .overflow_y_scroll()
        .p(px(24.))
        .gap(px(20.));

    container = container.child(
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .text_2xl()
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(rgb(theme::TEXT))
                    .child(SharedString::from(title))
            )
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(theme::TEXT_DIM))
                    .child(SharedString::from(count))
            )
    );

    if cards.is_empty() {
        container = container.child(
            div()
                .flex()
                .flex_1()
                .items_center()
                .justify_center()
                .text_color(rgb(theme::TEXT_DIM))
                .child(SharedString::from(
                    i18n!("no_store_games_available")
                        .unwrap_or(String::from("No games available"))
                ))
        );
    } else {
        let mut grid = div()
            .flex()
            .flex_wrap()
            .gap(px(20.))
            .items_start();

        for model in cards {
            grid = grid.child(card(model, on_action.clone()));
        }

        container = container.child(grid);
    }

    container
}

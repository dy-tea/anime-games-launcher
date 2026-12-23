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

//! Game card widgets.

use gpui::{CursorStyle, Div, SharedString, Stateful, div, prelude::*, px, rgb};

use crate::ui::actions::{UiAction, UiActionHandler};
use crate::ui::theme;
use crate::ui::widgets::image::{ImageRef, image};

#[derive(Debug, Clone)]
pub struct CardModel {
    pub title: String,
    pub image: ImageRef,
    pub width: f32,
    pub height: f32,
    pub action: Option<UiAction>
}

/// Render a clickable game card with poster and title.
pub fn card(model: CardModel, on_action: UiActionHandler) -> Stateful<Div> {
    let CardModel { title, image: image_ref, width, height, action } = model;

    let mut container = div()
        .id(SharedString::from(format!("card-{title}")))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(8.))
        .w(px(width));

    let picture = div()
        .relative()
        .rounded(theme::RADIUS)
        .overflow_hidden()
        .border_1()
        .border_color(rgb(theme::BORDER))
        .child(image(image_ref, width, height));

    if let Some(action) = action {
        let on_action = on_action.clone();

        container = container
            .cursor(CursorStyle::PointingHand)
            .hover(|style| style.opacity(0.9))
            .on_click(move |_, _, cx| {
                on_action(action.clone(), cx);
            });
    }

    container = container.child(picture);

    if !title.is_empty() {
        container = container.child(
            div()
                .text_sm()
                .text_color(rgb(theme::TEXT))
                .text_center()
                .truncate()
                .w_full()
                .child(SharedString::from(title))
        );
    }

    container
}

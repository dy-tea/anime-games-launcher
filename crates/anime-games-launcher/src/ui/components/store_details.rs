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

//! Store game details page.

use gpui::{
    Context, Div, Render, SharedString, Stateful, Window, div, prelude::*, px, rgb, svg
};

use crate::app::state::{StoreGame, StoreGameStatus};
use crate::ui::actions::{UiAction, UiActionHandler};
use crate::ui::assets::icon_path;
use crate::ui::theme;
use crate::ui::widgets::button::{ButtonKind, button, icon_only};
use crate::ui::widgets::image::{ImageRef, image, image_full};

#[derive(Debug, Clone)]
pub struct StoreDetailsModel {
    pub game: StoreGame,
    pub poster: ImageRef,
    pub slides: Vec<ImageRef>,
    pub slide_index: usize
}

/// Small tooltip view used for game tags and other compact hints.
struct TooltipView {
    pub text: SharedString
}

impl Render for TooltipView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .max_w(px(280.))
            .px(px(10.))
            .py(px(6.))
            .rounded(px(6.))
            .border_1()
            .border_color(rgb(theme::BORDER))
            .bg(rgb(theme::SURFACE_HOVER))
            .text_xs()
            .text_color(rgb(theme::TEXT))
            .child(self.text.clone())
    }
}

fn tag_chip(
    title: String,
    description: Option<String>,
    icon: Option<&'static str>,
    id: String
) -> Stateful<Div> {
    let mut chip = div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .gap(px(4.))
        .px(px(8.))
        .py(px(4.))
        .rounded(px(999.))
        .border_1()
        .border_color(rgb(theme::BORDER))
        .bg(rgb(theme::SURFACE_ALT))
        .text_xs()
        .text_color(rgb(theme::TEXT));

    if let Some(icon) = icon {
        chip = chip.child(
            svg()
                .path(icon_path(icon))
                .size(px(12.))
                .text_color(rgb(theme::TEXT))
        );
    }

    chip = chip.child(SharedString::from(title));

    if let Some(description) = description
        && !description.trim().is_empty()
    {
        let text = SharedString::from(description);

        chip = chip.tooltip(move |_window, cx| {
            cx.new(|_| TooltipView { text: text.clone() }).into()
        });
    }

    chip
}

/// Render the store game details page.
pub fn store_details(
    model: StoreDetailsModel,
    on_action: UiActionHandler
) -> Stateful<Div> {
    let StoreDetailsModel { game, poster, slides, slide_index } = model;

    let mut container = div()
        .id("store-details-scroll")
        .flex()
        .flex_col()
        .size_full()
        .min_w(px(0.))
        .overflow_y_scroll()
        .p(px(32.))
        .gap(px(20.));

    container = container.child(
        div()
            .min_w(px(0.))
            .text_2xl()
            .font_weight(gpui::FontWeight::BOLD)
            .text_color(rgb(theme::TEXT))
            .child(SharedString::from(game.title.clone()))
    );

    let mut left = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w(px(0.))
        .gap(px(16.));

    // Carousel. It fills the left column so it can never overlap the right
    // column regardless of the window size.
    let mut carousel = div()
        .relative()
        .w_full()
        .h(px(340.))
        .rounded(theme::RADIUS)
        .overflow_hidden()
        .border_1()
        .border_color(rgb(theme::BORDER))
        .bg(rgb(theme::SURFACE));

    if let Some(image_ref) = slides.get(slide_index).or_else(|| slides.first()) {
        carousel = carousel.child(image_full(image_ref.clone()));
    } else {
        carousel = carousel.child(image_full(poster.clone()));
    }

    if slides.len() > 1 {
        let prev_action = on_action.clone();
        let next_action = on_action.clone();

        carousel = carousel
            .child(
                div()
                    .absolute()
                    .left(px(8.))
                    .top(px(150.))
                    .child(
                        icon_only("slide-prev", "go-previous-symbolic", ButtonKind::Ghost)
                            .on_click(move |_, _, cx| prev_action(UiAction::CarouselPrev, cx))
                    )
            )
            .child(
                div()
                    .absolute()
                    .right(px(8.))
                    .top(px(150.))
                    .child(
                        icon_only("slide-next", "go-next-symbolic", ButtonKind::Ghost)
                            .on_click(move |_, _, cx| next_action(UiAction::CarouselNext, cx))
                    )
            );
    }

    left = left.child(carousel);

    left = left.child(
        div()
            .flex()
            .flex_col()
            .min_w(px(0.))
            .gap(px(8.))
            .child(
                div()
                    .text_lg()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::TEXT))
                    .child(SharedString::from(
                        crate::i18n!("about_game").unwrap_or(String::from("About game"))
                    ))
            )
            .child(
                div()
                    .min_w(px(0.))
                    .text_sm()
                    .text_color(rgb(theme::TEXT_DIM))
                    .line_height(px(22.))
                    .child(SharedString::from(game.description.clone()))
            )
    );

    // Right column.
    let mut right = div()
        .flex()
        .flex_col()
        .w(px(280.))
        .flex_none()
        .gap(px(16.))
        .child(
            div()
                .w_full()
                .h(px(392.))
                .rounded(theme::RADIUS)
                .overflow_hidden()
                .border_1()
                .border_color(rgb(theme::BORDER))
                .child(image(poster, 280., 392.))
        );

    let status_label = match game.status {
        StoreGameStatus::NotAdded => crate::i18n!("game_add_to_library")
            .unwrap_or(String::from("Add to library")),
        StoreGameStatus::Adding => crate::i18n!("game_adding_to_library")
            .unwrap_or(String::from("Adding to library...")),
        StoreGameStatus::Added => crate::i18n!("open_game_in_library")
            .unwrap_or(String::from("Open in library"))
    };

    let kind = match game.status {
        StoreGameStatus::NotAdded => ButtonKind::Primary,
        StoreGameStatus::Adding => ButtonKind::Ghost,
        StoreGameStatus::Added => ButtonKind::Secondary
    };

    let mut add_button = button("store-details-action", status_label, kind);

    if game.status != StoreGameStatus::Adding {
        let on_action_click = on_action.clone();
        let game_name = game.name.clone();

        add_button = add_button.on_click(move |_, _, cx| {
            let action = match game.status {
                StoreGameStatus::NotAdded => UiAction::AddStoreGame(game_name.clone()),
                StoreGameStatus::Added => UiAction::SelectLibraryGame {
                    name: game_name.clone(),
                    edition: None
                },
                StoreGameStatus::Adding => return
            };

            on_action_click(action, cx);
        });
    }

    right = right
        .child(add_button)
        .child(
            div()
                .flex()
                .flex_col()
                .min_w(px(0.))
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

    if !game.tags.is_empty() {
        let mut tags = div()
            .flex()
            .flex_wrap()
            .min_w(px(0.))
            .gap(px(6.));

        for (i, tag) in game.tags.iter().enumerate() {
            tags = tags.child(tag_chip(
                tag.title.clone(),
                tag.description.clone(),
                tag.icon,
                format!("tag-{i}")
            ));
        }

        right = right.child(tags);
    }

    if !game.maintainers.is_empty() {
        let mut maintainers = div()
            .flex()
            .flex_col()
            .min_w(px(0.))
            .gap(px(4.))
            .child(
                div()
                    .text_sm()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(rgb(theme::TEXT))
                    .child(SharedString::from(
                        crate::i18n!("game_package_maintainers")
                            .unwrap_or(String::from("Maintainers"))
                    ))
            );

        for maintainer in &game.maintainers {
            let mut row = div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::TEXT))
                        .child(SharedString::from(maintainer.name.clone()))
                );

            if let Some(link) = &maintainer.link {
                row = row.child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::TEXT_DIM))
                        .child(SharedString::from(link.clone()))
                );
            }

            maintainers = maintainers.child(row);
        }

        right = right.child(maintainers);
    }

    container.child(
        div()
            .flex()
            .w_full()
            .min_w(px(0.))
            .gap(px(24.))
            .items_start()
            .child(left)
            .child(right)
    )
}

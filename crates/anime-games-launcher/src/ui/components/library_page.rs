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

//! Library page: game list sidebar.

use gpui::{CursorStyle, Div, SharedString, Stateful, div, prelude::*, px, rgb, svg};

use crate::ui::actions::{UiAction, UiActionHandler};
use crate::ui::assets::icon_path;
use crate::ui::theme;
use crate::ui::widgets::image::{ImageRef, image};

#[derive(Debug, Clone)]
pub struct LibraryListItem {
    pub name: String,
    pub title: String,
    pub image: ImageRef,
    /// Game editions as `(name, title)` pairs.
    pub variants: Vec<(String, String)>,
    pub selected_variant: Option<usize>,
    pub show_variants: bool,
    pub selected: bool
}

/// Render the library sidebar list.
pub fn library_sidebar(
    items: Vec<LibraryListItem>,
    on_action: UiActionHandler
) -> Stateful<Div> {
    let mut sidebar = div()
        .id("library-sidebar")
        .flex()
        .flex_col()
        .w(px(320.))
        .flex_none()
        .h_full()
        .overflow_y_scroll()
        .p(px(12.))
        .gap(px(6.))
        .border_r_1()
        .border_color(rgb(theme::BORDER))
        .bg(rgb(theme::SURFACE));

    for item in items {
        let LibraryListItem {
            name, title, image: image_ref, variants, show_variants,
            selected_variant, selected
        } = item;

        let mut row = div()
            .id(SharedString::from(format!("library-item-{name}")))
            .flex()
            .flex_none()
            .w_full()
            .min_w(px(0.))
            .items_center()
            .gap(px(12.))
            .p(px(6.))
            .rounded(theme::RADIUS)
            .cursor(CursorStyle::PointingHand);

        if selected {
            row = row.bg(rgb(theme::SURFACE_HOVER));
        } else {
            row = row.hover(|style| style.bg(rgb(theme::SURFACE_ALT)));
        }

        let click_action = on_action.clone();
        let click_name = name.clone();

        row = row
            .on_click(move |_, _, cx| {
                click_action(UiAction::SelectLibraryGame {
                    name: click_name.clone(),
                    edition: None
                }, cx);
            })
            .child(
                div()
                    .w(px(44.))
                    .h(px(62.))
                    .flex_none()
                    .rounded(px(6.))
                    .overflow_hidden()
                    .child(image(image_ref, 44., 62.))
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .text_sm()
                    .text_color(rgb(theme::TEXT))
                    .truncate()
                    .child(SharedString::from(title))
            );

        sidebar = sidebar.child(row);

        if show_variants && !variants.is_empty() {
            let mut variants_list = div()
                .flex()
                .flex_col()
                .flex_none()
                .ml(px(56.))
                .min_w(px(0.))
                .gap(px(2.));

            for (index, (variant_name, variant_title)) in variants.into_iter().enumerate() {
                let selected_variant = selected_variant == Some(index);
                let variant_action = on_action.clone();
                let variant_name_owned = name.clone();
                let edition_name = variant_name;

                let mut variant_row = div()
                    .id(SharedString::from(format!("library-variant-{name}-{index}")))
                    .flex()
                    .flex_none()
                    .w_full()
                    .min_w(px(0.))
                    .items_center()
                    .gap(px(8.))
                    .px(px(8.))
                    .py(px(5.))
                    .rounded(px(6.))
                    .cursor(CursorStyle::PointingHand)
                    .text_xs();

                variant_row = if selected_variant {
                    variant_row
                        .bg(rgb(theme::SURFACE_ALT))
                        .text_color(rgb(theme::TEXT))
                } else {
                    variant_row
                        .text_color(rgb(theme::TEXT_DIM))
                        .hover(|style| style.bg(rgb(theme::SURFACE_ALT)))
                };

                variants_list = variants_list.child(
                    variant_row
                        .on_click(move |_, _, cx| {
                            variant_action(UiAction::SelectLibraryGame {
                                name: variant_name_owned.clone(),
                                edition: Some(edition_name.clone())
                            }, cx);
                        })
                        .child(
                            svg()
                                .path(icon_path("globe-symbolic"))
                                .flex_none()
                                .size(px(12.))
                                .text_color(rgb(theme::TEXT_DIM))
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .truncate()
                                .child(SharedString::from(variant_title))
                        )
                );
            }

            sidebar = sidebar.child(variants_list);
        }
    }

    sidebar
}

/// Render the empty library state.
pub fn library_empty() -> Div {
    div()
        .flex()
        .flex_col()
        .size_full()
        .items_center()
        .justify_center()
        .text_color(rgb(theme::TEXT_DIM))
        .child(SharedString::from(
            crate::i18n!("no_library_games_available")
                .unwrap_or(String::from("No games available"))
        ))
}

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

//! Top navigation header.

use gpui::{CursorStyle, Div, SharedString, Stateful, div, prelude::*, px, rgb, svg};

use crate::app::state::Page;
use crate::ui::actions::{UiAction, UiActionHandler};
use crate::ui::assets::icon_path;
use crate::ui::theme;
use crate::ui::widgets::button::{ButtonKind, icon_only};

fn tab(
    id: &'static str,
    icon: &'static str,
    title: String,
    selected: bool,
    action: UiAction,
    on_action: UiActionHandler
) -> Stateful<Div> {
    let mut tab = div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(8.))
        .px(px(16.))
        .py(px(8.))
        .rounded(theme::RADIUS)
        .text_sm()
        .cursor(CursorStyle::PointingHand);

    if selected {
        tab = tab
            .bg(rgb(theme::SURFACE_ALT))
            .text_color(rgb(theme::TEXT));
    } else {
        tab = tab
            .text_color(rgb(theme::TEXT_DIM))
            .hover(|style| style.bg(rgb(theme::SURFACE)).text_color(rgb(theme::TEXT)));
    }

    tab.on_click(move |_, _, cx| on_action(action.clone(), cx))
        .child(
            svg()
                .path(icon_path(icon))
                .size(px(16.))
                .text_color(rgb(theme::TEXT))
        )
        .child(SharedString::from(title))
}

/// Render the application header bar.
pub fn header(
    page: Page,
    show_back: bool,
    store_title: String,
    library_title: String,
    on_action: UiActionHandler
) -> Div {
    let mut bar = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .px(px(16.))
        .py(px(10.))
        .border_b_1()
        .border_color(rgb(theme::BORDER))
        .bg(rgb(theme::SURFACE));

    if show_back {
        let on_action_back = on_action.clone();

        bar = bar.child(
            icon_only("header-back", "go-previous-symbolic", ButtonKind::Ghost)
                .on_click(move |_, _, cx| on_action_back(UiAction::LibraryBack, cx))
        );
    }

    let mut tabs = div()
        .flex()
        .flex_1()
        .items_center()
        .justify_center()
        .gap(px(4.));

    tabs = tabs.child(tab(
        "tab-store",
        "shopping-cart-symbolic",
        store_title,
        page == Page::Store,
        UiAction::SwitchPage(Page::Store),
        on_action.clone()
    ));

    tabs = tabs.child(tab(
        "tab-library",
        "applications-games-symbolic",
        library_title,
        page == Page::Library,
        UiAction::SwitchPage(Page::Library),
        on_action.clone()
    ));

    let on_action_about = on_action.clone();

    bar.child(tabs)
        .child(
            icon_only("header-about", "open-menu-symbolic", ButtonKind::Ghost)
                .on_click(move |_, _, cx| on_action_about(UiAction::ShowAbout, cx))
        )
}

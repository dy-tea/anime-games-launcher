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

//! Folder picker modal with a path text input.

use gpui::{Div, Entity, SharedString, div, prelude::*, px, rgb};

use crate::ui::actions::{UiAction, UiActionHandler};
use crate::ui::components::dialogs::{modal_card, modal_header};
use crate::ui::theme;
use crate::ui::widgets::button::{ButtonKind, button};
use crate::ui::widgets::text_input::TextInput;

pub fn folder_picker(
    title: String,
    input: Entity<TextInput>,
    on_action: UiActionHandler
) -> Div {
    let cancel_action = on_action.clone();
    let confirm_action = on_action;

    let content = div()
        .flex()
        .flex_col()
        .w_full()
        .min_w(px(0.))
        .gap(px(14.))
        .p(px(20.))
        .child(
            div()
                .text_xs()
                .text_color(rgb(theme::TEXT_DIM))
                .child(SharedString::from("Folder path"))
        )
        .child(div().w_full().min_w(px(0.)).child(input))
        .child(
            div()
                .flex()
                .justify_end()
                .gap(px(8.))
                .child(
                    button(
                        "folder-cancel",
                        crate::i18n!("cancel").unwrap_or(String::from("Cancel")),
                        ButtonKind::Secondary
                    )
                    .on_click(move |_, _, cx| {
                        cancel_action(UiAction::FolderPickerCancel, cx);
                    })
                )
                .child(
                    button(
                        "folder-confirm",
                        crate::i18n!("continue").unwrap_or(String::from("Continue")),
                        ButtonKind::Primary
                    )
                    .on_click(move |_, _, cx| {
                        confirm_action(UiAction::FolderPickerConfirm, cx);
                    })
                )
        );

    modal_card(560., modal_header(title, None).child(content))
}

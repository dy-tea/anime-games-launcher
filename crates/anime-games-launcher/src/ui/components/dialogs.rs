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

//! Modal dialogs: overlay frame, error, agreement/confirm, about, portal and
//! toast views.

use gpui::{Div, SharedString, Stateful, div, prelude::*, px, rgb, rgba};

use crate::app::state::{
    PortalButtonStatus, PortalDialogState, StoreGame, ToastState
};
use crate::ui::actions::{UiAction, UiActionHandler};
use crate::ui::theme;
use crate::ui::widgets::button::{ButtonKind, button};

/// Centered modal overlay card.
pub fn modal_backdrop(content: impl IntoElement) -> Div {
    div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(rgba(theme::BACKDROP))
        .occlude()
        .child(content)
}

/// White-ish card frame for modal content.
pub fn modal_card(width: f32, content: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_col()
        .w(px(width))
        .max_h(px(680.))
        .rounded(px(12.))
        .border_1()
        .border_color(rgb(theme::BORDER))
        .bg(rgb(theme::SURFACE))
        .overflow_hidden()
        .child(content)
}

pub fn modal_header(title: String, on_close: Option<UiActionHandler>) -> Div {
    let mut row = div()
        .flex()
        .w_full()
        .min_w(px(0.))
        .items_center()
        .justify_between()
        .gap(px(8.))
        .px(px(20.))
        .py(px(14.))
        .border_b_1()
        .border_color(rgb(theme::BORDER))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .text_lg()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(rgb(theme::TEXT))
                .truncate()
                .child(SharedString::from(title))
        );

    if let Some(on_action) = on_close {
        row = row.child(
            crate::ui::widgets::button::icon_only(
                "modal-close",
                "window-close-symbolic",
                ButtonKind::Ghost
            )
            .on_click(move |_, _, cx| on_action(UiAction::CloseModal, cx))
        );
    }

    div()
        .flex()
        .flex_col()
        .flex_none()
        .w_full()
        .min_w(px(0.))
        .child(row)
}

#[derive(Debug, Clone)]
pub struct ErrorState {
    pub title: String,
    pub body: String,
    pub critical: bool
}

/// Render an error dialog.
pub fn error_dialog(state: ErrorState, on_action: UiActionHandler) -> Div {
    let close_action = on_action.clone();
    let backtrace_action = on_action.clone();

    let content = div()
        .id("error-body")
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.))
        .w_full()
        .min_w(px(0.))
        .gap(px(12.))
        .p(px(20.))
        .overflow_y_scroll()
        .child(
            div()
                .min_w(px(0.))
                .text_base()
                .text_color(rgb(theme::TEXT))
                .child(SharedString::from(state.body))
        )
        .child(
            div()
                .flex()
                .gap(px(8.))
                .justify_end()
                .child(
                    button("error-backtrace", "Backtrace", ButtonKind::Secondary)
                        .on_click(move |_, _, cx| backtrace_action(UiAction::ShowBacktrace, cx))
                )
                .child(
                    button(
                        "error-close",
                        crate::i18n!("close").unwrap_or(String::from("Close")),
                        if state.critical { ButtonKind::Danger } else { ButtonKind::Primary }
                    )
                    .on_click(move |_, _, cx| close_action(UiAction::DismissError, cx))
                )
        );

    modal_card(620., modal_header(state.title, None).child(content))
}

/// Render the backtrace modal.
pub fn backtrace_dialog(text: String, on_action: UiActionHandler) -> Div {
    let close_action = on_action.clone();

    let content = div()
        .id("backtrace-scroll")
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.))
        .w_full()
        .min_w(px(0.))
        .overflow_y_scroll()
        .p(px(20.))
        .gap(px(12.))
        .child(
            div()
                .min_w(px(0.))
                .text_xs()
                .text_color(rgb(theme::TEXT))
                .child(SharedString::from(text))
        )
        .child(
            div()
                .flex()
                .justify_end()
                .child(
                    button(
                        "backtrace-close",
                        crate::i18n!("close").unwrap_or(String::from("Close")),
                        ButtonKind::Primary
                    )
                    .on_click(move |_, _, cx| close_action(UiAction::CloseBacktrace, cx))
                )
        );

    modal_card(860., modal_header(
        crate::i18n!("backtrace").unwrap_or(String::from("Backtrace")),
        Some(on_action)
    ).child(content))
}

/// Render game agreement modal.
pub fn agreement_dialog(game: &StoreGame, on_action: UiActionHandler) -> Div {
    let text = game.agreement.clone().unwrap_or_default();
    let title = game.title.clone();
    let message = crate::i18n!("game_agreement_message", {
        game_title => title,
        agreement => text
    }).unwrap_or(text);

    let decline_action = on_action.clone();
    let agree_action = on_action.clone();
    let game_name = game.name.clone();

    let content = div()
        .id("agreement-scroll")
        .flex()
        .flex_col()
        .flex_1()
        .min_h(px(0.))
        .w_full()
        .min_w(px(0.))
        .overflow_y_scroll()
        .p(px(20.))
        .gap(px(16.))
        .child(
            div()
                .min_w(px(0.))
                .text_sm()
                .text_color(rgb(theme::TEXT))
                .line_height(px(22.))
                .child(SharedString::from(message))
        )
        .child(
            div()
                .flex()
                .gap(px(8.))
                .justify_end()
                .child(
                    button(
                        "agreement-decline",
                        crate::i18n!("game_agreement_disagree").unwrap_or(String::from("Disagree")),
                        ButtonKind::Secondary
                    )
                    .on_click(move |_, _, cx| {
                        decline_action(UiAction::DeclineAgreement, cx);
                    })
                )
                .child(
                    button(
                        "agreement-agree",
                        crate::i18n!("game_agreement_agree").unwrap_or(String::from("Agree")),
                        ButtonKind::Primary
                    )
                    .on_click(move |_, _, cx| {
                        agree_action(UiAction::AddStoreGame(game_name.clone()), cx);
                    })
                )
        );

    modal_card(560., modal_header(
        crate::i18n!("game_agreement_title")
            .unwrap_or(String::from("Game integration agreement")),
        None
    ).child(content))
}

/// Render uninstall-all confirmation.
pub fn confirm_uninstall_dialog(game_title: String, on_action: UiActionHandler) -> Div {
    let cancel_action = on_action.clone();
    let confirm_action = on_action.clone();

    let content = div()
        .flex()
        .flex_col()
        .gap(px(16.))
        .p(px(20.))
        .child(
            div()
                .text_sm()
                .text_color(rgb(theme::TEXT))
                .line_height(px(22.))
                .child(SharedString::from(
                    crate::i18n!("game_components_uninstall_all_approve_dialog_message")
                        .unwrap_or(String::from(
                            "This action will uninstall every game component and delete the game from your library. Do you want to continue?"
                        ))
                ))
        )
        .child(
            div()
                .flex()
                .gap(px(8.))
                .justify_end()
                .child(
                    button(
                        "uninstall-cancel",
                        crate::i18n!("cancel").unwrap_or(String::from("Cancel")),
                        ButtonKind::Secondary
                    )
                    .on_click(move |_, _, cx| {
                        cancel_action(UiAction::CloseModal, cx);
                    })
                )
                .child(
                    button(
                        "uninstall-confirm",
                        crate::i18n!("continue").unwrap_or(String::from("Continue")),
                        ButtonKind::Danger
                    )
                    .on_click(move |_, _, cx| {
                        confirm_action(UiAction::ConfirmUninstallAll, cx);
                    })
                )
        );

    modal_card(520., modal_header(
        crate::i18n!("game_components_uninstall_all_approve_dialog_title")
            .unwrap_or(String::from("Uninstall all game components?")),
        None
    ).child(
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .px(px(20.))
                    .pt(px(16.))
                    .text_base()
                    .text_color(rgb(theme::TEXT))
                    .child(SharedString::from(game_title))
            )
            .child(content)
    ))
}

/// Render portal API dialog.
pub fn portal_dialog(state: PortalDialogState, on_action: UiActionHandler) -> Div {
    let mut buttons = div()
        .flex()
        .flex_wrap()
        .gap(px(8.))
        .justify_end();

    for (index, button_state) in state.buttons.iter().enumerate() {
        let on_action_button = on_action.clone();

        let kind = match button_state.status {
            PortalButtonStatus::Normal => ButtonKind::Secondary,
            PortalButtonStatus::Suggested => ButtonKind::Primary,
            PortalButtonStatus::Dangerous => ButtonKind::Danger
        };

        buttons = buttons.child(
            button(
                SharedString::from(format!("portal-dialog-button-{index}")),
                button_state.label.clone(),
                kind
            )
            .on_click(move |_, _, cx| {
                on_action_button(UiAction::PortalDialogButton(index), cx);
            })
        );
    }

    if state.can_close || state.buttons.is_empty() {
        let on_action_close = on_action.clone();

        buttons = buttons.child(
            button(
                "portal-dialog-close",
                crate::i18n!("close").unwrap_or(String::from("Close")),
                ButtonKind::Secondary
            )
            .on_click(move |_, _, cx| {
                on_action_close(UiAction::PortalDialogClose, cx);
            })
        );
    }

    let content = div()
        .flex()
        .flex_col()
        .w_full()
        .min_w(px(0.))
        .gap(px(16.))
        .p(px(20.))
        .child(
            div()
                .min_w(px(0.))
                .text_sm()
                .text_color(rgb(theme::TEXT))
                .line_height(px(22.))
                .child(SharedString::from(state.message))
        )
        .child(buttons);

    modal_card(560., modal_header(state.title, None).child(content))
}

/// Render about dialog.
pub fn about_dialog(on_action: UiActionHandler) -> Div {
    let version = if *crate::consts::APP_DEBUG && !crate::consts::APP_VERSION.contains('-') {
        format!("{}-dev", crate::consts::APP_VERSION)
    } else {
        crate::consts::APP_VERSION.to_string()
    };

    let close_action = on_action.clone();

    let info = [
        ("Version", version),
        ("Developer", String::from("Nikita Podvirnyi")),
        ("Website", String::from("https://github.com/an-anime-team/anime-games-launcher")),
        ("Support", String::from("https://discord.gg/ck37X6UWBp")),
        ("License", String::from("GPL-3.0-or-later")),
        ("Core", agl_core::VERSION.to_string()),
        ("Packages", agl_packages::VERSION.to_string()),
        ("Runtime", agl_runtime::VERSION.to_string()),
        ("Games", agl_games::VERSION.to_string()),
    ];

    let mut rows = div()
        .flex()
        .flex_col()
        .gap(px(8.));

    for (key, value) in info {
        rows = rows.child(
            div()
                .flex()
                .gap(px(10.))
                .child(
                    div()
                        .w(px(100.))
                        .flex_none()
                        .text_xs()
                        .text_color(rgb(theme::TEXT_DIM))
                        .child(SharedString::from(key))
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::TEXT))
                        .child(SharedString::from(value))
                )
        );
    }

    let content = div()
        .flex()
        .flex_col()
        .gap(px(16.))
        .p(px(20.))
        .child(
            div()
                .text_sm()
                .text_color(rgb(theme::TEXT_DIM))
                .child(SharedString::from("Anime Games Launcher"))
        )
        .child(rows)
        .child(
            div()
                .flex()
                .justify_end()
                .child(
                    button(
                        "about-close",
                        crate::i18n!("close").unwrap_or(String::from("Close")),
                        ButtonKind::Primary
                    )
                    .on_click(move |_, _, cx| close_action(UiAction::CloseModal, cx))
                )
        );

    modal_card(560., modal_header(
        crate::i18n!("about_launcher").unwrap_or(String::from("About launcher")),
        None
    ).child(content))
}

/// Render a toast notification.
pub fn toast_view(state: ToastState, on_action: UiActionHandler) -> Stateful<Div> {
    let mut toast = div()
        .id("toast")
        .flex()
        .items_center()
        .gap(px(12.))
        .px(px(16.))
        .py(px(10.))
        .rounded(theme::RADIUS)
        .border_1()
        .border_color(rgb(theme::BORDER))
        .bg(rgb(theme::SURFACE_HOVER))
        .text_sm()
        .text_color(rgb(theme::TEXT))
        .child(SharedString::from(state.message));

    if let (Some(_id), Some(label)) = (&state.id, &state.action_label) {
        let action = on_action.clone();

        toast = toast.child(
            button("toast-action", label.clone(), ButtonKind::Primary)
                .on_click(move |_, _, cx| action(UiAction::ToastAction, cx))
        );
    }

    let dismiss = on_action;

    toast.on_click(move |_, _, cx| dismiss(UiAction::DismissToast, cx))
}

/// Render a loading status page.
pub fn loading_view(status: String) -> Div {
    div()
        .flex()
        .flex_col()
        .size_full()
        .items_center()
        .justify_center()
        .gap(px(16.))
        .bg(rgb(theme::BG))
        .child(
            div()
                .text_2xl()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(rgb(theme::TEXT))
                .child(SharedString::from(
                    crate::i18n!("loading").unwrap_or(String::from("Loading"))
                ))
        )
        .child(
            div()
                .text_sm()
                .text_color(rgb(theme::TEXT_DIM))
                .child(SharedString::from(status))
        )
}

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

//! Button helpers. Return plain `Div` elements so callers can attach their own
//! click handlers and layout.

use gpui::{
    CursorStyle, Div, SharedString, Stateful, div, prelude::*, px, rgb, svg
};

use crate::ui::assets::icon_path;
use crate::ui::theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    Primary,
    Secondary,
    Danger,
    Warning,
    Ghost
}

impl ButtonKind {
    fn background(self) -> u32 {
        match self {
            Self::Primary   => theme::ACCENT,
            Self::Secondary => theme::SURFACE_ALT,
            Self::Danger    => theme::DANGER,
            Self::Warning   => theme::WARNING,
            Self::Ghost     => theme::SURFACE
        }
    }

    fn hover_background(self) -> u32 {
        match self {
            Self::Primary   => theme::ACCENT_HOVER,
            Self::Secondary => theme::SURFACE_HOVER,
            Self::Danger    => theme::DANGER_HOVER,
            Self::Warning   => theme::WARNING,
            Self::Ghost     => theme::SURFACE_HOVER
        }
    }

    fn text_color(self) -> u32 {
        match self {
            Self::Warning => 0x1b1b1f,
            _ => theme::TEXT
        }
    }
}

fn base(id: impl Into<SharedString>, kind: ButtonKind) -> Stateful<Div> {
    div()
        .id(id.into())
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .px(px(14.))
        .py(px(7.))
        .rounded(theme::RADIUS)
        .border_1()
        .border_color(rgb(theme::BORDER))
        .bg(rgb(kind.background()))
        .text_color(rgb(kind.text_color()))
        .text_sm()
        .cursor(CursorStyle::PointingHand)
        .hover(move |style| style.bg(rgb(kind.hover_background())))
}

/// Simple text button.
pub fn button(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    kind: ButtonKind
) -> Stateful<Div> {
    base(id, kind).child(label.into())
}

/// Button with a leading symbolic icon.
pub fn icon_button(
    id: impl Into<SharedString>,
    icon: &'static str,
    label: impl Into<SharedString>,
    kind: ButtonKind
) -> Stateful<Div> {
    base(id, kind)
        .child(
            svg()
                .path(icon_path(icon))
                .size(px(16.))
                .text_color(rgb(kind.text_color()))
        )
        .child(label.into())
}

/// Square icon-only button.
pub fn icon_only(
    id: impl Into<SharedString>,
    icon: &'static str,
    kind: ButtonKind
) -> Stateful<Div> {
    base(id, kind)
        .p(px(7.))
        .child(
            svg()
                .path(icon_path(icon))
                .size(px(16.))
                .text_color(rgb(kind.text_color()))
        )
}

/// A small pill toggle used by selectors.
pub fn pill(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    selected: bool
) -> Stateful<Div> {
    let bg = if selected { theme::ACCENT } else { theme::SURFACE_ALT };
    let hover_bg = if selected { theme::ACCENT_HOVER } else { theme::SURFACE_HOVER };

    div()
        .id(id.into())
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .px(px(10.))
        .py(px(4.))
        .rounded(px(999.))
        .border_1()
        .border_color(rgb(if selected { theme::ACCENT } else { theme::BORDER }))
        .bg(rgb(bg))
        .text_color(rgb(theme::TEXT))
        .text_xs()
        .cursor(CursorStyle::PointingHand)
        .hover(move |style| style.bg(rgb(hover_bg)))
        .child(label.into())
}

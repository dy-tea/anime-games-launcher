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

//! Resolved image reference and image element helper.

use std::path::PathBuf;

use gpui::{Div, ImageSource, ObjectFit, SharedString, img, prelude::*, px};

use crate::ui::theme;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageRef {
    /// Cached image on the local filesystem.
    Path(PathBuf),
    /// Asset embedded into the binary (e.g. a fallback image).
    Asset(SharedString)
}

impl ImageRef {
    pub fn source(&self) -> ImageSource {
        match self {
            Self::Path(path) => ImageSource::from(path.clone()),
            Self::Asset(name) => ImageSource::from(name.clone())
        }
    }
}

/// Render an image filling the given box with cover fit.
pub fn image(
    image: ImageRef,
    width: f32,
    height: f32
) -> impl IntoElement {
    img(image.source())
        .w(px(width))
        .h(px(height))
        .object_fit(ObjectFit::Cover)
        .rounded(theme::RADIUS)
}

/// Render an image stretched to the parent box.
pub fn image_full(image: ImageRef) -> impl IntoElement {
    img(image.source())
        .size_full()
        .object_fit(ObjectFit::Cover)
        .rounded(theme::RADIUS)
}

/// Empty spacer used for layout alignment.
pub fn spacer() -> Div {
    gpui::div().flex_1()
}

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

//! Embedded application assets for GPUI.

use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};

pub const MISSING_CARD: &str = "images/missing-card.png";
pub const MISSING_BACKGROUND: &str = "images/missing-background.png";
pub const APRIL_FOOLS: &str = "images/april-fools.jpg";
pub const APP_ICON: &str = "images/icon.png";

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        macro_rules! icon {
            ($($name:literal),* $(,)?) => {
                $(
                    if path == concat!("icons/", $name) {
                        return Ok(Some(Cow::Borrowed(
                            include_bytes!(concat!("../../assets/images/icons/", $name)).as_slice()
                        )));
                    }
                )*
            };
        }

        if path == MISSING_CARD {
            return Ok(Some(Cow::Borrowed(
                include_bytes!("../../assets/images/missing-card.png").as_slice()
            )));
        }

        if path == MISSING_BACKGROUND {
            return Ok(Some(Cow::Borrowed(
                include_bytes!("../../assets/images/missing-background.png").as_slice()
            )));
        }

        if path == APRIL_FOOLS {
            return Ok(Some(Cow::Borrowed(
                include_bytes!("../../assets/images/april-fools.jpg").as_slice()
            )));
        }

        if path == APP_ICON {
            return Ok(Some(Cow::Borrowed(
                include_bytes!("../../assets/images/icon.png").as_slice()
            )));
        }

        icon!(
            "applications-games-symbolic.svg",
            "application-x-addon-symbolic.svg",
            "dice3-symbolic.svg",
            "document-save-symbolic.svg",
            "emblem-ok-symbolic.svg",
            "external-link-symbolic.svg",
            "flatpak-symbolic.svg",
            "folder-open-symbolic.svg",
            "globe-symbolic.svg",
            "go-next-symbolic.svg",
            "go-previous-symbolic.svg",
            "input-gaming-symbolic.svg",
            "list-add-symbolic.svg",
            "mail-unread-symbolic.svg",
            "media-playback-start-symbolic.svg",
            "money-symbolic.svg",
            "nudity-symbolic.svg",
            "open-menu-symbolic.svg",
            "settings-symbolic.svg",
            "shopping-cart-symbolic.svg",
            "social-network-symbolic.svg",
            "system-lock-screen-symbolic.svg",
            "system-users-symbolic.svg",
            "user-trash-symbolic.svg",
            "violence-symbolic.svg",
            "window-close-symbolic.svg"
        );

        Ok(None)
    }

    fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}

/// Get asset path of a symbolic icon by name.
pub fn icon_path(name: &str) -> String {
    format!("icons/{name}.svg")
}

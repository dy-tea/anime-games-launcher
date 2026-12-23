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

//! Image cache/download logic. UI-independent.

use std::path::PathBuf;

use agl_core::network::downloader::{Downloader, DownloadOptions};

use crate::cache;
use crate::config;

/// Get the local cache path of an image URL.
pub fn cache_path(url: &str) -> PathBuf {
    cache::get_path(url)
}

/// Make sure the image for the given URL is downloaded and cached.
///
/// Returns path to the cached file, or `None` when the image is not available.
pub async fn ensure_image(url: &str) -> Option<PathBuf> {
    let path = cache_path(url);

    let expired = cache::is_expired(
        &path,
        config::startup().cache_images_duration
    ).await.unwrap_or(true);

    if !expired {
        return Some(path);
    }

    let downloader = Downloader::default();

    let task = downloader.download_with_options(
        url,
        &path,
        DownloadOptions {
            continue_download: false,
            on_update: None,
            on_finish: None
        }
    );

    match task.wait().await {
        Ok(_) => Some(path),
        Err(err) => {
            tracing::warn!(?err, ?url, "failed to download image");

            None
        }
    }
}

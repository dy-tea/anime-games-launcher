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

use std::sync::LazyLock;
use std::fs::File;

use gpui::{
    App, AppContext as _, Bounds, KeyBinding, TitlebarOptions, WindowBounds, WindowOptions,
    px, size
};
use gpui::prelude::*;

use tracing_subscriber::prelude::*;
use tracing_subscriber::filter::*;

pub mod consts;
pub mod utils;
pub mod config;
pub mod cache;
pub mod games;
pub mod app;
pub mod ui;

pub static STARTUP_LANG: LazyLock<agl_locale::unic_langid::LanguageIdentifier> = LazyLock::new(|| {
    config::startup()
        .language()
        .unwrap_or_else(|_| agl_locale::SYSTEM_LANG.clone())
});

/// Custom `i18n` macro based on the `agl-locale`'s one which respects
/// launcher's config file.
///
/// - `i18n("string_key") -> Option<String>`
/// - `i18n("string_key", { arg => "value", ... }) -> Option<String>`
#[macro_export]
macro_rules! i18n {
    ($key:expr) => {
        agl_locale::i18n!($crate::STARTUP_LANG.as_ref(), $key)
            .map(String::from)
    };

    ($key:expr, {$( $arg_key:expr => $arg_value:expr $(,)* )+}) => {
        agl_locale::i18n!(
            $crate::STARTUP_LANG.as_ref(),
            $key,
            {$( $arg_key => $arg_value )+}
        ).map(String::from)
    };
}

#[cfg(feature = "mimalloc")]
#[global_allocator]
static GLOBAL: rustfs_mimalloc::MiMalloc = rustfs_mimalloc::MiMalloc;

fn main() -> anyhow::Result<()> {
    // Setup custom panic handler.
    if !*consts::APP_DEBUG {
        human_panic::setup_panic!(human_panic::metadata!());
    }

    // Include translations file.
    agl_locale::include_i18n!("../assets/locales/interface.toml");
    agl_locale::include_i18n!("../assets/locales/game_tags.toml");
    agl_locale::include_i18n!("../assets/locales/error_messages.toml");

    // Prepare stdout logger.
    let stdout_log = tracing_subscriber::fmt::layer()
        .with_filter({
            filter_fn(|metadata| {
                if metadata.target().starts_with("anime_games_launcher") {
                    return true;
                }

                if metadata.target().starts_with("agl_runtime")
                    || metadata.target().starts_with("agl_games")
                {
                    return metadata.level() != &tracing::Level::TRACE;
                }

                if metadata.target().starts_with("gpui") {
                    return metadata.level() <= &tracing::Level::WARN;
                }

                false
            })
        })
        .with_filter({
            if *consts::APP_DEBUG {
                LevelFilter::TRACE
            } else {
                LevelFilter::WARN
            }
        });

    // Prepare debug files logger.
    if let Some(parent) = consts::DEBUG_FILE.parent() {
        std::fs::create_dir_all(parent)?;
    }

    if let Some(parent) = consts::TRACE_FILE.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let debug_log = tracing_subscriber::fmt::layer()
        .with_writer(File::create(consts::DEBUG_FILE.as_path())?)
        .with_ansi(false)
        .with_filter({
            filter_fn(|metadata| {
                metadata.target().starts_with("anime_games_launcher")
                    || metadata.target().starts_with("agl_")
            })
        });

    let trace_log = tracing_subscriber::fmt::layer()
        .with_writer(File::create(consts::TRACE_FILE.as_path())?)
        .with_ansi(false)
        .with_filter({
            filter_fn(|metadata| {
                if metadata.target().starts_with("librqbit") {
                    return metadata.level() != &tracing::Level::TRACE;
                }

                !metadata.target().starts_with("h2") &&
                !metadata.target().starts_with("hyper_util")
            })
        });

    // Setup loggers.
    tracing_subscriber::registry()
        .with(stdout_log)
        .with(debug_log)
        .with(trace_log)
        .init();

    // Forward `log` crate records (used by GPUI) to tracing.
    let _ = tracing_log::LogTracer::init();

    tracing::info!(
        platform = consts::CURRENT_PLATFORM.to_string(),
        launcher_version = consts::APP_VERSION,
        core_version = agl_core::VERSION,
        packages_version = agl_packages::VERSION,
        runtime_version = agl_runtime::VERSION,
        games_version = agl_games::VERSION,
        "starting application"
    );

    // Check for WINE_CANONICAL_HOLE variable.
    if let Ok(value) = std::env::var("WINE_CANONICAL_HOLE") && !value.is_empty() {
        tracing::warn!("WINE_CANONICAL_HOLE={value} is not supported, please contact <https://github.com/NelloKudo> to fix it");
    }

    // Check that the user is running Linux.
    if consts::CURRENT_PLATFORM.system != agl_games::platform::System::Linux {
        tracing::warn!("you're running non-linux system which is not supported");
    }

    gpui_platform::application()
        .with_assets(ui::assets::Assets)
        .run(|cx: &mut App| {
            use ui::widgets::text_input::{
                Backspace, Copy, Cut, Delete, End, Home, Left, Paste, Right,
                SelectAll, SelectLeft, SelectRight, ShowCharacterPalette
            };

            cx.bind_keys([
                KeyBinding::new("backspace", Backspace, Some("TextInput")),
                KeyBinding::new("delete", Delete, Some("TextInput")),
                KeyBinding::new("left", Left, Some("TextInput")),
                KeyBinding::new("right", Right, Some("TextInput")),
                KeyBinding::new("shift-left", SelectLeft, Some("TextInput")),
                KeyBinding::new("shift-right", SelectRight, Some("TextInput")),
                KeyBinding::new("ctrl-a", SelectAll, Some("TextInput")),
                KeyBinding::new("cmd-a", SelectAll, Some("TextInput")),
                KeyBinding::new("ctrl-v", Paste, Some("TextInput")),
                KeyBinding::new("cmd-v", Paste, Some("TextInput")),
                KeyBinding::new("ctrl-c", Copy, Some("TextInput")),
                KeyBinding::new("cmd-c", Copy, Some("TextInput")),
                KeyBinding::new("ctrl-x", Cut, Some("TextInput")),
                KeyBinding::new("cmd-x", Cut, Some("TextInput")),
                KeyBinding::new("home", Home, Some("TextInput")),
                KeyBinding::new("end", End, Some("TextInput")),
                KeyBinding::new("ctrl-shift-space", ShowCharacterPalette, Some("TextInput"))
            ]);

            let bounds = Bounds::centered(None, size(px(1200.), px(800.)), cx);

            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(900.), px(620.))),
                    app_id: Some(consts::APP_ID.to_string()),
                    titlebar: Some(TitlebarOptions {
                        title: Some("Anime Games Launcher".into()),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                |_, cx| cx.new(ui::root::LauncherView::new)
            )
            .detach_and_log_err(cx);

            cx.activate(true);
        });

    Ok(())
}

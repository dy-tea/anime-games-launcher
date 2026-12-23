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

//! Progress bar and speed graph widgets.

use gpui::{
    Div, PathBuilder, div, canvas, point, prelude::*, px, rgb
};

use crate::ui::theme;

/// Horizontal progress bar with the given fraction in `0.0..=1.0`.
pub fn progress_bar(fraction: f64) -> Div {
    let fraction = fraction.clamp(0.0, 1.0);
    let percent = (fraction * 100.0) as f32;

    div()
        .w_full()
        .h(px(8.))
        .rounded(px(4.))
        .bg(rgb(theme::SURFACE_ALT))
        .overflow_hidden()
        .child(
            div()
                .h_full()
                .w(gpui::relative(percent / 100.0))
                .rounded(px(4.))
                .bg(rgb(theme::ACCENT))
        )
}

/// Draw the speed history graph.
pub fn speed_graph(points: Vec<u64>, width: f32, height: f32) -> Div {
    div()
        .w(px(width))
        .h(px(height))
        .rounded(theme::RADIUS)
        .border_1()
        .border_color(rgb(theme::BORDER))
        .bg(rgb(theme::BG))
        .overflow_hidden()
        .child(
            canvas(
                move |_bounds, _window, _cx| points,
                move |bounds, points, window, _cx| {
                    if points.len() < 2 {
                        return;
                    }

                    let max = points.iter().copied().max().unwrap_or(1).max(1) as f32;

                    let mut stroke = PathBuilder::stroke(px(2.));
                    let mut first = true;

                    let len = points.len();

                    for (index, value) in points.iter().enumerate() {
                        let x = bounds.origin.x
                            + bounds.size.width
                                * (index as f32 / (len - 1) as f32);
                        let fraction = (*value as f32 / max).clamp(0.0, 1.0);
                        let y = bounds.origin.y
                            + bounds.size.height
                                * (1.0 - fraction);

                        let p = point(x, y);

                        if first {
                            stroke.move_to(p);
                            first = false;
                        } else {
                            stroke.line_to(p);
                        }
                    }

                    if let Ok(path) = stroke.build() {
                        window.paint_path(path, rgb(theme::ACCENT));
                    }
                }
            )
            .size_full(),
        )
}

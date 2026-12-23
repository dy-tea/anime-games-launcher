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

//! Pure helpers for operation progress and speed graph calculation.

use std::collections::VecDeque;
use std::time::{Instant, Duration};

pub const GRAPH_POINTS: usize = 60;
const GRAPH_DIFF_INTERVAL: Duration = Duration::from_secs(1);
const GRAPH_DIFF_PRECISION: f64 = 1_000_000.0;
const GRAPH_WMA_SIZE: usize = 5;
const GRAPH_WMA_DIVISOR: f64 = (GRAPH_WMA_SIZE as f64 + 1.0) / 2.0 * (GRAPH_WMA_SIZE as f64);

/// Sliding window of progress speed values shown on the graph.
#[derive(Debug, Clone)]
pub struct SpeedGraph {
    points: VecDeque<u64>,
    last_update: Instant,
    last_fraction: f64,
    wma: [f64; GRAPH_WMA_SIZE]
}

impl Default for SpeedGraph {
    fn default() -> Self {
        Self {
            points: VecDeque::from_iter(std::iter::repeat_n(0, GRAPH_POINTS)),
            last_update: Instant::now(),
            last_fraction: 0.0,
            wma: [0.0; GRAPH_WMA_SIZE]
        }
    }
}

impl SpeedGraph {
    pub fn reset(&mut self) {
        self.points = VecDeque::from_iter(std::iter::repeat_n(0, GRAPH_POINTS));
        self.last_update = Instant::now();
        self.last_fraction = 0.0;
        self.wma = [0.0; GRAPH_WMA_SIZE];
    }

    /// Report new progress fraction. Returns `true` when the graph changed.
    pub fn report(&mut self, fraction: f64) -> bool {
        if self.last_update.elapsed() <= GRAPH_DIFF_INTERVAL {
            return false;
        }

        let mut delta = (fraction - self.last_fraction) * GRAPH_WMA_SIZE as f64;

        for i in 0..(GRAPH_WMA_SIZE - 1) {
            self.wma[i] = self.wma[i + 1];

            delta += self.wma[i] * (i + 1) as f64;
        }

        self.wma[GRAPH_WMA_SIZE - 1] = delta / GRAPH_WMA_DIVISOR;

        self.points.pop_back();
        self.points.push_front(
            (self.wma[GRAPH_WMA_SIZE - 1] * GRAPH_DIFF_PRECISION) as u64
        );

        self.last_update = Instant::now();
        self.last_fraction = fraction;

        true
    }

    /// Current graph points, oldest first.
    pub fn points(&self) -> Vec<u64> {
        self.points.iter().rev().copied().collect()
    }
}

/// Format seconds as `HH:MM:SS`.
pub fn pretty_seconds(mut seconds: u64) -> String {
    let hours = seconds / 3600;

    seconds -= hours * 3600;

    let minutes = seconds / 60;

    seconds -= minutes * 60;

    format!("{hours:02}:{minutes:02}:{seconds:02}")
}

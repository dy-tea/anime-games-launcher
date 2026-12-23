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

use agl_locale::string::LocalizableString;
use agl_locale::unic_langid::LanguageIdentifier;

/// Language identifier used by the launcher.
pub fn language() -> &'static LanguageIdentifier {
    &crate::STARTUP_LANG
}

/// Translate a localizable string into the launcher language.
pub fn tr(value: &LocalizableString) -> String {
    value.translate(language()).to_string()
}

/// Translate a localizable string, or return the given fallback when the
/// value is `None`.
pub fn tr_opt(value: Option<&LocalizableString>) -> Option<String> {
    value.map(tr)
}

/// Translate an interface string key.
pub fn t(key: &str) -> String {
    crate::i18n!(key)
        .map(String::from)
        .unwrap_or_else(|| key.to_string())
}

/// Translate an interface string key with fallback.
pub fn t_or(key: &str, fallback: &str) -> String {
    crate::i18n!(key)
        .map(String::from)
        .unwrap_or_else(|| fallback.to_string())
}

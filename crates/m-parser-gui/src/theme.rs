//! Theme persistence for desktop and WebAssembly builds.
//!
//! Desktop builds store `dark` or `light` under the user's config directory. WebAssembly builds
//! use `localStorage`. Both default to dark when no saved value exists.

#[cfg(not(target_family = "wasm"))]
use std::{fs, path::PathBuf};

#[cfg(not(target_family = "wasm"))]
pub(super) fn theme_path() -> Option<PathBuf> {
    if let Some(config) = std::env::var_os("XDG_CONFIG_HOME").filter(|value| !value.is_empty()) {
        return Some(PathBuf::from(config).join("m-parser-gui").join("theme"));
    }
    if let Some(app_data) = std::env::var_os("APPDATA").filter(|value| !value.is_empty()) {
        return Some(PathBuf::from(app_data).join("m-parser-gui").join("theme"));
    }
    std::env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .map(|home| PathBuf::from(home).join(".config/m-parser-gui/theme"))
}

#[cfg(not(target_family = "wasm"))]
pub(super) fn load_theme() -> bool {
    theme_path()
        .and_then(|path| fs::read_to_string(path).ok())
        .map(|value| value.trim() != "light")
        .unwrap_or(true)
}

#[cfg(not(target_family = "wasm"))]
pub(super) fn save_theme(dark: bool) {
    let Some(path) = theme_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(path, if dark { "dark" } else { "light" });
}

#[cfg(target_family = "wasm")]
const THEME_STORAGE_KEY: &str = "m-parser-gui-theme";

#[cfg(target_family = "wasm")]
pub(super) fn load_theme() -> bool {
    web_sys::window()
        .and_then(|window| window.local_storage().ok().flatten())
        .and_then(|storage| storage.get_item(THEME_STORAGE_KEY).ok().flatten())
        .map(|value| value.trim() != "light")
        .unwrap_or(true)
}

#[cfg(target_family = "wasm")]
pub(super) fn save_theme(dark: bool) {
    let Some(storage) = web_sys::window().and_then(|window| window.local_storage().ok().flatten())
    else {
        return;
    };
    let _ = storage.set_item(THEME_STORAGE_KEY, if dark { "dark" } else { "light" });
}

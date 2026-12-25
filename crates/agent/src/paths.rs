//! Lokasi file konfigurasi dan log.
//!
//! * konfigurasi : `%APPDATA%\abdi\`          (hotkeys.toml, nanti combos.toml, config.toml)
//! * log agen    : `%LOCALAPPDATA%\abdi\logs\`

use std::path::PathBuf;

pub fn config_dir() -> PathBuf {
    dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join("abdi")
}

pub fn log_dir() -> PathBuf {
    dirs::data_local_dir().unwrap_or_else(|| PathBuf::from(".")).join("abdi").join("logs")
}

pub fn hotkeys_file() -> PathBuf {
    config_dir().join("hotkeys.toml")
}

pub fn snippets_file() -> PathBuf {
    config_dir().join("snippets.toml")
}

/// Buat folder konfigurasi dan `hotkeys.toml` bawaan bila belum ada.
/// Mengembalikan `true` bila file baru dibuat.
pub fn ensure_default_config() -> std::io::Result<bool> {
    let dir = config_dir();
    std::fs::create_dir_all(&dir)?;
    let file = hotkeys_file();
    if file.exists() {
        return Ok(false);
    }
    std::fs::write(&file, abdi_core::config::DEFAULT_HOTKEYS_TOML)?;
    Ok(true)
}

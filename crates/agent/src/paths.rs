//! Lokasi file konfigurasi dan log.
//!
//! * konfigurasi : `%APPDATA%\abdi\`          (abdi.toml, hotkeys.toml, snippets.toml, netmon.toml)
//! * log agen    : `%LOCALAPPDATA%\abdi\logs\`
//! * riwayat net : `%LOCALAPPDATA%\abdi\netmon\`  (CSV harian + state.toml)
//!
//! Riwayat kecepatan jaringan sengaja di LocalAppData (bukan Roaming) agar tidak
//! ikut tersinkronisasi antar mesin.

use abdi_core::lang::Lang;
use std::path::PathBuf;

pub fn config_dir() -> PathBuf {
    dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join("abdi")
}

pub fn log_dir() -> PathBuf {
    dirs::data_local_dir().unwrap_or_else(|| PathBuf::from(".")).join("abdi").join("logs")
}

pub fn abdi_file() -> PathBuf {
    config_dir().join("abdi.toml")
}

pub fn hotkeys_file() -> PathBuf {
    config_dir().join("hotkeys.toml")
}

pub fn snippets_file() -> PathBuf {
    config_dir().join("snippets.toml")
}

pub fn netmon_config_file() -> PathBuf {
    config_dir().join("netmon.toml")
}

pub fn netmon_dir() -> PathBuf {
    dirs::data_local_dir().unwrap_or_else(|| PathBuf::from(".")).join("abdi").join("netmon")
}

pub fn netmon_state_file() -> PathBuf {
    netmon_dir().join("state.toml")
}

pub fn plugins_file() -> PathBuf {
    config_dir().join("plugins.toml")
}

/// Buat folder konfigurasi dan `hotkeys.toml` bawaan bila belum ada.
/// Mengembalikan `true` bila file baru dibuat. Isi bawaan mengikuti bahasa UI.
pub fn ensure_default_config(lang: Lang) -> std::io::Result<bool> {
    let dir = config_dir();
    std::fs::create_dir_all(&dir)?;
    let file = hotkeys_file();
    if file.exists() {
        return Ok(false);
    }
    std::fs::write(&file, abdi_core::config::default_hotkeys_toml(lang))?;
    Ok(true)
}

/// Buat `abdi.toml` bawaan bila belum ada. Mengembalikan `true` bila file baru dibuat.
pub fn ensure_default_abdi_config() -> std::io::Result<bool> {
    std::fs::create_dir_all(config_dir())?;
    let file = abdi_file();
    if file.exists() {
        return Ok(false);
    }
    std::fs::write(&file, abdi_core::config::DEFAULT_ABDI_TOML)?;
    Ok(true)
}

/// Buat `netmon.toml` bawaan bila belum ada (dan folder riwayat).
/// Mengembalikan `true` bila file baru dibuat.
pub fn ensure_default_netmon_config() -> std::io::Result<bool> {
    std::fs::create_dir_all(config_dir())?;
    std::fs::create_dir_all(netmon_dir())?;
    let file = netmon_config_file();
    if file.exists() {
        return Ok(false);
    }
    std::fs::write(&file, crate::netstore::DEFAULT_NETMON_TOML)?;
    Ok(true)
}

/// Buat `plugins.toml` bawaan bila belum ada (isi: contoh dikomentari).
/// Mengembalikan `true` bila file baru dibuat.
pub fn ensure_default_plugins_config() -> std::io::Result<bool> {
    std::fs::create_dir_all(config_dir())?;
    let file = plugins_file();
    if file.exists() {
        return Ok(false);
    }
    std::fs::write(&file, abdi_core::plugin::DEFAULT_PLUGINS_TOML)?;
    Ok(true)
}

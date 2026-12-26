//! Lokasi file konfigurasi dan log.
//!
//! * konfigurasi : `%APPDATA%\abdi\`          (hotkeys.toml, snippets.toml, netmon.toml)
//! * log agen    : `%LOCALAPPDATA%\abdi\logs\`
//! * riwayat net : `%LOCALAPPDATA%\abdi\netmon\`  (CSV harian + state.toml)
//!
//! Riwayat kecepatan jaringan sengaja di LocalAppData (bukan Roaming) agar tidak
//! ikut tersinkronisasi antar mesin.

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

pub fn netmon_config_file() -> PathBuf {
    config_dir().join("netmon.toml")
}

pub fn netmon_dir() -> PathBuf {
    dirs::data_local_dir().unwrap_or_else(|| PathBuf::from(".")).join("abdi").join("netmon")
}

pub fn netmon_state_file() -> PathBuf {
    netmon_dir().join("state.toml")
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

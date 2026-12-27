//! Abdi: agen latar belakang (tray) untuk Windows 11.
//!
//! MVP-A: hotkey global + transformasi clipboard + penyisipan teks bervariabel
//! (pengganti skrip AutoHotkey). Berikutnya: text expander (pengganti Beeftext)
//! dan monitor file dengan log terenkripsi.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]

mod logging;
mod paths;

#[cfg(windows)]
mod actions;
#[cfg(windows)]
mod app;
#[cfg(windows)]
mod chart;
#[cfg(windows)]
mod expander;
#[cfg(windows)]
mod gdi;
#[cfg(windows)]
mod lang;
#[cfg(windows)]
mod net;
#[cfg(windows)]
mod netstore;
#[cfg(windows)]
mod panic;
#[cfg(windows)]
mod picker;
#[cfg(windows)]
mod sys;
#[cfg(windows)]
mod widget;

#[cfg(windows)]
fn main() {
    if let Err(e) = app::run() {
        tracing::error!("fatal: {e:#}");
        sys::message_box("Abdi - galat", &format!("{e:#}"));
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Abdi hanya berjalan di Windows.");
    std::process::exit(1);
}

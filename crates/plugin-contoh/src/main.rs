//! Plugin contoh Abdi: data baterai untuk widget + aksi "detail".
//!
//! Contoh plugin Tingkat 1 (subprocess): bicara JSON-lines via stdin/stdout,
//! tanpa admin (Windows power API terbaca proses biasa). Rancangan protokol:
//! `docs/desain-0.5.0-plugin.md`. Alur:
//!
//! 1. start → tulis handshake (deklarasi field widget + aksi)
//! 2. tiap 5 detik → tulis `{"sample":{"batt":N}}`
//! 3. Abdi minta aksi → tulis `{"exec":{...}}` di stdin → jawab `exec_reply`
//! 4. stdin EOF (Abdi mati/muat ulang) → plugin keluar
//!
//! Widget menampilkan baris "Battery NN%" di bawah kecepatan up/down; aksi
//! `detail` (picker/hotkey) menampilkan status pengisian lewat toast.
//!
//! Tanpa console: `windows_subsystem = "windows"` — Abdi juga menjalankan
//! plugin dengan CREATE_NO_WINDOW, jadi tidak pernah ada jendela kosong.
//! Output tetap mengalir lewat pipa stdio, bukan layar.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use abdi_core::plugin::{ExecReqMsg, Handshake};
use std::io::{BufRead, Write};
use std::time::Duration;

/// Deklarasi diri plugin — WAJIB satu baris (protokol = JSON-lines per baris).
/// Field widget: satu baris "Battery NN%" warna amber.
const HANDSHAKE: &str = r##"{"v":1,"id":"batt","name":"Battery","data":{"period_ms":5000,"fields":[{"key":"batt","label":"Battery","unit":"%","decimals":0,"color":"#F59E0B"}]},"actions":[{"id":"detail","label":"Battery detail"}]}"##;

fn main() {
    // Jaga-jaga: handshake bawaan harus selalu lolos validasi protokol.
    if Handshake::parse(HANDSHAKE).is_err() {
        eprintln!("handshake bawaan tidak valid");
        std::process::exit(1);
    }
    cetak(HANDSHAKE);

    // Thread sampel: satu baris tiap 5 detik (sesuai period_ms handshake).
    std::thread::spawn(|| loop {
        if let Some((persen, _ac)) = baca_baterai() {
            let baris = serde_json::json!({ "sample": { "batt": persen as f64 } });
            cetak(&baris.to_string());
        }
        std::thread::sleep(Duration::from_secs(5));
    });

    // Thread utama: layani permintaan exec dari Abdi. stdin EOF = keluar.
    let stdin = std::io::stdin();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let Ok(req) = serde_json::from_str::<ExecReqMsg>(line.trim()) else { continue };
        let teks = match req.exec.id.as_str() {
            "detail" => match baca_baterai() {
                Some((persen, true)) => format!("AC plugged in, {persen}%"),
                Some((persen, false)) => format!("On battery, {persen}%"),
                None => "Battery status unknown".to_string(),
            },
            lain => format!("unknown action '{lain}'"),
        };
        let jawab = serde_json::json!({
            "exec_reply": { "rid": req.exec.rid, "ok": true, "text": teks }
        });
        cetak(&jawab.to_string());
    }
}

/// Tulis satu baris protokol + flush (wajib: Abdi membaca per baris).
fn cetak(s: &str) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{s}");
    let _ = out.flush();
}

/// (persen baterai, AC tercolok) — `None` bila tidak diketahui.
#[cfg(windows)]
fn baca_baterai() -> Option<(u8, bool)> {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    unsafe {
        let mut s: SYSTEM_POWER_STATUS = std::mem::zeroed();
        if GetSystemPowerStatus(&mut s) == 0 {
            return None;
        }
        // 255 = tidak diketahui; 1 = AC online, 0 = baterai
        if s.BatteryLifePercent == 255 {
            return None;
        }
        let ac = match s.ACLineStatus {
            1 => true,
            0 => false,
            _ => return None,
        };
        Some((s.BatteryLifePercent, ac))
    }
}

#[cfg(not(windows))]
fn baca_baterai() -> Option<(u8, bool)> {
    None
}

//! Agen tray: ikon + menu, registrasi hotkey, dan loop pesan Win32.
//!
//! Semua objek UI (tray, hotkey manager) dibuat dan dipakai di thread utama, yang juga
//! menjalankan message loop (`sys::pump_messages`). Aksi dieksekusi di thread terpisah
//! agar loop tidak tertahan.

use crate::{actions, expander, logging, paths, sys};
use abdi_core::{keys, Action, HotkeysFile};
use anyhow::{anyhow, Context as _};
use global_hotkey::{
    hotkey::{Code, HotKey, Modifiers},
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
};
use std::{
    collections::HashMap,
    str::FromStr,
    sync::atomic::{AtomicBool, Ordering},
};
use tray_icon::{
    menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem},
    Icon, TrayIcon, TrayIconBuilder,
};

const APP_NAME: &str = "Abdi";
const MUTEX_NAME: &str = "Local\\Abdi.Agent.Singleton";
const AUTOSTART_VALUE: &str = "Abdi";

/// Mencegah aksi menumpuk (mis. tombol ditahan sehingga hotkey berulang).
static BUSY: AtomicBool = AtomicBool::new(false);

pub fn run() -> anyhow::Result<()> {
    let _log_guard = logging::init().ok(); // tanpa log pun agen tetap jalan
    tracing::info!("Abdi {} mulai", env!("CARGO_PKG_VERSION"));

    let Some(_single) = sys::SingleInstance::acquire(MUTEX_NAME) else {
        sys::message_box(APP_NAME, "Abdi sudah berjalan (lihat ikon di area tray).");
        return Ok(());
    };

    if paths::ensure_default_config().context("tidak bisa menyiapkan folder konfigurasi")? {
        tracing::info!("hotkeys.toml bawaan dibuat di {}", paths::config_dir().display());
    }

    load_snippets(); // ekspansi teks siap sebelum menu dibangun

    // ---- tray ----------------------------------------------------------------
    let item_pause = CheckMenuItem::new("Jeda hotkey", true, false, None);
    let item_expander = CheckMenuItem::new("Ekspansi otomatis (snippet)", true, expander::is_enabled(), None);
    let item_reload = MenuItem::new("Muat ulang konfigurasi", true, None);
    let item_edit = MenuItem::new("Edit hotkeys.toml (Notepad)", true, None);
    let item_folder = MenuItem::new("Buka folder konfigurasi", true, None);
    let item_autostart =
        CheckMenuItem::new("Jalankan saat login", true, sys::autostart_enabled(AUTOSTART_VALUE), None);
    let item_about = MenuItem::new("Tentang Abdi", true, None);
    let item_quit = MenuItem::new("Keluar", true, None);

    let menu = Menu::new();
    menu.append_items(&[
        &item_pause,
        &item_reload,
        &PredefinedMenuItem::separator(),
        &item_edit,
        &item_folder,
        &item_autostart,
        &item_expander,
        &PredefinedMenuItem::separator(),
        &item_about,
        &item_quit,
    ])?;

    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("Abdi - aktif")
        .with_icon(make_icon(true))
        .build()
        .context("tidak bisa membuat ikon tray")?;

    // ---- hotkey --------------------------------------------------------------
    let mut hk = Hotkeys::new()?;
    match read_config() {
        Ok(cfg) => {
            hk.config = cfg;
            report_failures(hk.apply());
        }
        Err(e) => {
            tracing::error!("{e}");
            notify("Konfigurasi bermasalah", &format!("{e}\n\nAbdi berjalan tanpa hotkey sampai konfigurasi diperbaiki (menu tray -> Muat ulang konfigurasi)."));
        }
    }

    // ---- text expander ---------------------------------------------------------
    if let Err(e) = expander::install() {
        tracing::error!("{e}");
        notify("Text expander gagal", &format!("{e}\n\nHotkey tetap berfungsi."));
    }

    // ---- loop ----------------------------------------------------------------
    let mut quit = false;
    while !quit && sys::pump_messages(50) {
        while let Ok(ev) = MenuEvent::receiver().try_recv() {
            let id = ev.id();
            if id == item_quit.id() {
                quit = true;
            } else if id == item_pause.id() {
                hk.paused = !hk.paused;
                item_pause.set_checked(hk.paused);
                report_failures(hk.apply());
                set_tray_state(&tray, !hk.paused);
                tracing::info!("hotkey {}", if hk.paused { "dijeda" } else { "dilanjutkan" });
            } else if id == item_reload.id() {
                match read_config() {
                    Ok(cfg) => {
                        hk.config = cfg;
                        let failures = hk.apply();
                        tracing::info!("konfigurasi dimuat ulang ({} hotkey aktif)", hk.registered.len());
                        if failures.is_empty() {
                            notify(APP_NAME, &format!("Konfigurasi dimuat ulang: {} hotkey aktif.", hk.registered.len()));
                        } else {
                            report_failures(failures);
                        }
                    }
                    Err(e) => {
                        tracing::error!("{e}");
                        notify("Konfigurasi bermasalah", &format!("{e}\n\nKonfigurasi sebelumnya tetap dipakai."));
                    }
                }
                load_snippets();
            } else if id == item_edit.id() {
                spawn_quietly("notepad.exe", &paths::hotkeys_file().to_string_lossy());
            } else if id == item_folder.id() {
                spawn_quietly("explorer.exe", &paths::config_dir().to_string_lossy());
            } else if id == item_autostart.id() {
                let want = !sys::autostart_enabled(AUTOSTART_VALUE);
                let exe = std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
                match sys::set_autostart(AUTOSTART_VALUE, &exe, want) {
                    Ok(()) => tracing::info!("autostart {}", if want { "aktif" } else { "nonaktif" }),
                    Err(e) => {
                        tracing::error!("autostart: {e:#}");
                        notify("Autostart gagal", &format!("{e:#}"));
                    }
                }
                item_autostart.set_checked(sys::autostart_enabled(AUTOSTART_VALUE));
            } else if id == item_expander.id() {
                expander::set_enabled(!expander::is_enabled());
                item_expander.set_checked(expander::is_enabled());
            } else if id == item_about.id() {
                let _ = actions::execute(&Action::About);
            }
        }

        while let Ok(ev) = GlobalHotKeyEvent::receiver().try_recv() {
            if ev.state() != HotKeyState::Pressed {
                continue;
            }
            if let Some(action) = hk.actions.get(&ev.id()).cloned() {
                dispatch(action);
            }
        }
    }

    hk.clear();
    expander::unhook();
    tracing::info!("Abdi berhenti");
    Ok(())
}

/// Baca `snippets.toml` dan terapkan ke expander. File yang hilang dibuat
/// bawaan (ekspansi idle sampai ada snippet); galat parse mematikan ekspansi
/// agar ketikan normal tidak pernah terganggu.
fn load_snippets() {
    let path = paths::snippets_file();
    let src = match std::fs::read_to_string(&path) {
        Ok(s) => Some(s),
        Err(_) => match std::fs::write(&path, abdi_core::snippet::DEFAULT_SNIPPETS_TOML) {
            Ok(()) => {
                tracing::info!("snippets.toml bawaan dibuat di {}", paths::config_dir().display());
                Some(abdi_core::snippet::DEFAULT_SNIPPETS_TOML.to_string())
            }
            Err(e) => {
                tracing::error!("tidak bisa membuat snippets.toml: {e}");
                None
            }
        },
    };
    let Some(src) = src else {
        expander::apply(false, Vec::new());
        return;
    };
    match abdi_core::snippet::SnippetsFile::parse(&src) {
        Ok(f) => {
            let aktif = f.snippets.iter().filter(|s| s.enabled).count();
            tracing::info!("expander: {} snippet aktif (ekspansi {})", aktif, if f.enabled { "on" } else { "off" });
            expander::apply(f.enabled && aktif > 0, f.snippets);
        }
        Err(e) => {
            tracing::error!("snippets.toml: {e}");
            expander::apply(false, Vec::new());
            notify(
                "snippets.toml bermasalah",
                &format!("{e}\n\nEkspansi teks dimatikan sampai file diperbaiki (menu tray -> Muat ulang konfigurasi)."),
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Hotkey registry
// ---------------------------------------------------------------------------

struct Hotkeys {
    manager: GlobalHotKeyManager,
    config: HotkeysFile,
    paused: bool,
    registered: Vec<HotKey>,
    actions: HashMap<u32, Action>,
}

impl Hotkeys {
    fn new() -> anyhow::Result<Self> {
        Ok(Self {
            manager: GlobalHotKeyManager::new().map_err(|e| anyhow!("tidak bisa membuat hotkey manager: {e}"))?,
            config: HotkeysFile::default(),
            paused: false,
            registered: Vec::new(),
            actions: HashMap::new(),
        })
    }

    fn clear(&mut self) {
        if !self.registered.is_empty() {
            let _ = self.manager.unregister_all(&self.registered);
        }
        self.registered.clear();
        self.actions.clear();
    }

    /// Daftarkan ulang semua hotkey dari `config` (kosong bila dijeda).
    /// Mengembalikan daftar hotkey yang gagal didaftarkan.
    fn apply(&mut self) -> Vec<String> {
        self.clear();
        if self.paused {
            return Vec::new();
        }
        let mut failures = Vec::new();
        for entry in self.config.hotkeys.iter().filter(|h| h.enabled) {
            let result = keys::parse(&entry.keys)
                .map_err(|e| anyhow!("{e}"))
                .and_then(|spec| to_hotkey(&spec))
                .and_then(|hotkey| {
                    self.manager.register(hotkey).map_err(|e| anyhow!("{e}"))?;
                    Ok(hotkey)
                });
            match result {
                Ok(hotkey) => {
                    self.actions.insert(hotkey.id(), entry.action.clone());
                    self.registered.push(hotkey);
                }
                Err(e) => failures.push(format!("{} ({e})", entry.keys)),
            }
        }
        failures
    }
}

fn to_hotkey(spec: &keys::KeySpec) -> anyhow::Result<HotKey> {
    let mut mods = Modifiers::empty();
    if spec.ctrl {
        mods |= Modifiers::CONTROL;
    }
    if spec.shift {
        mods |= Modifiers::SHIFT;
    }
    if spec.alt {
        mods |= Modifiers::ALT;
    }
    if spec.win {
        mods |= Modifiers::SUPER;
    }
    let code = Code::from_str(&spec.code).map_err(|_| anyhow!("kode tombol tidak dikenal: {}", spec.code))?;
    Ok(HotKey::new(Some(mods), code))
}

fn read_config() -> Result<HotkeysFile, String> {
    let path = paths::hotkeys_file();
    let src = std::fs::read_to_string(&path).map_err(|e| format!("Tidak bisa membaca {}: {e}", path.display()))?;
    HotkeysFile::parse(&src).map_err(|e| format!("{}: {e}", path.display()))
}

fn report_failures(failures: Vec<String>) {
    if failures.is_empty() {
        return;
    }
    tracing::warn!("hotkey gagal didaftarkan: {failures:?}");
    notify(
        "Sebagian hotkey gagal didaftarkan",
        &format!(
            "{}\n\nKemungkinan kombinasi itu sedang dipakai program lain (mis. AutoHotkey atau Beeftext). \
             Tutup programnya lalu pilih \"Muat ulang konfigurasi\".",
            failures.join("\n")
        ),
    );
}

/// Dialog di thread terpisah supaya message loop tidak terblokir.
fn notify(title: &str, text: &str) {
    let (t, c) = (title.to_string(), text.to_string());
    std::thread::spawn(move || sys::message_box(&t, &c));
}

fn spawn_quietly(program: &str, arg: &str) {
    if let Err(e) = std::process::Command::new(program).arg(arg).spawn() {
        tracing::error!("gagal menjalankan {program}: {e}");
    }
}

fn dispatch(action: Action) {
    if BUSY.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire).is_err() {
        return; // aksi sebelumnya masih berjalan
    }
    std::thread::spawn(move || {
        if let Err(e) = actions::execute(&action) {
            tracing::error!("aksi gagal: {e:#}");
        }
        BUSY.store(false, Ordering::Release);
    });
}

// ---------------------------------------------------------------------------
// Ikon tray (digambar dengan kode, tanpa file aset)
// ---------------------------------------------------------------------------

fn set_tray_state(tray: &TrayIcon, active: bool) {
    let _ = tray.set_icon(Some(make_icon(active)));
    let _ = tray.set_tooltip(Some(if active { "Abdi - aktif" } else { "Abdi - dijeda" }));
}

/// Lingkaran berwarna dengan huruf "A" putih. Hijau-teal = aktif, abu-abu = dijeda.
fn make_icon(active: bool) -> Icon {
    const N: u32 = 32;
    let (r, g, b) = if active { (15u8, 118u8, 110u8) } else { (107u8, 114u8, 128u8) };
    let mut rgba = vec![0u8; (N * N * 4) as usize];
    let c = (N as f32 - 1.0) / 2.0;

    for y in 0..N {
        for x in 0..N {
            let (fx, fy) = (x as f32, y as f32);
            let dist = ((fx - c).powi(2) + (fy - c).powi(2)).sqrt();
            let alpha = (15.5 - dist).clamp(0.0, 1.0); // tepi lingkaran halus
            if alpha <= 0.0 {
                continue;
            }
            // huruf A
            let mut white = false;
            if (7.0..=25.0).contains(&fy) {
                let t = (fy - 7.0) / 18.0;
                let half = 0.8 + t * 7.5;
                let (left, right) = (c - half, c + half);
                white = (fx - left).abs() <= 1.3 || (fx - right).abs() <= 1.3;
                if (18.0..=20.5).contains(&fy) && fx >= left && fx <= right {
                    white = true;
                }
            }
            let i = ((y * N + x) * 4) as usize;
            let (pr, pg, pb) = if white { (255, 255, 255) } else { (r, g, b) };
            rgba[i] = pr;
            rgba[i + 1] = pg;
            rgba[i + 2] = pb;
            rgba[i + 3] = (alpha * 255.0) as u8;
        }
    }
    Icon::from_rgba(rgba, N, N).expect("ukuran ikon valid")
}

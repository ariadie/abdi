//! Agen tray: ikon + menu, registrasi hotkey, dan loop pesan Win32.
//!
//! Semua objek UI (tray, hotkey manager) dibuat dan dipakai di thread utama, yang juga
//! menjalankan message loop (`sys::pump_messages`). Aksi dieksekusi di thread terpisah
//! agar loop tidak tertahan.

use crate::{
    actions, chart, expander, lang, logging, net, netstore, paths, picker, plugins, settings, sys,
    toast, widget,
};
use abdi_core::lang::fill;
use abdi_core::netmon::{fmt_speed_unit, patch_enabled};
use abdi_core::{keys, Action, AbdiConfig, HotkeysFile, PickerEntry};
use anyhow::{anyhow, Context as _};
use global_hotkey::{
    hotkey::{Code, HotKey, Modifiers},
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
};
use netstore::{NetState, NetmonConfig};
use std::{
    collections::{HashMap, HashSet},
    str::FromStr,
    sync::{atomic::Ordering, Arc},
    time::{Duration, Instant},
};
use tray_icon::{
    menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem},
    Icon, TrayIcon, TrayIconBuilder,
};
use windows_sys::Win32::Foundation::HWND;

const APP_NAME: &str = "Abdi";
const MUTEX_NAME: &str = "Local\\Abdi.Agent.Singleton";
const AUTOSTART_VALUE: &str = "Abdi";

pub fn run() -> anyhow::Result<()> {
    let _log_guard = logging::init().ok(); // tanpa log pun agen tetap jalan
    tracing::info!("Abdi {} mulai", env!("CARGO_PKG_VERSION"));
    // Jendela widget/grafik digambar sendiri (GDI): sadar DPI agar teks tidak buram.
    unsafe {
        windows_sys::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(
            windows_sys::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        );
    }

    let mut single = sys::SingleInstance::acquire(MUTEX_NAME);
    if single.is_none() && std::env::var("ABDI_RESTART").is_ok() {
        // Restart dari menu tray: instans lama masih menutup (flush CSV, dll.) —
        // tunggu mutex dilepas, maksimal ~4 detik.
        for _ in 0..20 {
            std::thread::sleep(std::time::Duration::from_millis(200));
            single = sys::SingleInstance::acquire(MUTEX_NAME);
            if single.is_some() {
                break;
            }
        }
    }
    let Some(_single) = single else {
        sys::message_box(APP_NAME, "Abdi sudah berjalan (lihat ikon di area tray).");
        return Ok(());
    };
    // ---- bahasa UI (abdi.toml) — sebelum semua teks dibangun -----------------
    let abdi_cfg = load_abdi_config();
    lang::init(abdi_cfg.lang);
    if paths::ensure_default_abdi_config().unwrap_or(false) {
        tracing::info!("abdi.toml bawaan dibuat di {}", paths::config_dir().display());
    }
    if paths::ensure_default_config(abdi_cfg.lang).context("tidak bisa menyiapkan folder konfigurasi")? {
        tracing::info!("hotkeys.toml bawaan dibuat di {}", paths::config_dir().display());
    }

    load_snippets(); // ekspansi teks siap sebelum menu dibangun

    // ---- monitor kecepatan jaringan -------------------------------------------
    if paths::ensure_default_netmon_config().unwrap_or(false) {
        tracing::info!("netmon.toml bawaan dibuat di {}", paths::config_dir().display());
    }
    let mut net_cfg = load_netmon_config();
    let net_state = NetState::load(&paths::netmon_state_file());
    let shared = Arc::new(net::NetShared::new(net_cfg.enabled));
    let mut sampler = Some(start_sampler(&shared, &net_cfg));

    // ---- plugin eksternal (plugins.toml) ---------------------------------------
    if paths::ensure_default_plugins_config().unwrap_or(false) {
        tracing::info!("plugins.toml bawaan dibuat di {}", paths::config_dir().display());
    }
    let plugin_shared = plugins::start();

    let widget_hwnd: Option<HWND> =
        match widget::create(shared.clone(), plugin_shared.clone(), &net_cfg, &net_state) {
            Ok(h) => Some(h),
            Err(e) => {
                tracing::error!("widget: {e:#}");
                None
            }
        };
    let mut widget_visible = net_state.widget_visible.unwrap_or(net_cfg.widget.show);
    if let Some(h) = widget_hwnd {
        if widget_visible {
            widget::show_window(h);
        }
    }

    // ---- tray ----------------------------------------------------------------
    let t = lang::t();
    let item_pause = CheckMenuItem::new(t.menu_pause, true, false, None);
    let item_picker = MenuItem::new(t.menu_picker, true, None);
    let item_settings = MenuItem::new(t.menu_settings, true, None);
    let item_expander = CheckMenuItem::new(t.menu_expander, true, expander::is_enabled(), None);
    let item_reload = MenuItem::new(t.menu_reload, true, None);
    let item_record = CheckMenuItem::new(t.menu_record, true, net_cfg.enabled, None);
    let item_widget = CheckMenuItem::new(t.menu_widget, true, widget_visible, None);
    let item_graph = MenuItem::new(t.menu_graph, true, None);
    let item_netfolder = MenuItem::new(t.menu_netfolder, true, None);
    let item_edit = MenuItem::new(t.menu_edit, true, None);
    let item_folder = MenuItem::new(t.menu_folder, true, None);
    let item_autostart =
        CheckMenuItem::new(t.menu_autostart, true, sys::autostart_enabled(AUTOSTART_VALUE), None);
    let item_about = MenuItem::new(t.menu_about, true, None);
    let item_restart = MenuItem::new(t.menu_restart, true, None);
    let item_quit = MenuItem::new(t.menu_quit, true, None);

    let menu = Menu::new();
    menu.append_items(&[
        &item_pause,
        &item_picker,
        &item_expander,
        &PredefinedMenuItem::separator(),
        &item_record,
        &item_widget,
        &item_graph,
        &item_netfolder,
        &PredefinedMenuItem::separator(),
        &item_settings,
        &item_reload,
        &item_edit,
        &item_folder,
        &PredefinedMenuItem::separator(),
        &item_autostart,
        &item_restart,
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

    // Jendela toast tersembunyi untuk umpan balik non-modal (mis. aksi timer).
    toast::create();

    // ---- hotkey --------------------------------------------------------------
    let mut hk = Hotkeys::new()?;
    match read_config() {
        Ok(cfg) => {
            hk.config = cfg;
            report_failures(hk.apply());
        }
        Err(e) => {
            tracing::error!("{e}");
            let t = lang::t();
            notify(t.err_cfg_title, &format!("{e}\n\n{}", t.cfg_startup_note));
        }
    }

    // ---- text expander ---------------------------------------------------------
    if let Err(e) = expander::install() {
        tracing::error!("{e}");
        let t = lang::t();
        notify(t.expander_fail_title, &format!("{e}\n\n{}", t.expander_fail_note));
    }

    // ---- loop ----------------------------------------------------------------
    // Flag dev: buka dialog Pengaturan langsung saat start (untuk pengujian UI).
    if std::env::args().any(|a| a == "--settings") {
        settings::open();
    }
    let mut quit = false;
    let mut last_tip = Instant::now() - Duration::from_secs(5);
    while !quit && sys::pump_messages(50) {
        // Permintaan dari widget (klik ganda / klik kanan).
        if widget::take_open_chart() {
            chart::open(&net_cfg);
        }
        if widget::take_hide_request() {
            if let Some(h) = widget_hwnd {
                widget::hide_window(h);
            }
            widget_visible = false;
            item_widget.set_checked(false);
            save_widget_visible(false);
        }
        if settings::take_apply_request() {
            reload_all(&mut hk, &mut net_cfg, &shared, &mut sampler, widget_hwnd, &item_record);
        }

        // Tooltip tray: kecepatan saat ini (diperbarui tiap 2 detik).
        if last_tip.elapsed() >= Duration::from_secs(2) {
            last_tip = Instant::now();
            let tip = if hk.paused {
                lang::t().tip_paused.to_string()
            } else {
                let (d, u) = shared.snapshot();
                format!("Abdi — ↓ {} ↑ {}", fmt_speed_unit(d, net_cfg.unit), fmt_speed_unit(u, net_cfg.unit))
            };
            let _ = tray.set_tooltip(Some(&tip));
        }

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
            } else if id == item_picker.id() {
                picker::toggle();
            } else if id == item_settings.id() {
                settings::open();
            } else if id == item_reload.id() {
                reload_all(&mut hk, &mut net_cfg, &shared, &mut sampler, widget_hwnd, &item_record);
            } else if id == item_record.id() {
                let want = !net_cfg.enabled;
                net_cfg.enabled = want;
                shared.recording.store(want, Ordering::Release);
                item_record.set_checked(want);
                persist_enabled(want);
                tracing::info!("netmon: rekam riwayat {}", if want { "aktif" } else { "nonaktif" });
            } else if id == item_widget.id() {
                widget_visible = !widget_visible;
                if let Some(h) = widget_hwnd {
                    if widget_visible {
                        widget::show_window(h);
                    } else {
                        widget::hide_window(h);
                    }
                }
                item_widget.set_checked(widget_visible);
                save_widget_visible(widget_visible);
            } else if id == item_graph.id() {
                chart::open(&net_cfg);
            } else if id == item_netfolder.id() {
                let dir = paths::netmon_dir();
                let _ = std::fs::create_dir_all(&dir);
                spawn_quietly("explorer.exe", &dir.to_string_lossy());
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
                        notify(lang::t().autostart_err_title, &format!("{e:#}"));
                    }
                }
                item_autostart.set_checked(sys::autostart_enabled(AUTOSTART_VALUE));
            } else if id == item_expander.id() {
                expander::set_enabled(!expander::is_enabled());
                item_expander.set_checked(expander::is_enabled());
            } else if id == item_restart.id() {
                tracing::info!("restart diminta dari menu tray");
                let exe =
                    std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
                // Instans baru menunggu singleton dilepas (ABDI_RESTART), lalu proses
                // ini menutup dengan bersih (flush CSV, stop plugin, unhook).
                let _ = std::process::Command::new(&exe).env("ABDI_RESTART", "1").spawn();
                quit = true;
            } else if id == item_about.id() {
                actions::dispatch(Action::About);
            }
        }

        while let Ok(ev) = GlobalHotKeyEvent::receiver().try_recv() {
            if ev.state() != HotKeyState::Pressed {
                continue;
            }
            if let Some(action) = hk.actions.get(&ev.id()).cloned() {
                // Jendela picker harus dibuat di thread main-loop (message loop
                // yang sama dengan widget/grafik); aksi lain di thread latar.
                if action == Action::Picker {
                    picker::toggle();
                } else {
                    actions::dispatch(action);
                }
            }
        }
    }

    shared.stop.store(true, Ordering::Release);
    if let Some(j) = sampler.take() {
        let _ = j.join();
    }
    plugins::stop_all();
    hk.clear();
    expander::unhook();
    tracing::info!("Abdi berhenti");
    Ok(())
}

fn load_netmon_config() -> NetmonConfig {
    match NetmonConfig::load(&paths::netmon_config_file()) {
        Ok(c) => c,
        Err(e) => {
            tracing::error!("netmon.toml: {e}");
            let t = lang::t();
            notify(t.netmon_err_title, &format!("{e}\n\n{}", t.netmon_default_note));
            NetmonConfig::default()
        }
    }
}

/// Urutan muat-ulang penuh — dipakai menu "Muat ulang konfigurasi" dan tombol
/// Terapkan di dialog Pengaturan (lewat `settings::take_apply_request`).
fn reload_all(
    hk: &mut Hotkeys,
    net_cfg: &mut NetmonConfig,
    shared: &Arc<net::NetShared>,
    sampler: &mut Option<std::thread::JoinHandle<()>>,
    widget_hwnd: Option<HWND>,
    item_record: &CheckMenuItem,
) {
    match read_config() {
        Ok(cfg) => {
            hk.config = cfg;
            let failures = hk.apply();
            tracing::info!("konfigurasi dimuat ulang ({} hotkey aktif)", hk.registered.len());
            if failures.is_empty() {
                notify(APP_NAME, &fill(lang::t().reload_ok, &[&hk.registered.len().to_string()]));
            } else {
                report_failures(failures);
            }
        }
        Err(e) => {
            tracing::error!("{e}");
            let t = lang::t();
            notify(t.err_cfg_title, &format!("{e}\n\n{}", t.cfg_kept_note));
        }
    }
    load_snippets();
    // Muat ulang netmon.toml: rekam ulang sampler (flush menit berjalan) + widget.
    match NetmonConfig::load(&paths::netmon_config_file()) {
        Ok(c) => {
            *net_cfg = c;
            shared.recording.store(net_cfg.enabled, Ordering::Release);
            item_record.set_checked(net_cfg.enabled);
            shared.stop.store(true, Ordering::Release);
            if let Some(j) = sampler.take() {
                let _ = j.join();
            }
            shared.stop.store(false, Ordering::Release);
            *sampler = Some(start_sampler(shared, net_cfg));
            if let Some(h) = widget_hwnd {
                widget::update_config(h, net_cfg);
            }
            tracing::info!(
                "netmon: konfigurasi dimuat ulang (interval {} ms, retensi {} hari, rekam {})",
                net_cfg.interval_ms,
                net_cfg.retention_days,
                net_cfg.enabled
            );
        }
        Err(e) => {
            tracing::error!("netmon.toml: {e}");
            let t = lang::t();
            notify(t.netmon_err_title, &format!("{e}\n\n{}", t.netmon_kept_note));
        }
    }

    // Muat ulang plugins.toml: matikan proses lama, jalankan daftar baru,
    // lalu bangun ulang picker (aksi plugin bisa berubah).
    plugins::reload();
    report_failures(hk.apply());
}

/// Baca `abdi.toml`; file rusak → bawaan Inggris + pemberitahuan (teks
/// pemberitahuan tetap Inggris karena bahasa memang belum diketahui).
fn load_abdi_config() -> AbdiConfig {
    match AbdiConfig::load(&paths::abdi_file()) {
        Ok(c) => c,
        Err(e) => {
            tracing::error!("abdi.toml: {e}");
            notify("abdi.toml problem", &format!("{e}\n\nDefault (English) is used."));
            AbdiConfig::default()
        }
    }
}

fn start_sampler(shared: &Arc<net::NetShared>, cfg: &NetmonConfig) -> std::thread::JoinHandle<()> {
    net::spawn(
        shared.clone(),
        net::SamplerCfg {
            interval_ms: cfg.interval_ms,
            retention_days: cfg.retention_days,
            dir: paths::netmon_dir(),
            filter: net::AdapterFilter::from_config(cfg),
        },
    )
}

/// Tulis `enabled` ke `netmon.toml` dengan hanya mengubah baris itu.
fn persist_enabled(enabled: bool) {
    let path = paths::netmon_config_file();
    match std::fs::read_to_string(&path) {
        Ok(src) => {
            let new = patch_enabled(&src, enabled);
            if let Err(e) = std::fs::write(&path, new) {
                tracing::warn!("netmon: gagal menulis {}: {e}", path.display());
            }
        }
        Err(e) => tracing::warn!("netmon: gagal membaca {}: {e}", path.display()),
    }
}

/// Simpan visibilitas widget ke `state.toml`.
fn save_widget_visible(visible: bool) {
    let path = paths::netmon_state_file();
    let mut st = NetState::load(&path);
    if st.widget_visible == Some(visible) {
        return;
    }
    st.widget_visible = Some(visible);
    if let Err(e) = st.save(&path) {
        tracing::warn!("netmon: gagal menyimpan state widget: {e}");
    }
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
            let t = lang::t();
            notify(t.snippets_err_title, &format!("{e}\n\n{}", t.snippets_err_note));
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
    picker_entries: Vec<PickerEntry>,
}

impl Hotkeys {
    fn new() -> anyhow::Result<Self> {
        Ok(Self {
            manager: GlobalHotKeyManager::new().map_err(|e| anyhow!("tidak bisa membuat hotkey manager: {e}"))?,
            config: HotkeysFile::default(),
            paused: false,
            registered: Vec::new(),
            actions: HashMap::new(),
            picker_entries: Vec::new(),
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
        self.picker_entries.clear();
        if self.paused {
            picker::set_entries(Vec::new()); // dijeda: picker juga kosong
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
                    if entry.action != Action::Picker {
                        self.picker_entries.push(PickerEntry {
                            label: entry.display_name(crate::lang::current()),
                            keys: entry.keys.clone(),
                            action: entry.action.clone(),
                        });
                    }
                }
                Err(e) => failures.push(format!("{} ({e})", entry.keys)),
            }
        }
        // Aksi plugin yang tidak terikat hotkey tetap tampil di picker (tanpa tombol);
        // yang terikat hotkey sudah masuk lewat loop di atas.
        let terpakai: HashSet<(String, String)> = self
            .config
            .hotkeys
            .iter()
            .filter_map(|h| match &h.action {
                Action::Plugin { plugin, id } => Some((plugin.clone(), id.clone())),
                _ => None,
            })
            .collect();
        for a in crate::plugins::actions() {
            if !terpakai.contains(&(a.plugin_id.clone(), a.action_id.clone())) {
                self.picker_entries.push(PickerEntry {
                    label: a.label,
                    keys: String::new(),
                    action: Action::Plugin { plugin: a.plugin_id, id: a.action_id },
                });
            }
        }
        picker::set_entries(std::mem::take(&mut self.picker_entries));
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
    let src = std::fs::read_to_string(&path).map_err(|e| format!("{} {}: {}", lang::t().err_cannot_read, path.display(), e))?;
    HotkeysFile::parse(&src).map_err(|e| format!("{}: {e}", path.display()))
}

fn report_failures(failures: Vec<String>) {
    if failures.is_empty() {
        return;
    }
    tracing::warn!("hotkey gagal didaftarkan: {failures:?}");
    let t = lang::t();
    notify(
        t.hk_fail_title,
        &format!("{}\n\n{}", failures.join("\n"), t.hk_fail_note),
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

// ---------------------------------------------------------------------------
// Ikon tray (digambar dengan kode, tanpa file aset)
// ---------------------------------------------------------------------------

fn set_tray_state(tray: &TrayIcon, active: bool) {
    let t = lang::t();
    let _ = tray.set_icon(Some(make_icon(active)));
    let _ = tray.set_tooltip(Some(if active { t.tip_active } else { t.tip_paused }));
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

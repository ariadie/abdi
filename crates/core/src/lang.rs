//! Bahasa antarmuka (UI) + tabel teks aplikasi.
//!
//! Bawaan **Inggris** (`"en"`); bisa diganti ke Indonesia (`"id"`) lewat
//! `abdi.toml`. Perubahan berlaku setelah Abdi dijalankan ulang (label menu
//! tray dibangun sekali saat start).
//!
//! Tidak diterjemahkan (bukan teks UI): pesan log `tracing`, pesan galat
//! validasi dari modul core, dan komentar di dalam file config.

use serde::Deserialize;

/// Bahasa teks antarmuka. Bawaan `En`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    En,
    Id,
}

impl Default for Lang {
    fn default() -> Self {
        Lang::En
    }
}

impl Lang {
    /// Tabel teks untuk bahasa ini.
    pub fn texts(self) -> &'static Texts {
        match self {
            Lang::En => &EN,
            Lang::Id => &ID,
        }
    }
}

/// Ganti setiap `{}` pada templat dengan argumen berurutan.
pub fn fill(tpl: &str, args: &[&str]) -> String {
    let mut s = tpl.to_string();
    for a in args {
        if let Some(i) = s.find("{}") {
            s.replace_range(i..i + 2, a);
        }
    }
    s
}

/// Kumpulan teks UI dalam satu bahasa. Semua field `&'static str`;
/// teks dengan `{}` adalah templat (dipakai lewat [`fill`]).
#[derive(Debug)]
pub struct Texts {
    // ---- menu tray ----
    pub menu_pause: &'static str,
    pub menu_picker: &'static str,
    pub menu_reload: &'static str,
    pub menu_expander: &'static str,
    pub menu_record: &'static str,
    pub menu_widget: &'static str,
    pub menu_graph: &'static str,
    pub menu_netfolder: &'static str,
    pub menu_edit: &'static str,
    pub menu_folder: &'static str,
    pub menu_autostart: &'static str,
    pub menu_about: &'static str,
    pub menu_quit: &'static str,
    // ---- tooltip tray ----
    pub tip_active: &'static str,
    pub tip_paused: &'static str,
    // ---- dialog konfigurasi ----
    pub err_cfg_title: &'static str,
    pub cfg_startup_note: &'static str,
    pub cfg_kept_note: &'static str,
    pub err_cannot_read: &'static str,
    pub hk_fail_title: &'static str,
    pub hk_fail_note: &'static str,
    pub reload_ok: &'static str,
    pub expander_fail_title: &'static str,
    pub expander_fail_note: &'static str,
    pub netmon_err_title: &'static str,
    pub netmon_default_note: &'static str,
    pub netmon_kept_note: &'static str,
    pub snippets_err_title: &'static str,
    pub snippets_err_note: &'static str,
    pub autostart_err_title: &'static str,
    // ---- tentang ----
    pub about_title: &'static str,
    pub about_body: &'static str,
    // ---- picker ----
    pub picker_title: &'static str,
    pub picker_empty: &'static str,
    // ---- tombol panik ----
    pub panic_title: &'static str,
    pub panic_body: &'static str,
    // ---- grafik ----
    pub chart_title: &'static str,
    pub chip_h1: &'static str,
    pub chip_h6: &'static str,
    pub chip_h24: &'static str,
    pub chip_d7: &'static str,
    pub chip_d30: &'static str,
    pub chip_custom: &'static str,
    pub chart_no_data: &'static str,
    pub legend_down: &'static str,
    pub legend_up: &'static str,
    pub info_custom: &'static str,
    pub info_avg: &'static str,
    pub sum_down: &'static str,
    pub sum_up: &'static str,
    pub gap_one: &'static str,
    pub gap_many: &'static str,
    pub dlg_title: &'static str,
    pub dlg_from: &'static str,
    pub dlg_to: &'static str,
    pub dlg_apply: &'static str,
    pub dlg_cancel: &'static str,
    pub dlg_err_title: &'static str,
    pub dlg_err_format: &'static str,
    pub dlg_err_order: &'static str,
    pub dlg_err_future: &'static str,
    pub dlg_err_retention: &'static str,
    // ---- widget ----
    pub widget_title: &'static str,
    pub widget_hide: &'static str,
    // ---- label turunan picker (core) ----
    pub label_typed: &'static str,
    pub label_clipboard: &'static str,
    pub label_run: &'static str,
    pub label_run_arg: &'static str,
    pub label_picker: &'static str,
    pub label_about: &'static str,
    pub step_upper: &'static str,
    pub step_lower: &'static str,
    pub step_title: &'static str,
    pub step_replace: &'static str,
    pub step_regex: &'static str,
    pub step_remove: &'static str,
    pub step_trim: &'static str,
    pub step_snake: &'static str,
    pub step_kebab: &'static str,
    pub step_camel: &'static str,
    pub step_pascal: &'static str,
    // ---- bucket & preset ----
    pub bucket_1m: &'static str,
    pub bucket_5m: &'static str,
    pub bucket_15m: &'static str,
    pub bucket_1h: &'static str,
    pub bucket_1d: &'static str,
    pub preset_1h: &'static str,
    pub preset_6h: &'static str,
    pub preset_24h: &'static str,
    pub preset_7d: &'static str,
    pub preset_30d: &'static str,
}

/// Inggris — bawaan.
pub static EN: Texts = Texts {
    menu_pause: "Pause hotkeys",
    menu_picker: "Find actions…  (Ctrl+Alt+P)",
    menu_reload: "Reload configuration",
    menu_expander: "Auto-expand (snippets)",
    menu_record: "Record network speed",
    menu_widget: "Network speed widget",
    menu_graph: "Network speed chart…",
    menu_netfolder: "Open speed history folder",
    menu_edit: "Edit hotkeys.toml (Notepad)",
    menu_folder: "Open configuration folder",
    menu_autostart: "Run at login",
    menu_about: "About Abdi",
    menu_quit: "Exit",
    tip_active: "Abdi - active",
    tip_paused: "Abdi - paused",
    err_cfg_title: "Configuration problem",
    cfg_startup_note: "Abdi runs without hotkeys until the configuration is fixed (tray menu -> Reload configuration).",
    cfg_kept_note: "The previous configuration stays in effect.",
    err_cannot_read: "Cannot read",
    hk_fail_title: "Some hotkeys failed to register",
    hk_fail_note: "The key combination is probably already used by another program (e.g. AutoHotkey or Beeftext). Close it, then choose \"Reload configuration\".",
    reload_ok: "Configuration reloaded: {} hotkeys active.",
    expander_fail_title: "Auto-expand failed",
    expander_fail_note: "Hotkeys keep working.",
    netmon_err_title: "netmon.toml problem",
    netmon_default_note: "Default settings are used for the network monitor.",
    netmon_kept_note: "The previous network monitor settings stay in effect.",
    snippets_err_title: "snippets.toml problem",
    snippets_err_note: "Auto-expand is turned off until the file is fixed (tray menu -> Reload configuration).",
    autostart_err_title: "Autostart failed",
    about_title: "About Abdi",
    about_body: "Abdi {}\nBackground agent: global hotkeys and text transforms.\n\nConfiguration: {}",
    picker_title: "Abdi — Find actions",
    picker_empty: "No matching action",
    panic_title: "Abdi - panic button",
    panic_body: "Kill ALL windowed apps?\n\n(Abdi and the desktop/taskbar stay alive; background processes are untouched)\n\nEnter = yes, Esc = cancel",
    chart_title: "Abdi — Network speed chart",
    chip_h1: "1h",
    chip_h6: "6h",
    chip_h24: "24h",
    chip_d7: "7d",
    chip_d30: "30d",
    chip_custom: "Custom…",
    chart_no_data: "No data for this range.",
    legend_down: "Down",
    legend_up: "Up",
    info_custom: "Custom: {} – {}",
    info_avg: "Avg per {}",
    sum_down: "Down: {} · avg {} · peak {}",
    sum_up: "Up: {} · avg {} · peak {}",
    gap_one: "No data: {}–{}",
    gap_many: "No data: {}–{} (+{} more)",
    dlg_title: "Abdi — Custom range",
    dlg_from: "From date (YYYY-MM-DD):",
    dlg_to: "To date (YYYY-MM-DD):",
    dlg_apply: "Apply",
    dlg_cancel: "Cancel",
    dlg_err_title: "Custom range",
    dlg_err_format: "Date format must be YYYY-MM-DD, e.g. 2026-12-20.",
    dlg_err_order: "The end date must be the same as or after the start date.",
    dlg_err_future: "The end date cannot be beyond today.",
    dlg_err_retention: "The start date can be at most {} days back (history retention limit).",
    widget_title: "Abdi - network speed",
    widget_hide: "Hide widget",
    label_typed: "type: \"{}\"",
    label_clipboard: "clipboard: {}",
    label_run: "run: {}",
    label_run_arg: "run: {} {}",
    label_picker: "Open the action list (picker)",
    label_about: "About Abdi",
    step_upper: "uppercase",
    step_lower: "lowercase",
    step_title: "Title Case",
    step_replace: "replace text",
    step_regex: "regex",
    step_remove: "remove text",
    step_trim: "trim",
    step_snake: "snake_case",
    step_kebab: "kebab-case",
    step_camel: "camelCase",
    step_pascal: "PascalCase",
    bucket_1m: "1 min",
    bucket_5m: "5 min",
    bucket_15m: "15 min",
    bucket_1h: "1 h",
    bucket_1d: "1 day",
    preset_1h: "1 hour",
    preset_6h: "6 hours",
    preset_24h: "24 hours",
    preset_7d: "7 days",
    preset_30d: "30 days",
};

/// Indonesia.
pub static ID: Texts = Texts {
    menu_pause: "Jeda hotkey",
    menu_picker: "Cari aksi…  (Ctrl+Alt+P)",
    menu_reload: "Muat ulang konfigurasi",
    menu_expander: "Ekspansi otomatis (snippet)",
    menu_record: "Rekam kecepatan jaringan",
    menu_widget: "Widget kecepatan jaringan",
    menu_graph: "Grafik kecepatan jaringan…",
    menu_netfolder: "Buka folder riwayat kecepatan",
    menu_edit: "Edit hotkeys.toml (Notepad)",
    menu_folder: "Buka folder konfigurasi",
    menu_autostart: "Jalankan saat login",
    menu_about: "Tentang Abdi",
    menu_quit: "Keluar",
    tip_active: "Abdi - aktif",
    tip_paused: "Abdi - dijeda",
    err_cfg_title: "Konfigurasi bermasalah",
    cfg_startup_note: "Abdi berjalan tanpa hotkey sampai konfigurasi diperbaiki (menu tray -> Muat ulang konfigurasi).",
    cfg_kept_note: "Konfigurasi sebelumnya tetap dipakai.",
    err_cannot_read: "Tidak bisa membaca",
    hk_fail_title: "Sebagian hotkey gagal didaftarkan",
    hk_fail_note: "Kemungkinan kombinasi itu sedang dipakai program lain (mis. AutoHotkey atau Beeftext). Tutup programnya lalu pilih \"Muat ulang konfigurasi\".",
    reload_ok: "Konfigurasi dimuat ulang: {} hotkey aktif.",
    expander_fail_title: "Text expander gagal",
    expander_fail_note: "Hotkey tetap berfungsi.",
    netmon_err_title: "netmon.toml bermasalah",
    netmon_default_note: "Pengaturan bawaan dipakai untuk monitor jaringan.",
    netmon_kept_note: "Pengaturan monitor jaringan sebelumnya tetap dipakai.",
    snippets_err_title: "snippets.toml bermasalah",
    snippets_err_note: "Ekspansi teks dimatikan sampai file diperbaiki (menu tray -> Muat ulang konfigurasi).",
    autostart_err_title: "Autostart gagal",
    about_title: "Tentang Abdi",
    about_body: "Abdi {}\nAgen latar belakang: hotkey dan transformasi teks.\n\nKonfigurasi: {}",
    picker_title: "Abdi — cari aksi",
    picker_empty: "Tidak ada aksi yang cocok",
    panic_title: "Abdi - tombol panik",
    panic_body: "Hentikan SEMUA aplikasi berjendela?\n\n(Abdi dan desktop/taskbar tetap hidup; proses latar belakang tidak disentuh)\n\nEnter = ya, Esc = batal",
    chart_title: "Abdi — Grafik kecepatan jaringan",
    chip_h1: "1 jam",
    chip_h6: "6 jam",
    chip_h24: "24 jam",
    chip_d7: "7 hari",
    chip_d30: "30 hari",
    chip_custom: "Kustom…",
    chart_no_data: "Tidak ada data untuk rentang ini.",
    legend_down: "Unduh",
    legend_up: "Unggah",
    info_custom: "Kustom: {} s/d {}",
    info_avg: "Rata-rata per {}",
    sum_down: "Unduh: {} · rata² {} · puncak {}",
    sum_up: "Unggah: {} · rata² {} · puncak {}",
    gap_one: "Data kosong: {}–{}",
    gap_many: "Data kosong: {}–{} (+{} lainnya)",
    dlg_title: "Abdi — Rentang kustom",
    dlg_from: "Dari tanggal (YYYY-MM-DD):",
    dlg_to: "Sampai tanggal (YYYY-MM-DD):",
    dlg_apply: "Terapkan",
    dlg_cancel: "Batal",
    dlg_err_title: "Rentang kustom",
    dlg_err_format: "Format tanggal harus YYYY-MM-DD, mis. 2026-12-20.",
    dlg_err_order: "Tanggal akhir harus sama atau setelah tanggal awal.",
    dlg_err_future: "Tanggal akhir tidak boleh melewati hari ini.",
    dlg_err_retention: "Tanggal awal paling lama {} hari lalu (batas retensi riwayat).",
    widget_title: "Abdi - kecepatan jaringan",
    widget_hide: "Sembunyikan widget",
    label_typed: "ketik: \"{}\"",
    label_clipboard: "ubah clipboard: {}",
    label_run: "jalankan: {}",
    label_run_arg: "jalankan: {} {}",
    label_picker: "Buka daftar aksi (picker)",
    label_about: "Tentang Abdi",
    step_upper: "huruf besar",
    step_lower: "huruf kecil",
    step_title: "Title Case",
    step_replace: "ganti teks",
    step_regex: "regex",
    step_remove: "hapus teks",
    step_trim: "trim",
    step_snake: "snake_case",
    step_kebab: "kebab-case",
    step_camel: "camelCase",
    step_pascal: "PascalCase",
    bucket_1m: "1 menit",
    bucket_5m: "5 menit",
    bucket_15m: "15 menit",
    bucket_1h: "1 jam",
    bucket_1d: "1 hari",
    preset_1h: "1 jam",
    preset_6h: "6 jam",
    preset_24h: "24 jam",
    preset_7d: "7 hari",
    preset_30d: "30 hari",
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_english() {
        assert_eq!(Lang::default(), Lang::En);
    }

    #[test]
    fn lang_parses_from_config_value() {
        #[derive(Deserialize)]
        struct Cfg {
            lang: Lang,
        }
        let id: Cfg = toml::from_str("lang = \"id\"").unwrap();
        assert_eq!(id.lang, Lang::Id);
        let en: Cfg = toml::from_str("lang = \"en\"").unwrap();
        assert_eq!(en.lang, Lang::En);
        assert!(toml::from_str::<Cfg>("lang = \"fr\"").is_err());
    }

    #[test]
    fn fill_replaces_in_order() {
        assert_eq!(fill("a {} b {} c", &["1", "2"]), "a 1 b 2 c");
        assert_eq!(fill("no args", &["x"]), "no args");
        assert_eq!(fill("only {}", &["1", "2"]), "only 1");
    }

    #[test]
    fn en_and_id_tables_complete() {
        // Kedua tabel harus mengisi SEMUA field (bandingkan lewat debug string
        // bukan cara ideal, tapi mencegah field kosong: tidak ada string kosong).
        for t in [&EN, &ID] {
            let dump = format!("{t:?}");
            assert!(!dump.contains(": \"\""), "ada field teks kosong");
        }
    }
}

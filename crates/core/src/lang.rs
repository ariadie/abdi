//! Bahasa antarmuka (UI) + tabel teks aplikasi.
//!
//! Bawaan **Inggris** (`"en"`); bisa diganti ke Indonesia (`"id"`) atau
//! Tionghoa Sederhana (`"zh"`) lewat `abdi.toml`. Perubahan berlaku setelah
//! Abdi dijalankan ulang (label menu tray dibangun sekali saat start).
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
    Zh,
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
            Lang::Zh => &ZH,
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
    pub label_timer_start: &'static str,
    pub label_timer_stop: &'static str,
    pub label_plugin: &'static str,
    pub timer_toast_started: &'static str,
    pub timer_toast_restarted: &'static str,
    pub timer_toast_stopped: &'static str,
    pub timer_toast_none: &'static str,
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
    hk_fail_note: "The key combination is probably already used by another program that registers global hotkeys. Close it, then choose \"Reload configuration\".",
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
    label_timer_start: "start timer: {}",
    label_timer_stop: "stop timer: {}",
    label_plugin: "plugin {}: {}",
    timer_toast_started: "Timer '{}' is running",
    timer_toast_restarted: "Timer '{}' restarted from zero",
    timer_toast_stopped: "Timer '{}' stopped: {}",
    timer_toast_none: "No timer '{}' running",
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
    hk_fail_note: "Kemungkinan kombinasi itu sedang dipakai program lain yang mendaftarkan hotkey global. Tutup programnya lalu pilih \"Muat ulang konfigurasi\".",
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
    label_timer_start: "mulai timer: {}",
    label_timer_stop: "hentikan timer: {}",
    label_plugin: "plugin {}: {}",
    timer_toast_started: "Timer '{}' berjalan",
    timer_toast_restarted: "Timer '{}' diulang dari nol",
    timer_toast_stopped: "Timer '{}' berhenti: {}",
    timer_toast_none: "Tidak ada timer '{}' berjalan",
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

/// Tionghoa Sederhana (简体中文).
pub static ZH: Texts = Texts {
    menu_pause: "暂停热键",
    menu_picker: "查找操作…  (Ctrl+Alt+P)",
    menu_reload: "重新加载配置",
    menu_expander: "自动展开（片段）",
    menu_record: "记录网络速度",
    menu_widget: "网络速度小组件",
    menu_graph: "网络速度图表…",
    menu_netfolder: "打开速度历史记录文件夹",
    menu_edit: "编辑 hotkeys.toml（记事本）",
    menu_folder: "打开配置文件夹",
    menu_autostart: "登录时运行",
    menu_about: "关于 Abdi",
    menu_quit: "退出",
    tip_active: "Abdi - 运行中",
    tip_paused: "Abdi - 已暂停",
    err_cfg_title: "配置出现问题",
    cfg_startup_note: "配置修复之前，Abdi 会在没有热键的情况下运行（托盘菜单 -> 重新加载配置）。",
    cfg_kept_note: "之前的配置继续生效。",
    err_cannot_read: "无法读取",
    hk_fail_title: "部分热键注册失败",
    hk_fail_note: "该组合键可能已被其他注册全局热键的程序占用。请关闭该程序，然后选择\"重新加载配置\"。",
    reload_ok: "配置已重新加载：{} 个热键已激活。",
    expander_fail_title: "自动展开失败",
    expander_fail_note: "热键仍可正常使用。",
    netmon_err_title: "netmon.toml 出现问题",
    netmon_default_note: "网络监视器将使用默认设置。",
    netmon_kept_note: "之前的网络监视器设置继续生效。",
    snippets_err_title: "snippets.toml 出现问题",
    snippets_err_note: "文件修复之前自动展开保持关闭（托盘菜单 -> 重新加载配置）。",
    autostart_err_title: "自启动失败",
    about_title: "关于 Abdi",
    about_body: "Abdi {}\n后台代理：全局热键与文本变换。\n\n配置：{}",
    picker_title: "Abdi — 查找操作",
    picker_empty: "没有匹配的操作",
    panic_title: "Abdi - 紧急按钮",
    panic_body: "终止所有有窗口的应用程序？\n\n（Abdi 与桌面/任务栏保持运行；后台进程不受影响）\n\nEnter = 是，Esc = 取消",
    chart_title: "Abdi — 网络速度图表",
    chip_h1: "1小时",
    chip_h6: "6小时",
    chip_h24: "24小时",
    chip_d7: "7天",
    chip_d30: "30天",
    chip_custom: "自定义…",
    chart_no_data: "该时间范围内没有数据。",
    legend_down: "下载",
    legend_up: "上传",
    info_custom: "自定义: {} – {}",
    info_avg: "每 {} 平均",
    sum_down: "下载: {} · 平均 {} · 峰值 {}",
    sum_up: "上传: {} · 平均 {} · 峰值 {}",
    gap_one: "无数据: {}–{}",
    gap_many: "无数据: {}–{}（另有 {} 个）",
    dlg_title: "Abdi — 自定义范围",
    dlg_from: "开始日期 (YYYY-MM-DD):",
    dlg_to: "结束日期 (YYYY-MM-DD):",
    dlg_apply: "应用",
    dlg_cancel: "取消",
    dlg_err_title: "自定义范围",
    dlg_err_format: "日期格式必须为 YYYY-MM-DD，例如 2026-12-20。",
    dlg_err_order: "结束日期必须等于或晚于开始日期。",
    dlg_err_future: "结束日期不能晚于今天。",
    dlg_err_retention: "开始日期最多回溯 {} 天（历史保留上限）。",
    widget_title: "Abdi - 网络速度",
    widget_hide: "隐藏小组件",
    label_typed: "输入: \"{}\"",
    label_clipboard: "剪贴板: {}",
    label_run: "运行: {}",
    label_run_arg: "运行: {} {}",
    label_picker: "打开操作列表 (picker)",
    label_about: "关于 Abdi",
    label_timer_start: "开始计时: {}",
    label_timer_stop: "停止计时: {}",
    label_plugin: "插件 {}: {}",
    timer_toast_started: "计时器 '{}' 正在运行",
    timer_toast_restarted: "计时器 '{}' 已从零重新开始",
    timer_toast_stopped: "计时器 '{}' 已停止: {}",
    timer_toast_none: "没有正在运行的计时器 '{}'",
    step_upper: "全部大写",
    step_lower: "全部小写",
    step_title: "标题式大小写",
    step_replace: "替换文本",
    step_regex: "正则表达式",
    step_remove: "删除文本",
    step_trim: "去除首尾空白",
    step_snake: "snake_case",
    step_kebab: "kebab-case",
    step_camel: "camelCase",
    step_pascal: "PascalCase",
    bucket_1m: "1 分钟",
    bucket_5m: "5 分钟",
    bucket_15m: "15 分钟",
    bucket_1h: "1 小时",
    bucket_1d: "1 天",
    preset_1h: "1 小时",
    preset_6h: "6 小时",
    preset_24h: "24 小时",
    preset_7d: "7 天",
    preset_30d: "30 天",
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
        let zh: Cfg = toml::from_str("lang = \"zh\"").unwrap();
        assert_eq!(zh.lang, Lang::Zh);
        assert!(toml::from_str::<Cfg>("lang = \"fr\"").is_err());
    }

    #[test]
    fn fill_replaces_in_order() {
        assert_eq!(fill("a {} b {} c", &["1", "2"]), "a 1 b 2 c");
        assert_eq!(fill("no args", &["x"]), "no args");
        assert_eq!(fill("only {}", &["1", "2"]), "only 1");
    }

    #[test]
    fn all_language_tables_complete() {
        // Semua tabel harus mengisi SEMUA field (bandingkan lewat debug string
        // bukan cara ideal, tapi mencegah field kosong: tidak ada string kosong).
        for t in [&EN, &ID, &ZH] {
            let dump = format!("{t:?}");
            assert!(!dump.contains(": \"\""), "ada field teks kosong");
        }
    }
}

//! Penyimpanan riwayat kecepatan jaringan: `netmon.toml`, CSV harian, state widget.
//!
//! * CSV per hari di `%LOCALAPPDATA%\abdi\netmon\YYYY-MM-DD.csv`, satu baris per menit.
//! * Retensi: file yang lebih tua dari `retention_days` dihapus.
//! * State runtime (posisi/visibilitas widget) di `state.toml` terpisah, sehingga
//!   `netmon.toml` tidak pernah ditulis ulang oleh agen kecuali kunci `enabled`.

use abdi_core::netmon::{self, day_file_name, date_from_file_name, parse_day, MinuteSample, Sample, SpeedUnit};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::fs::OpenOptions;
use std::io::{self, Write};
use std::path::Path;

pub const DEFAULT_NETMON_TOML: &str = r##"# Abdi - monitor kecepatan jaringan (pengganti dasar NetSpeedMeter)
# Kecepatan unduh/unggah dibaca dari penghitung byte adaptor fisik (GetIfTable2).
# Riwayat harian disimpan di %LOCALAPPDATA%\abdi\netmon\YYYY-MM-DD.csv (1 baris/menit).

enabled = true            # rekam riwayat kecepatan (menu tray: "Rekam kecepatan jaringan")
interval_ms = 1000        # 500..5000
retention_days = 90       # file harian lebih tua dari ini dihapus
unit = "bits"             # "bits" (Mbps/Kbps, seperti NetSpeedMeter) atau "bytes" (MB/s, KB/s)
adapters = "auto"         # "auto" (semua adaptor fisik) atau daftar alias: ["Wi-Fi"]
exclude = "(?i)vpn|tailscale|zerotier|wintun|wireguard|tap|tun|hyper-v|vmware|virtualbox|loopback"

[widget]
show = true
download_first = false    # false = unggah di atas (seperti NetSpeedMeter), true = unduh di atas
opacity = 0.92            # 0.2..1.0
font_size = 9             # pt, mengikuti skala DPI Windows
sparkline = false         # false = hanya angka (bawaan); true = angka + grafik mini 60 dtk
download_color = "#3B82F6"
upload_color = "#10B981"
"##;

fn yes() -> bool {
    true
}
fn no() -> bool {
    false
}
fn def_interval() -> u32 {
    1000
}
fn def_retention() -> u32 {
    90
}
fn def_exclude() -> String {
    r"(?i)vpn|tailscale|zerotier|wintun|wireguard|tap|tun|hyper-v|vmware|virtualbox|loopback".to_string()
}
fn def_opacity() -> f64 {
    0.92
}
fn def_font_size() -> u32 {
    9
}
fn def_down_color() -> String {
    "#3B82F6".to_string()
}
fn def_up_color() -> String {
    "#10B981".to_string()
}

/// `adapters = "auto"` atau `adapters = ["Wi-Fi"]`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum Adapters {
    Auto(String),
    List(Vec<String>),
}

impl Adapters {
    /// `None` = semua adaptor fisik yang lolos filter.
    pub fn only_names(&self) -> Option<Vec<String>> {
        match self {
            Adapters::Auto(_) => None,
            Adapters::List(v) if v.is_empty() => None,
            Adapters::List(v) => Some(v.clone()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct WidgetCfg {
    #[serde(default = "yes")]
    pub show: bool,
    /// `false` (bawaan) = baris unggah di atas, unduh di bawah (seperti NetSpeedMeter).
    #[serde(default = "no")]
    pub download_first: bool,
    #[serde(default = "def_opacity")]
    pub opacity: f64,
    #[serde(default = "def_font_size")]
    pub font_size: u32,
    /// `false` (bawaan) = hanya angka; `true` = angka + sparkline 60 detik.
    #[serde(default = "no")]
    pub sparkline: bool,
    #[serde(default = "def_down_color")]
    pub download_color: String,
    #[serde(default = "def_up_color")]
    pub upload_color: String,
}

impl Default for WidgetCfg {
    fn default() -> Self {
        Self {
            show: true,
            download_first: false,
            opacity: def_opacity(),
            font_size: def_font_size(),
            sparkline: false,
            download_color: def_down_color(),
            upload_color: def_up_color(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct NetmonConfig {
    pub enabled: bool,
    pub interval_ms: u32,
    pub retention_days: u32,
    pub adapters: Adapters,
    pub exclude: String,
    pub unit: SpeedUnit,
    pub widget: WidgetCfg,
}

impl Default for NetmonConfig {
    fn default() -> Self {
        let mut cfg = NetmonConfig {
            enabled: true,
            interval_ms: def_interval(),
            retention_days: def_retention(),
            adapters: Adapters::Auto("auto".into()),
            exclude: def_exclude(),
            unit: SpeedUnit::default(),
            widget: WidgetCfg::default(),
        };
        cfg.normalize();
        cfg
    }
}

impl NetmonConfig {
    pub fn parse(src: &str) -> Result<Self, String> {
        let mut cfg: NetmonConfig = toml::from_str(src).map_err(|e| e.to_string())?;
        cfg.normalize();
        if let Err(e) = regex::Regex::new(&cfg.exclude) {
            return Err(format!("regex `exclude` tidak valid: {e}"));
        }
        Ok(cfg)
    }

    /// Baca `netmon.toml`; galat baca/parse → `Err`, pemanggil memakai `Default`.
    pub fn load(path: &Path) -> Result<Self, String> {
        let src = std::fs::read_to_string(path).map_err(|e| format!("Tidak bisa membaca {}: {e}", path.display()))?;
        Self::parse(&src).map_err(|e| format!("{}: {e}", path.display()))
    }

    fn normalize(&mut self) {
        self.interval_ms = self.interval_ms.clamp(500, 5000);
        self.retention_days = self.retention_days.clamp(1, 3650);
        self.widget.opacity = self.widget.opacity.clamp(0.2, 1.0);
        self.widget.font_size = self.widget.font_size.clamp(6, 24);
    }
}

// ---------------------------------------------------------------------------
// State runtime (posisi & visibilitas widget)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NetState {
    pub widget_x: Option<i32>,
    pub widget_y: Option<i32>,
    pub widget_visible: Option<bool>,
}

impl NetState {
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| toml::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let body = toml::to_string(self).map_err(|e| io::Error::new(io::ErrorKind::Other, e))?;
        std::fs::write(path, body)
    }
}

// ---------------------------------------------------------------------------
// CSV harian
// ---------------------------------------------------------------------------

/// Tambahkan satu baris menit ke file harian `date`. Header ditulis bila file baru.
pub fn append_minute(dir: &Path, date: NaiveDate, interval_ms: u32, row: &MinuteSample) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let path = dir.join(day_file_name(date));
    let mut f = OpenOptions::new().create(true).append(true).open(&path)?;
    if f.metadata()?.len() == 0 {
        writeln!(f, "{}", netmon::csv_header(interval_ms))?;
        writeln!(f, "{}", netmon::CSV_COLUMNS)?;
    }
    writeln!(f, "{}", netmon::csv_row(row))?;
    f.flush()
}

/// Baca semua sampel dalam `[from_ts, to_ts)` dari file harian yang beririsan.
/// File hilang/rusak dilewati — grafik cukup menampilkan data yang ada.
pub fn load_range(dir: &Path, from_ts: i64, to_ts: i64) -> Vec<Sample> {
    let mut out: Vec<Sample> = Vec::new();
    if to_ts <= from_ts {
        return out;
    }
    let mut date = netmon::local_date(from_ts);
    let last = netmon::local_date(to_ts - 1);
    loop {
        let path = dir.join(day_file_name(date));
        if let Ok(src) = std::fs::read_to_string(&path) {
            let day = parse_day(&src, date);
            for m in &day.samples {
                let s = Sample::from_minute(date, m, day.interval_ms);
                if s.ts >= from_ts && s.ts < to_ts {
                    out.push(s);
                }
            }
        }
        if date >= last {
            break;
        }
        match date.succ_opt() {
            Some(d) => date = d,
            None => break,
        }
    }
    out.sort_by_key(|s| s.ts);
    out
}

/// Hapus file CSV harian yang lebih tua dari `retention_days` (relatif `today`).
/// Mengembalikan jumlah file yang dihapus.
pub fn prune(dir: &Path, today: NaiveDate, retention_days: u32) -> usize {
    let keep = retention_days.max(1) as i64;
    let Ok(entries) = std::fs::read_dir(dir) else { return 0 };
    let mut removed = 0;
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let Some(date) = date_from_file_name(&name) else { continue };
        if (today - date).num_days() >= keep {
            if std::fs::remove_file(e.path()).is_ok() {
                removed += 1;
            }
        }
    }
    removed
}


#[cfg(test)]
mod tests {
    use super::*;
    use abdi_core::netmon::SpeedUnit;

    #[test]
    fn default_config_and_parse_variants() {
        let cfg = NetmonConfig::parse(DEFAULT_NETMON_TOML).unwrap();
        assert!(cfg.enabled);
        assert_eq!(cfg.interval_ms, 1000);
        assert_eq!(cfg.retention_days, 90);
        assert_eq!(cfg.unit, SpeedUnit::Bits);
        assert_eq!(cfg.adapters.only_names(), None);
        assert!(cfg.widget.show);
        assert!(!cfg.widget.sparkline, "bawaan v0.3.2: hanya angka");
        assert!(!cfg.widget.download_first, "bawaan: unggah di atas");

        let swapped = NetmonConfig::parse("[widget]\ndownload_first = true\n").unwrap();
        assert!(swapped.widget.download_first);
        assert_eq!(swapped.widget.font_size, 9);

        let plain = NetmonConfig::parse("[widget]\nsparkline = true\n").unwrap();
        assert!(plain.widget.sparkline, "sparkline bisa dinyalakan lewat setelan");
        assert_eq!(plain.widget.opacity, 0.92);

        let bytes = NetmonConfig::parse(
            "unit = \"bytes\"\ninterval_ms = 100\nretention_days = 9999\n[widget]\nopacity = 5.0\n",
        )
        .unwrap();
        assert_eq!(bytes.unit, SpeedUnit::Bytes);
        assert_eq!(bytes.interval_ms, 500);
        assert_eq!(bytes.retention_days, 3650);
        assert_eq!(bytes.widget.opacity, 1.0);
        assert_eq!(bytes.widget.font_size, 9);

        // regex exclude tidak valid → ditolak
        assert!(NetmonConfig::parse("adapters = \"auto\"\nexclude = \"(\"\n").is_err());
        // daftar adaptor eksplisit
        let list = NetmonConfig::parse("adapters = [\"Wi-Fi\"]\n").unwrap();
        assert_eq!(list.adapters.only_names(), Some(vec!["Wi-Fi".to_string()]));
        // toml rusak → Err
        assert!(NetmonConfig::parse("enabled = bukanbool").is_err());
    }

    #[test]
    fn csv_append_load_and_prune() {
        let dir = std::env::temp_dir().join(format!("abdi-netstore-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let d = NaiveDate::from_ymd_opt(2026, 12, 26).unwrap();
        let row = |minute: u16, down: u64| MinuteSample {
            minute,
            down_bytes: down,
            up_bytes: 10,
            down_peak_bps: 111,
            up_peak_bps: 22,
            samples: 60,
        };
        append_minute(&dir, d, 1000, &row(0, 6000)).unwrap();
        append_minute(&dir, d, 1000, &row(1, 12000)).unwrap();
        let old = NaiveDate::from_ymd_opt(2026, 9, 1).unwrap();
        append_minute(&dir, old, 1000, &row(0, 1)).unwrap();
        // header hanya ditulis sekali di file baru
        let text = std::fs::read_to_string(dir.join(day_file_name(d))).unwrap();
        assert_eq!(text.matches("# abdi netmon v1").count(), 1);

        let (from, to) = netmon::date_bounds(d, d).unwrap();
        let samples = load_range(&dir, from, to);
        assert_eq!(samples.len(), 2);
        assert_eq!(samples[0].down_bytes, 6000);
        assert_eq!(samples[0].covered_ms, 60_000);
        assert_eq!(samples[0].ts, netmon::sample_ts(d, 0));
        assert_eq!(load_range(&dir, from + 60, to).len(), 1);
        assert!(load_range(&dir, from, from).is_empty());

        // retensi 90 hari: file 2026-09-01 terhapus, file hari ini tetap
        assert_eq!(prune(&dir, d, 90), 1);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn state_round_trip() {
        let path = std::env::temp_dir().join(format!("abdi-netstate-test-{}.toml", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let st = NetState { widget_x: Some(120), widget_y: Some(40), widget_visible: Some(false) };
        st.save(&path).unwrap();
        assert_eq!(NetState::load(&path), st);
        let _ = std::fs::remove_file(&path);
    }
}

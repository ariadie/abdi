//! Monitor kecepatan jaringan (pengganti dasar NetSpeedMeter): format angka,
//! format CSV harian per menit, dan agregasi trend untuk grafik.
//!
//! Modul ini murni (tanpa I/O, tanpa Win32) agar mudah diuji. Penulisan file
//! dan pengambilan angka dari sistem ada di `abdi-agent` (`net.rs`, `netstore.rs`).

use crate::lang::Lang;
use chrono::{Local, NaiveDate, TimeZone, Timelike};
use serde::Deserialize;
use std::collections::BTreeMap;

// ---------------------------------------------------------------------------
// Format angka
// ---------------------------------------------------------------------------

const SPEED_UNITS: [&str; 5] = ["B/s", "KB/s", "MB/s", "GB/s", "TB/s"];
const BIT_UNITS: [&str; 5] = ["bps", "Kbps", "Mbps", "Gbps", "Tbps"];
const SIZE_UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];

/// Satuan tampilan kecepatan. Bawaan `bits` seperti NetSpeedMeter (desimal: 1 Mbps = 1000 Kbps).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SpeedUnit {
    #[default]
    Bits,
    Bytes,
}

fn trim_decimal(s: &str) -> String {
    let mut out = s.replace('.', ",");
    if out.contains(',') {
        while out.ends_with('0') {
            out.pop();
        }
        if out.ends_with(',') {
            out.pop();
        }
    }
    out
}

/// Tiga angka penting dengan desimal koma Indonesia: `0 B/s`, `1 KB/s`,
/// `45,2 KB/s`, `1,24 MB/s`. Basis 1024, satuan naik bila ≥ 1023,5.
fn fmt_unit(value: u64, units: &[&str]) -> String {
    if value < 1024 {
        return format!("{value} {}", units[0]);
    }
    let mut v = value as f64 / 1024.0;
    let mut u = 1;
    while v >= 1023.5 && u < units.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    let raw = if v < 10.0 {
        format!("{v:.2}")
    } else if v < 100.0 {
        format!("{v:.1}")
    } else {
        format!("{v:.0}")
    };
    format!("{} {}", trim_decimal(&raw), units[u])
}

/// Kecepatan dalam byte per detik, basis 1024: `1,24 MB/s`.
pub fn fmt_speed(bytes_per_sec: u64) -> String {
    fmt_unit(bytes_per_sec, &SPEED_UNITS)
}

/// Kecepatan dalam bit per detik, basis 1000 (gaya NetSpeedMeter): `3,15 Mbps`.
pub fn fmt_bits(bytes_per_sec: u64) -> String {
    let bits = bytes_per_sec.saturating_mul(8);
    if bits < 1000 {
        return format!("{bits} bps");
    }
    let mut v = bits as f64 / 1000.0;
    let mut u = 1;
    while v >= 999.5 && u < BIT_UNITS.len() - 1 {
        v /= 1000.0;
        u += 1;
    }
    let raw = if v < 10.0 {
        format!("{v:.2}")
    } else if v < 100.0 {
        format!("{v:.1}")
    } else {
        format!("{v:.0}")
    };
    format!("{} {}", trim_decimal(&raw), BIT_UNITS[u])
}

/// Format kecepatan sesuai satuan yang dipilih (`netmon.toml`: `unit = "bits" | "bytes"`).
pub fn fmt_speed_unit(bytes_per_sec: u64, unit: SpeedUnit) -> String {
    match unit {
        SpeedUnit::Bits => fmt_bits(bytes_per_sec),
        SpeedUnit::Bytes => fmt_speed(bytes_per_sec),
    }
}

pub fn fmt_bytes(total: u64) -> String {
    fmt_unit(total, &SIZE_UNITS)
}

/// Durasi singkat: `45 detik`, `12 menit`, `2 jam 35 menit`, `1 hari 1 jam`.
pub fn fmt_span(secs: u64) -> String {
    if secs < 60 {
        return format!("{secs} detik");
    }
    let mins = secs / 60;
    if mins < 60 {
        return format!("{mins} menit");
    }
    let hours = mins / 60;
    if hours < 24 {
        let m = mins % 60;
        return if m == 0 { format!("{hours} jam") } else { format!("{hours} jam {m} menit") };
    }
    let days = hours / 24;
    let h = hours % 24;
    if h == 0 {
        format!("{days} hari")
    } else {
        format!("{days} hari {h} jam")
    }
}

// ---------------------------------------------------------------------------
// Waktu lokal
// ---------------------------------------------------------------------------

/// Epoch detik pukul 00:00 waktu lokal pada `date`. (WIB/WITA/WIT tanpa DST;
/// hari DST 23/25 jam tidak diperhitungkan — dicatat sebagai batasan.)
pub fn local_midnight_ts(date: NaiveDate) -> i64 {
    let naive = date.and_hms_opt(0, 0, 0).expect("00:00 selalu valid");
    Local
        .from_local_datetime(&naive)
        .earliest()
        .map(|d| d.timestamp())
        .unwrap_or_else(|| naive.and_utc().timestamp())
}

/// Epoch detik untuk sampel menit ke-`minute` (0..1439) pada `date`.
pub fn sample_ts(date: NaiveDate, minute: u16) -> i64 {
    local_midnight_ts(date) + minute as i64 * 60
}

/// Tanggal lokal dari epoch detik.
pub fn local_date(ts: i64) -> NaiveDate {
    Local
        .timestamp_opt(ts, 0)
        .earliest()
        .map(|d| d.date_naive())
        .unwrap_or_else(|| NaiveDate::from_ymd_opt(1970, 1, 1).unwrap())
}

/// Jam:menit lokal dari epoch detik.
pub fn local_hhmm(ts: i64) -> (u32, u32) {
    Local
        .timestamp_opt(ts, 0)
        .earliest()
        .map(|d| (d.hour(), d.minute()))
        .unwrap_or((0, 0))
}

pub fn day_file_name(date: NaiveDate) -> String {
    format!("{}.csv", date.format("%Y-%m-%d"))
}

/// Nama file `YYYY-MM-DD.csv` → tanggal (menolak format lain).
pub fn date_from_file_name(name: &str) -> Option<NaiveDate> {
    let stem = name.strip_suffix(".csv")?;
    let date = NaiveDate::parse_from_str(stem, "%Y-%m-%d").ok()?;
    (date.format("%Y-%m-%d").to_string() == stem).then_some(date)
}

// ---------------------------------------------------------------------------
// CSV harian
// ---------------------------------------------------------------------------

pub const CSV_MAGIC: &str = "# abdi netmon v1";
pub const CSV_COLUMNS: &str = "minute,down_bytes,up_bytes,down_peak_bps,up_peak_bps,samples";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MinuteSample {
    /// Menit dalam hari lokal: 0..1439.
    pub minute: u16,
    pub down_bytes: u64,
    pub up_bytes: u64,
    pub down_peak_bps: u32,
    pub up_peak_bps: u32,
    pub samples: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DayFile {
    pub date: NaiveDate,
    pub interval_ms: u32,
    pub samples: Vec<MinuteSample>,
}

pub fn csv_header(interval_ms: u32) -> String {
    format!("{CSV_MAGIC} interval_ms={interval_ms}")
}

pub fn csv_row(row: &MinuteSample) -> String {
    format!(
        "{:02}:{:02},{},{},{},{},{}",
        row.minute / 60,
        row.minute % 60,
        row.down_bytes,
        row.up_bytes,
        row.down_peak_bps,
        row.up_peak_bps,
        row.samples
    )
}

/// Isi lengkap satu file harian (header + baris terurut menit).
pub fn day_to_csv(interval_ms: u32, rows: &[MinuteSample]) -> String {
    let mut sorted = rows.to_vec();
    sorted.sort_by_key(|r| r.minute);
    let mut out = String::new();
    out.push_str(&csv_header(interval_ms));
    out.push('\n');
    out.push_str(CSV_COLUMNS);
    out.push('\n');
    for r in &sorted {
        out.push_str(&csv_row(r));
        out.push('\n');
    }
    out
}

fn parse_row(line: &str) -> Option<MinuteSample> {
    let mut it = line.split(',');
    let (h, m) = it.next()?.trim().split_once(':')?;
    let h: u16 = h.parse().ok()?;
    let m: u16 = m.parse().ok()?;
    if h > 23 || m > 59 {
        return None;
    }
    let down_bytes: u64 = it.next()?.trim().parse().ok()?;
    let up_bytes: u64 = it.next()?.trim().parse().ok()?;
    let down_peak_bps: u32 = it.next()?.trim().parse().ok()?;
    let up_peak_bps: u32 = it.next()?.trim().parse().ok()?;
    let samples: u16 = it.next()?.trim().parse().ok()?;
    if it.next().is_some() || samples == 0 {
        return None;
    }
    Some(MinuteSample { minute: h * 60 + m, down_bytes, up_bytes, down_peak_bps, up_peak_bps, samples })
}

/// Baca CSV harian dengan toleran: baris/header rusak dilewati, menit ganda
/// memakai baris terakhir, urutan tidak rapi diurutkan.
pub fn parse_day(src: &str, date: NaiveDate) -> DayFile {
    let mut interval_ms = 1000u32;
    let mut map: BTreeMap<u16, MinuteSample> = BTreeMap::new();
    for line in src.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('#') {
            for tok in line[1..].split_whitespace() {
                if let Some(v) = tok.strip_prefix("interval_ms=") {
                    if let Ok(n) = v.parse::<u32>() {
                        if (100..=60_000).contains(&n) {
                            interval_ms = n;
                        }
                    }
                }
            }
            continue;
        }
        if line.starts_with("minute,") {
            continue;
        }
        if let Some(row) = parse_row(line) {
            map.insert(row.minute, row);
        }
    }
    DayFile { date, interval_ms, samples: map.into_values().collect() }
}

// ---------------------------------------------------------------------------
// Agregasi trend
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sample {
    pub ts: i64,
    pub down_bytes: u64,
    pub up_bytes: u64,
    pub down_peak_bps: u32,
    pub up_peak_bps: u32,
    /// Total waktu yang benar-benar terukur di menit ini (ms).
    pub covered_ms: u64,
}

impl Sample {
    pub fn from_minute(date: NaiveDate, m: &MinuteSample, interval_ms: u32) -> Sample {
        Sample {
            ts: sample_ts(date, m.minute),
            down_bytes: m.down_bytes,
            up_bytes: m.up_bytes,
            down_peak_bps: m.down_peak_bps,
            up_peak_bps: m.up_peak_bps,
            covered_ms: m.samples as u64 * interval_ms as u64,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bucket {
    Min1,
    Min5,
    Min15,
    Hour1,
    Day1,
}

impl Bucket {
    pub fn secs(self) -> i64 {
        match self {
            Bucket::Min1 => 60,
            Bucket::Min5 => 300,
            Bucket::Min15 => 900,
            Bucket::Hour1 => 3600,
            Bucket::Day1 => 86_400,
        }
    }

    pub fn label(self, lang: Lang) -> &'static str {
        let t = lang.texts();
        match self {
            Bucket::Min1 => t.bucket_1m,
            Bucket::Min5 => t.bucket_5m,
            Bucket::Min15 => t.bucket_15m,
            Bucket::Hour1 => t.bucket_1h,
            Bucket::Day1 => t.bucket_1d,
        }
    }
}

/// Pilihan bucket otomatis agar grafik maksimal ±300–370 titik.
pub fn pick_bucket(range_secs: i64) -> Bucket {
    if range_secs <= 2 * 3600 {
        Bucket::Min1
    } else if range_secs <= 12 * 3600 {
        Bucket::Min5
    } else if range_secs <= 3 * 86_400 {
        Bucket::Min15
    } else if range_secs <= 14 * 86_400 {
        Bucket::Hour1
    } else {
        Bucket::Day1
    }
}

/// Awal bucket yang memuat `ts`, sejajar dengan tengah malam waktu lokal.
pub fn bucket_start(ts: i64, bucket: Bucket) -> i64 {
    let day0 = local_midnight_ts(local_date(ts));
    match bucket {
        Bucket::Day1 => day0,
        _ => {
            let secs = bucket.secs();
            let off = (ts - day0).max(0);
            day0 + (off / secs) * secs
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Point {
    pub start_ts: i64,
    pub down_avg_bps: u64,
    pub up_avg_bps: u64,
    pub down_peak_bps: u32,
    pub up_peak_bps: u32,
    pub down_bytes: u64,
    pub up_bytes: u64,
    pub covered_ms: u64,
}

/// Kumpulkan sampel dalam `[from_ts, to_ts)` ke bucket; rata-rata memakai
/// waktu tercakup (`covered_ms`), bukan panjang bucket, sehingga menit kosong
/// tidak menyeret rata-rata turun. Bucket tanpa sampel tidak muncul (gap).
pub fn aggregate(samples: &[Sample], from_ts: i64, to_ts: i64, bucket: Bucket) -> Vec<Point> {
    let mut map: BTreeMap<i64, Point> = BTreeMap::new();
    for s in samples {
        if s.ts < from_ts || s.ts >= to_ts || s.covered_ms == 0 {
            continue;
        }
        let key = bucket_start(s.ts, bucket);
        let e = map.entry(key).or_insert(Point {
            start_ts: key,
            down_avg_bps: 0,
            up_avg_bps: 0,
            down_peak_bps: 0,
            up_peak_bps: 0,
            down_bytes: 0,
            up_bytes: 0,
            covered_ms: 0,
        });
        e.down_bytes += s.down_bytes;
        e.up_bytes += s.up_bytes;
        e.covered_ms += s.covered_ms;
        e.down_peak_bps = e.down_peak_bps.max(s.down_peak_bps);
        e.up_peak_bps = e.up_peak_bps.max(s.up_peak_bps);
    }
    map.into_values()
        .map(|mut p| {
            if p.covered_ms > 0 {
                p.down_avg_bps = p.down_bytes * 1000 / p.covered_ms;
                p.up_avg_bps = p.up_bytes * 1000 / p.covered_ms;
            }
            p
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gap {
    pub start_ts: i64,
    pub end_ts: i64,
}

/// Lubang data di antara dua titik yang berurutan (bucket hilang).
pub fn gaps(points: &[Point], bucket: Bucket) -> Vec<Gap> {
    let step = bucket.secs();
    let mut out = Vec::new();
    for w in points.windows(2) {
        let (a, b) = (&w[0], &w[1]);
        if b.start_ts - a.start_ts > step {
            out.push(Gap { start_ts: a.start_ts + step, end_ts: b.start_ts });
        }
    }
    out
}

/// Batas atas sumbu Y yang "bulat" (1-2-5 × 10ⁿ) ≥ `max_bps`.
pub fn nice_axis_max(max_bps: u64) -> u64 {
    if max_bps == 0 {
        return 1024;
    }
    let max = max_bps as f64;
    let base = 10f64.powf(max.log10().floor());
    let m = max / base;
    let nice = if m <= 1.0 {
        1.0
    } else if m <= 2.0 {
        2.0
    } else if m <= 5.0 {
        5.0
    } else {
        10.0
    };
    (nice * base).ceil() as u64
}

// ---------------------------------------------------------------------------
// Rentang waktu
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    H1,
    H6,
    H24,
    D7,
    D30,
}

impl Preset {
    pub const ALL: [Preset; 5] = [Preset::H1, Preset::H6, Preset::H24, Preset::D7, Preset::D30];

    pub fn label(self, lang: Lang) -> &'static str {
        let t = lang.texts();
        match self {
            Preset::H1 => t.preset_1h,
            Preset::H6 => t.preset_6h,
            Preset::H24 => t.preset_24h,
            Preset::D7 => t.preset_7d,
            Preset::D30 => t.preset_30d,
        }
    }

    pub fn secs(self) -> i64 {
        match self {
            Preset::H1 => 3600,
            Preset::H6 => 6 * 3600,
            Preset::H24 => 86_400,
            Preset::D7 => 7 * 86_400,
            Preset::D30 => 30 * 86_400,
        }
    }
}

/// Rentang `[now - durasi, now)` untuk sebuah preset.
pub fn preset_bounds(preset: Preset, now_ts: i64) -> (i64, i64) {
    (now_ts - preset.secs(), now_ts)
}

/// Rentang tanggal lokal inklusif `from..=to` → `[from 00:00, to+1 00:00)`.
pub fn date_bounds(from: NaiveDate, to: NaiveDate) -> Option<(i64, i64)> {
    if to < from {
        return None;
    }
    let end = to.succ_opt()?;
    Some((local_midnight_ts(from), local_midnight_ts(end)))
}

// ---------------------------------------------------------------------------
// Sunting konfigurasi minimal (menu tray menulis `enabled`)
// ---------------------------------------------------------------------------

/// Ganti nilai kunci `enabled` pada teks TOML tanpa menyentuh baris/ komentar
/// lain. Bila tidak ada, sisipkan di awal.
pub fn patch_enabled(src: &str, enabled: bool) -> String {
    let val = if enabled { "true" } else { "false" };
    let mut out = String::new();
    let mut replaced = false;
    for line in src.lines() {
        if !replaced {
            let trimmed = line.trim_start();
            if let Some(rest) = trimmed.strip_prefix("enabled") {
                let after = rest.trim_start();
                if let Some(after_eq) = after.strip_prefix('=') {
                    // Pertahankan spasi + komentar di kanan nilai.
                    let tail = after_eq
                        .find('#')
                        .map(|i| {
                            let ws = after_eq[..i]
                                .rfind(|c: char| c != ' ' && c != '\t')
                                .map(|j| j + 1)
                                .unwrap_or(0);
                            &after_eq[ws..]
                        })
                        .unwrap_or("");
                    out.push_str("enabled = ");
                    out.push_str(val);
                    out.push_str(tail);
                    out.push('\n');
                    replaced = true;
                    continue;
                }
            }
        }
        out.push_str(line);
        out.push('\n');
    }
    if replaced {
        out
    } else {
        format!("enabled = {val}\n{src}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 26).unwrap()
    }

    fn ms(minute: u16, down: u64, up: u64, down_peak: u32, up_peak: u32, n: u16) -> MinuteSample {
        MinuteSample {
            minute,
            down_bytes: down,
            up_bytes: up,
            down_peak_bps: down_peak,
            up_peak_bps: up_peak,
            samples: n,
        }
    }

    #[test]
    fn speed_formatting_units_and_separator() {
        assert_eq!(fmt_speed(0), "0 B/s");
        assert_eq!(fmt_speed(1023), "1023 B/s");
        assert_eq!(fmt_speed(1024), "1 KB/s");
        assert_eq!(fmt_speed(1536), "1,5 KB/s");
        assert_eq!(fmt_speed(46_285), "45,2 KB/s");
        assert_eq!(fmt_speed(1_300_000), "1,24 MB/s");
        assert_eq!(fmt_speed(1024 * 1024), "1 MB/s");
        assert_eq!(fmt_speed(1024 * 1024 * 1024 * 2 + 512 * 1024 * 1024), "2,5 GB/s");
        // 1024 KB/s dibulatkan naik ke MB/s, bukan "1024 KB/s".
        assert_eq!(fmt_speed(1023 * 1024 + 1023), "1 MB/s");
    }

    #[test]
    fn bits_formatting_matches_netspeedmeter_style() {
        assert_eq!(fmt_bits(0), "0 bps");
        assert_eq!(fmt_bits(123), "984 bps");
        assert_eq!(fmt_bits(125), "1 Kbps");
        assert_eq!(fmt_bits(23_450), "188 Kbps");
        assert_eq!(fmt_bits(385 * 1024), "3,15 Mbps");
        assert_eq!(fmt_bits(1_250_000), "10 Mbps");
        assert_eq!(fmt_bits(125_000_000), "1 Gbps");
        assert_eq!(fmt_speed_unit(385 * 1024, SpeedUnit::Bytes), "385 KB/s");
        assert_eq!(fmt_speed_unit(385 * 1024, SpeedUnit::Bits), "3,15 Mbps");
        assert_eq!(SpeedUnit::default(), SpeedUnit::Bits);
    }

    #[test]
    fn bytes_and_span_formatting() {
        assert_eq!(fmt_bytes(0), "0 B");
        assert_eq!(fmt_bytes(512), "512 B");
        assert_eq!(fmt_bytes(4500), "4,39 KB");
        assert_eq!(fmt_bytes(4_400_000_000), "4,1 GB");
        assert_eq!(fmt_span(45), "45 detik");
        assert_eq!(fmt_span(59), "59 detik");
        assert_eq!(fmt_span(60), "1 menit");
        assert_eq!(fmt_span(3600), "1 jam");
        assert_eq!(fmt_span(9300), "2 jam 35 menit");
        assert_eq!(fmt_span(86_400), "1 hari");
        assert_eq!(fmt_span(90_000), "1 hari 1 jam");
    }

    #[test]
    fn csv_round_trip_and_order() {
        let rows = vec![ms(61, 1200, 340, 500, 200, 60), ms(0, 7340032, 1048576, 2_140_000, 412_000, 60)];
        let text = day_to_csv(1000, &rows);
        assert!(text.starts_with("# abdi netmon v1 interval_ms=1000\n"));
        let back = parse_day(&text, date());
        assert_eq!(back.interval_ms, 1000);
        assert_eq!(back.samples, vec![ms(0, 7340032, 1048576, 2_140_000, 412_000, 60), ms(61, 1200, 340, 500, 200, 60)]);
    }

    #[test]
    fn csv_is_tolerant_to_damage_and_duplicates() {
        let src = "\
# abdi netmon v1 interval_ms=500
minute,down_bytes,up_bytes,down_peak_bps,up_peak_bps,samples
00:02,300,40,120,20,30
rusak total
00:01,100,10,50,5,30
00:02,900,90,400,60,30
00:99,1,1,1,1,1
00:03,1,1,1,1,0
00:04,1,1
";
        let d = parse_day(src, date());
        assert_eq!(d.interval_ms, 500);
        // menit 1, menit 2 (baris terakhir menang), baris rusak/duplikat/tanpa sampel dilewati
        assert_eq!(d.samples.len(), 2);
        assert_eq!(d.samples[0].minute, 1);
        assert_eq!(d.samples[1], ms(2, 900, 90, 400, 60, 30));
        // Text tanpa header tetap terbaca dengan interval bawaan.
        let plain = parse_day("00:10,10,20,30,40,50", date());
        assert_eq!(plain.interval_ms, 1000);
        assert_eq!(plain.samples[0].minute, 10);
    }

    #[test]
    fn bucket_picking_at_every_boundary() {
        assert_eq!(pick_bucket(60), Bucket::Min1);
        assert_eq!(pick_bucket(7200), Bucket::Min1);
        assert_eq!(pick_bucket(7201), Bucket::Min5);
        assert_eq!(pick_bucket(43_200), Bucket::Min5);
        assert_eq!(pick_bucket(43_201), Bucket::Min15);
        assert_eq!(pick_bucket(259_200), Bucket::Min15);
        assert_eq!(pick_bucket(259_201), Bucket::Hour1);
        assert_eq!(pick_bucket(1_209_600), Bucket::Hour1);
        assert_eq!(pick_bucket(1_209_601), Bucket::Day1);
        assert_eq!(Bucket::Hour1.secs(), 3600);
    }

    #[test]
    fn aggregate_averages_over_covered_time_and_keeps_peaks() {
        let d = date();
        // 5 menit data dengan menit ke-3 hilang; interval 500 ms (sampel 30 = 15 dtk).
        let rows = vec![
            ms(0, 600, 60, 100, 10, 30),
            ms(1, 1200, 120, 200, 20, 30),
            ms(3, 300, 30, 900, 90, 30),
            ms(4, 0, 0, 0, 0, 30),
        ];
        let samples: Vec<Sample> = rows.iter().map(|m| Sample::from_minute(d, m, 500)).collect();
        assert_eq!(samples[0].ts, sample_ts(d, 0));
        assert_eq!(samples[0].covered_ms, 15_000);

        let (from, to) = (local_midnight_ts(d), local_midnight_ts(d) + 3600);
        let pts = aggregate(&samples, from, to, Bucket::Min1);
        assert_eq!(pts.len(), 4, "menit kosong tidak ikut menjadi titik");
        assert_eq!(pts[0].start_ts, sample_ts(d, 0));
        // 600 byte / 15 dtk = 40 B/s
        assert_eq!(pts[0].down_avg_bps, 40);
        assert_eq!(pts[0].up_avg_bps, 4);
        assert_eq!(pts[2].down_peak_bps, 900);
        assert_eq!(pts[3].down_avg_bps, 0);

        // Filter rentang: hanya menit 1..3.
        let pts = aggregate(&samples, sample_ts(d, 1), sample_ts(d, 3), Bucket::Min1);
        assert_eq!(pts.len(), 1);
        assert_eq!(pts[0].start_ts, sample_ts(d, 1));
        // Rentang kosong.
        assert!(aggregate(&samples, from + 7200, to, Bucket::Min1).is_empty());
    }

    #[test]
    fn aggregate_merges_minutes_into_bigger_buckets() {
        let d = date();
        let rows: Vec<MinuteSample> = (0..120).map(|m| ms(m, 60_000, 6_000, 5_000, 500, 60)).collect();
        let samples: Vec<Sample> = rows.iter().map(|m| Sample::from_minute(d, m, 1000)).collect();
        let (from, to) = (local_midnight_ts(d), local_midnight_ts(d) + 7200);

        let pts = aggregate(&samples, from, to, Bucket::Hour1);
        assert_eq!(pts.len(), 2);
        assert_eq!(pts[0].start_ts, from);
        assert_eq!(pts[1].start_ts, from + 3600);
        // 60 menit × 60_000 byte = 3,6 MB per jam / 3600 dtk = 1000 B/s
        assert_eq!(pts[0].down_bytes, 3_600_000);
        assert_eq!(pts[0].down_avg_bps, 1000);
        assert_eq!(pts[0].down_peak_bps, 5000);
        assert_eq!(pts[0].covered_ms, 3_600_000);

        let pts = aggregate(&samples, from, to, Bucket::Min5);
        assert_eq!(pts.len(), 24);
        assert_eq!(pts[0].down_bytes, 5 * 60_000);
        assert_eq!(pts[0].down_avg_bps, 1000);
    }

    #[test]
    fn gaps_detected_only_between_points() {
        let d = date();
        let rows = vec![
            ms(0, 1, 1, 1, 1, 60),
            ms(1, 1, 1, 1, 1, 60),
            ms(2, 1, 1, 1, 1, 60),
            ms(5, 1, 1, 1, 1, 60),
            ms(6, 1, 1, 1, 1, 60),
        ];
        let samples: Vec<Sample> = rows.iter().map(|m| Sample::from_minute(d, m, 1000)).collect();
        let (from, to) = (local_midnight_ts(d), local_midnight_ts(d) + 3600);
        let pts = aggregate(&samples, from, to, Bucket::Min1);
        let g = gaps(&pts, Bucket::Min1);
        assert_eq!(g.len(), 1);
        assert_eq!(g[0], Gap { start_ts: sample_ts(d, 3), end_ts: sample_ts(d, 5) });
        // Tanpa lubang → tidak ada gap; gap di awal rentang bukan gap.
        let pts = aggregate(&samples[..3], from, to, Bucket::Min1);
        assert!(gaps(&pts, Bucket::Min1).is_empty());
    }

    #[test]
    fn nice_axis_values() {
        assert_eq!(nice_axis_max(0), 1024);
        assert_eq!(nice_axis_max(1), 1);
        assert_eq!(nice_axis_max(3), 5);
        assert_eq!(nice_axis_max(1500), 2000);
        assert_eq!(nice_axis_max(2000), 2000);
        assert_eq!(nice_axis_max(6000), 10_000);
        assert_eq!(nice_axis_max(12_000), 20_000);
        assert_eq!(nice_axis_max(30_000), 50_000);
        assert_eq!(nice_axis_max(70_000), 100_000);
    }

    #[test]
    fn presets_and_date_bounds() {
        let (from, to) = preset_bounds(Preset::H24, 1_000_000);
        assert_eq!(to - from, 86_400);
        assert_eq!(from, 1_000_000 - 86_400);
        assert_eq!(Preset::H1.label(Lang::Id), "1 jam");
        assert_eq!(Preset::H1.label(Lang::En), "1 hour");
        assert_eq!(Preset::ALL.len(), 5);

        let a = NaiveDate::from_ymd_opt(2026, 12, 20).unwrap();
        let b = NaiveDate::from_ymd_opt(2026, 12, 22).unwrap();
        let (from, to) = date_bounds(a, b).unwrap();
        assert_eq!(from, local_midnight_ts(a));
        assert_eq!(to, local_midnight_ts(NaiveDate::from_ymd_opt(2026, 12, 23).unwrap()));
        assert_eq!(to - from, 3 * 86_400);
        assert!(date_bounds(b, a).is_none());
        let (from, to) = date_bounds(a, a).unwrap();
        assert_eq!(to - from, 86_400);
    }

    #[test]
    fn file_names_and_local_time_helpers() {
        let d = date();
        assert_eq!(day_file_name(d), "2026-12-26.csv");
        assert_eq!(date_from_file_name("2026-12-26.csv"), Some(d));
        assert_eq!(date_from_file_name("2026-1-5.csv"), None);
        assert_eq!(date_from_file_name("catatan.csv"), None);
        assert_eq!(date_from_file_name("2026-12-26.csv.bak"), None);

        let ts = sample_ts(d, 14 * 60 + 5);
        assert_eq!(local_date(ts), d);
        assert_eq!(local_hhmm(ts), (14, 5));
        // Bucket harian mulai tepat di tengah malam lokal.
        assert_eq!(bucket_start(ts, Bucket::Day1), local_midnight_ts(d));
        assert_eq!(bucket_start(ts, Bucket::Hour1), local_midnight_ts(d) + 14 * 3600);
        assert_eq!(bucket_start(ts, Bucket::Min5), ts);
    }

    #[test]
    fn patch_enabled_keeps_other_lines_and_comments() {
        let src = "# komentar\nenabled = false            # rekam riwayat\ninterval_ms = 1000\nenabled_unused = 1\n";
        let out = patch_enabled(src, true);
        assert!(out.contains("enabled = true            # rekam riwayat\n"));
        assert!(out.contains("interval_ms = 1000\n"));
        assert!(out.contains("enabled_unused = 1\n"));
        assert_eq!(patch_enabled(&out, false), out.replace("enabled = true", "enabled = false"));

        let no_key = "interval_ms = 1000\n";
        let out = patch_enabled(no_key, false);
        assert!(out.starts_with("enabled = false\n"));
        assert!(out.contains("interval_ms = 1000"));
    }
}

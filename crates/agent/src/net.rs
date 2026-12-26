//! Sampler kecepatan jaringan (Windows): `GetIfTable2` tiap `interval_ms`,
//! hitung delta byte per antarmuka fisik, simpan ke ring buffer 60 detik dan
//! (bila direkam) agregasi menit ke CSV harian.

use crate::netstore::{append_minute, prune, NetmonConfig};
use abdi_core::netmon::MinuteSample;
use chrono::{Local, Timelike};
use regex::Regex;
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows_sys::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
use windows_sys::Win32::NetworkManagement::Ndis::IfOperStatusUp;

/// Panjang riwayat di memori untuk sparkline (detik).
pub const HISTORY_LEN: usize = 60;

/// Berapa kali `interval_ms` sebelum sebuah tick dianggap gap (sleep/hang).
const GAP_FACTOR: u64 = 3;

// ---------------------------------------------------------------------------
// Keadaan bersama antara sampler dan UI
// ---------------------------------------------------------------------------

pub struct NetShared {
    down_bps: AtomicU64,
    up_bps: AtomicU64,
    /// `true` = hasil sampler dicatat ke CSV harian.
    pub recording: AtomicBool,
    pub stop: AtomicBool,
    history: Mutex<VecDeque<(u64, u64)>>,
}

impl NetShared {
    pub fn new(recording: bool) -> Self {
        Self {
            down_bps: AtomicU64::new(0),
            up_bps: AtomicU64::new(0),
            recording: AtomicBool::new(recording),
            stop: AtomicBool::new(false),
            history: Mutex::new(VecDeque::with_capacity(HISTORY_LEN)),
        }
    }

    /// Kecepatan terakhir (unduh, unggah) dalam B/s.
    pub fn snapshot(&self) -> (u64, u64) {
        (self.down_bps.load(Ordering::Relaxed), self.up_bps.load(Ordering::Relaxed))
    }

    /// Riwayat 60 tick terakhir (lama → baru) untuk sparkline.
    pub fn history(&self) -> Vec<(u64, u64)> {
        self.history.lock().map(|h| h.iter().copied().collect()).unwrap_or_default()
    }

    fn push(&self, down: u64, up: u64) {
        self.down_bps.store(down, Ordering::Relaxed);
        self.up_bps.store(up, Ordering::Relaxed);
        if let Ok(mut h) = self.history.lock() {
            if h.len() == HISTORY_LEN {
                h.pop_front();
            }
            h.push_back((down, up));
        }
    }
}

// ---------------------------------------------------------------------------
// Filter adaptor
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct AdapterFilter {
    only: Option<Vec<String>>,
    exclude: Option<Regex>,
}

impl AdapterFilter {
    pub fn from_config(cfg: &NetmonConfig) -> Self {
        let only = cfg.adapters.only_names();
        let exclude = if only.is_some() {
            // Pilihan eksplisit pengguna tidak disaring regex lagi.
            None
        } else {
            Regex::new(&cfg.exclude).ok()
        };
        Self { only, exclude }
    }

    fn accepts(&self, alias: &str, desc: &str, if_type: u32) -> bool {
        // loopback (24) & tunnel (131) tidak pernah dihitung
        if if_type == 24 || if_type == 131 {
            return false;
        }
        if let Some(only) = &self.only {
            return only.iter().any(|n| n.eq_ignore_ascii_case(alias));
        }
        if let Some(re) = &self.exclude {
            if re.is_match(alias) || re.is_match(desc) {
                return false;
            }
        }
        true
    }

    fn describe(&self) -> String {
        match &self.only {
            Some(v) => format!("adaptor {:?}", v),
            None => match &self.exclude {
                Some(re) => format!("auto, kecuali /{}/", re.as_str()),
                None => "auto".to_string(),
            },
        }
    }
}

// ---------------------------------------------------------------------------
// Pembacaan penghitung byte (Win32)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Default)]
struct Counters {
    down: u64,
    up: u64,
}

fn utf16z(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

/// Ambil InOctets/OutOctets semua antarmuka yang lolos filter, dikunci LUID.
fn read_counters(filter: &AdapterFilter) -> anyhow::Result<HashMap<u64, Counters>> {
    let mut map = HashMap::new();
    unsafe {
        let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        let rc = GetIfTable2(&mut table);
        if rc != 0 || table.is_null() {
            anyhow::bail!("GetIfTable2 gagal (kode {rc})");
        }
        let n = (*table).NumEntries as usize;
        let rows = (*table).Table.as_ptr();
        for i in 0..n {
            let row = &*rows.add(i);
            if row.OperStatus != IfOperStatusUp {
                continue;
            }
            // bit 0 InterfaceAndOperStatusFlags = HardwareInterface (membuang Wintun/VPN virtual)
            if row.InterfaceAndOperStatusFlags._bitfield & 1 == 0 {
                continue;
            }
            let alias = utf16z(&row.Alias);
            let desc = utf16z(&row.Description);
            if !filter.accepts(&alias, &desc, row.Type) {
                continue;
            }
            let luid = row.InterfaceLuid.Value;
            map.insert(luid, Counters { down: row.InOctets, up: row.OutOctets });
        }
        FreeMibTable(table as *const std::ffi::c_void);
    }
    Ok(map)
}

// ---------------------------------------------------------------------------
// Sampler
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct SamplerCfg {
    pub interval_ms: u32,
    pub retention_days: u32,
    pub dir: PathBuf,
    pub filter: AdapterFilter,
}

struct MinuteAcc {
    date: chrono::NaiveDate,
    minute: u16,
    down_bytes: u64,
    up_bytes: u64,
    down_peak: u32,
    up_peak: u32,
    samples: u16,
}

impl MinuteAcc {
    fn new(date: chrono::NaiveDate, minute: u16) -> Self {
        Self { date, minute, down_bytes: 0, up_bytes: 0, down_peak: 0, up_peak: 0, samples: 0 }
    }

    fn add(&mut self, down: u64, up: u64, down_bps: u64, up_bps: u64) {
        self.down_bytes = self.down_bytes.saturating_add(down);
        self.up_bytes = self.up_bytes.saturating_add(up);
        self.down_peak = self.down_peak.max(down_bps.min(u32::MAX as u64) as u32);
        self.up_peak = self.up_peak.max(up_bps.min(u32::MAX as u64) as u32);
        self.samples = self.samples.saturating_add(1);
    }

    fn row(&self) -> MinuteSample {
        MinuteSample {
            minute: self.minute,
            down_bytes: self.down_bytes,
            up_bytes: self.up_bytes,
            down_peak_bps: self.down_peak,
            up_peak_bps: self.up_peak,
            samples: self.samples,
        }
    }
}

/// Jalankan thread sampler. Berhenti saat `shared.stop` diset `true`; menit
/// berjalan di-flush sebelum thread selesai.
pub fn spawn(shared: Arc<NetShared>, cfg: SamplerCfg) -> JoinHandle<()> {
    std::thread::Builder::new()
        .name("abdi-netmon".into())
        .spawn(move || sampler_loop(shared, cfg))
        .expect("thread sampler")
}

fn sampler_loop(shared: Arc<NetShared>, cfg: SamplerCfg) {
    let interval = cfg.interval_ms.clamp(500, 5000) as u64;
    tracing::info!(
        "netmon: sampler mulai (interval {interval} ms, retensi {} hari, {})",
        cfg.retention_days,
        cfg.filter.describe()
    );

    let mut baseline: HashMap<u64, Counters> = HashMap::new();
    let mut adapter_count: Option<usize> = None;
    let mut prev_tick: Option<Instant> = None;
    let mut acc: Option<MinuteAcc> = None;
    let mut last_prune = chrono::NaiveDate::from_ymd_opt(1970, 1, 1).unwrap();
    let mut err_streak: u32 = 0;

    loop {
        if shared.stop.load(Ordering::Acquire) {
            break;
        }
        let tick_start = Instant::now();
        let wall = Local::now();
        let date = wall.date_naive();
        let minute = (wall.hour() * 60 + wall.minute()) as u16;

        let mut down_bytes = 0u64;
        let mut up_bytes = 0u64;
        let mut down_bps = 0u64;
        let mut up_bps = 0u64;
        let mut measured = false;

        match read_counters(&cfg.filter) {
            Ok(cur) => {
                err_streak = 0;
                // Catat saat jumlah adaptor berubah (mis. Wi-Fi baru tersambung).
                if adapter_count != Some(cur.len()) {
                    adapter_count = Some(cur.len());
                    if cur.is_empty() {
                        tracing::warn!("netmon: belum ada adaptor yang cocok dengan filter");
                    } else {
                        tracing::info!("netmon: {} adaptor dipantau", cur.len());
                    }
                }
                if let Some(prev) = prev_tick {
                    let elapsed_ms = prev.elapsed().as_millis().max(1) as u64;
                    if elapsed_ms <= GAP_FACTOR * interval {
                        for (luid, c) in &cur {
                            if let Some(b) = baseline.get(luid) {
                                // Counter reset/mundur → 0, bukan lonjakan.
                                down_bytes += c.down.checked_sub(b.down).unwrap_or(0);
                                up_bytes += c.up.checked_sub(b.up).unwrap_or(0);
                            }
                            // adaptor baru: hanya dijadikan baseline tick ini
                        }
                        down_bps = down_bytes * 1000 / elapsed_ms;
                        up_bps = up_bytes * 1000 / elapsed_ms;
                        measured = true;
                    } else {
                        tracing::debug!("netmon: gap {elapsed_ms} ms dilewati (sleep/hang)");
                    }
                }
                baseline = cur;
                prev_tick = Some(tick_start);
            }
            Err(e) => {
                err_streak += 1;
                if err_streak == 1 || err_streak % 60 == 0 {
                    tracing::warn!("netmon: {e:#} (gagal {err_streak}× berurutan)");
                }
                prev_tick = Some(tick_start);
            }
        }

        if measured {
            shared.push(down_bps, up_bps);
        } else {
            shared.push(0, 0);
        }

        // Akumulasi menit + flush saat menit/tanggal berganti.
        if acc.as_ref().map(|a| (a.date, a.minute)) != Some((date, minute)) {
            flush(acc.take(), &cfg);
            if date != last_prune {
                last_prune = date;
                let removed = prune(&cfg.dir, date, cfg.retention_days);
                if removed > 0 {
                    tracing::info!("netmon: {removed} file riwayat lama dihapus");
                }
            }
            acc = Some(MinuteAcc::new(date, minute));
        }
        if shared.recording.load(Ordering::Relaxed) {
            if let Some(a) = acc.as_mut() {
                if measured {
                    a.add(down_bytes, up_bytes, down_bps, up_bps);
                }
            }
        }

        // Jaga irama tick tetap; tidur bertahap agar `stop` cepat direspons.
        let spent = tick_start.elapsed();
        let target = Duration::from_millis(interval);
        let mut slept = spent;
        while slept < target && !shared.stop.load(Ordering::Acquire) {
            let step = (target - slept).min(Duration::from_millis(100));
            std::thread::sleep(step);
            slept += step;
        }
    }

    flush(acc.take(), &cfg);
    tracing::info!("netmon: sampler berhenti");
}

fn flush(acc: Option<MinuteAcc>, cfg: &SamplerCfg) {
    let Some(acc) = acc else { return };
    if acc.samples == 0 {
        return;
    }
    match append_minute(&cfg.dir, acc.date, cfg.interval_ms.clamp(500, 5000), &acc.row()) {
        Ok(()) => {}
        Err(e) => tracing::warn!("netmon: gagal menulis riwayat: {e}"),
    }
}

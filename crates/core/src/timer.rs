//! Stopwatch per-id untuk aksi `timer`: satu pasangan hotkey berbagi satu
//! stopwatch (`op = "start"` memulai/mengulang, `op = "stop"` menghentikan dan
//! menghasilkan durasi terformat, mis. `"03:27"`).
//!
//! Murni: jam disuntik lewat parameter `now` (preseden trait `vars::Context`),
//! sehingga mudah diuji tanpa Windows. State hanya di memori — hilang saat
//! Abdi dijalankan ulang; penyimpanannya ada di sisi agent (`Mutex<Timers>`).

use chrono::NaiveDateTime;
use serde::Deserialize;
use std::collections::HashMap;

/// Operasi stopwatch aksi `timer`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimerOp {
    /// Mulai stopwatch; bila masih berjalan → diulang dari nol.
    Start,
    /// Hentikan stopwatch dan hasilkan durasinya.
    Stop,
}

/// Hasil satu operasi stopwatch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimerOutcome {
    /// Stopwatch mulai; tidak ada teks untuk disisipkan.
    Started,
    /// Mulai saat masih berjalan → stopwatch diulang dari nol
    /// (waktu berjalan sebelumnya dibuang).
    Restarted,
    /// Stopwatch berhenti; durasi siap disisipkan di kursor (mis. `"03:27"`).
    Stopped(String),
}

/// Kumpulan stopwatch yang sedang berjalan, dikelompokkan per `id`.
/// `id` yang sama pada beberapa hotkey berarti satu stopwatch yang sama.
#[derive(Default)]
pub struct Timers {
    running: HashMap<String, NaiveDateTime>,
}

impl Timers {
    pub fn new() -> Self {
        Self::default()
    }

    /// Proses satu operasi; `now` adalah jam saat ini (disuntik agar murni).
    /// `None` berarti tidak ada yang perlu disisipkan (stop tanpa start).
    pub fn handle(&mut self, id: &str, op: TimerOp, now: NaiveDateTime) -> Option<TimerOutcome> {
        match op {
            TimerOp::Start => {
                let baru = self.running.insert(id.to_string(), now);
                Some(if baru.is_some() { TimerOutcome::Restarted } else { TimerOutcome::Started })
            }
            TimerOp::Stop => {
                let started = self.running.remove(id)?;
                let detik = (now - started).num_seconds().max(0) as u64;
                Some(TimerOutcome::Stopped(fmt_elapsed(detik)))
            }
        }
    }
}

/// Format durasi detik: `mm:ss`, menjadi `h:mm:ss` bila ≥ 1 jam.
pub fn fmt_elapsed(total_secs: u64) -> String {
    let s = total_secs % 60;
    let m = (total_secs / 60) % 60;
    let h = total_secs / 3600;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn at(h: u32, m: u32, s: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, 27).unwrap().and_hms_opt(h, m, s).unwrap()
    }

    #[test]
    fn format_mmss_and_hmmss() {
        assert_eq!(fmt_elapsed(0), "00:00");
        assert_eq!(fmt_elapsed(9), "00:09");
        assert_eq!(fmt_elapsed(59), "00:59");
        assert_eq!(fmt_elapsed(60), "01:00");
        assert_eq!(fmt_elapsed(207), "03:27");
        assert_eq!(fmt_elapsed(3600), "1:00:00");
        assert_eq!(fmt_elapsed(3661), "1:01:01");
        assert_eq!(fmt_elapsed(90061), "25:01:01");
    }

    #[test]
    fn start_stop_round_trip() {
        let mut t = Timers::new();
        assert_eq!(t.handle("cek", TimerOp::Start, at(9, 0, 0)), Some(TimerOutcome::Started));
        assert_eq!(
            t.handle("cek", TimerOp::Stop, at(9, 3, 27)),
            Some(TimerOutcome::Stopped("03:27".into()))
        );
        // setelah berhenti, stop lagi tanpa start tidak menghasilkan apa pun
        assert_eq!(t.handle("cek", TimerOp::Stop, at(9, 4, 0)), None);
    }

    #[test]
    fn restart_resets_the_clock() {
        let mut t = Timers::new();
        assert_eq!(t.handle("cek", TimerOp::Start, at(9, 0, 0)), Some(TimerOutcome::Started));
        // masih berjalan → diulang (hasil berbeda agar umpan baliknya jelas)
        assert_eq!(t.handle("cek", TimerOp::Start, at(9, 10, 0)), Some(TimerOutcome::Restarted));
        assert_eq!(
            t.handle("cek", TimerOp::Stop, at(9, 10, 30)),
            Some(TimerOutcome::Stopped("00:30".into()))
        );
    }

    #[test]
    fn ids_are_independent() {
        let mut t = Timers::new();
        t.handle("a", TimerOp::Start, at(9, 0, 0));
        t.handle("b", TimerOp::Start, at(9, 1, 0));
        assert_eq!(
            t.handle("b", TimerOp::Stop, at(9, 2, 0)),
            Some(TimerOutcome::Stopped("01:00".into()))
        );
        assert_eq!(
            t.handle("a", TimerOp::Stop, at(9, 5, 0)),
            Some(TimerOutcome::Stopped("05:00".into()))
        );
    }

    #[test]
    fn stop_without_start_is_none_and_clock_skew_is_clamped() {
        let mut t = Timers::new();
        assert_eq!(t.handle("x", TimerOp::Stop, at(9, 0, 0)), None);
        // jam melompat mundur (mis. NTP) → durasi tidak pernah negatif
        t.handle("y", TimerOp::Start, at(10, 0, 0));
        assert_eq!(
            t.handle("y", TimerOp::Stop, at(9, 59, 0)),
            Some(TimerOutcome::Stopped("00:00".into()))
        );
    }
}

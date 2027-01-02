//! State global stopwatch aksi `timer` di sisi agent.
//!
//! Logika murninya ada di `abdi_core::timer` (teruji tanpa Windows); modul ini
//! hanya menyimpan `Timers` dalam satu `Mutex` global dan meneruskan operasi
//! dari `actions::dispatch` ke sana.

use abdi_core::timer::{TimerOp, TimerOutcome, Timers};
use chrono::NaiveDateTime;
use std::sync::{Mutex, OnceLock};

fn timers() -> &'static Mutex<Timers> {
    static TIMERS: OnceLock<Mutex<Timers>> = OnceLock::new();
    TIMERS.get_or_init(|| Mutex::new(Timers::new()))
}

/// Proses satu operasi stopwatch pada state global. `None` = tidak ada yang
/// perlu disisipkan (stop tanpa start). Mutex yang rusak (poisoned) tidak
/// mengunci modul ini: isinya tetap dipakai, operasi berikutnya jalan lagi.
pub fn handle(id: &str, op: TimerOp, now: NaiveDateTime) -> Option<TimerOutcome> {
    let mut timers = timers().lock().unwrap_or_else(|p| p.into_inner());
    timers.handle(id, op, now)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn at(h: u32, m: u32, s: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, 27).unwrap().and_hms_opt(h, m, s).unwrap()
    }

    #[test]
    fn global_state_survives_across_calls() {
        // id unik agar tidak bentrok dengan tes lain yang berbagi state global
        assert_eq!(
            handle("uji-global", TimerOp::Start, at(8, 0, 0)),
            Some(TimerOutcome::Started)
        );
        assert_eq!(
            handle("uji-global", TimerOp::Stop, at(8, 1, 5)),
            Some(TimerOutcome::Stopped("01:05".into()))
        );
    }
}

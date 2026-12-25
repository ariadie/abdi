//! Logika tombol panik: Esc ditekan-lepas N kali beruntun dengan jarak antar-tekan
//! kurang dari `GAP_MS` → pemicu konfirmasi. Murni dan bebas jam dinding agar mudah diuji.

/// Pelacak rangkaian penekanan Esc.
#[derive(Debug, Clone, PartialEq)]
pub struct EscTracker {
    count: u32,
    last: Option<u64>,
}

impl EscTracker {
    /// Jumlah penekanan yang harus tercapai.
    pub const N: u32 = 5;
    /// Jarak maksimum antar penekanan (ms).
    pub const GAP_MS: u64 = 1000;

    pub const fn new() -> Self {
        Self { count: 0, last: None }
    }

    /// Catat satu penekanan pada `now_ms` (ms monotonic). Mengembalikan `true`
    /// tepat pada penekanan ke-[`Self::N`] yang memenuhi syarat jarak.
    pub fn press(&mut self, now_ms: u64) -> bool {
        match self.last {
            Some(t) if now_ms.saturating_sub(t) < Self::GAP_MS => self.count += 1,
            _ => self.count = 1,
        }
        self.last = Some(now_ms);
        self.count >= Self::N
    }

    /// Kosongkan rangkaian (dipanggil setelah pemicu diterapkan).
    pub fn reset(&mut self) {
        self.count = 0;
        self.last = None;
    }
}

impl Default for EscTracker {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triggers_exactly_on_fifth_press() {
        let mut t = EscTracker::new();
        assert!(!t.press(0));
        assert!(!t.press(400));
        assert!(!t.press(800));
        assert!(!t.press(1200));
        assert!(t.press(1600), "tekanan ke-5 memicu");
    }

    #[test]
    fn gap_over_one_second_resets_chain() {
        let mut t = EscTracker::new();
        for i in 0..4 {
            assert!(!t.press(i * 500));
        }
        // Jarak dari tekanan terakhir (1500) ke 2700 = 1200 ms >= 1000 → mulai dari satu.
        assert!(!t.press(2700));
        assert!(!t.press(3000));
        assert!(!t.press(3400));
        assert!(!t.press(3800));
        assert!(t.press(4200));
    }

    #[test]
    fn boundary_exactly_one_second_is_a_reset() {
        let mut t = EscTracker::new();
        t.press(0);
        // 1000 ms persis = TIDAK "kurang dari 1 detik" → rangkaian mulai dari satu.
        assert!(!t.press(1000));
        assert!(!t.press(1400));
        assert!(!t.press(1800));
        assert!(!t.press(2200));
        assert!(t.press(2600));
    }

    #[test]
    fn first_press_of_a_chain_never_triggers() {
        let mut t = EscTracker::new();
        assert!(!t.press(999_999));
    }

    #[test]
    fn reset_requires_full_chain_again() {
        let mut t = EscTracker::new();
        for i in 0..5 {
            t.press(i * 100);
        }
        t.reset();
        for i in 0..4 {
            assert!(!t.press(10_000 + i * 100));
        }
        assert!(t.press(10_400));
    }
}

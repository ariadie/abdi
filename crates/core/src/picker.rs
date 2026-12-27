//! Picker: entri daftar aksi + filter (logika murni, mudah diuji).
//!
//! Jendela picker-nya ada di agen (`crates/agent/src/picker.rs`); modul ini
//! hanya membawa data agar penyarannya bisa diuji tanpa Windows.

use crate::config::Action;

/// Satu baris di picker: label terbaca + kombinasi tombol + aksi yang dijalankan.
#[derive(Debug, Clone, PartialEq)]
pub struct PickerEntry {
    pub label: String,
    pub keys: String,
    pub action: Action,
}

/// Saring entri dengan satu substring tak-peduli-huruf pada label dan tombol.
/// Query kosong (atau cuma spasi) → semua entri. Urutan masukan dipertahankan.
pub fn filter(entries: &[PickerEntry], query: &str) -> Vec<PickerEntry> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return entries.to_vec();
    }
    entries
        .iter()
        .filter(|e| e.label.to_lowercase().contains(&q) || e.keys.to_lowercase().contains(&q))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entri(label: &str, keys: &str) -> PickerEntry {
        PickerEntry { label: label.into(), keys: keys.into(), action: Action::About }
    }

    #[test]
    fn empty_query_returns_all() {
        let e = vec![entri("A", "Ctrl+1"), entri("B", "Ctrl+2")];
        assert_eq!(filter(&e, "").len(), 2);
        assert_eq!(filter(&e, "   ").len(), 2);
    }

    #[test]
    fn substring_matches_label_and_keys() {
        let e = vec![
            entri("Cek level fan (OMEN)", "Ctrl+Alt+O"),
            entri("Tanggal hari ini", "Ctrl+Shift+D"),
        ];
        assert_eq!(filter(&e, "fan").len(), 1);
        assert_eq!(filter(&e, "shift+d").len(), 1);
        assert_eq!(filter(&e, "ctrl+alt").len(), 1);
        assert_eq!(filter(&e, "zzz").len(), 0);
    }

    #[test]
    fn case_insensitive_and_stable_order() {
        let e = vec![
            entri("Huruf BESAR", "Ctrl+Shift+U"),
            entri("Huruf besar (alias)", "Ctrl+Alt+U"),
            entri("Tanggal", "Ctrl+Shift+D"),
        ];
        let hasil = filter(&e, "BESAR");
        assert_eq!(hasil.len(), 2);
        assert_eq!(hasil[0].label, "Huruf BESAR");
        assert_eq!(hasil[1].label, "Huruf besar (alias)");
    }
}

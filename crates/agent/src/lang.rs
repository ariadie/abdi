//! Bahasa UI aktif: dibaca sekali dari `abdi.toml` saat start, lalu dipakai
//! semua komponen lewat [`t`]. Mengubah bahasa = edit `abdi.toml` + restart.

use abdi_core::lang::{Lang, Texts};
use std::sync::OnceLock;

static LANG: OnceLock<Lang> = OnceLock::new();

/// Simpan bahasa pilihan (dipanggil sekali di awal `app::run`).
pub fn init(l: Lang) {
    let _ = LANG.set(l);
}

/// Bahasa aktif; bila belum di-init (mis. dalam tes) → bawaan Inggris.
pub fn current() -> Lang {
    LANG.get().copied().unwrap_or(Lang::En)
}

/// Tabel teks UI untuk bahasa aktif.
pub fn t() -> &'static Texts {
    current().texts()
}

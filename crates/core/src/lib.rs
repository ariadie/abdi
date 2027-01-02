//! Abdi core: bagian yang tidak bergantung pada Windows, sehingga mudah diuji.
//!
//! * [`text`]    – pemecah kata, snake/kebab/camel/Pascal, Title Case
//! * [`step`]    – langkah transformasi clipboard (`Step`)
//! * [`timer`]   – stopwatch per-id aksi `timer` (mulai/henti → durasi `mm:ss`)
//! * [`datefmt`] – format tanggal gaya Windows (`.NET`) → strftime
//! * [`vars`]    – evaluator `#{variabel}` untuk teks yang disisipkan
//! * [`snippet`] – model snippet text expander + matcher
//! * [`combos`] – importer berkas ekspor combo (JSON) → snippet Abdi
//! * [`panic`]   – logika tombol panik Esc×5
//! * [`keys`]    – parser string hotkey, mis. "Ctrl+Shift+U"
//! * [`config`]  – model `hotkeys.toml` + `abdi.toml`
//! * [`lang`]    – bahasa UI + tabel teks aplikasi (EN/ID/ZH)
//! * [`picker`]  – entri daftar aksi + filter picker (murni)
//! * [`netmon`]  – monitor kecepatan jaringan: format, CSV harian, agregasi trend
//! * [`plugin`]  – protokol plugin eksternal v1 (handshake, sampel, aksi, plugins.toml)

pub mod combos;
pub mod config;
pub mod datefmt;
pub mod lang;
pub mod keys;
pub mod netmon;
pub mod panic;
pub mod picker;
pub mod plugin;
pub mod snippet;
pub mod step;
pub mod text;
pub mod timer;
pub mod vars;

pub use config::{Action, AbdiConfig, Hotkey, HotkeysFile};
pub use lang::{Lang, Texts};
pub use picker::PickerEntry;
pub use snippet::{Snippet, SnippetsFile};
pub use step::Step;
pub use timer::{TimerOp, TimerOutcome};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("konfigurasi tidak valid: {0}")]
    Config(String),
    #[error("hotkey tidak valid \"{0}\": {1}")]
    Key(String, String),
    #[error("regex tidak valid: {0}")]
    Regex(#[from] regex::Error),
    #[error("variabel tidak dikenal: #{{{0}}}")]
    UnknownVariable(String),
    #[error("sintaks variabel salah: {0}")]
    BadVariable(String),
}

pub type Result<T> = std::result::Result<T, Error>;

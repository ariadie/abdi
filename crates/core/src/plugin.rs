//! Protokol plugin eksternal Abdi (v1) — Tingkat 1: subprocess.
//!
//! Plugin = program `.exe` apa pun yang bicara **JSON-lines via stdin/stdout**
//! (pola LSP/MCP). Rancangan lengkap: `docs/desain-0.5.0-plugin.md`.
//!
//! Urutan percakapan:
//! 1. Abdi menjalankan plugin; plugin segera menulis **satu baris handshake**:
//!    `{"v":1,"id":"batt","name":"Baterai","data":{...},"actions":[...]}`
//! 2. Bila ada `data`: plugin menulis sampel berkala:
//!    `{"sample":{"batt":87}}` — Abdi menggambarnya sebagai baris tambahan widget.
//! 3. Aksi (`actions`) bisa dijalankan dari picker/hotkey; Abdi menulis:
//!    `{"exec":{"id":"detail","rid":7}}` → plugin menjawab sekali:
//!    `{"exec_reply":{"rid":7,"ok":true,"text":"AC plugged in, 100%"}}`
//!
//! Semua tipe di sini murni (parse/validasi/format teruji); proses hidup di
//! sisi agent (`agent/src/plugins.rs`). `plugins.toml` (daftar plugin milik
//! pengguna) juga dimodelkan di sini agar abdi tetap generik: path mesin
//! spesifik tidak pernah masuk kode/default.

use serde::Deserialize;
use std::collections::BTreeMap;

// ---------------------------------------------------------------------------
// Handshake
// ---------------------------------------------------------------------------

/// Baris pertama yang ditulis plugin saat start.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Handshake {
    /// Versi protokol; hanya `1` yang diterima v1.
    pub v: u32,
    /// Id plugin, dipakai `hotkeys.toml` untuk merujuk aksi (`a-z0-9_-`, maks 32).
    pub id: String,
    /// Nama tampil (dialog/log), maks 40 karakter.
    pub name: String,
    /// Deklarasi data widget (opsional).
    #[serde(default)]
    pub data: Option<DataSpec>,
    /// Daftar aksi yang bisa dijalankan (maks 16).
    #[serde(default)]
    pub actions: Vec<ActionSpec>,
}

/// Data berkala untuk widget: satu baris per field, urutan = urutan deklarasi.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct DataSpec {
    /// Periode sampel; 250..=60_000 ms.
    pub period_ms: u64,
    /// 1..=8 field.
    pub fields: Vec<FieldSpec>,
}

/// Satu baris widget: `label <nilai><unit>`, warna teks dari `color`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct FieldSpec {
    /// Kunci pada `{"sample":{...}}` (`a-z0-9_-`, unik, maks 32).
    pub key: String,
    /// Label tampil, maks 24 karakter.
    pub label: String,
    /// Satuan tanpa spasi pembuka: `%`/`°C` menempel, lainnya diberi spasi.
    #[serde(default)]
    pub unit: String,
    /// Angka di belakang koma: 0..=2.
    #[serde(default)]
    pub decimals: u8,
    /// Warna teks `#RRGGBB`; kosong = abu-abu bawaan widget.
    #[serde(default)]
    pub color: String,
}

/// Aksi yang bisa dijalankan lewat picker/hotkey.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ActionSpec {
    /// Id aksi (`a-z0-9_-`, unik antar plugin, maks 32).
    pub id: String,
    /// Label tampil di picker/toast, maks 60 karakter.
    pub label: String,
}

impl Handshake {
    /// Parse + validasi satu baris handshake. Galatnya string (pesan log,
    /// tidak diterjemahkan — konsisten dengan pesan validasi core lain).
    pub fn parse(line: &str) -> Result<Handshake, String> {
        let h: Handshake = serde_json::from_str(line).map_err(|e| format!("handshake tidak valid: {e}"))?;
        h.validate()?;
        Ok(h)
    }

    fn validate(&self) -> Result<(), String> {
        if self.v != 1 {
            return Err(format!("versi protokol {} tidak didukung (hanya 1)", self.v));
        }
        valid_id(&self.id, "id plugin")?;
        if self.name.trim().is_empty() {
            return Err("`name` tidak boleh kosong".into());
        }
        if self.name.chars().count() > 40 {
            return Err("`name` terlalu panjang (maks 40 karakter)".into());
        }
        if let Some(d) = &self.data {
            if !(250..=60_000).contains(&d.period_ms) {
                return Err(format!("period_ms harus 250..60000 (dapat {})", d.period_ms));
            }
            if d.fields.is_empty() || d.fields.len() > 8 {
                return Err("data.fields harus 1..=8".into());
            }
            let mut keys = std::collections::HashSet::new();
            for f in &d.fields {
                valid_id(&f.key, "field key")?;
                if !keys.insert(f.key.clone()) {
                    return Err(format!("field key ganda: {}", f.key));
                }
                if f.label.trim().is_empty() {
                    return Err("field label tidak boleh kosong".into());
                }
                if f.label.chars().count() > 24 {
                    return Err("field label terlalu panjang (maks 24 karakter)".into());
                }
                if f.decimals > 2 {
                    return Err("field decimals maks 2".into());
                }
                if !f.color.is_empty() && !valid_color(&f.color) {
                    return Err(format!("field color harus #RRGGBB atau kosong (dapat {})", f.color));
                }
            }
        }
        if self.actions.len() > 16 {
            return Err("actions maks 16".into());
        }
        let mut ids = std::collections::HashSet::new();
        for a in &self.actions {
            valid_id(&a.id, "action id")?;
            if !ids.insert(a.id.clone()) {
                return Err(format!("action id ganda: {}", a.id));
            }
            if a.label.trim().is_empty() {
                return Err("action label tidak boleh kosong".into());
            }
            if a.label.chars().count() > 60 {
                return Err("action label terlalu panjang (maks 60 karakter)".into());
            }
        }
        Ok(())
    }
}

fn valid_id(s: &str, apa: &str) -> Result<(), String> {
    let ok = !s.is_empty()
        && s.len() <= 32
        && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
    if ok {
        Ok(())
    } else {
        Err(format!("{apa} harus a-z0-9-_/maks 32 (dapat \"{s}\")"))
    }
}

fn valid_color(s: &str) -> bool {
    s.len() == 7
        && s.starts_with('#')
        && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// Sampel data: kunci field → nilai.
pub type Sample = BTreeMap<String, f64>;

/// Baris sampel dari plugin: `{"sample":{"batt":87}}`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct SampleMsg {
    pub sample: Sample,
}

/// Permintaan eksekusi: `{"exec":{"id":"detail","rid":7}}` (ditulis Abdi ke stdin).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ExecReq {
    pub id: String,
    pub rid: u64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ExecReqMsg {
    pub exec: ExecReq,
}

/// Jawaban aksi: `{"exec_reply":{"rid":7,"ok":true,"text":"AC on, 100%"}}`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ExecReply {
    pub rid: u64,
    pub ok: bool,
    #[serde(default)]
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ExecReplyMsg {
    pub exec_reply: ExecReply,
}

/// Format satu baris widget dari spec + nilai: `"Baterai 87%"`.
/// Kunci tidak ada di sampel → `None` (baris sebelumnya dipertahankan agent).
pub fn fmt_field(field: &FieldSpec, value: f64) -> String {
    let angka = format!("{:.*}", field.decimals as usize, value);
    let sep = if field.unit.is_empty() {
        ""
    } else if field.unit.starts_with('%') || field.unit.starts_with('°') {
        ""
    } else {
        " "
    };
    format!("{} {}{}{}", field.label, angka, sep, field.unit)
}

// ---------------------------------------------------------------------------
// plugins.toml — daftar plugin milik pengguna (path mesin tidak masuk kode)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct PluginEntry {
    /// Path program plugin (`.exe`). Bahasa apa pun yang bisa bicara protokol.
    pub path: String,
    /// v1: selalu `false`. `true` disiapkan untuk v1b (named pipe + satu UAC
    /// per boot — lihat dokumen desain §Admin).
    #[serde(default)]
    pub admin: bool,
    #[serde(default = "yes")]
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Default)]
pub struct PluginsFile {
    #[serde(default, rename = "plugin")]
    pub plugins: Vec<PluginEntry>,
}

fn yes() -> bool {
    true
}

impl PluginsFile {
    /// Parse + validasi: path tiap entri wajib, maks 8 plugin.
    pub fn parse(src: &str) -> Result<PluginsFile, String> {
        let f: PluginsFile = toml::from_str(src).map_err(|e| format!("plugins.toml: {e}"))?;
        if f.plugins.len() > 8 {
            return Err("plugins.toml: maks 8 plugin".into());
        }
        let mut paths = std::collections::HashSet::new();
        for p in &f.plugins {
            if p.path.trim().is_empty() {
                return Err("plugins.toml: `path` tidak boleh kosong".into());
            }
            if !paths.insert(p.path.clone()) {
                return Err(format!("plugins.toml: path ganda: {}", p.path));
            }
        }
        Ok(f)
    }

    /// Baca file; tidak ada → kosong (plugin fitur opsional).
    pub fn load(path: &std::path::Path) -> Result<PluginsFile, String> {
        match std::fs::read_to_string(path) {
            Ok(src) => Self::parse(&src),
            Err(_) => Ok(PluginsFile::default()),
        }
    }
}

/// Isi awal `plugins.toml` (semua contoh dikomentari; plugin fitur opsional).
pub const DEFAULT_PLUGINS_TOML: &str = r##"# Abdi - plugins.toml
# Plugin eksternal = program .exe yang bicara protokol JSON-lines via stdio
# (rancangan: docs/desain-0.5.0-plugin.md). Setelah mengubah file ini:
# klik kanan ikon tray -> "Muat ulang konfigurasi".
#
# Contoh (plugin contoh ikut dibangun oleh `cargo build --release`):
#[[plugin]]
#path = 'D:\cargo-target\abdi\release\abdi-plugin-contoh.exe'
#admin = false          # v1: selalu false
#enabled = true
"##;

#[cfg(test)]
mod tests {
    use super::*;

    const HS_OK: &str = r##"{"v":1,"id":"batt","name":"Baterai","data":{"period_ms":5000,"fields":[
        {"key":"batt","label":"Battery","unit":"%","decimals":0,"color":"#F59E0B"}]},
        "actions":[{"id":"detail","label":"Battery detail"}]}"##;

    #[test]
    fn handshake_ok_and_formatted() {
        let h = Handshake::parse(HS_OK).expect("handshake valid");
        assert_eq!(h.id, "batt");
        let f = &h.data.as_ref().unwrap().fields[0];
        assert_eq!(fmt_field(f, 87.4), "Battery 87%");
        assert_eq!(fmt_field(f, 9.0), "Battery 9%");
    }

    #[test]
    fn fmt_field_units_and_decimals() {
        let suhu = FieldSpec {
            key: "t".into(),
            label: "CPU".into(),
            unit: "°C".into(),
            decimals: 1,
            color: String::new(),
        };
        assert_eq!(fmt_field(&suhu, 61.25), "CPU 61.2°C");
        let kecepatan = FieldSpec {
            key: "k".into(),
            label: "Fan".into(),
            unit: "rpm".into(),
            decimals: 0,
            color: String::new(),
        };
        assert_eq!(fmt_field(&kecepatan, 2400.0), "Fan 2400 rpm");
    }

    #[test]
    fn handshake_rejects_bad_input() {
        assert!(Handshake::parse(r#"{"v":2,"id":"x","name":"X"}"#).is_err(), "versi salah");
        assert!(Handshake::parse(r#"{"v":1,"id":"BUDAJAJAX","name":"X"}"#).is_err(), "id huruf besar");
        assert!(Handshake::parse(r#"{"v":1,"id":"x","name":"  "}"#).is_err(), "nama kosong");
        let dup = r#"{"v":1,"id":"x","name":"X","data":{"period_ms":1000,"fields":[
            {"key":"a","label":"A"},{"key":"a","label":"B"}]}}"#;
        assert!(Handshake::parse(dup).is_err(), "field key ganda");
        let periode = r#"{"v":1,"id":"x","name":"X","data":{"period_ms":100,"fields":[
            {"key":"a","label":"A"}]}}"#;
        assert!(Handshake::parse(periode).is_err(), "period < 250");
        let warna = r#"{"v":1,"id":"x","name":"X","data":{"period_ms":1000,"fields":[
            {"key":"a","label":"A","color":"merah"}]}}"#;
        assert!(Handshake::parse(warna).is_err(), "color bukan #RRGGBB");
    }

    #[test]
    fn exec_messages_round_trip() {
        let req: ExecReqMsg = serde_json::from_str(r#"{"exec":{"id":"detail","rid":7}}"#).unwrap();
        assert_eq!(req.exec.id, "detail");
        assert_eq!(req.exec.rid, 7);
        let ya: ExecReplyMsg =
            serde_json::from_str(r#"{"exec_reply":{"rid":7,"ok":true,"text":"AC on, 100%"}}"#).unwrap();
        assert!(ya.exec_reply.ok);
        let gagal: ExecReplyMsg =
            serde_json::from_str(r#"{"exec_reply":{"rid":8,"ok":false,"text":"boom"}}"#).unwrap();
        assert!(!gagal.exec_reply.ok);
    }

    #[test]
    fn sample_parses() {
        let s: SampleMsg = serde_json::from_str(r#"{"sample":{"batt":87.0,"temp":61.5}}"#).unwrap();
        assert_eq!(s.sample.get("batt"), Some(&87.0));
        assert_eq!(s.sample.get("temp"), Some(&61.5));
    }

    #[test]
    fn plugins_file_parse_and_load() {
        let ok = PluginsFile::parse(
            "[[plugin]]\npath = 'C:\\Alat\\p.exe'\nadmin = false\nenabled = true\n",
        )
        .unwrap();
        assert_eq!(ok.plugins.len(), 1);
        assert!(!ok.plugins[0].admin);
        // file hilang → daftar kosong, bukan galat (plugin fitur opsional)
        let kosong = PluginsFile::load(std::path::Path::new("Z:/tentu/tidak/ada/plugins.toml")).unwrap();
        assert!(kosong.plugins.is_empty());
        // path ganda ditolak
        assert!(PluginsFile::parse(
            "[[plugin]]\npath = 'C:\\a.exe'\n[[plugin]]\npath = 'C:\\a.exe'\n"
        )
        .is_err());
        // default TOML harus valid (semua dikomentari → 0 plugin)
        let bawaan = PluginsFile::parse(DEFAULT_PLUGINS_TOML).unwrap();
        assert!(bawaan.plugins.is_empty());
    }
}

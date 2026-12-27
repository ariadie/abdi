//! Model `hotkeys.toml` + validasi.

use crate::step::Step;
use crate::{keys, Result, Error};
use serde::Deserialize;
use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    /// Ketik teks (boleh berisi `#{variabel}`).
    Insert { text: String },
    /// Ambil teks clipboard → pipeline → (opsional) tempel.
    ClipboardTransform {
        pipeline: Vec<Step>,
        #[serde(default = "yes")]
        paste: bool,
    },
    /// Jalankan program/dokumen eksternal seperti Win+R: `.exe`, `.cmd`/`.bat`,
    /// file terasosiasi, dan pintasan `.lnk`. `admin = true` meminta elevasi
    /// lewat dialog UAC. Tidak menunggu program selesai.
    Run {
        program: String,
        #[serde(default)]
        args: Vec<String>,
        #[serde(default)]
        admin: bool,
    },
    /// Buka jendela picker: daftar semua aksi aktif + filter ketik-lalu-Enter.
    Picker,
    /// Dialog "Tentang Abdi".
    About,
}

impl Action {
    /// Label turunan untuk picker, dipakai bila `name` hotkey tidak diisi.
    pub fn derived_label(&self) -> String {
        match self {
            Action::Insert { text } => format!("ketik: \"{}\"", ringkas(text, 40)),
            Action::ClipboardTransform { pipeline, .. } => match pipeline.first() {
                Some(s) => format!("ubah clipboard: {}", step_label(s)),
                None => "ubah clipboard".to_string(),
            },
            Action::Run { program, args, .. } => {
                let nama = std::path::Path::new(program)
                    .file_name()
                    .map(|f| f.to_string_lossy().into_owned())
                    .unwrap_or_else(|| program.clone());
                match args.first() {
                    Some(a) => format!("jalankan: {nama} {}", ringkas(a, 24)),
                    None => format!("jalankan: {nama}"),
                }
            }
            Action::Picker => "Buka daftar aksi (picker)".to_string(),
            Action::About => "Tentang Abdi".to_string(),
        }
    }
}

fn step_label(s: &Step) -> &'static str {
    match s {
        Step::Upper => "huruf besar",
        Step::Lower => "huruf kecil",
        Step::Title { .. } => "Title Case",
        Step::Replace { .. } => "ganti teks",
        Step::Regex { .. } => "regex",
        Step::Remove { .. } => "hapus teks",
        Step::Trim => "trim",
        Step::Snake => "snake_case",
        Step::Kebab => "kebab-case",
        Step::Camel => "camelCase",
        Step::Pascal => "PascalCase",
    }
}

/// Teks ringkas untuk label: `#{…}` jadi `…`, baris baru jadi spasi,
/// dipotong pada `maks` karakter (diberi `…` bila terpotong).
fn ringkas(text: &str, maks: usize) -> String {
    let re = regex::Regex::new(r"#\{[^}]*\}").expect("pola tetap, selalu valid");
    let bersih = re.replace_all(text, "…").replace(['\n', '\r'], " ");
    let bersih = bersih.trim();
    let mut s: String = bersih.chars().take(maks).collect();
    if bersih.chars().count() > maks {
        s.push('…');
    }
    s
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Hotkey {
    pub keys: String,
    /// Nama tampil di picker; kosong → label turunan dari aksi.
    #[serde(default)]
    pub name: Option<String>,
    pub action: Action,
    #[serde(default = "yes")]
    pub enabled: bool,
}

impl Hotkey {
    /// Nama untuk picker: `name` bila diisi, selain itu label turunan.
    pub fn display_name(&self) -> String {
        self.name.clone().unwrap_or_else(|| self.action.derived_label())
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize, Default)]
pub struct HotkeysFile {
    #[serde(default, rename = "hotkey")]
    pub hotkeys: Vec<Hotkey>,
}

impl HotkeysFile {
    /// Parse + validasi: sintaks hotkey, regex, duplikat, dan `name`.
    pub fn parse(src: &str) -> Result<Self> {
        let file: HotkeysFile = toml::from_str(src).map_err(|e| Error::Config(e.to_string()))?;
        let mut seen = HashSet::new();
        for hk in &file.hotkeys {
            let spec = keys::parse(&hk.keys)?;
            if hk.enabled && !seen.insert(spec) {
                return Err(Error::Config(format!("hotkey ganda: {}", hk.keys)));
            }
            if let Action::ClipboardTransform { pipeline, .. } = &hk.action {
                for s in pipeline {
                    if let Step::Regex { pattern, .. } = s {
                        regex::Regex::new(pattern)?;
                    }
                }
            }
            if let Action::Run { program, .. } = &hk.action {
                if program.trim().is_empty() {
                    return Err(Error::Config(format!(
                        "hotkey {}: `program` tidak boleh kosong",
                        hk.keys
                    )));
                }
            }
            if let Some(n) = &hk.name {
                let t = n.trim();
                if t.is_empty() {
                    return Err(Error::Config(format!("hotkey {}: `name` tidak boleh kosong", hk.keys)));
                }
                if t.chars().count() > 80 {
                    return Err(Error::Config(format!(
                        "hotkey {}: `name` terlalu panjang (maks 80 karakter)",
                        hk.keys
                    )));
                }
            }
        }
        Ok(file)
    }
}

/// Isi awal `hotkeys.toml` (hasil terjemahan skrip AutoHotkey).
pub const DEFAULT_HOTKEYS_TOML: &str = r##"# Abdi - hotkeys.toml
# Setelah mengubah file ini: klik kanan ikon tray -> "Muat ulang konfigurasi".
#
# Aksi:
#   insert              : mengetik teks, boleh berisi #{date:yyyy-MM-dd}, #{clipboard}, #{envVar:NAMA}
#   clipboard_transform : ambil teks clipboard -> pipeline -> tempel (paste = false: hanya simpan ke clipboard)
#   run                 : jalankan program eksternal (.exe/.cmd/.bat/.lnk); opsional args = ["..."], admin = true (UAC)
#   picker              : buka daftar semua aksi; cari dengan mengetik, Enter menjalankan
#   about               : dialog tentang Abdi
# `name` (opsional) = label yang tampil di picker; tanpa name, label diturunkan dari aksinya.
# Langkah pipeline: upper, lower, title, replace, regex, remove, trim, snake, kebab, camel, pascal

[[hotkey]]
keys = "Ctrl+Alt+P"
name = "Cari aksi (picker)"
action = { type = "picker" }

[[hotkey]]
keys = "Ctrl+Shift+U"
name = "Huruf besar (dari clipboard)"
action = { type = "clipboard_transform", pipeline = [ { step = "upper" } ] }

[[hotkey]]
keys = "Ctrl+Shift+L"
name = "Huruf kecil (dari clipboard)"
action = { type = "clipboard_transform", pipeline = [ { step = "lower" } ] }

[[hotkey]]
keys = "Ctrl+Shift+K"
name = "Title Case (dari clipboard)"
action = { type = "clipboard_transform", pipeline = [
  { step = "title", small_words = ["a", "an", "and", "of", "the", "in", "on", "for", "to"] },
] }

[[hotkey]]
keys = "Ctrl+Shift+8"
name = "Spasi jadi underscore"
action = { type = "clipboard_transform", pipeline = [ { step = "replace", from = " ", to = "_" } ] }

[[hotkey]]
keys = "Ctrl+Shift+9"
name = "Underscore jadi spasi"
action = { type = "clipboard_transform", pipeline = [ { step = "replace", from = "_", to = " " } ] }

[[hotkey]]
keys = "Ctrl+Shift+S"
name = "snake_case (huruf kecil)"
action = { type = "clipboard_transform", pipeline = [ { step = "snake" } ] }

[[hotkey]]
keys = "Ctrl+Shift+P"
name = "Spasi jadi underscore, huruf tetap"
action = { type = "clipboard_transform", pipeline = [ { step = "replace", from = " ", to = "_" } ] }

[[hotkey]]
keys = "Ctrl+Shift+7"
name = "Buang prefix path proyek"
action = { type = "clipboard_transform", pipeline = [
  { step = "remove", text = 'D:\Proyek\contoh\' },
] }

[[hotkey]]
keys = "Ctrl+Shift+D"
name = "Tanggal hari ini (yyyy-MM-dd)"
action = { type = "insert", text = "#{date:yyyy-MM-dd}" }

[[hotkey]]
keys = "Ctrl+Shift+E"
name = "Tanggal padat (yyyyMMdd)"
action = { type = "insert", text = "#{date:yyyyMMdd}" }

[[hotkey]]
keys = "Ctrl+Shift+A"
name = "Tanggal + jam"
action = { type = "insert", text = "#{date:yyyy-MM-dd HH:mm}" }

[[hotkey]]
keys = "Ctrl+Shift+C"
name = "Code <tanggal>"
action = { type = "insert", text = "Code #{date:yyyy-MM-dd}" }

[[hotkey]]
keys = "Ctrl+Shift+0"
name = "Tentang Abdi"
action = { type = "about" }
"##;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::step::run_pipeline;

    #[test]
    fn default_config_is_valid_and_complete() {
        let f = HotkeysFile::parse(DEFAULT_HOTKEYS_TOML).expect("default harus valid");
        assert_eq!(f.hotkeys.len(), 14);
        assert!(f.hotkeys.iter().all(|h| h.enabled));
        assert!(f.hotkeys.iter().all(|h| h.name.is_some()));
        assert!(f.hotkeys.iter().any(|h| h.action == Action::Picker));
    }

    #[test]
    fn default_pipelines_do_what_the_ahk_script_did() {
        let f = HotkeysFile::parse(DEFAULT_HOTKEYS_TOML).unwrap();
        let find = |k: &str| f.hotkeys.iter().find(|h| h.keys == k).unwrap();
        let run = |k: &str, input: &str| match &find(k).action {
            Action::ClipboardTransform { pipeline, .. } => run_pipeline(pipeline, input).unwrap(),
            _ => panic!("bukan clipboard_transform"),
        };
        assert_eq!(run("Ctrl+Shift+U", "abc"), "ABC");
        assert_eq!(run("Ctrl+Shift+L", "ABC"), "abc");
        assert_eq!(run("Ctrl+Shift+K", "a study of data and robots"), "A Study of Data and Robots");
        assert_eq!(run("Ctrl+Shift+8", "a b c"), "a_b_c");
        assert_eq!(run("Ctrl+Shift+9", "a_b_c"), "a b c");
        assert_eq!(run("Ctrl+Shift+S", "Hello World"), "hello_world");
        assert_eq!(run("Ctrl+Shift+P", "Hello World"), "Hello_World");
        assert_eq!(
            run("Ctrl+Shift+7", r"D:\Proyek\contoh\src\main.rs"),
            r"src\main.rs"
        );
    }

    #[test]
    fn rejects_duplicates_and_bad_input() {
        let dup = r#"
[[hotkey]]
keys = "Ctrl+Shift+U"
action = { type = "about" }
[[hotkey]]
keys = "ctrl+shift+u"
action = { type = "about" }
"#;
        assert!(HotkeysFile::parse(dup).is_err());
        assert!(HotkeysFile::parse("[[hotkey]]\nkeys = \"U\"\naction = { type = \"about\" }").is_err());
        assert!(HotkeysFile::parse("[[hotkey]]\nkeys = \"Ctrl+U\"\naction = { type = \"nope\" }").is_err());
        let bad_re = r#"
[[hotkey]]
keys = "Ctrl+U"
action = { type = "clipboard_transform", pipeline = [ { step = "regex", pattern = "(", to = "" } ] }
"#;
        assert!(HotkeysFile::parse(bad_re).is_err());
    }

    #[test]
    fn run_action_parses_with_defaults() {
        let f = HotkeysFile::parse(
            "[[hotkey]]\nkeys = \"Ctrl+Alt+O\"\naction = { type = \"run\", program = 'C:\\Alat\\alat.cmd' }\n",
        )
        .unwrap();
        assert_eq!(f.hotkeys[0].keys, "Ctrl+Alt+O");
        match &f.hotkeys[0].action {
            Action::Run { program, args, admin } => {
                assert_eq!(program, r"C:\Alat\alat.cmd");
                assert!(args.is_empty());
                assert!(!admin);
            }
            _ => panic!("bukan run"),
        }
    }

    #[test]
    fn run_action_parses_args_and_admin() {
        let f = HotkeysFile::parse(concat!(
            "[[hotkey]]\n",
            "keys = \"Ctrl+Alt+X\"\n",
            "action = { type = \"run\", program = \"tool.exe\", args = [\"-m\", \"cepat\"], admin = true }\n",
        ))
        .unwrap();
        match &f.hotkeys[0].action {
            Action::Run { program, args, admin } => {
                assert_eq!(program, "tool.exe");
                assert_eq!(args, &["-m", "cepat"]);
                assert!(admin);
            }
            _ => panic!("bukan run"),
        }
    }

    #[test]
    fn run_action_rejects_empty_program() {
        assert!(HotkeysFile::parse(
            "[[hotkey]]\nkeys = \"Ctrl+Alt+O\"\naction = { type = \"run\", program = \"\" }"
        )
        .is_err());
    }

    #[test]
    fn picker_action_and_name_parse() {
        let f = HotkeysFile::parse(
            "[[hotkey]]\nkeys = \"Ctrl+Alt+P\"\nname = \"Cari aksi\"\naction = { type = \"picker\" }\n",
        )
        .unwrap();
        assert_eq!(f.hotkeys[0].action, Action::Picker);
        assert_eq!(f.hotkeys[0].display_name(), "Cari aksi");
    }

    #[test]
    fn name_validation() {
        let valid = "[[hotkey]]\nkeys = \"Ctrl+Alt+O\"\nname = \"Cek level fan\"\naction = { type = \"about\" }\n";
        assert_eq!(HotkeysFile::parse(valid).unwrap().hotkeys[0].name.as_deref(), Some("Cek level fan"));
        let kosong = "[[hotkey]]\nkeys = \"Ctrl+Alt+O\"\nname = \"   \"\naction = { type = \"about\" }\n";
        assert!(HotkeysFile::parse(kosong).is_err());
        let panjang = format!(
            "[[hotkey]]\nkeys = \"Ctrl+Alt+O\"\nname = \"{}\"\naction = {{ type = \"about\" }}\n",
            "x".repeat(81)
        );
        assert!(HotkeysFile::parse(&panjang).is_err());
    }

    #[test]
    fn derived_labels_per_action() {
        assert_eq!(
            Action::Insert { text: "Catatan #{date:dd MMMM yyyy}: ".into() }.derived_label(),
            "ketik: \"Catatan …:\""
        );
        assert_eq!(
            Action::ClipboardTransform { pipeline: vec![Step::Upper], paste: true }.derived_label(),
            "ubah clipboard: huruf besar"
        );
        assert_eq!(
            Action::Run { program: r"D:\Alat\OmenHwCtl.cmd".into(), args: vec!["-GetFanLevel".into()], admin: true }
                .derived_label(),
            "jalankan: OmenHwCtl.cmd -GetFanLevel"
        );
        assert_eq!(Action::Picker.derived_label(), "Buka daftar aksi (picker)");
        assert_eq!(Action::About.derived_label(), "Tentang Abdi");
    }

    #[test]
    fn display_name_falls_back_to_derived() {
        let hk = Hotkey {
            keys: "Ctrl+Alt+J".into(),
            name: None,
            action: Action::About,
            enabled: true,
        };
        assert_eq!(hk.display_name(), "Tentang Abdi");
    }
}

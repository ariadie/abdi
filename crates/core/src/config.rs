//! Model `hotkeys.toml` + validasi.

use crate::{keys, step::Step, Error, Result};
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
    /// Dialog "Tentang Abdi".
    About,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Hotkey {
    pub keys: String,
    pub action: Action,
    #[serde(default = "yes")]
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Default)]
pub struct HotkeysFile {
    #[serde(default, rename = "hotkey")]
    pub hotkeys: Vec<Hotkey>,
}

impl HotkeysFile {
    /// Parse + validasi: sintaks hotkey, regex, dan duplikat.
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
#   about               : dialog tentang Abdi
# Langkah pipeline: upper, lower, title, replace, regex, remove, trim, snake, kebab, camel, pascal

[[hotkey]]
keys = "Ctrl+Shift+U"          # HURUF BESAR
action = { type = "clipboard_transform", pipeline = [ { step = "upper" } ] }

[[hotkey]]
keys = "Ctrl+Shift+L"          # huruf kecil
action = { type = "clipboard_transform", pipeline = [ { step = "lower" } ] }

[[hotkey]]
keys = "Ctrl+Shift+K"          # Title Case (kata kecil tetap kecil)
action = { type = "clipboard_transform", pipeline = [
  { step = "title", small_words = ["a", "an", "and", "of", "the", "in", "on", "for", "to"] },
] }

[[hotkey]]
keys = "Ctrl+Shift+8"          # spasi -> underscore
action = { type = "clipboard_transform", pipeline = [ { step = "replace", from = " ", to = "_" } ] }

[[hotkey]]
keys = "Ctrl+Shift+9"          # underscore -> spasi
action = { type = "clipboard_transform", pipeline = [ { step = "replace", from = "_", to = " " } ] }

[[hotkey]]
keys = "Ctrl+Shift+S"          # snake_case
action = { type = "clipboard_transform", pipeline = [ { step = "snake" } ] }

[[hotkey]]
keys = "Ctrl+Shift+P"          # spasi -> underscore (seperti AHK lama)
action = { type = "clipboard_transform", pipeline = [ { step = "replace", from = " ", to = "_" } ] }

[[hotkey]]
keys = "Ctrl+Shift+7"          # buang prefix path proyek (semua kemunculan)
action = { type = "clipboard_transform", pipeline = [
  { step = "remove", text = 'D:\GDrive\@ProjectA\moo-mrpp\' },
] }

[[hotkey]]
keys = "Ctrl+Shift+D"
action = { type = "insert", text = "#{date:yyyy-MM-dd}" }

[[hotkey]]
keys = "Ctrl+Shift+E"
action = { type = "insert", text = "#{date:yyyyMMdd}" }

[[hotkey]]
keys = "Ctrl+Shift+A"
action = { type = "insert", text = "#{date:yyyy-MM-dd HH:mm}" }

[[hotkey]]
keys = "Ctrl+Shift+C"
action = { type = "insert", text = "Code #{date:yyyy-MM-dd}" }

[[hotkey]]
keys = "Ctrl+Shift+0"
action = { type = "about" }
"##;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::step::run_pipeline;

    #[test]
    fn default_config_is_valid_and_complete() {
        let f = HotkeysFile::parse(DEFAULT_HOTKEYS_TOML).expect("default harus valid");
        assert_eq!(f.hotkeys.len(), 13);
        assert!(f.hotkeys.iter().all(|h| h.enabled));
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
            run("Ctrl+Shift+7", r"D:\GDrive\@ProjectA\moo-mrpp\src\main.rs"),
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
}

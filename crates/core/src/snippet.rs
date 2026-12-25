//! Model snippet (pengganti Beeftext): kata kunci diketik → langsung diganti teks.
//!
//! Perilaku mengikuti bawaan Beeftext: pencocokan *case-insensitive*, ekspansi
//! *instant* (begitu kata kunci lengkap diketik, tanpa perlu spasi/Enter), dan
//! hanya di awal kata (karakter sebelum kata kunci bukan alfanumerik).

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use crate::{Error, Result};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Snippet {
    /// Kata kunci yang diketik, mis. `:ass~`. Tanpa spasi.
    pub keyword: String,
    /// Teks pengganti; boleh berisi `#{variabel}`.
    pub text: String,
    /// Nama/deskripsi (opsional, hanya untuk keterbacaan).
    #[serde(default)]
    pub name: String,
    #[serde(default = "yes")]
    pub enabled: bool,
    /// Kata kunci tidak membedakan huruf besar/kecil (bawaan Beeftext).
    #[serde(default = "yes")]
    pub case_insensitive: bool,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct SnippetsFile {
    /// Saklar ekspansi otomatis (menu tray bisa mematikan sementara).
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default, rename = "snippet")]
    pub snippets: Vec<Snippet>,
}

impl SnippetsFile {
    pub fn parse(src: &str) -> Result<Self> {
        let file: SnippetsFile = toml::from_str(src).map_err(|e| Error::Config(e.to_string()))?;
        file.validate()?;
        Ok(file)
    }

    fn validate(&self) -> Result<()> {
        let mut seen = HashSet::new();
        for s in &self.snippets {
            if s.keyword.is_empty() {
                return Err(Error::Config("ada snippet dengan keyword kosong".into()));
            }
            if s.keyword.chars().any(char::is_whitespace) {
                return Err(Error::Config(format!(
                    "keyword \"{}\" mengandung spasi; keyword tidak boleh ada spasinya",
                    s.keyword
                )));
            }
            if s.text.is_empty() {
                return Err(Error::Config(format!("snippet \"{}\" tanpa teks", s.keyword)));
            }
            if !seen.insert(s.keyword.to_lowercase()) {
                return Err(Error::Config(format!("keyword ganda: {}", s.keyword)));
            }
        }
        Ok(())
    }
}

/// Cari snippet dengan kata kunci terpanjang yang cocok di akhir `typed`
/// (seluruh buffer ketikan) dan diawali batas kata. Mengembalikan snippet beserta
/// jumlah karakter kata kunci yang harus dihapus (jumlah Backspace).
pub fn match_at_end<'a>(typed: &str, snippets: &'a [Snippet]) -> Option<(&'a Snippet, usize)> {
    let typed_lower = typed.to_lowercase();
    let mut best: Option<(&Snippet, usize)> = None;
    for s in snippets.iter().filter(|s| s.enabled) {
        let (hay, needle) = if s.case_insensitive {
            (typed_lower.as_str(), s.keyword.to_lowercase())
        } else {
            (typed, s.keyword.clone())
        };
        if needle.is_empty() || !hay.ends_with(needle.as_str()) {
            continue;
        }
        // Batas kata: karakter sebelum awal kata kunci tidak boleh alfanumerik.
        if let Some(c) = hay[..hay.len() - needle.len()].chars().next_back() {
            if c.is_alphanumeric() {
                continue;
            }
        }
        let keyword_chars = s.keyword.chars().count();
        if best.as_ref().is_none_or(|(_, n)| keyword_chars > *n) {
            best = Some((s, keyword_chars));
        }
    }
    best
}

/// Isi awal `snippets.toml` bila file belum ada (ekspansi idle sampai ada snippet).
pub const DEFAULT_SNIPPETS_TOML: &str = r##"# Abdi - snippets.toml (text expander, pengganti Beeftext)
# Ketik kata kunci -> langsung diganti `text` (case-insensitive, di awal kata).
# Variabel: #{date:yyyy-MM-dd}, #{time}, #{dateTime}, #{clipboard}, #{envVar:NAMA};
# tulis ##{ untuk literal "#{". Saklar `enabled` = ekspansi otomatis aktif.
#
# Import dari Beeftext:
#   import-beeftext "C:\...\beeftext.org\Beeftext\comboList.json" -o "%APPDATA%\abdi\snippets.toml"

enabled = true

# Contoh (hapus tanda # untuk mengaktifkan):
# [[snippet]]
# keyword = ":ttd"
# text = "Ariadie Chandra Nugraha"
"##;

#[cfg(test)]
mod tests {
    use super::*;

    fn snip(keyword: &str, text: &str) -> Snippet {
        Snippet {
            keyword: keyword.into(),
            text: text.into(),
            name: String::new(),
            enabled: true,
            case_insensitive: true,
        }
    }

    #[test]
    fn parse_and_validate() {
        let f = SnippetsFile::parse(
            "enabled = true\n[[snippet]]\nkeyword = \":a\"\ntext = \"x\"\n[[snippet]]\nkeyword = \":A\"\ntext = \"y\"\n",
        );
        assert!(f.is_err(), "keyword ganda (case-insensitive) harus ditolak");
        assert!(SnippetsFile::parse("[[snippet]]\nkeyword = \"a b\"\ntext = \"x\"\n").is_err());
        assert!(SnippetsFile::parse("[[snippet]]\nkeyword = \"\"\ntext = \"x\"\n").is_err());
        let ok = SnippetsFile::parse("[[snippet]]\nkeyword = \":a\"\ntext = \"x\"\n").unwrap();
        assert!(ok.enabled);
        assert_eq!(ok.snippets.len(), 1);
    }

    #[test]
    fn matches_at_end_case_insensitive_with_boundary() {
        let list = vec![snip(":ass~", "Assalamu'alaikum")];
        let (s, n) = match_at_end("halo :ass~", &list).unwrap();
        assert_eq!(s.keyword, ":ass~");
        assert_eq!(n, 5);
        assert_eq!(match_at_end("HALO :ASS~", &list).unwrap().1, 5);
        // Tidak di awal kata: karakter sebelum kata kunci alfanumerik.
        assert!(match_at_end("x:ass~", &list).is_none());
        assert!(match_at_end("ass~", &list).is_none());
        // Di awal buffer boleh.
        assert!(match_at_end(":ass~", &list).is_some());
        assert!(match_at_end(":ass", &list).is_none());
    }

    #[test]
    fn longest_keyword_wins_and_disabled_skipped() {
        let mut list = vec![snip(":p03~", "pendek"), snip(":p03f~", "panjang")];
        assert_eq!(match_at_end(":p03f~", &list).unwrap().0.text, "panjang");
        list[1].enabled = false;
        // ":p03f~" tidak lagi cocok (dan tak otomatis jatuh ke ":p03~" karena beda akhiran)...
        assert!(match_at_end(":p03f~", &list).is_none());
        // ...tetapi ":p03~" sendiri tetap berfungsi.
        assert_eq!(match_at_end(":p03~", &list).unwrap().0.text, "pendek");
    }

    #[test]
    fn case_sensitive_snippet_respected() {
        let mut s = snip(":MiX", "ditemukan");
        s.case_insensitive = false;
        let list = vec![s];
        assert!(match_at_end(" :MiX", &list).is_some());
        assert!(match_at_end("x:MiX", &list).is_none(), "menempel alfanumerik = bukan awal kata");
        assert!(match_at_end(":mix", &list).is_none());
    }
}

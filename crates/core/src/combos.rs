//! Importer combo: baca berkas ekspor `comboList.json` (format JSON combo aplikasi
//! text expander pihak ketiga) dan ubah menjadi daftar [`Snippet`] Abdi.
//!
//! Aturan migrasi:
//! * combo dan grup yang `enabled = false` dilewati (dihitung dalam `skipped`);
//! * `caseSensitivity`: 0/1 → case-insensitive, 2 → case-sensitive;
//! * `matchingMode` 2 (manual, tidak pernah ekspansi otomatis) dilewati;
//! * variabel format combo (`%@CLIPBOARD()` dll.) tidak diterjemahkan — snippet yang
//!   memakainya tetap diimpor apa adanya karena Abdi memakai sintaks `#{...}`.

use serde::Deserialize;
use std::collections::HashSet;
use crate::{snippet::Snippet, Error};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ComboFile {
    #[serde(default)]
    combos: Vec<Combo>,
    #[serde(default)]
    groups: Vec<Group>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Combo {
    #[serde(default)]
    keyword: String,
    #[serde(default)]
    snippet: String,
    #[serde(default)]
    name: String,
    #[serde(default = "t")]
    enabled: bool,
    #[serde(default)]
    group: String,
    #[serde(default)]
    case_sensitivity: i64,
    #[serde(default)]
    matching_mode: i64,
}

fn t() -> bool {
    true
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Group {
    #[serde(default)]
    uuid: String,
    #[serde(default = "t")]
    enabled: bool,
}

/// Import `comboList.json`. Mengembalikan (snippet siap pakai, jumlah combo yang dilewati).
pub fn import(json: &str) -> crate::Result<(Vec<Snippet>, usize)> {
    let file: ComboFile =
        serde_json::from_str(json).map_err(|e| Error::Config(format!("comboList.json: {e}")))?;
    let active_groups: HashSet<&str> =
        file.groups.iter().filter(|g| g.enabled).map(|g| g.uuid.as_str()).collect();

    let mut out = Vec::new();
    let mut skipped = 0usize;
    for c in file.combos {
        let keyword = c.keyword.trim();
        let layak = c.enabled
            && active_groups.contains(c.group.as_str())
            && !keyword.is_empty()
            && !keyword.chars().any(char::is_whitespace)
            && !c.snippet.is_empty()
            && c.matching_mode != 2;
        if !layak {
            skipped += 1;
            continue;
        }
        out.push(Snippet {
            keyword: keyword.to_string(),
            text: c.snippet,
            name: c.name,
            enabled: true,
            case_insensitive: c.case_sensitivity != 2,
        });
    }
    Ok((out, skipped))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_enabled_and_skips_the_rest() {
        let json = r#"{
            "combos": [
                {"keyword": ":a", "snippet": "A", "enabled": true, "group": "{g1}", "caseSensitivity": 0, "matchingMode": 0},
                {"keyword": ":b", "snippet": "B", "enabled": false, "group": "{g1}"},
                {"keyword": ":c", "snippet": "C", "enabled": true, "group": "{g2}"},
                {"keyword": ":d", "snippet": "D", "enabled": true, "group": "{g1}", "caseSensitivity": 2},
                {"keyword": ":e", "snippet": "E", "enabled": true, "group": "{g1}", "matchingMode": 2},
                {"keyword": "dua kata", "snippet": "F", "enabled": true, "group": "{g1}"}
            ],
            "groups": [
                {"uuid": "{g1}", "enabled": true},
                {"uuid": "{g2}", "enabled": false}
            ]
        }"#;
        let (snips, skipped) = import(json).unwrap();
        assert_eq!(skipped, 4); // :b nonaktif, grup {g2} mati, manual mode, keyword berspasi
        assert_eq!(snips.len(), 2);
        assert_eq!(snips[0].keyword, ":a");
        assert!(snips[0].case_insensitive);
        assert_eq!(snips[1].keyword, ":d");
        assert!(!snips[1].case_insensitive);
    }

    #[test]
    fn rejects_malformed_json() {
        assert!(import("{").is_err());
    }
}

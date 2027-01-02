//! Uji migrasi memakai fixture combo JSON rekaan (bukan data pengguna asli) dengan
//! karakter kasus uji yang sama: karakter non-ASCII, tanda kutip, backslash jalur
//! Windows, dan grup — agar cakupan pemeriksaannya tetap identik.

use abdi_core::{combos, snippet::match_at_end, SnippetsFile};

const COMBOLIST: &str = include_str!("fixtures/comboList.json");

#[test]
fn imports_all_twelve_fictional_combos() {
    let (snips, skipped) = combos::import(COMBOLIST).unwrap();
    assert_eq!(snips.len(), 12, "semua combo harus terimpor");
    assert_eq!(skipped, 0);
    // Round-trip melalui snippets.toml: hasil import harus tetap valid saat diparse.
    let file = SnippetsFile { enabled: true, snippets: snips.clone() };
    let toml_src = toml::to_string_pretty(&file).unwrap();
    let reparsed = SnippetsFile::parse(&toml_src).unwrap();
    assert_eq!(reparsed.snippets.len(), 12);
    assert_eq!(reparsed.snippets, snips);
}

#[test]
fn spot_check_keywords_and_texts() {
    let (snips, _) = combos::import(COMBOLIST).unwrap();
    let find = |k: &str| snips.iter().find(|s| s.keyword == k).unwrap();
    assert_eq!(find(":ass~").text, "Assalamu'alaikum");
    assert_eq!(find(":amn~").text, "Aamiin — semoga bermanfaat!");
    assert_eq!(find(":arg~").text, "user@example.com");
    assert_eq!(
        find(":p03f~").text,
        r#""D:\Proyek\contoh\Paper03\paper03_draf_versi1.pdf""#
    );
    assert_eq!(find(":prm~").text.len(), 279);
}

#[test]
fn matcher_matches_case_insensitive_default() {
    let (snips, _) = combos::import(COMBOLIST).unwrap();
    // Case-insensitive (bawaan format sumber: caseSensitivity = 0).
    let (s, n) = match_at_end(":ASS~", &snips).unwrap();
    assert_eq!((s.keyword.as_str(), n), (":ass~", 5));
    // Longest match: :p03f~ menang atas :p03~.
    let (s, n) = match_at_end("lihat :p03f~", &snips).unwrap();
    assert_eq!((s.keyword.as_str(), n), (":p03f~", 6));
    // Batas kata: tidak ekspansif bila menempel huruf.
    assert!(match_at_end("abc:p03f~", &snips).is_none());
    // Snippet panjang (:prm~) ikut termatcher.
    assert_eq!(match_at_end(":prm~", &snips).unwrap().0.keyword, ":prm~");
}

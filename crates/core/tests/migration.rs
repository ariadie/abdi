//! Uji migrasi memakai `comboList.json` Beeftext ASLI milik pengguna (fixture)
//! agar hasil ekspansi 0.2.0 terjamin identik dengan Beeftext yang digantikan.

use abdi_core::{beeftext, snippet::match_at_end, SnippetsFile};

const COMBOLIST: &str = include_str!("fixtures/beeftext_comboList.json");

#[test]
fn imports_all_twelve_live_combos() {
    let (snips, skipped) = beeftext::import(COMBOLIST).unwrap();
    assert_eq!(snips.len(), 12, "semua combo Beeftext harus terimpor");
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
    let (snips, _) = beeftext::import(COMBOLIST).unwrap();
    let find = |k: &str| snips.iter().find(|s| s.keyword == k).unwrap();
    assert_eq!(find(":ass~").text, "Assalamu'alaikum");
    assert_eq!(find(":ayra").text, "Aamiin yaa Rabbal  ’aalamiin");
    assert_eq!(find(":arg~").text, "ariadie@mail.ugm.ac.id");
    assert_eq!(
        find(":p03f~").text,
        r#""D:\GDrive\@ProjectA\moo-mrpp\paper\Manuscripts\Paper03_BISTE\p03_formulation_BISTE_ver43i.pdf""#
    );
    assert_eq!(find(":prm~").text.len(), 357);
}

#[test]
fn matcher_matches_like_beeftext_default() {
    let (snips, _) = beeftext::import(COMBOLIST).unwrap();
    // Case-insensitive (bawaan Beeftext: caseSensitivity = 0).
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

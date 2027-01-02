//! Parser string hotkey seperti `"Ctrl+Shift+U"` menjadi struktur netral-platform.
//! Agen yang memetakan `KeySpec` ke tipe `global-hotkey`.

use crate::{Error, Result};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct KeySpec {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub win: bool,
    /// Nama tombol dalam notasi `keyboard-types::Code`: `KeyU`, `Digit8`, `F5`, `Space`, ...
    pub code: String,
}

pub fn parse(spec: &str) -> Result<KeySpec> {
    let bad = |why: &str| Error::Key(spec.to_string(), why.to_string());
    let mut ks = KeySpec { ctrl: false, shift: false, alt: false, win: false, code: String::new() };

    let parts: Vec<&str> = spec.split('+').map(str::trim).collect();
    if parts.iter().any(|p| p.is_empty()) {
        return Err(bad("bagian kosong (cek tanda '+')"));
    }
    for (i, p) in parts.iter().enumerate() {
        let last = i == parts.len() - 1;
        let up = p.to_ascii_uppercase();
        if !last {
            match up.as_str() {
                "CTRL" | "CONTROL" => ks.ctrl = true,
                "SHIFT" => ks.shift = true,
                "ALT" => ks.alt = true,
                "WIN" | "SUPER" | "META" => ks.win = true,
                _ => return Err(bad("modifier tidak dikenal (pakai Ctrl, Shift, Alt, Win)")),
            }
        } else {
            ks.code = key_code(&up).ok_or_else(|| bad("tombol tidak dikenal"))?;
        }
    }
    // Tombol fungsi F1..F24 bukan tombol ketik, jadi aman berdiri sendiri
    // (tanpa modifier) tanpa risiko menelan pengetikan biasa.
    let fungsi = ks
        .code
        .strip_prefix('F')
        .and_then(|s| s.parse::<u8>().ok())
        .is_some_and(|n| (1..=24).contains(&n));
    if !(ks.ctrl || ks.alt || ks.win || fungsi) {
        return Err(bad(
            "butuh minimal Ctrl, Alt, atau Win agar tidak mengganggu pengetikan biasa (F1–F24 boleh tanpa modifier)",
        ));
    }
    Ok(ks)
}

fn key_code(up: &str) -> Option<String> {
    let mut chars = up.chars();
    let first = chars.next()?;
    if up.len() == 1 {
        if first.is_ascii_uppercase() {
            return Some(format!("Key{first}"));
        }
        if first.is_ascii_digit() {
            return Some(format!("Digit{first}"));
        }
    }
    // F1..F24
    if first == 'F' {
        if let Ok(n) = up[1..].parse::<u8>() {
            if (1..=24).contains(&n) {
                return Some(format!("F{n}"));
            }
        }
    }
    let named = match up {
        "SPACE" => "Space",
        "ENTER" | "RETURN" => "Enter",
        "TAB" => "Tab",
        "ESC" | "ESCAPE" => "Escape",
        "BACKSPACE" => "Backspace",
        "DELETE" | "DEL" => "Delete",
        "INSERT" | "INS" => "Insert",
        "HOME" => "Home",
        "END" => "End",
        "PAGEUP" => "PageUp",
        "PAGEDOWN" => "PageDown",
        "UP" => "ArrowUp",
        "DOWN" => "ArrowDown",
        "LEFT" => "ArrowLeft",
        "RIGHT" => "ArrowRight",
        _ => return None,
    };
    Some(named.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_script_hotkeys() {
        let k = parse("Ctrl+Shift+U").unwrap();
        assert!(k.ctrl && k.shift && !k.alt && !k.win);
        assert_eq!(k.code, "KeyU");
        assert_eq!(parse("ctrl+shift+8").unwrap().code, "Digit8");
        assert_eq!(parse("Ctrl+Alt+F12").unwrap().code, "F12");
        assert_eq!(parse("Win+Shift+Space").unwrap().code, "Space");
    }

    #[test]
    fn rejects_bad_specs() {
        assert!(parse("U").is_err());
        assert!(parse("Shift+U").is_err());
        assert!(parse("Ctrl+").is_err());
        assert!(parse("Ctrl+Foo+U").is_err());
        assert!(parse("Ctrl+Shift+Banana").is_err());
        assert!(parse("Ctrl+F25").is_err());
    }

    #[test]
    fn standalone_function_keys_are_allowed() {
        let f6 = parse("F6").unwrap();
        assert_eq!(f6.code, "F6");
        assert!(!f6.ctrl && !f6.shift && !f6.alt && !f6.win);
        assert_eq!(parse("Shift+F6").unwrap().code, "F6");
        assert_eq!(parse("F1").unwrap().code, "F1");
        assert_eq!(parse("F24").unwrap().code, "F24");
        // Tombol non-fungsi tetap wajib minimal Ctrl/Alt/Win.
        assert!(parse("Enter").is_err());
        assert!(parse("Home").is_err());
        // Bukan nomor tombol fungsi yang valid.
        assert!(parse("F25").is_err());
        assert!(parse("F0").is_err());
    }
}

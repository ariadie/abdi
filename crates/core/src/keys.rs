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
    if !(ks.ctrl || ks.alt || ks.win) {
        return Err(bad("butuh minimal Ctrl, Alt, atau Win agar tidak mengganggu pengetikan biasa"));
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
}

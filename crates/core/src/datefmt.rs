//! Konversi format tanggal ala AutoHotkey (`yyyy-MM-dd HH:mm`) ke format strftime chrono,
//! supaya format dari skrip lama bisa disalin apa adanya.
//!
//! Token (huruf besar/kecil dibedakan, seperti AutoHotkey / Windows):
//! `yyyy yy MMMM MMM MM M dddd ddd dd d HH H hh h mm m ss s tt t`.
//! Teks literal diapit tanda petik tunggal: `yyyy'T'HH`.

use chrono::NaiveDateTime;

pub fn ahk_to_strftime(fmt: &str) -> String {
    // urut dari yang terpanjang agar pencocokan awalan benar
    const TOKENS: &[(&str, &str)] = &[
        ("yyyy", "%Y"),
        ("yy", "%y"),
        ("MMMM", "%B"),
        ("MMM", "%b"),
        ("MM", "%m"),
        ("M", "%-m"),
        ("dddd", "%A"),
        ("ddd", "%a"),
        ("dd", "%d"),
        ("d", "%-d"),
        ("HH", "%H"),
        ("H", "%-H"),
        ("hh", "%I"),
        ("h", "%-I"),
        ("mm", "%M"),
        ("m", "%-M"),
        ("ss", "%S"),
        ("s", "%-S"),
        ("tt", "%p"),
    ];

    let mut out = String::new();
    let mut rest = fmt;
    'outer: while !rest.is_empty() {
        if let Some(stripped) = rest.strip_prefix('\'') {
            // literal sampai petik berikutnya
            match stripped.find('\'') {
                Some(end) => {
                    push_literal(&mut out, &stripped[..end]);
                    rest = &stripped[end + 1..];
                }
                None => {
                    push_literal(&mut out, stripped);
                    rest = "";
                }
            }
            continue;
        }
        for (tok, rep) in TOKENS {
            if rest.starts_with(tok) {
                out.push_str(rep);
                rest = &rest[tok.len()..];
                continue 'outer;
            }
        }
        let c = rest.chars().next().unwrap();
        push_literal(&mut out, &c.to_string());
        rest = &rest[c.len_utf8()..];
    }
    out
}

fn push_literal(out: &mut String, s: &str) {
    for c in s.chars() {
        if c == '%' {
            out.push_str("%%");
        } else {
            out.push(c);
        }
    }
}

pub fn format_ahk(now: NaiveDateTime, fmt: &str) -> String {
    now.format(&ahk_to_strftime(fmt)).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn t() -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 10, 9).unwrap().and_hms_opt(14, 5, 7).unwrap()
    }

    #[test]
    fn formats_from_the_ahk_script() {
        assert_eq!(format_ahk(t(), "yyyy-MM-dd"), "2026-10-09");
        assert_eq!(format_ahk(t(), "yyyyMMdd"), "20261009");
        assert_eq!(format_ahk(t(), "yyyy-MM-dd HH:mm"), "2026-10-09 14:05");
    }

    #[test]
    fn other_tokens_and_literals() {
        assert_eq!(format_ahk(t(), "d/M/yy H:m:s"), "9/10/26 14:5:7");
        assert_eq!(format_ahk(t(), "hh:mm tt"), "02:05 PM");
        assert_eq!(format_ahk(t(), "yyyy'T'HH"), "2026T14");
        assert_eq!(format_ahk(t(), "100% yyyy"), "100% 2026");
    }
}

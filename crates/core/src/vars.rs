//! Evaluator variabel `#{nama}` / `#{nama:argumen}` untuk teks yang disisipkan.
//!
//! MVP-A: `date`, `time`, `dateTime`, `clipboard`, `envVar`.
//! Untuk menulis literal `#{`, tulis `##{`.

use crate::{datefmt, Error, Result};
use chrono::NaiveDateTime;

/// Sumber data eksternal. Dipisahkan sebagai trait agar evaluator mudah diuji.
pub trait Context {
    fn now(&self) -> NaiveDateTime;
    fn clipboard_text(&self) -> Option<String>;
    fn env_var(&self, name: &str) -> Option<String>;
}

pub fn evaluate(template: &str, ctx: &dyn Context) -> Result<String> {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;

    while let Some(pos) = rest.find("#{") {
        // "##{" = literal "#{"
        if pos > 0 && rest.as_bytes()[pos - 1] == b'#' {
            out.push_str(&rest[..pos - 1]);
            out.push_str("#{");
            rest = &rest[pos + 2..];
            continue;
        }
        out.push_str(&rest[..pos]);
        let after = &rest[pos + 2..];
        let end = after
            .find('}')
            .ok_or_else(|| Error::BadVariable(format!("'#{{' tanpa penutup '}}' di: {}", &rest[pos..])))?;
        let body = &after[..end];
        out.push_str(&eval_one(body, ctx)?);
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

fn eval_one(body: &str, ctx: &dyn Context) -> Result<String> {
    let (name, arg) = match body.split_once(':') {
        Some((n, a)) => (n.trim(), Some(a)),
        None => (body.trim(), None),
    };
    match name {
        "date" => Ok(datefmt::format_ahk(ctx.now(), arg.unwrap_or("yyyy-MM-dd"))),
        "time" => Ok(datefmt::format_ahk(ctx.now(), arg.unwrap_or("HH:mm:ss"))),
        "dateTime" => Ok(datefmt::format_ahk(ctx.now(), arg.unwrap_or("yyyy-MM-dd HH:mm"))),
        "clipboard" => Ok(ctx.clipboard_text().unwrap_or_default()),
        "envVar" => {
            let n = arg.ok_or_else(|| Error::BadVariable("#{envVar} butuh nama: #{envVar:NAMA}".into()))?;
            Ok(ctx.env_var(n.trim()).unwrap_or_default())
        }
        other => Err(Error::UnknownVariable(other.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    struct Fake;
    impl Context for Fake {
        fn now(&self) -> NaiveDateTime {
            NaiveDate::from_ymd_opt(2026, 10, 29).unwrap().and_hms_opt(14, 30, 0).unwrap()
        }
        fn clipboard_text(&self) -> Option<String> {
            Some("CLIP".into())
        }
        fn env_var(&self, name: &str) -> Option<String> {
            (name == "USERNAME").then(|| "ari".to_string())
        }
    }

    #[test]
    fn dates_like_the_ahk_script() {
        assert_eq!(evaluate("#{date:yyyy-MM-dd}", &Fake).unwrap(), "2026-10-29");
        assert_eq!(evaluate("#{date:yyyyMMdd}", &Fake).unwrap(), "20261029");
        assert_eq!(evaluate("#{date:yyyy-MM-dd HH:mm}", &Fake).unwrap(), "2026-10-29 14:30");
        assert_eq!(evaluate("Code #{date:yyyy-MM-dd}", &Fake).unwrap(), "Code 2026-10-29");
    }

    #[test]
    fn defaults_and_other_vars() {
        assert_eq!(evaluate("#{date}", &Fake).unwrap(), "2026-10-29");
        assert_eq!(evaluate("#{time}", &Fake).unwrap(), "14:30:00");
        assert_eq!(evaluate("[#{clipboard}] #{envVar:USERNAME}", &Fake).unwrap(), "[CLIP] ari");
        assert_eq!(evaluate("#{envVar:NOPE}", &Fake).unwrap(), "");
    }

    #[test]
    fn escapes_and_errors() {
        assert_eq!(evaluate("##{date}", &Fake).unwrap(), "#{date}");
        assert_eq!(evaluate("plain # text", &Fake).unwrap(), "plain # text");
        assert!(matches!(evaluate("#{nope}", &Fake), Err(Error::UnknownVariable(_))));
        assert!(matches!(evaluate("#{date", &Fake), Err(Error::BadVariable(_))));
    }
}

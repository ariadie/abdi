//! Langkah transformasi teks clipboard. Beberapa langkah dirangkai menjadi pipeline.

use crate::{text, Result};
use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "step", rename_all = "snake_case")]
pub enum Step {
    Upper,
    Lower,
    /// Title Case; kata dalam `small_words` tetap huruf kecil (kecuali kata pertama).
    Title {
        #[serde(default)]
        small_words: Vec<String>,
    },
    /// Ganti semua kemunculan `from` dengan `to` (tanpa regex).
    Replace {
        from: String,
        to: String,
        #[serde(default)]
        case_sensitive: bool,
    },
    /// Ganti memakai regex (`to` boleh memakai `$1`, `${nama}`).
    Regex { pattern: String, to: String },
    /// Hapus semua kemunculan `text` (padanan `StrReplace(x, text, "")`).
    /// Dipakai mis. untuk membuang prefix path proyek.
    #[serde(alias = "strip_prefix")]
    Remove {
        #[serde(alias = "prefix")]
        text: String,
        #[serde(default)]
        case_sensitive: bool,
    },
    Trim,
    Snake,
    Kebab,
    Camel,
    Pascal,
}

impl Step {
    pub fn apply(&self, input: &str) -> Result<String> {
        Ok(match self {
            Step::Upper => input.to_uppercase(),
            Step::Lower => input.to_lowercase(),
            Step::Title { small_words } => text::title_case(input, small_words),
            Step::Replace { from, to, case_sensitive } => {
                text::replace_all(input, from, to, *case_sensitive)
            }
            Step::Regex { pattern, to } => {
                let re = regex::Regex::new(pattern)?;
                re.replace_all(input, to.as_str()).into_owned()
            }
            Step::Remove { text: t, case_sensitive } => text::replace_all(input, t, "", *case_sensitive),
            Step::Trim => input.trim().to_string(),
            Step::Snake => text::snake_case(input),
            Step::Kebab => text::kebab_case(input),
            Step::Camel => text::camel_case(input),
            Step::Pascal => text::pascal_case(input),
        })
    }
}

/// Jalankan seluruh pipeline berurutan.
pub fn run_pipeline(steps: &[Step], input: &str) -> Result<String> {
    let mut cur = input.to_string();
    for s in steps {
        cur = s.apply(&cur)?;
    }
    Ok(cur)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pipeline_runs_in_order() {
        let p = vec![Step::Trim, Step::Snake, Step::Upper];
        assert_eq!(run_pipeline(&p, "  Hello World ").unwrap(), "HELLO_WORLD");
    }

    #[test]
    fn regex_step() {
        let s = Step::Regex { pattern: r"(\d+)-(\d+)".into(), to: "$2-$1".into() };
        assert_eq!(s.apply("12-34").unwrap(), "34-12");
        assert!(Step::Regex { pattern: "(".into(), to: "".into() }.apply("x").is_err());
    }
}

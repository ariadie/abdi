//! Fungsi teks murni (tanpa I/O).

/// Pecah teks menjadi kata huruf kecil. Batas kata: karakter non-alfanumerik
/// (spasi, `_`, `-`, tanda baca), perpindahan kecil→BESAR (`myVar`), angka→BESAR,
/// dan akhir singkatan (`HTTPServer` → `http`, `server`).
pub fn split_words(s: &str) -> Vec<String> {
    let chars: Vec<char> = s.chars().collect();
    let mut words: Vec<String> = Vec::new();
    let mut cur = String::new();

    for (i, &c) in chars.iter().enumerate() {
        if !c.is_alphanumeric() {
            if !cur.is_empty() {
                words.push(std::mem::take(&mut cur));
            }
            continue;
        }
        let prev = i.checked_sub(1).map(|j| chars[j]);
        let next = chars.get(i + 1).copied();
        let boundary = c.is_uppercase()
            && prev.is_some_and(|p| {
                p.is_lowercase()
                    || p.is_ascii_digit()
                    || (p.is_uppercase() && next.is_some_and(|n| n.is_lowercase()))
            });
        if boundary && !cur.is_empty() {
            words.push(std::mem::take(&mut cur));
        }
        cur.extend(c.to_lowercase());
    }
    if !cur.is_empty() {
        words.push(cur);
    }
    words
}

pub fn snake_case(s: &str) -> String {
    split_words(s).join("_")
}

pub fn kebab_case(s: &str) -> String {
    split_words(s).join("-")
}

fn capitalize(w: &str) -> String {
    let mut it = w.chars();
    match it.next() {
        Some(f) => f.to_uppercase().collect::<String>() + it.as_str(),
        None => String::new(),
    }
}

pub fn pascal_case(s: &str) -> String {
    split_words(s).iter().map(|w| capitalize(w)).collect()
}

pub fn camel_case(s: &str) -> String {
    let mut out = String::new();
    for (i, w) in split_words(s).iter().enumerate() {
        if i == 0 {
            out.push_str(w);
        } else {
            out.push_str(&capitalize(w));
        }
    }
    out
}

/// Title Case. Kata pertama selalu berhuruf besar di awal; kata dalam
/// `small_words` (tanpa membedakan huruf besar/kecil) ditulis huruf kecil.
/// Pemisah (spasi, tanda baca, baris baru) dipertahankan apa adanya.
pub fn title_case(s: &str, small_words: &[String]) -> String {
    let is_word_char = |c: char| c.is_alphanumeric() || c == '\'' || c == '’';
    let mut out = String::with_capacity(s.len());
    let mut word = String::new();
    let mut index = 0usize;

    let flush = |word: &mut String, index: &mut usize, out: &mut String| {
        if word.is_empty() {
            return;
        }
        let lower = word.to_lowercase();
        let small = *index > 0 && small_words.iter().any(|w| w.to_lowercase() == lower);
        if small {
            out.push_str(&lower);
        } else {
            out.push_str(&capitalize(&lower));
        }
        word.clear();
        *index += 1;
    };

    for c in s.chars() {
        if is_word_char(c) {
            word.push(c);
        } else {
            flush(&mut word, &mut index, &mut out);
            out.push(c);
        }
    }
    flush(&mut word, &mut index, &mut out);
    out
}

/// Ganti semua kemunculan `from` dengan `to`. Tidak membedakan huruf besar/kecil
/// bila `case_sensitive == false` (perilaku bawaan `StrReplace` AutoHotkey).
pub fn replace_all(s: &str, from: &str, to: &str, case_sensitive: bool) -> String {
    if from.is_empty() {
        return s.to_string();
    }
    if case_sensitive {
        return s.replace(from, to);
    }
    let re = regex::RegexBuilder::new(&regex::escape(from))
        .case_insensitive(true)
        .build()
        .expect("pola yang di-escape selalu valid");
    re.replace_all(s, regex::NoExpand(to)).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snake_and_kebab() {
        assert_eq!(snake_case("Hello World"), "hello_world");
        assert_eq!(snake_case("Multi-Robot Path Planning"), "multi_robot_path_planning");
        assert_eq!(snake_case("myVariableName"), "my_variable_name");
        assert_eq!(snake_case("HTTPServer Config"), "http_server_config");
        assert_eq!(snake_case("  data   set 2 "), "data_set_2");
        assert_eq!(kebab_case("my_variable_name"), "my-variable-name");
        assert_eq!(kebab_case("Hello World"), "hello-world");
        assert_eq!(snake_case(""), "");
    }

    #[test]
    fn camel_and_pascal() {
        assert_eq!(camel_case("hello big world"), "helloBigWorld");
        assert_eq!(pascal_case("hello_big-world"), "HelloBigWorld");
    }

    #[test]
    fn title_small_words() {
        let small: Vec<String> = ["a", "an", "and", "of", "the"].iter().map(|s| s.to_string()).collect();
        assert_eq!(title_case("a study of data AND the robots", &small), "A Study of Data and the Robots");
        assert_eq!(title_case("multi-robot path planning", &small), "Multi-Robot Path Planning");
        assert_eq!(title_case("line one\nline two", &small), "Line One\nLine Two");
        assert_eq!(title_case("don't stop", &small), "Don't Stop");
    }

    #[test]
    fn replace_behaviour() {
        assert_eq!(replace_all("a b c", " ", "_", true), "a_b_c");
        assert_eq!(
            replace_all("D:\\GDrive\\X\\f.txt d:\\gdrive\\x\\g.txt", "D:\\GDrive\\X\\", "", false),
            "f.txt g.txt"
        );
        assert_eq!(replace_all("Cost $5", "$5", "$1", false), "Cost $1");
    }
}

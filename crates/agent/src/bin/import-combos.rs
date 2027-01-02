//! Import combo dari berkas ekspor `comboList.json` aplikasi text expander lain → `snippets.toml` Abdi.
//!
//! Pakai:
//! ```text
//! import-combos "C:\Users\<u>\AppData\Local\<folder-data-aplikasi-asal>\comboList.json" -o "%APPDATA%\abdi\snippets.toml"
//! ```
//! Tanpa `-o` hasil dicetak ke stdout.

use abdi_core::{combos, snippet::SnippetsFile};

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(input) = args.next() else {
        eprintln!("pakai: import-combos <path\\ke\\comboList.json> [-o output.toml]");
        std::process::exit(2);
    };
    let output = match (args.next().as_deref(), args.next().as_deref()) {
        (Some("-o"), Some(out)) => Some(out.to_string()),
        (None, None) => None,
        _ => {
            eprintln!("argumen tidak dikenal; pakai: import-combos <comboList.json> [-o out.toml]");
            std::process::exit(2);
        }
    };

    let json = match std::fs::read_to_string(&input) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("tidak bisa membaca {input}: {e}");
            std::process::exit(1);
        }
    };
    let (snippets, skipped) = match combos::import(&json) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("import gagal: {e}");
            std::process::exit(1);
        }
    };
    let file = SnippetsFile { enabled: true, snippets };
    let toml_src = toml::to_string_pretty(&file).expect("serialisasi TOML");

    match &output {
        Some(path) => {
            if let Some(parent) = std::path::Path::new(path).parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            std::fs::write(path, &toml_src).unwrap_or_else(|e| {
                eprintln!("tidak bisa menulis {path}: {e}");
                std::process::exit(1);
            });
            println!(
                "{} snippet diimpor ({} dilewati) -> {path}",
                file.snippets.len(),
                skipped
            );
        }
        None => {
            print!("{toml_src}");
            eprintln!("-- {} snippet, {} dilewati", file.snippets.len(), skipped);
        }
    }
}

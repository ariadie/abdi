//! Eksekusi `Action` (dari hotkey, tray, dan picker) via satu jalur.
//!
//! `dispatch` menjalankan aksi di thread latar belakang; penjaga `BUSY`
//! mencegah aksi menumpuk (mis. tombol ditahan sehingga hotkey berulang).

use crate::sys;
use abdi_core::{step::run_pipeline, vars, Action};
use anyhow::{anyhow, Context as _};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Di atas panjang ini (atau bila ada baris baru) teks ditempel lewat clipboard,
/// karena lebih cepat dan lebih andal daripada mengetik karakter satu per satu.
const TYPE_LIMIT_CHARS: usize = 120;
const MODIFIER_TIMEOUT: Duration = Duration::from_millis(800);

static BUSY: AtomicBool = AtomicBool::new(false);

/// Jalankan `action` di thread latar belakang; bila masih ada aksi berjalan,
/// permintaan ini diabaikan. Dipakai hotkey, menu tray, dan picker.
pub fn dispatch(action: Action) {
    if BUSY.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire).is_err() {
        return; // aksi sebelumnya masih berjalan
    }
    std::thread::spawn(move || {
        if let Err(e) = execute(&action) {
            tracing::error!("aksi gagal: {e:#}");
        }
        BUSY.store(false, Ordering::Release);
    });
}

struct SysContext;

impl vars::Context for SysContext {
    fn now(&self) -> chrono::NaiveDateTime {
        chrono::Local::now().naive_local()
    }
    fn clipboard_text(&self) -> Option<String> {
        arboard::Clipboard::new().ok()?.get_text().ok()
    }
    fn env_var(&self, name: &str) -> Option<String> {
        std::env::var(name).ok()
    }
}

pub fn execute(action: &Action) -> anyhow::Result<()> {
    match action {
        Action::Insert { text } => {
            sys::wait_modifiers_released(MODIFIER_TIMEOUT);
            insert_template(text)
        }
        Action::ClipboardTransform { pipeline, paste } => {
            let mut cb = arboard::Clipboard::new().context("tidak bisa membuka clipboard")?;
            let text = cb.get_text().map_err(|_| anyhow!("clipboard tidak berisi teks"))?;
            let out = run_pipeline(pipeline, &text)?;
            cb.set_text(out).context("tidak bisa menulis ke clipboard")?;
            if *paste {
                sys::wait_modifiers_released(MODIFIER_TIMEOUT);
                std::thread::sleep(Duration::from_millis(30));
                sys::send_ctrl_v()?;
            }
            Ok(())
        }
        Action::Run { program, args, admin } => sys::shell_execute(program, args, *admin),
        Action::Picker => {
            // Jendela picker dibuat di thread main-loop: buka/tutup hanya
            // diteruskan; peristiwa hotkey picker ditangani langsung di app.rs.
            crate::picker::toggle();
            Ok(())
        }
        Action::About => {
            std::thread::spawn(|| {
                sys::message_box(
                    "Tentang Abdi",
                    &format!(
                        "Abdi {}\nAgen latar belakang: hotkey dan transformasi teks.\n\nKonfigurasi: {}",
                        env!("CARGO_PKG_VERSION"),
                        crate::paths::config_dir().display()
                    ),
                )
            });
            Ok(())
        }
    }
}

/// Evaluasi `#{variabel}` pada `text` lalu sisipkan hasilnya di kursor.
/// Dipakai aksi hotkey `insert` dan juga text expander.
pub fn insert_template(text: &str) -> anyhow::Result<()> {
    let out = vars::evaluate(text, &SysContext)?;
    insert_text(&out)
}

fn insert_text(text: &str) -> anyhow::Result<()> {
    if text.contains('\n') || text.chars().count() > TYPE_LIMIT_CHARS {
        paste_preserving_clipboard(text)
    } else {
        sys::type_text(text)
    }
}

/// Tempel `text` via clipboard lalu pulihkan isi clipboard sebelumnya (teks saja).
fn paste_preserving_clipboard(text: &str) -> anyhow::Result<()> {
    let mut cb = arboard::Clipboard::new().context("tidak bisa membuka clipboard")?;
    let previous = cb.get_text().ok();
    cb.set_text(text.to_string())?;
    std::thread::sleep(Duration::from_millis(30));
    sys::send_ctrl_v()?;
    std::thread::sleep(Duration::from_millis(200)); // beri waktu aplikasi target membaca
    match previous {
        Some(p) => cb.set_text(p)?,
        None => cb.clear()?,
    }
    Ok(())
}

//! Text expander (pengganti Beeftext): hook keyboard low-level (`WH_KEYBOARD_LL`)
//! + buffer ketikan + ekspansi kata kunci → teks.
//!
//! * Hanya ketikan biasa (tanpa Ctrl/Alt/Win) yang diobservasi.
//! * Input milik Abdi sendiri (`sys::OWN_TAG`) dan input suntikan lain dilewati.
//! * Saat kata kunci lengkap: keystroke terakhir "dimakan", lalu di thread lain
//!   dikirim Backspace selebar keyword dan teks snippet disisipkan
//!   (diketik bila pendek, ditempel lewat clipboard bila panjang/berbaris).
//! * Batasan: aplikasi yang berjalan sebagai Administrator menolak input
//!   suntikan (UIPI); layout keyboard disederhanakan ke AS untuk karakter OEM.

use crate::{actions, sys};
use abdi_core::snippet::{match_at_end, Snippet};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex,
};
use std::time::Duration;
use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, SetWindowsHookExW, UnhookWindowsHookEx, KBDLLHOOKSTRUCT, LLKHF_INJECTED,
    WH_KEYBOARD_LL, WM_KEYDOWN, HHOOK,
};

/// Buffer ketikan dibatasi agar pencocokan tetap murah.
const BUFFER_CAP: usize = 96;
const MODIFIER_TIMEOUT: Duration = Duration::from_millis(800);

/// Penangan `HHOOK` disimpan sebagai `usize` agar statis bisa `Send + Sync`.
static HOOK: Mutex<usize> = Mutex::new(0);
static ENABLED: AtomicBool = AtomicBool::new(false);
static BUSY: AtomicBool = AtomicBool::new(false);
static BUFFER: Mutex<Vec<char>> = Mutex::new(Vec::new());
static SNIPPETS: Mutex<Vec<Snippet>> = Mutex::new(Vec::new());

/// Pasang hook global. Harus dipanggil dari thread yang menjalankan message loop.
pub fn install() -> anyhow::Result<()> {
    let hook = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), std::ptr::null_mut(), 0) };
    if hook.is_null() {
        anyhow::bail!("tidak bisa memasang keyboard hook (kode {})", unsafe {
            windows_sys::Win32::Foundation::GetLastError()
        });
    }
    *HOOK.lock().unwrap() = hook as usize;
    tracing::info!("keyboard hook terpasang (WH_KEYBOARD_LL)");
    Ok(())
}

/// Lepas hook (saat keluar).
pub fn unhook() {
    let ptr = *HOOK.lock().unwrap();
    if ptr != 0 {
        unsafe {
            UnhookWindowsHookEx(ptr as HHOOK);
        }
        *HOOK.lock().unwrap() = 0;
        tracing::info!("keyboard hook dilepas");
    }
}

/// Ganti daftar snippet dan saklar ekspansi (dari `snippets.toml`).
pub fn apply(enabled: bool, snippets: Vec<Snippet>) {
    *SNIPPETS.lock().unwrap() = snippets;
    set_enabled(enabled);
}

pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Release);
    BUFFER.lock().unwrap().clear();
    tracing::info!("ekspansi teks {}", if on { "aktif" } else { "nonaktif" });
}

pub fn is_enabled() -> bool {
    ENABLED.load(Ordering::Acquire)
}

fn clear_buffer() {
    BUFFER.lock().unwrap().clear();
}

fn any_modifier_down() -> bool {
    [VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN].iter().any(|&k| unsafe { GetAsyncKeyState(k as i32) } as u16 & 0x8000 != 0)
}

unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code < 0 {
        return CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam);
    }
    let kb = &*(lparam as *const KBDLLHOOKSTRUCT);
    let milik_sendiri = kb.dwExtraInfo == sys::OWN_TAG;
    let suntikan_lain = kb.flags & LLKHF_INJECTED != 0;

    if wparam as u32 == WM_KEYDOWN && !milik_sendiri && !suntikan_lain {
        crate::panic::observe(kb.vkCode as u16); // tombol panik Esc×5
        if any_modifier_down() {
            // Shortcut/IME: buffer tidak lagi mewakili ketikan biasa.
            clear_buffer();
        } else if handle_key(kb.vkCode as u16) {
            // Karakter penyelesaian keyword dimakan: ekspansi menggantikannya.
            return 1;
        }
    }
    CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
}

/// Tombol modifier: keydown-nya diabaikan (bukan penghapus buffer) — Shift/Ctrl/Alt
/// dipakai sebagai kombinasi karakter (mis. Shift+`:`), bukan batas ketikan.
const MODIFIER_VKS: [u16; 11] = [0x10, 0x11, 0x12, 0x5B, 0x5C, 0xA0, 0xA1, 0xA2, 0xA3, 0xA4, 0xA5];

/// Proses key-down biasa. Mengembalikan `true` bila keystroke harus dimakan
/// (kata kunci baru saja selesai diketik).
fn handle_key(vk: u16) -> bool {
    if !is_enabled() {
        return false;
    }
    if vk == 0x08 {
        // Backspace: tarik satu karakter dari buffer agar tetap sinkron.
        BUFFER.lock().unwrap().pop();
        return false;
    }
    let Some(c) = vk_to_char(vk) else {
        // Modifier (Shift/Ctrl/Alt/Win) ditekan/dilepas: jangan ganggu buffer.
        // Tombol non-cetak lain (panah, Enter, Tab, F-key, ...) membatalkan buffer.
        if !MODIFIER_VKS.contains(&vk) {
            clear_buffer();
        }
        return false;
    };

    let mut buf = BUFFER.lock().unwrap();
    buf.push(c);
    if buf.len() > BUFFER_CAP {
        let drain = buf.len() - BUFFER_CAP;
        buf.drain(..drain);
    }
    let typed: String = buf.iter().collect();
    // Guard `SNIPPETS` tidak boleh keluar blok (masa hidup referensi), jadi klon.
    let found = {
        let snippets = SNIPPETS.lock().unwrap();
        match_at_end(&typed, &snippets).map(|(s, n)| (s.clone(), n))
    };
    let Some((snippet, keyword_chars)) = found else {
        return false;
    };
    tracing::info!("expander: kecocokan, hapus {} karakter lalu sisip", keyword_chars);
    if BUSY.swap(true, Ordering::AcqRel) {
        return false; // ekspansi sebelumnya masih berjalan; biarkan karakter lewat
    }
    buf.clear();
    drop(buf);

    let text = snippet.text.clone();
    std::thread::spawn(move || {
        sys::wait_modifiers_released(MODIFIER_TIMEOUT);
        std::thread::sleep(Duration::from_millis(20));
        let r = sys::send_backspaces(keyword_chars).and_then(|()| actions::insert_template(&text));
        match r {
            Ok(()) => tracing::info!("ekspansi selesai ({} karakter teks)", text.chars().count()),
            Err(e) => tracing::error!("ekspansi gagal: {e:#}"),
        }
        BUSY.store(false, Ordering::Release);
    });
    true
}

/// Peta VK → karakter layout AS (hanya yang lazim dipakai keyword).
fn vk_to_char(vk: u16) -> Option<char> {
    let shift = unsafe { GetAsyncKeyState(0x10) } as u16 & 0x8000 != 0;
    let c = match vk {
        0x20 => ' ',
        0x30..=0x39 => {
            let i = (vk - 0x30) as usize;
            if shift {
                ['!', '@', '#', '$', '%', '^', '&', '*', '(', ')'][i]
            } else {
                (b'0' + i as u8) as char
            }
        }
        0x41..=0x5A => {
            let base = b'a' + (vk - 0x41) as u8;
            if shift { base.to_ascii_uppercase() as char } else { base as char }
        }
        0xBA => if shift { ':' } else { ';' },
        0xBB => if shift { '+' } else { '=' },
        0xBC => if shift { '<' } else { ',' },
        0xBD => if shift { '_' } else { '-' },
        0xBE => if shift { '>' } else { '.' },
        0xBF => if shift { '?' } else { '/' },
        0xC0 => if shift { '~' } else { '`' },
        0xDB => if shift { '{' } else { '[' },
        0xDC => if shift { '|' } else { '\\' },
        0xDD => if shift { '}' } else { ']' },
        0xDE => if shift { '"' } else { '\'' },
        _ => return None,
    };
    Some(c)
}

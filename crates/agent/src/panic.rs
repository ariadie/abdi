//! Tombol panik: Esc ditekan-lepas 5× berjarak antar-tekan < 1 detik → dialog
//! konfirmasi → bila Enter, semua **aplikasi berjendela** dihentikan, kecuali
//! Abdi dan shell (`explorer.exe`). Proses latar belakang tanpa jendela tidak
//! disentuh. Rangkaian Esc diperiksa di hook yang sama dengan text expander.

use crate::sys;
use abdi_core::panic::EscTracker;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex, OnceLock,
};
use std::time::Instant;
use windows_sys::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM};
use windows_sys::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, TerminateProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_TERMINATE, PROCESS_NAME_WIN32,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowThreadProcessId,
    IsWindowVisible, GWL_EXSTYLE, WS_EX_TOOLWINDOW,
};

const VK_ESC: u16 = 0x1B;
const SHELL_EXE: &str = "explorer.exe";

static TRACKER: Mutex<EscTracker> = Mutex::new(EscTracker::new());
/// True selagi dialog konfirmasi/kill berjalan: Esc tambahan tidak menumpuk dialog.
static ACTIVE: AtomicBool = AtomicBool::new(false);

fn monotonic_ms() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// Catat satu keydown fisik; dipanggil dari hook untuk SETIAP tombol.
pub fn observe(vk: u16) {
    if vk != VK_ESC {
        return;
    }
    let terpicu = {
        let mut t = TRACKER.lock().unwrap();
        let hit = t.press(monotonic_ms());
        if hit {
            t.reset();
        }
        hit
    };
    if terpicu && !ACTIVE.swap(true, Ordering::AcqRel) {
        std::thread::spawn(confirm_and_kill);
    }
}

fn confirm_and_kill() {
    let jawaban = sys::message_box_confirm(
        "Abdi - tombol panik",
        "Hentikan SEMUA aplikasi berjendela?\n\n\
         (Abdi dan desktop/taskbar tetap hidup; proses latar belakang tidak disentuh)\n\n\
         Enter = ya, Esc = batal",
    );
    let hasil = if jawaban { Some(kill_all_apps()) } else { None };
    ACTIVE.store(false, Ordering::Release);
    match hasil {
        Some(Ok(n)) => tracing::info!("tombol panik: {n} proses dihentikan"),
        Some(Err(e)) => tracing::error!("tombol panik: {e:#}"),
        None => tracing::info!("tombol panik dibatalkan"),
    }
}

/// Hentikan semua proses pemilik jendela terlihat (bukan tool window, tidak dicloak),
/// kecuali Abdi dan shell. Mengembalikan jumlah proses yang berhasil dihentikan.
fn kill_all_apps() -> anyhow::Result<usize> {
    let pids = collect_window_pids();
    let mut dihentikan = 0usize;
    for pid in pids {
        unsafe {
            let h = OpenProcess(PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h.is_null() {
                tracing::warn!("tombol panik: pid {pid} tidak bisa dibuka (dilewati)");
                continue;
            }
            let mut name = [0u16; 512];
            let mut len = name.len() as u32;
            let nama = if QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, name.as_mut_ptr(), &mut len) != 0 {
                String::from_utf16_lossy(&name[..len as usize])
            } else {
                String::new()
            };
            let bawah = nama.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase();
            if bawah == SHELL_EXE {
                CloseHandle(h);
                continue;
            }
            if TerminateProcess(h, 1) != 0 {
                dihentikan += 1;
                tracing::info!("tombol panik: pid {pid} ({bawah}) dihentikan");
            } else {
                tracing::warn!("tombol panik: pid {pid} ({bawah}) gagal dihentikan");
            }
            CloseHandle(h);
        }
    }
    Ok(dihentikan)
}

/// Kumpulkan PID pemilik jendela yang benar-benar terlihat di layar.
fn collect_window_pids() -> Vec<u32> {
    let mut pids: Vec<u32> = Vec::new();
    let sendiri = std::process::id();
    unsafe {
        EnumWindows(Some(enum_proc), &mut pids as *mut Vec<u32> as LPARAM);
    }
    pids.sort_unstable();
    pids.dedup();
    pids.retain(|&p| p != 0 && p != sendiri);
    pids
}

unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let out = &mut *(lparam as *mut Vec<u32>);
    if IsWindowVisible(hwnd) == 0 {
        return 1;
    }
    // Jendela UWP yang sembunyi tetap "visible" bagi Win32 — cek cloaking DWM.
    let mut cloaked: u32 = 0;
    if DwmGetWindowAttribute(
        hwnd,
        DWMWA_CLOAKED as u32,
        &mut cloaked as *mut u32 as *mut core::ffi::c_void,
        std::mem::size_of::<u32>() as u32,
    ) == 0
        && cloaked != 0
    {
        return 1;
    }
    if GetWindowTextLengthW(hwnd) == 0 {
        return 1;
    }
    if GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as isize & WS_EX_TOOLWINDOW as isize != 0 {
        return 1;
    }
    let mut pid: u32 = 0;
    GetWindowThreadProcessId(hwnd, &mut pid);
    out.push(pid);
    1
}

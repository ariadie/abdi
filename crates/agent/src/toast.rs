//! Toast kecil di pojok kanan-bawah layar: umpan balik non-modal (mis. aksi `timer`).
//!
//! * Jendela dibuat **tersembunyi** sekali di thread main-loop saat start
//!   (`create()`, sama seperti widget/picker) — pesannya dipompa
//!   `sys::pump_messages` yang sudah ada, tidak ada loop baru.
//! * `show()` boleh dipanggil dari thread mana pun (thread aksi): simpan teks +
//!   warna, kirim `WM_APP_TOAST`; jendela muncul ±2,5 detik lalu
//!   menyembunyikan diri lewat `WM_TIMER`.
//! * Tanpa mengambil fokus: `SW_SHOWNOACTIVATE` + `WS_EX_NOACTIVATE`, jadi
//!   ketikan pengguna tidak terganggu. Lebar mengikuti panjang teks.

use crate::gdi;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Mutex;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, GetDC, InvalidateRect, ReleaseDC, UpdateWindow, HDC, PAINTSTRUCT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetClientRect, GetWindowLongPtrW, KillTimer, LoadCursorW,
    PostMessageW, RegisterClassExW, SetTimer, SetWindowLongPtrW, SetWindowPos, ShowWindow,
    SystemParametersInfoW, SPI_GETWORKAREA, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE,
    SWP_NOZORDER, WM_APP, WM_ERASEBKGND, WM_NCDESTROY, WM_PAINT, WM_TIMER, WNDCLASSEXW,
    GWLP_USERDATA, IDC_ARROW, WS_BORDER, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_POPUP,
};

const CLASS_NAME: &str = "AbdiToast";
const TIMER_ID: usize = 1;
const WM_APP_TOAST: u32 = WM_APP + 1;
const SHOW_MS: u32 = 2500;

// Ukuran logis (100% DPI), diskalakan dengan gdi::px.
const BAR_W: f32 = 4.0;
const PAD: f32 = 12.0;
const H: f32 = 44.0;
const MIN_W: f32 = 280.0;
const MAX_W: f32 = 620.0;
const LINE_H: f32 = 20.0; // perkiraan tinggi baris teks untuk perataan vertikal

// Warna bilah kiri sesuai hasil aksi (dipilih pemanggil).
pub const HIJAU: gdi::Rgb = (0x10, 0xB9, 0x81);
pub const KUNING: gdi::Rgb = (0xF5, 0x9E, 0x0B);
pub const BIRU: gdi::Rgb = (0x3B, 0x82, 0xF6);
pub const ABU: gdi::Rgb = (0x94, 0xA3, 0xB8);

// Palet gelap, senada widget (widget.rs).
const BG: gdi::Rgb = (0x0F, 0x17, 0x2A);
const BORDER: gdi::Rgb = (0x33, 0x41, 0x55);
const TEKS: gdi::Rgb = (0xE2, 0xE8, 0xF0);

static TOAST_HWND: AtomicIsize = AtomicIsize::new(0);
static PESAN: Mutex<(String, gdi::Rgb)> = Mutex::new((String::new(), ABU));

struct ToastState {
    font: gdi::UiFont,
    scale: f32,
}

unsafe fn state<'a>(hwnd: HWND) -> Option<&'a mut ToastState> {
    let p = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut ToastState;
    p.as_mut()
}

/// Buat jendela toast tersembunyi. HARUS dari thread main-loop, sekali saat start.
pub fn create() {
    ensure_class();
    let class = gdi::wide(CLASS_NAME);
    let judul = gdi::wide("Abdi");
    let hwnd = unsafe {
        CreateWindowExW(
            (WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE) as u32,
            class.as_ptr(),
            judul.as_ptr(),
            WS_POPUP | WS_BORDER,
            0,
            0,
            10,
            10,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            gdi::hinstance(),
            std::ptr::null(),
        )
    };
    if hwnd.is_null() {
        tracing::warn!("toast: jendela tidak bisa dibuat — umpan balik visual nonaktif");
        return;
    }
    let s = gdi::scale_of(hwnd);
    let boxed = Box::into_raw(Box::new(ToastState { font: gdi::UiFont::new(14, 400), scale: s }));
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, boxed as isize);
    }
    TOAST_HWND.store(hwnd as isize, Ordering::Release);
}

/// Tampilkan `text` ±2,5 detik di pojok kanan-bawah area kerja, tanpa ambil fokus.
pub fn show(text: &str, warna: gdi::Rgb) {
    let hwnd = TOAST_HWND.load(Ordering::Acquire) as HWND;
    if hwnd.is_null() {
        tracing::warn!("toast: jendela belum ada — pesan hanya di log: {text}");
        return;
    }
    *PESAN.lock().unwrap() = (text.to_string(), warna);
    unsafe {
        PostMessageW(hwnd, WM_APP_TOAST, 0, 0);
    }
}

fn ensure_class() {
    static CLASS_REG: AtomicIsize = AtomicIsize::new(0);
    if CLASS_REG.swap(1, Ordering::AcqRel) == 1 {
        return;
    }
    let class = gdi::wide(CLASS_NAME);
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: 0,
        lpfnWndProc: Some(wndproc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: gdi::hinstance(),
        hIcon: std::ptr::null_mut(),
        hCursor: unsafe { LoadCursorW(std::ptr::null_mut(), IDC_ARROW) },
        hbrBackground: std::ptr::null_mut(),
        lpszMenuName: std::ptr::null(),
        lpszClassName: class.as_ptr(),
        hIconSm: std::ptr::null_mut(),
    };
    unsafe {
        RegisterClassExW(&wc);
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_APP_TOAST => {
            let Some(st) = state(hwnd) else { return 0 };
            let s = st.scale;
            let (teks, _) = PESAN.lock().unwrap().clone();
            let w_teks = unsafe {
                let hdc: HDC = GetDC(hwnd);
                let tw = gdi::text_width(hdc, st.font.0, &teks);
                ReleaseDC(hwnd, hdc);
                tw
            };
            let w = gdi::px(MIN_W, s)
                .max(gdi::px(BAR_W + PAD + w_teks as f32 + PAD, s))
                .min(gdi::px(MAX_W, s));
            let h = gdi::px(H, s);
            let mut wa: RECT = unsafe { std::mem::zeroed() };
            unsafe {
                SystemParametersInfoW(
                    SPI_GETWORKAREA as u32,
                    0,
                    &mut wa as *mut RECT as *mut core::ffi::c_void,
                    0,
                );
                SetWindowPos(
                    hwnd,
                    std::ptr::null_mut(),
                    wa.right - w - gdi::px(PAD, s),
                    wa.bottom - h - gdi::px(PAD, s),
                    w,
                    h,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                InvalidateRect(hwnd, std::ptr::null(), 0);
                UpdateWindow(hwnd);
                SetTimer(hwnd, TIMER_ID, SHOW_MS, None);
            }
            0
        }
        WM_TIMER => {
            unsafe {
                KillTimer(hwnd, TIMER_ID);
                ShowWindow(hwnd, SW_HIDE);
            }
            0
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = unsafe { std::mem::zeroed() };
            let hdc: HDC = unsafe { BeginPaint(hwnd, &mut ps) };
            let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            unsafe { GetClientRect(hwnd, &mut rc) };
            let w = rc.right - rc.left;
            let h = rc.bottom - rc.top;
            let (teks, warna) = PESAN.lock().unwrap().clone();
            let (font, s) = match state(hwnd) {
                Some(st) => (Some(st.font.0), st.scale),
                None => (None, 1.0),
            };
            unsafe {
                gdi::fill_rect(hdc, 0, 0, w, h, BG);
                gdi::frame_rect(hdc, 0, 0, w, h, BORDER);
                gdi::fill_rect(hdc, 0, 0, gdi::px(BAR_W, s), h, warna);
                if let Some(f) = font {
                    let y = (h - gdi::px(LINE_H, s)) / 2;
                    gdi::text(hdc, f, TEKS, gdi::px(BAR_W + PAD, s), y, &teks);
                }
                EndPaint(hwnd, &ps);
            }
            0
        }
        WM_NCDESTROY => {
            if TOAST_HWND.load(Ordering::Acquire) == hwnd as isize {
                TOAST_HWND.store(0, Ordering::Release);
            }
            let p = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut ToastState;
            if !p.is_null() {
                unsafe {
                    drop(Box::from_raw(p));
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                }
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

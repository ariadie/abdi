//! Widget kecepatan jaringan: jendela kecil selalu-di-atas (tanpa tombol taskbar)
//! berisi kecepatan unduh/unggah terakhir + sparkline 60 detik.
//!
//! * Dibuat & dipakai hanya di thread utama (pemilik message loop).
//! * Diseret dengan tombol kiri (posisi disimpan di `state.toml`).
//! * Klik ganda → minta buka grafik; klik kanan → menu kecil.
//! * Permintaan dari jendela ke loop utama lewat flag atomik (`take_*`).

use crate::gdi::{self, MemDc, UiFont};
use crate::net::NetShared;
use crate::netstore::{NetmonConfig, NetState};
use crate::paths;
use crate::plugins::{PluginRow, PluginShared};
use abdi_core::netmon::fmt_speed_unit;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use windows_sys::Win32::Foundation::{GetLastError, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, GetDC, InvalidateRect, ReleaseDC, UpdateWindow, FW_NORMAL, PAINTSTRUCT,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, GetCursorPos,
    GetClientRect, GetSystemMetrics, GetWindowLongPtrW, GetWindowRect, LoadCursorW, RegisterClassExW,
    SendMessageW,
    SetForegroundWindow, SetLayeredWindowAttributes, SetWindowLongPtrW, SetWindowPos, SetTimer,
    ShowWindow, TrackPopupMenuEx, CREATESTRUCTW, CS_DBLCLKS, GWLP_USERDATA, HTCAPTION, IDC_ARROW,
    LWA_ALPHA, MF_STRING, SM_CXSCREEN, SWP_NOZORDER, SW_HIDE, SW_SHOWNOACTIVATE, TPM_NONOTIFY,
    TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_CREATE, WM_ERASEBKGND, WM_EXITSIZEMOVE, WM_LBUTTONDBLCLK,
    WM_LBUTTONDOWN, WM_NCCREATE, WM_NCDESTROY, WM_NCLBUTTONDOWN, WM_PAINT, WM_RBUTTONUP, WM_TIMER,
    WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

const CLASS_NAME: &str = "AbdiNetWidget";
const TIMER_ID: usize = 1;
const BASE_W: f32 = 176.0;
const BASE_H: f32 = 52.0;

const BG: gdi::Rgb = (0x1A, 0x1D, 0x29);

static CLASS_REG: AtomicBool = AtomicBool::new(false);
static OPEN_CHART: AtomicBool = AtomicBool::new(false);
static HIDE_REQ: AtomicBool = AtomicBool::new(false);

/// `true` sekali bila pengguna meminta jendela grafik dibuka (klik ganda / menu).
pub fn take_open_chart() -> bool {
    OPEN_CHART.swap(false, Ordering::AcqRel)
}

/// `true` sekali bila pengguna meminta widget disembunyikan (menu klik kanan).
pub fn take_hide_request() -> bool {
    HIDE_REQ.swap(false, Ordering::AcqRel)
}

struct WState {
    shared: Arc<NetShared>,
    plugins: Arc<PluginShared>,
    cfg: NetmonConfig,
}

fn state_of<'a>(hwnd: HWND) -> Option<&'a mut WState> {
    unsafe {
        let p = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WState;
        p.as_mut()
    }
}

fn ensure_class() {
    if CLASS_REG.swap(true, Ordering::AcqRel) {
        return;
    }
    let class = gdi::wide(CLASS_NAME);
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: CS_DBLCLKS,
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

/// Ukuran widget sesuai isi: 2 baris kecepatan (+ sparkline) + baris plugin.
fn desired_size(hwnd: HWND, cfg: &NetmonConfig, plugin_teks: &[String]) -> (i32, i32) {
    let s = gdi::scale_of(hwnd);
    let font_px = (cfg.widget.font_size as f32 * 96.0 / 72.0 * s).round() as i32;
    let row_h = gdi::px(font_px as f32 * 1.35, 1.0);
    let h = gdi::px(BASE_H, s) + row_h * plugin_teks.len() as i32;
    if cfg.widget.sparkline {
        (gdi::px(BASE_W, s), h)
    } else {
        (plain_width(cfg, s, plugin_teks), h)
    }
}

/// Lebar minimum yang pas untuk baris angka + baris plugin (tanpa sparkline).
fn plain_width(cfg: &NetmonConfig, s: f32, plugin_teks: &[String]) -> i32 {
    let font_px = (cfg.widget.font_size as f32 * 96.0 / 72.0 * s).round() as i32;
    let font = UiFont::new(font_px, FW_NORMAL);
    let fallback = gdi::px(118.0, s);
    unsafe {
        let dc = GetDC(std::ptr::null_mut());
        if dc.is_null() {
            return fallback;
        }
        let mut w = gdi::text_width(dc, font.0, "↑ 888,8 Mbps")
            .max(gdi::text_width(dc, font.0, "↓ 888,8 Mbps"));
        for t in plugin_teks {
            w = w.max(gdi::text_width(dc, font.0, t));
        }
        ReleaseDC(std::ptr::null_mut(), dc);
        w + gdi::px(20.0, s)
    }
}

/// Buat jendela widget (belum ditampilkan). `state` menyimpan posisi terakhir.
pub fn create(
    shared: Arc<NetShared>,
    plugins: Arc<PluginShared>,
    cfg: &NetmonConfig,
    state: &NetState,
) -> anyhow::Result<HWND> {
    ensure_class();
    let class = gdi::wide(CLASS_NAME);
    let title = gdi::wide(crate::lang::t().widget_title);
    let teks_awal: Vec<String> = plugins.snapshot().iter().map(|r| r.text.clone()).collect();
    let boxed = Box::new(WState { shared, plugins, cfg: cfg.clone() });
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_NOACTIVATE,
            class.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            0,
            0,
            BASE_W as i32,
            BASE_H as i32,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            gdi::hinstance(),
            Box::into_raw(boxed) as *const std::ffi::c_void,
        )
    };
    if hwnd.is_null() {
        anyhow::bail!("CreateWindowExW widget gagal (kode {})", unsafe { GetLastError() });
    }

    let s = gdi::scale_of(hwnd);
    let (w, h) = desired_size(hwnd, cfg, &teks_awal);
    let (mut x, mut y) = match (state.widget_x, state.widget_y) {
        (Some(x), Some(y)) => (x, y),
        _ => {
            let sw = unsafe { GetSystemMetrics(SM_CXSCREEN) };
            (sw - w - gdi::px(24.0, s), gdi::px(16.0, s))
        }
    };
    x = x.max(0);
    y = y.max(0);
    unsafe {
        SetWindowPos(hwnd, std::ptr::null_mut(), x, y, w, h, SWP_NOZORDER);
        let alpha = (cfg.widget.opacity.clamp(0.2, 1.0) * 255.0).round() as u8;
        SetLayeredWindowAttributes(hwnd, 0, alpha, LWA_ALPHA);
    }
    Ok(hwnd)
}

pub fn show_window(hwnd: HWND) {
    unsafe {
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        UpdateWindow(hwnd);
    }
}

pub fn hide_window(hwnd: HWND) {
    unsafe {
        ShowWindow(hwnd, SW_HIDE);
    }
}

/// Terapkan konfigurasi baru (warna/font/opacity/ukuran) ke widget yang sudah ada.
pub fn update_config(hwnd: HWND, cfg: &NetmonConfig) {
    if let Some(st) = state_of(hwnd) {
        st.cfg = cfg.clone();
        unsafe {
            let alpha = (cfg.widget.opacity.clamp(0.2, 1.0) * 255.0).round() as u8;
            SetLayeredWindowAttributes(hwnd, 0, alpha, LWA_ALPHA);
            // Lebar mengikuti ada/tidaknya sparkline (baris plugin ikut dihitung);
            // posisi dipertahankan.
            let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            if GetWindowRect(hwnd, &mut rc) != 0 {
                let teks: Vec<String> =
                    st.plugins.snapshot().iter().map(|r| r.text.clone()).collect();
                let (w, h) = desired_size(hwnd, cfg, &teks);
                SetWindowPos(hwnd, std::ptr::null_mut(), rc.left, rc.top, w, h, SWP_NOZORDER);
            }
            InvalidateRect(hwnd, std::ptr::null(), 0);
        }
    }
}

/// Posisi kiri-atas jendela saat ini.
pub fn position(hwnd: HWND) -> Option<(i32, i32)> {
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    let ok = unsafe { GetWindowRect(hwnd, &mut r) };
    (ok != 0).then_some((r.left, r.top))
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_NCCREATE => {
            let cs = &*(lparam as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_CREATE => {
            SetTimer(hwnd, TIMER_ID, 1000, None);
            0
        }
        WM_TIMER => {
            // Tinggi widget mengikuti jumlah baris plugin; ubah ukuran bila berubah.
            if let Some(st) = state_of(hwnd) {
                let teks: Vec<String> =
                    st.plugins.snapshot().iter().map(|r| r.text.clone()).collect();
                let (w_baru, h_baru) = desired_size(hwnd, &st.cfg, &teks);
                let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
                if GetWindowRect(hwnd, &mut rc) != 0
                    && (rc.right - rc.left != w_baru || rc.bottom - rc.top != h_baru)
                {
                    unsafe {
                        SetWindowPos(hwnd, std::ptr::null_mut(), rc.left, rc.top, w_baru, h_baru, SWP_NOZORDER);
                    }
                }
            }
            InvalidateRect(hwnd, std::ptr::null(), 0);
            0
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            paint(hwnd);
            0
        }
        WM_LBUTTONDOWN => {
            // Seret jendela lewat caption (diserahkan ke OS).
            ReleaseCapture();
            SendMessageW(hwnd, WM_NCLBUTTONDOWN, HTCAPTION as WPARAM, 0);
            0
        }
        WM_LBUTTONDBLCLK => {
            OPEN_CHART.store(true, Ordering::Release);
            0
        }
        WM_RBUTTONUP => {
            show_context_menu(hwnd);
            0
        }
        WM_EXITSIZEMOVE => {
            save_position(hwnd);
            0
        }
        WM_NCDESTROY => {
            let p = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WState;
            if !p.is_null() {
                drop(Box::from_raw(p));
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn save_position(hwnd: HWND) {
    let Some((x, y)) = position(hwnd) else { return };
    let path = paths::netmon_state_file();
    let mut st = NetState::load(&path);
    if st.widget_x == Some(x) && st.widget_y == Some(y) {
        return;
    }
    st.widget_x = Some(x);
    st.widget_y = Some(y);
    if let Err(e) = st.save(&path) {
        tracing::warn!("netmon: gagal menyimpan posisi widget: {e}");
    }
}

fn show_context_menu(hwnd: HWND) {
    unsafe {
        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        let menu = CreatePopupMenu();
        let a = gdi::wide(crate::lang::t().menu_graph);
        let b = gdi::wide(crate::lang::t().widget_hide);
        AppendMenuW(menu, MF_STRING, 1, a.as_ptr());
        AppendMenuW(menu, MF_STRING, 2, b.as_ptr());
        SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenuEx(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY, pt.x, pt.y, hwnd, std::ptr::null());
        DestroyMenu(menu);
        match cmd {
            1 => OPEN_CHART.store(true, Ordering::Release),
            2 => HIDE_REQ.store(true, Ordering::Release),
            _ => {}
        }
    }
}

unsafe fn paint(hwnd: HWND) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let hdc = BeginPaint(hwnd, &mut ps);
    let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    GetClientRect(hwnd, &mut rc);
    let (w, h) = (rc.right.max(1), rc.bottom.max(1));
    let mem = MemDc::new(hdc, w, h);
    let dc = mem.dc;
    let s = gdi::scale_of(hwnd);

    gdi::fill_rect(dc, 0, 0, w, h, BG);

    if let Some(st) = state_of(hwnd) {
        let (down, up) = st.shared.snapshot();
        let down_col = gdi::parse_hex(&st.cfg.widget.download_color, (0x3B, 0x82, 0xF6));
        let up_col = gdi::parse_hex(&st.cfg.widget.upload_color, (0x10, 0xB9, 0x81));
        let font_px = (st.cfg.widget.font_size as f32 * 96.0 / 72.0 * s).round() as i32;
        let font = UiFont::new(font_px, FW_NORMAL);
        let row_h = gdi::px(font_px as f32 * 1.35, 1.0);
        let pad_x = gdi::px(8.0, s);
        let y1 = ((h - row_h * 2) / 2).max(gdi::px(3.0, s));
        let (first, second) = if st.cfg.widget.download_first {
            (
                (down_col, format!("↓ {}", fmt_speed_unit(down, st.cfg.unit))),
                (up_col, format!("↑ {}", fmt_speed_unit(up, st.cfg.unit))),
            )
        } else {
            (
                (up_col, format!("↑ {}", fmt_speed_unit(up, st.cfg.unit))),
                (down_col, format!("↓ {}", fmt_speed_unit(down, st.cfg.unit))),
            )
        };
        gdi::text(dc, font.0, first.0, pad_x, y1, &first.1);
        gdi::text(dc, font.0, second.0, pad_x, y1 + row_h, &second.1);

        // Baris plugin di bawah kecepatan (label+nilai; warna dari handshake plugin).
        let prows: Vec<PluginRow> = st.plugins.snapshot();
        for (i, row) in prows.iter().enumerate() {
            gdi::text(dc, font.0, row.color, pad_x, y1 + row_h * (2 + i as i32), &row.text);
        }

        if st.cfg.widget.sparkline {
            let hist = st.shared.history();
            let area_w = gdi::px(56.0, s);
            let area_h = gdi::px(26.0, s);
            let x0 = w - pad_x - area_w;
            let y0 = (h - area_h) / 2;
            let max = hist.iter().map(|(d, u)| (*d).max(*u)).max().unwrap_or(0);
            if area_w >= 8 && hist.len() >= 2 && max > 0 {
                let n = hist.len() as i32;
                let thickness = gdi::px(1.0, s).max(1);
                let series = |idx: usize| -> Vec<POINT> {
                    hist.iter()
                        .enumerate()
                        .map(|(i, v)| {
                            let val = if idx == 0 { v.0 } else { v.1 };
                            let x = x0 + i as i32 * (area_w - 1) / (n - 1);
                            let y = y0 + area_h - 1 - (val * (area_h - 1) as u64 / max) as i32;
                            POINT { x, y }
                        })
                        .collect()
                };
                gdi::polyline(dc, &series(0), down_col, thickness);
                gdi::polyline(dc, &series(1), up_col, thickness);
            }
        }
    }

    mem.flush(hdc);
    EndPaint(hwnd, &ps);
}

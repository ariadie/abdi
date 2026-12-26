//! Util GDI/Win32 kecil untuk jendela widget & grafik (tanpa crate GUI).
//!
//! Semua fungsi di sini hanya boleh dipanggil dari thread pemilik jendela
//! (thread utama yang menjalankan message loop).

use windows_sys::Win32::Foundation::{COLORREF, HINSTANCE, HWND, POINT, RECT, SIZE};
use windows_sys::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreatePen, CreateSolidBrush,
    DeleteDC, DeleteObject, FillRect, FrameRect, GetTextExtentPoint32W, LineTo, MoveToEx, Polyline,
    SelectObject, SetBkMode, SetTextColor, TextOutW, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS,
    DEFAULT_CHARSET, HBRUSH, HBITMAP, HDC, HFONT, HGDIOBJ, OUT_DEFAULT_PRECIS, PS_SOLID,
    SRCCOPY, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;

pub type Rgb = (u8, u8, u8);

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn hinstance() -> HINSTANCE {
    unsafe { GetModuleHandleW(std::ptr::null()) }
}

/// `#RRGGBB` → RGB; nilai tidak valid → `fallback`.
pub fn parse_hex(s: &str, fallback: Rgb) -> Rgb {
    let t = s.trim().trim_start_matches('#');
    if t.len() != 6 {
        return fallback;
    }
    let p = |i: usize| u8::from_str_radix(&t[i..i + 2], 16).ok();
    match (p(0), p(2), p(4)) {
        (Some(r), Some(g), Some(b)) => (r, g, b),
        _ => fallback,
    }
}

pub fn colorref(c: Rgb) -> COLORREF {
    c.0 as u32 | (c.1 as u32) << 8 | (c.2 as u32) << 16
}

/// DPI jendela (96 = 100%). 0 → 96.
pub fn dpi_of(hwnd: HWND) -> u32 {
    let d = unsafe { GetDpiForWindow(hwnd) };
    if d == 0 {
        96
    } else {
        d
    }
}

pub fn scale_of(hwnd: HWND) -> f32 {
    dpi_of(hwnd) as f32 / 96.0
}

/// `x` piksel logis (100%) → piksel fisik sesuai DPI.
pub fn px(v: f32, scale: f32) -> i32 {
    (v * scale).round() as i32
}

/// Font "Segoe UI" setinggi `height_px` piksel.
pub struct UiFont(pub HFONT);

impl UiFont {
    pub fn new(height_px: i32, weight: u32) -> Self {
        let face = wide("Segoe UI");
        let h = unsafe {
            CreateFontW(
                -height_px.abs().max(1),
                0,
                0,
                0,
                weight as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                OUT_DEFAULT_PRECIS as u32,
                CLIP_DEFAULT_PRECIS as u32,
                CLEARTYPE_QUALITY as u32,
                0,
                face.as_ptr(),
            )
        };
        UiFont(h)
    }

}

impl Drop for UiFont {
    fn drop(&mut self) {
        unsafe {
            DeleteObject(self.0);
        }
    }
}

/// DC memori + bitmap seukuran klien (double-buffer, anti kedip).
pub struct MemDc {
    pub dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    pub w: i32,
    pub h: i32,
}

impl MemDc {
    pub fn new(target: HDC, w: i32, h: i32) -> Self {
        let (w, h) = (w.max(1), h.max(1));
        unsafe {
            let dc = CreateCompatibleDC(target);
            let bmp = CreateCompatibleBitmap(target, w, h);
            let old = SelectObject(dc, bmp);
            Self { dc, bmp, old, w, h }
        }
    }

    pub fn flush(&self, target: HDC) {
        unsafe {
            BitBlt(target, 0, 0, self.w, self.h, self.dc, 0, 0, SRCCOPY);
        }
    }
}

impl Drop for MemDc {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}

pub unsafe fn fill_rect(dc: HDC, x: i32, y: i32, w: i32, h: i32, color: Rgb) {
    if w <= 0 || h <= 0 {
        return;
    }
    let brush = CreateSolidBrush(colorref(color));
    let r = RECT { left: x, top: y, right: x + w, bottom: y + h };
    FillRect(dc, &r, brush);
    DeleteObject(brush);
}

pub unsafe fn frame_rect(dc: HDC, x: i32, y: i32, w: i32, h: i32, color: Rgb) {
    if w <= 0 || h <= 0 {
        return;
    }
    let brush: HBRUSH = CreateSolidBrush(colorref(color));
    let r = RECT { left: x, top: y, right: x + w, bottom: y + h };
    FrameRect(dc, &r, brush);
    DeleteObject(brush);
}

pub unsafe fn line(dc: HDC, x1: i32, y1: i32, x2: i32, y2: i32, color: Rgb, width: i32) {
    let pen = CreatePen(PS_SOLID, width.max(1), colorref(color));
    let old = SelectObject(dc, pen);
    MoveToEx(dc, x1, y1, std::ptr::null_mut());
    LineTo(dc, x2, y2);
    SelectObject(dc, old);
    DeleteObject(pen);
}

pub unsafe fn polyline(dc: HDC, pts: &[POINT], color: Rgb, width: i32) {
    if pts.len() < 2 {
        return;
    }
    let pen = CreatePen(PS_SOLID, width.max(1), colorref(color));
    let old = SelectObject(dc, pen);
    Polyline(dc, pts.as_ptr(), pts.len() as i32);
    SelectObject(dc, old);
    DeleteObject(pen);
}

/// Lebar teks (piksel) dengan font tertentu.
pub unsafe fn text_width(dc: HDC, font: HFONT, s: &str) -> i32 {
    let old = SelectObject(dc, font);
    let w = wide(s);
    let mut sz = SIZE { cx: 0, cy: 0 };
    GetTextExtentPoint32W(dc, w.as_ptr(), w.len() as i32 - 1, &mut sz);
    SelectObject(dc, old);
    sz.cx
}

/// Teks satu baris (latar transparan), pojok kiri-atas di `(x, y)`.
pub unsafe fn text(dc: HDC, font: HFONT, color: Rgb, x: i32, y: i32, s: &str) -> i32 {
    let old = SelectObject(dc, font);
    SetBkMode(dc, TRANSPARENT as i32);
    SetTextColor(dc, colorref(color));
    let w = wide(s);
    let n = w.len() as i32 - 1;
    TextOutW(dc, x, y, w.as_ptr(), n);
    let mut sz = SIZE { cx: 0, cy: 0 };
    GetTextExtentPoint32W(dc, w.as_ptr(), n, &mut sz);
    SelectObject(dc, old);
    sz.cx
}

/// Teks rata kanan berakhir di `x_right`.
pub unsafe fn text_right(dc: HDC, font: HFONT, color: Rgb, x_right: i32, y: i32, s: &str) -> i32 {
    let tw = text_width(dc, font, s);
    text(dc, font, color, x_right - tw, y, s);
    tw
}

/// Teks rata tengah pada kotak `[x, x+w)`.
pub unsafe fn text_center(dc: HDC, font: HFONT, color: Rgb, x: i32, y: i32, w: i32, s: &str) {
    let tw = text_width(dc, font, s);
    text(dc, font, color, x + (w - tw) / 2, y, s);
}

/// Lingkaran/ titik kecil (kotak terisi).
pub unsafe fn dot(dc: HDC, x: i32, y: i32, size: i32, color: Rgb) {
    fill_rect(dc, x - size / 2, y - size / 2, size, size, color);
}

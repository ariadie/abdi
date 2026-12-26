//! Jendela grafik trend kecepatan jaringan (Win32 GDI, tanpa crate GUI).
//!
//! * Chip rentang: 1 jam / 6 jam / 24 jam / 7 hari / 30 hari / Kustom…
//! * Data dibaca dari CSV harian (`netstore::load_range`) lalu diagregasi di
//!   `abdi_core::netmon`; gap diputus, bukan digambar nol.
//! * Jendela disembunyikan (bukan dihancurkan) saat ditutup agar bisa dibuka lagi.

use crate::gdi::{self, MemDc, Rgb, UiFont};
use crate::netstore::{self, NetmonConfig};
use crate::paths;
use crate::sys;
use abdi_core::netmon::{self, fmt_bytes, fmt_speed_unit, Bucket, Gap, Point, Preset};
use chrono::{Local, NaiveDate, TimeZone};
use std::sync::atomic::{AtomicIsize, Ordering};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, GetStockObject, InvalidateRect, UpdateWindow, DEFAULT_GUI_FONT, FW_BOLD,
    FW_NORMAL, HDC, PAINTSTRUCT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetSystemMetrics,
    GetWindowLongPtrW, GetWindowRect, GetWindowTextW, IsWindow, LoadCursorW, RegisterClassExW,
    SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, SetWindowTextW, SetTimer, ShowWindow,
    BS_DEFPUSHBUTTON, BS_PUSHBUTTON, CREATESTRUCTW, CS_HREDRAW, CS_VREDRAW, ES_AUTOHSCROLL,
    GWLP_USERDATA, IDC_ARROW, SM_CXSCREEN, SM_CYSCREEN, SWP_NOZORDER, SW_HIDE, SW_SHOWNORMAL,
    WM_CLOSE, WM_COMMAND, WM_CREATE, WM_ERASEBKGND, WM_LBUTTONDOWN, WM_NCCREATE, WM_NCDESTROY,
    WM_PAINT, WM_SETFONT, WM_SIZE, WM_TIMER, WNDCLASSEXW, WS_BORDER, WS_CAPTION, WS_CHILD,
    WS_CLIPCHILDREN, WS_OVERLAPPEDWINDOW, WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};

const CLASS_NAME: &str = "AbdiNetChart";
const DLG_CLASS: &str = "AbdiNetCustom";
const TIMER_ID: usize = 1;
const TIMER_INTERVAL_MS: u32 = 30_000;

const BASE_W: f32 = 920.0;
const BASE_H: f32 = 560.0;

const CHIP_LABELS: [&str; 5] = ["1 jam", "6 jam", "24 jam", "7 hari", "30 hari"];
const CUSTOM_LABEL: &str = "Kustom…";
const CHIP_W: [f32; 6] = [58.0, 58.0, 64.0, 62.0, 68.0, 80.0];

const BG_CHART: Rgb = (0xF8, 0xFA, 0xFC);
const CARD: Rgb = (255, 255, 255);
const GRID: Rgb = (0xE2, 0xE8, 0xF0);
const AXIS: Rgb = (0x94, 0xA3, 0xB8);
const TEXT: Rgb = (0x1E, 0x29, 0x3B);
const MUTED: Rgb = (0x47, 0x55, 0x69);
const CHIP_BG: Rgb = (0xE2, 0xE8, 0xF0);
const CHIP_ACTIVE: Rgb = (0x25, 0x63, 0xEB);
const GAP_SHADE: Rgb = (0xF1, 0xF5, 0xF9);

static CLASS_REG: AtomicIsize = AtomicIsize::new(0);
static DLG_REG: AtomicIsize = AtomicIsize::new(0);
static CHART_HWND: AtomicIsize = AtomicIsize::new(0);

// ---------------------------------------------------------------------------
// Data
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sel {
    Preset(Preset),
    Custom(NaiveDate, NaiveDate),
}

struct ChartData {
    points: Vec<Point>,
    bucket: Bucket,
    from_ts: i64,
    to_ts: i64,
    gaps: Vec<Gap>,
    total_down: u64,
    total_up: u64,
    covered_ms: u64,
    peak_down: u32,
    peak_up: u32,
}

fn bounds(sel: &Sel, now_ts: i64) -> (i64, i64) {
    match sel {
        Sel::Preset(p) => netmon::preset_bounds(*p, now_ts),
        Sel::Custom(a, b) => netmon::date_bounds(*a, *b).unwrap_or((now_ts, now_ts)),
    }
}

fn load_data(sel: &Sel, now_ts: i64) -> ChartData {
    let (from_ts, to_ts) = bounds(sel, now_ts);
    let bucket = netmon::pick_bucket((to_ts - from_ts).max(60));
    let dir = paths::netmon_dir();
    let samples = netstore::load_range(&dir, from_ts, to_ts);
    let points = netmon::aggregate(&samples, from_ts, to_ts, bucket);
    let gaps = netmon::gaps(&points, bucket);
    let mut total_down = 0u64;
    let mut total_up = 0u64;
    let mut covered_ms = 0u64;
    let mut peak_down = 0u32;
    let mut peak_up = 0u32;
    for p in &points {
        total_down = total_down.saturating_add(p.down_bytes);
        total_up = total_up.saturating_add(p.up_bytes);
        covered_ms = covered_ms.saturating_add(p.covered_ms);
        peak_down = peak_down.max(p.down_peak_bps);
        peak_up = peak_up.max(p.up_peak_bps);
    }
    ChartData { points, bucket, from_ts, to_ts, gaps, total_down, total_up, covered_ms, peak_down, peak_up }
}

struct ChartState {
    cfg: NetmonConfig,
    sel: Sel,
    data: ChartData,
    custom_dlg: HWND,
}

impl ChartState {
    fn reload(&mut self) {
        let now = Local::now().timestamp();
        self.data = load_data(&self.sel, now);
    }
}

unsafe fn pstate<'a, T>(hwnd: HWND) -> Option<&'a mut T> {
    let p = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut T;
    p.as_mut()
}

// ---------------------------------------------------------------------------
// Jendela
// ---------------------------------------------------------------------------

fn ensure_class() {
    if CLASS_REG.swap(1, Ordering::AcqRel) == 1 {
        return;
    }
    let class = gdi::wide(CLASS_NAME);
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: CS_HREDRAW | CS_VREDRAW,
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

/// Buka (atau fokuskan) jendela grafik. Aman dipanggil berulang dari menu tray.
pub fn open(cfg: &NetmonConfig) {
    let existing = CHART_HWND.load(Ordering::Acquire) as HWND;
    if !existing.is_null() && unsafe { IsWindow(existing) } != 0 {
        if let Some(st) = unsafe { pstate::<ChartState>(existing) } {
            st.reload();
        }
        unsafe {
            ShowWindow(existing, SW_SHOWNORMAL);
            SetForegroundWindow(existing);
            InvalidateRect(existing, std::ptr::null(), 0);
        }
        return;
    }
    if let Err(e) = create_and_show(cfg) {
        tracing::error!("grafik: {e}");
        sys::message_box("Abdi - grafik", &format!("Tidak bisa membuka jendela grafik:\n{e}"));
    }
}

fn create_and_show(cfg: &NetmonConfig) -> anyhow::Result<()> {
    ensure_class();
    let class = gdi::wide(CLASS_NAME);
    let title = gdi::wide("Abdi — Grafik kecepatan jaringan");
    let sel = Sel::Preset(Preset::H24);
    let data = load_data(&sel, Local::now().timestamp());
    let boxed = Box::new(ChartState { cfg: cfg.clone(), sel, data, custom_dlg: std::ptr::null_mut() });
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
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
        anyhow::bail!("CreateWindowExW grafik gagal");
    }
    let s = gdi::scale_of(hwnd);
    unsafe {
        let w = gdi::px(BASE_W, s);
        let h = gdi::px(BASE_H, s);
        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        let x = ((sw - w) / 2).max(0);
        let y = ((sh - h) / 2).max(0);
        SetWindowPos(hwnd, std::ptr::null_mut(), x, y, w, h, SWP_NOZORDER);
        ShowWindow(hwnd, SW_SHOWNORMAL);
        UpdateWindow(hwnd);
        SetForegroundWindow(hwnd);
    }
    Ok(())
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_NCCREATE => {
            let cs = &*(lparam as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_CREATE => {
            CHART_HWND.store(hwnd as isize, Ordering::Release);
            SetTimer(hwnd, TIMER_ID, TIMER_INTERVAL_MS, None);
            0
        }
        WM_TIMER => {
            if let Some(st) = pstate::<ChartState>(hwnd) {
                st.reload();
            }
            InvalidateRect(hwnd, std::ptr::null(), 0);
            0
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            paint(hwnd);
            0
        }
        WM_SIZE => {
            InvalidateRect(hwnd, std::ptr::null(), 0);
            0
        }
        WM_LBUTTONDOWN => {
            on_click(hwnd, lparam);
            0
        }
        WM_CLOSE => {
            ShowWindow(hwnd, SW_HIDE);
            0
        }
        WM_NCDESTROY => {
            if CHART_HWND.load(Ordering::Acquire) == hwnd as isize {
                CHART_HWND.store(0, Ordering::Release);
            }
            let p = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut ChartState;
            if !p.is_null() {
                drop(Box::from_raw(p));
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

// ---------------------------------------------------------------------------
// Tata letak & gambar
// ---------------------------------------------------------------------------

struct Layout {
    chips: Vec<(i32, i32, i32, i32)>,
    plot: (i32, i32, i32, i32), // kiri, atas, kanan, bawah
}

fn layout(w: i32, h: i32, s: f32) -> Layout {
    let mut chips = Vec::with_capacity(6);
    let mut x = gdi::px(12.0, s);
    let y = gdi::px(10.0, s);
    let ch = gdi::px(26.0, s);
    for lw in CHIP_W {
        let cw = gdi::px(lw, s);
        chips.push((x, y, cw, ch));
        x += cw + gdi::px(6.0, s);
    }
    let left = gdi::px(96.0, s);
    let right = (w - gdi::px(18.0, s)).max(left + gdi::px(40.0, s));
    let top = gdi::px(52.0, s);
    let bottom = (h - gdi::px(104.0, s)).max(top + gdi::px(40.0, s));
    Layout { chips, plot: (left, top, right, bottom) }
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
    let lay = layout(w, h, s);

    gdi::fill_rect(dc, 0, 0, w, h, BG_CHART);

    let font_chip = UiFont::new(gdi::px(12.0, s), FW_NORMAL);
    let font_small = UiFont::new(gdi::px(11.0, s), FW_NORMAL);
    let font_text = UiFont::new(gdi::px(12.0, s), FW_NORMAL);
    let font_bold = UiFont::new(gdi::px(12.0, s), FW_BOLD);

    let Some(st) = pstate::<ChartState>(hwnd) else {
        mem.flush(hdc);
        EndPaint(hwnd, &ps);
        return;
    };
    let down_col = gdi::parse_hex(&st.cfg.widget.download_color, (0x3B, 0x82, 0xF6));
    let up_col = gdi::parse_hex(&st.cfg.widget.upload_color, (0x10, 0xB9, 0x81));

    // ---- chip rentang ----
    let active_idx = match st.sel {
        Sel::Preset(p) => Preset::ALL.iter().position(|x| *x == p),
        Sel::Custom(..) => Some(5),
    };
    for (i, &(cx, cy, cw, ch)) in lay.chips.iter().enumerate() {
        let active = active_idx == Some(i);
        let label = if i < 5 { CHIP_LABELS[i] } else { CUSTOM_LABEL };
        let ty = cy + (ch - gdi::px(15.0, s)) / 2;
        if active {
            gdi::fill_rect(dc, cx, cy, cw, ch, CHIP_ACTIVE);
            gdi::text_center(dc, font_chip.0, (255, 255, 255), cx, ty, cw, label);
        } else {
            gdi::fill_rect(dc, cx, cy, cw, ch, CHIP_BG);
            gdi::text_center(dc, font_chip.0, TEXT, cx, ty, cw, label);
        }
    }

    // ---- area plot ----
    let (pl, pt, pr, pb) = lay.plot;
    let (pw, ph) = (pr - pl, pb - pt);
    gdi::fill_rect(dc, pl, pt, pw, ph, CARD);
    gdi::frame_rect(dc, pl, pt, pw, ph, GRID);

    let data = &st.data;
    if data.points.is_empty() {
        let msg = "Tidak ada data untuk rentang ini.";
        let tw = gdi::text_width(dc, font_text.0, msg);
        gdi::text(dc, font_text.0, MUTED, pl + (pw - tw) / 2, pt + ph / 2 - gdi::px(8.0, s), msg);
    } else {
        let max_avg = data.points.iter().map(|p| p.down_avg_bps.max(p.up_avg_bps)).max().unwrap_or(0);
        let ymax = netmon::nice_axis_max(max_avg) as f64;
        let span = (data.to_ts - data.from_ts).max(1) as f64;
        let x_of = |ts: i64| -> i32 {
            pl + (((ts - data.from_ts) as f64 / span) * pw as f64).round() as i32
        };
        let y_of = |v: u64| -> i32 {
            pb - ((v as f64 / ymax) * ph as f64).round() as i32
        };

        // area gap
        for g in &data.gaps {
            let gx1 = x_of(g.start_ts);
            let gx2 = x_of(g.end_ts);
            gdi::fill_rect(dc, gx1, pt + 1, (gx2 - gx1).max(1), ph - 1, GAP_SHADE);
        }

        // garis bantu + label sumbu Y (5 garis)
        for i in 0..=4 {
            let frac = i as f64 / 4.0;
            let y = pb - (ph as f64 * frac).round() as i32;
            gdi::line(dc, pl, y, pr, y, if i == 0 { AXIS } else { GRID }, 1);
            let val = (ymax * frac) as u64;
            let label = fmt_speed_unit(val, st.cfg.unit);
            gdi::text_right(dc, font_small.0, MUTED, pl - gdi::px(8.0, s), y - gdi::px(7.0, s), &label);
        }

        // label sumbu X (6 titik)
        let xfmt = if data.to_ts - data.from_ts <= 2 * 86_400 { "%H:%M" } else { "%d/%m" };
        for i in 0..=5 {
            let frac = i as f64 / 5.0;
            let ts = data.from_ts + ((data.to_ts - data.from_ts) as f64 * frac) as i64;
            let label = match Local.timestamp_opt(ts, 0).earliest() {
                Some(dt) => dt.format(xfmt).to_string(),
                None => continue,
            };
            let tw = gdi::text_width(dc, font_small.0, &label);
            let lx = pl + (pw as f64 * frac).round() as i32;
            let tx = (lx - tw / 2).clamp(pl, (pr - tw).max(pl));
            gdi::text(dc, font_small.0, MUTED, tx, pb + gdi::px(5.0, s), &label);
        }

        // deret
        let thickness = gdi::px(2.0, s).max(1);
        draw_series(dc, &data.points, data.bucket, &x_of, &y_of, |p| p.down_avg_bps, down_col, thickness);
        draw_series(dc, &data.points, data.bucket, &x_of, &y_of, |p| p.up_avg_bps, up_col, thickness);
    }

    // ---- kaki: legenda, ringkasan, catatan gap ----
    let foot_x = pl;
    let mut y = pb + gdi::px(26.0, s);
    let sw = gdi::px(10.0, s);
    gdi::fill_rect(dc, foot_x, y + gdi::px(3.0, s), sw, sw, down_col);
    let tw_down = gdi::text(dc, font_small.0, TEXT, foot_x + sw + gdi::px(5.0, s), y, "Unduh");
    let lx2 = foot_x + sw + gdi::px(5.0, s) + tw_down + gdi::px(18.0, s);
    gdi::fill_rect(dc, lx2, y + gdi::px(3.0, s), sw, sw, up_col);
    gdi::text(dc, font_small.0, TEXT, lx2 + sw + gdi::px(5.0, s), y, "Unggah");

    let info = match st.sel {
        Sel::Custom(a, b) => format!("Kustom: {} s/d {}", a.format("%Y-%m-%d"), b.format("%Y-%m-%d")),
        Sel::Preset(_) => format!("Rata-rata per {}", data.bucket.label()),
    };
    gdi::text_right(dc, font_small.0, MUTED, pr, y, &info);
    y += gdi::px(19.0, s);

    if !data.points.is_empty() {
        let avg_down = if data.covered_ms > 0 { data.total_down * 1000 / data.covered_ms } else { 0 };
        let avg_up = if data.covered_ms > 0 { data.total_up * 1000 / data.covered_ms } else { 0 };
        let line_down = format!(
            "Unduh: {} · rata² {} · puncak {}",
            fmt_bytes(data.total_down),
            fmt_speed_unit(avg_down, st.cfg.unit),
            fmt_speed_unit(data.peak_down as u64, st.cfg.unit)
        );
        let line_up = format!(
            "Unggah: {} · rata² {} · puncak {}",
            fmt_bytes(data.total_up),
            fmt_speed_unit(avg_up, st.cfg.unit),
            fmt_speed_unit(data.peak_up as u64, st.cfg.unit)
        );
        gdi::text(dc, font_bold.0, TEXT, foot_x, y, &line_down);
        y += gdi::px(18.0, s);
        gdi::text(dc, font_small.0, TEXT, foot_x, y, &line_up);
        y += gdi::px(18.0, s);
        if let Some(g) = data.gaps.first() {
            let note = if data.gaps.len() == 1 {
                format!("Data kosong: {}–{}", span_label(g.start_ts, data.bucket), span_label(g.end_ts, data.bucket))
            } else {
                format!(
                    "Data kosong: {}–{} (+{} lainnya)",
                    span_label(g.start_ts, data.bucket),
                    span_label(g.end_ts, data.bucket),
                    data.gaps.len() - 1
                )
            };
            gdi::text(dc, font_small.0, MUTED, foot_x, y, &note);
        }
    }

    mem.flush(hdc);
    EndPaint(hwnd, &ps);
}

fn span_label(ts: i64, bucket: Bucket) -> String {
    let fmt = if bucket == Bucket::Day1 { "%d/%m" } else { "%H:%M" };
    Local
        .timestamp_opt(ts, 0)
        .earliest()
        .map(|dt| dt.format(fmt).to_string())
        .unwrap_or_default()
}

#[allow(clippy::too_many_arguments)]
fn draw_series(
    dc: HDC,
    points: &[Point],
    bucket: Bucket,
    x_of: &dyn Fn(i64) -> i32,
    y_of: &dyn Fn(u64) -> i32,
    value: impl Fn(&Point) -> u64,
    color: Rgb,
    thickness: i32,
) {
    let step = bucket.secs();
    let mut seg: Vec<POINT> = Vec::new();
    let mut prev_ts: Option<i64> = None;
    for p in points {
        if let Some(prev) = prev_ts {
            if p.start_ts - prev > step {
                flush_seg(dc, &mut seg, color, thickness);
            }
        }
        seg.push(POINT { x: x_of(p.start_ts), y: y_of(value(p)) });
        prev_ts = Some(p.start_ts);
    }
    flush_seg(dc, &mut seg, color, thickness);
}

fn flush_seg(dc: HDC, seg: &mut Vec<POINT>, color: Rgb, thickness: i32) {
    unsafe {
        if seg.len() >= 2 {
            gdi::polyline(dc, seg, color, thickness);
        } else if seg.len() == 1 {
            let p = seg[0];
            gdi::dot(dc, p.x, p.y, thickness.max(3), color);
        }
    }
    seg.clear();
}

// ---------------------------------------------------------------------------
// Interaksi
// ---------------------------------------------------------------------------

unsafe fn on_click(hwnd: HWND, lparam: LPARAM) {
    let x = (lparam & 0xFFFF) as u16 as i16 as i32;
    let y = ((lparam >> 16) & 0xFFFF) as u16 as i16 as i32;
    let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    GetClientRect(hwnd, &mut rc);
    let s = gdi::scale_of(hwnd);
    let lay = layout(rc.right.max(1), rc.bottom.max(1), s);
    let Some(st) = pstate::<ChartState>(hwnd) else { return };
    for (i, &(cx, cy, cw, ch)) in lay.chips.iter().enumerate() {
        if x >= cx && x < cx + cw && y >= cy && y < cy + ch {
            if i < 5 {
                st.sel = Sel::Preset(Preset::ALL[i]);
                st.reload();
                InvalidateRect(hwnd, std::ptr::null(), 0);
            } else {
                open_custom_dialog(hwnd);
            }
            return;
        }
    }
}

// ---------------------------------------------------------------------------
// Dialog rentang kustom
// ---------------------------------------------------------------------------

struct DlgState {
    owner: HWND,
    edit_from: HWND,
    edit_to: HWND,
    btn_ok: HWND,
    btn_cancel: HWND,
}

fn ensure_dlg_class() {
    if DLG_REG.swap(1, Ordering::AcqRel) == 1 {
        return;
    }
    let class = gdi::wide(DLG_CLASS);
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: 0,
        lpfnWndProc: Some(dlg_proc),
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

fn open_custom_dialog(chart: HWND) {
    unsafe {
        if let Some(st) = pstate::<ChartState>(chart) {
            if !st.custom_dlg.is_null() && IsWindow(st.custom_dlg) != 0 {
                SetForegroundWindow(st.custom_dlg);
                return;
            }
        }
    }
    ensure_dlg_class();
    let class = gdi::wide(DLG_CLASS);
    let title = gdi::wide("Abdi — Rentang kustom");
    let (tx, ty, tw, th) = unsafe {
        let mut cr = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        GetWindowRect(chart, &mut cr);
        let s = gdi::scale_of(chart);
        let w = gdi::px(392.0, s);
        let h = gdi::px(206.0, s);
        (cr.left + ((cr.right - cr.left) - w) / 2, cr.top + ((cr.bottom - cr.top) - h) / 2, w, h)
    };
    let boxed = Box::new(DlgState {
        owner: chart,
        edit_from: std::ptr::null_mut(),
        edit_to: std::ptr::null_mut(),
        btn_ok: std::ptr::null_mut(),
        btn_cancel: std::ptr::null_mut(),
    });
    let dlg = unsafe {
        CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_CAPTION | WS_SYSMENU,
            tx,
            ty,
            tw,
            th,
            chart,
            std::ptr::null_mut(),
            gdi::hinstance(),
            Box::into_raw(boxed) as *const std::ffi::c_void,
        )
    };
    if dlg.is_null() {
        return;
    }
    unsafe {
        if let Some(st) = pstate::<ChartState>(chart) {
            st.custom_dlg = dlg;
        }
        ShowWindow(dlg, SW_SHOWNORMAL);
        UpdateWindow(dlg);
        SetForegroundWindow(dlg);
    }
}

unsafe fn read_text(hwnd: HWND) -> String {
    let mut buf = [0u16; 64];
    let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
    if n <= 0 {
        String::new()
    } else {
        String::from_utf16_lossy(&buf[..n as usize])
    }
}

unsafe extern "system" fn dlg_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_NCCREATE => {
            let cs = &*(lparam as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_CREATE => {
            let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            GetClientRect(hwnd, &mut rc);
            let s = gdi::scale_of(hwnd);
            let cw = rc.right;
            let ch = rc.bottom;
            let font = GetStockObject(DEFAULT_GUI_FONT);
            let child = |class: &str, text: &str, style: u32, x: i32, y: i32, w: i32, h: i32| -> HWND {
                let cls = gdi::wide(class);
                let t = gdi::wide(text);
                let hw = CreateWindowExW(
                    0,
                    cls.as_ptr(),
                    t.as_ptr(),
                    style,
                    x,
                    y,
                    w,
                    h,
                    hwnd,
                    std::ptr::null_mut(),
                    gdi::hinstance(),
                    std::ptr::null(),
                );
                if !hw.is_null() {
                    windows_sys::Win32::UI::WindowsAndMessaging::SendMessageW(hw, WM_SETFONT, font as WPARAM, 1);
                }
                hw
            };
            let pad = gdi::px(14.0, s);
            let ew = cw - pad * 2;
            let eh = gdi::px(24.0, s);
            let lbl1 = child("STATIC", "Dari tanggal (YYYY-MM-DD):", WS_CHILD | WS_VISIBLE, pad, gdi::px(12.0, s), ew, gdi::px(18.0, s));
            let e1 = child(
                "EDIT",
                "",
                WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP | ES_AUTOHSCROLL as u32,
                pad,
                gdi::px(32.0, s),
                ew,
                eh,
            );
            let lbl2 = child("STATIC", "Sampai tanggal (YYYY-MM-DD):", WS_CHILD | WS_VISIBLE, pad, gdi::px(66.0, s), ew, gdi::px(18.0, s));
            let e2 = child(
                "EDIT",
                "",
                WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP | ES_AUTOHSCROLL as u32,
                pad,
                gdi::px(86.0, s),
                ew,
                eh,
            );
            let bw = gdi::px(92.0, s);
            let bh = gdi::px(28.0, s);
            let by = ch - bh - gdi::px(14.0, s);
            let ok = child(
                "BUTTON",
                "Terapkan",
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_DEFPUSHBUTTON as u32,
                cw - pad - bw,
                by,
                bw,
                bh,
            );
            let cancel = child(
                "BUTTON",
                "Batal",
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON as u32,
                cw - pad - bw - gdi::px(8.0, s) - bw,
                by,
                bw,
                bh,
            );
            let _ = (lbl1, lbl2);

            // Isi awal dari pilihan grafik (atau 6 hari terakhir).
            let owner = pstate::<DlgState>(hwnd).map(|ds| ds.owner);
            let (def_from, def_to) = {
                let today = Local::now().date_naive();
                let s_owner = owner.and_then(|o| pstate::<ChartState>(o));
                let retention = s_owner.as_ref().map(|st| st.cfg.retention_days.max(1) as i64).unwrap_or(90);
                let min_date = today - chrono::Duration::days(retention - 1);
                match s_owner.map(|st| st.sel) {
                    Some(Sel::Custom(a, b)) => (a, b),
                    _ => ((today - chrono::Duration::days(6)).max(min_date), today),
                }
            };
            if let Some(ds) = pstate::<DlgState>(hwnd) {
                ds.edit_from = e1;
                ds.edit_to = e2;
                ds.btn_ok = ok;
                ds.btn_cancel = cancel;
            }
            let f = gdi::wide(&def_from.format("%Y-%m-%d").to_string());
            let t = gdi::wide(&def_to.format("%Y-%m-%d").to_string());
            SetWindowTextW(e1, f.as_ptr());
            SetWindowTextW(e2, t.as_ptr());
            0
        }
        WM_ERASEBKGND => {
            let dc = wparam as HDC;
            let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            GetClientRect(hwnd, &mut rc);
            gdi::fill_rect(dc, 0, 0, rc.right, rc.bottom, BG_CHART);
            1
        }
        WM_COMMAND => {
            let ctrl = lparam as HWND;
            if let Some(ds) = pstate::<DlgState>(hwnd) {
                if ctrl == ds.btn_ok {
                    apply_custom(hwnd);
                    return 0;
                }
                if ctrl == ds.btn_cancel {
                    DestroyWindow(hwnd);
                    return 0;
                }
            }
            0
        }
        WM_NCDESTROY => {
            let p = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DlgState;
            if !p.is_null() {
                let ds = Box::from_raw(p);
                if let Some(st) = pstate::<ChartState>(ds.owner) {
                    if st.custom_dlg == hwnd {
                        st.custom_dlg = std::ptr::null_mut();
                    }
                }
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn apply_custom(dlg: HWND) {
    let Some(ds) = pstate::<DlgState>(dlg) else { return };
    let owner = ds.owner;
    let from_s = read_text(ds.edit_from);
    let to_s = read_text(ds.edit_to);
    let Some(st) = pstate::<ChartState>(owner) else { return };

    let retention = st.cfg.retention_days.max(1) as i64;
    let today = Local::now().date_naive();
    let min_date = today - chrono::Duration::days(retention - 1);
    let parse = |s: &str| NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok();
    let (Some(from), Some(to)) = (parse(&from_s), parse(&to_s)) else {
        sys::message_box("Rentang kustom", "Format tanggal harus YYYY-MM-DD, mis. 2026-12-20.");
        return;
    };
    if to < from {
        sys::message_box("Rentang kustom", "Tanggal akhir harus sama atau setelah tanggal awal.");
        return;
    }
    if to > today {
        sys::message_box("Rentang kustom", "Tanggal akhir tidak boleh melewati hari ini.");
        return;
    }
    if from < min_date {
        sys::message_box(
            "Rentang kustom",
            &format!(
                "Tanggal awal paling lama {} hari lalu (batas retensi riwayat).",
                retention
            ),
        );
        return;
    }
    st.sel = Sel::Custom(from, to);
    st.reload();
    InvalidateRect(owner, std::ptr::null(), 0);
    DestroyWindow(dlg);
}

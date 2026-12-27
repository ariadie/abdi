//! Jendela picker: cari aksi dengan mengetik, Enter menjalankan.
//!
//! * Jendela dibuat di thread main-loop (sama seperti widget/grafik) sehingga
//!   pesannya dipompa `sys::pump_messages` yang sudah ada — tidak ada loop baru.
//! * Daftar aksi datang sebagai snapshot (`set_entries`) setiap kali config
//!   diterapkan; hanya aksi yang berhasil didaftarkan yang tampil.
//! * Selama picker terbuka, text expander ditunda supaya ketikan di filter tidak
//!   memicu ekspansi; dipulihkan saat jendela ditutup (`WM_NCDESTROY`).
//! * Menutup: Enter (setelah menjalankan), Esc, toggle hotkey lagi, atau fokus
//!   pindah ke jendela lain (klik luar / Alt-Tab).

use crate::{actions, expander, gdi};
use abdi_core::picker::{filter, PickerEntry};
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Mutex;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, InvalidateRect, UpdateWindow, HDC, PAINTSTRUCT,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetFocus, SetFocus, VK_DOWN, VK_ESCAPE, VK_RETURN, VK_UP,
};
use windows_sys::Win32::UI::Controls::{DRAWITEMSTRUCT, ODS_SELECTED, ODT_LISTBOX};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, CreateWindowExW, DefWindowProcW, DestroyWindow, GetAncestor, GetClientRect,
    GetParent, GetSystemMetrics, GetWindowLongPtrW, GetWindowTextW, LoadCursorW,
    PostMessageW, RegisterClassExW, SendMessageW, SetForegroundWindow,
    SetWindowLongPtrW, SetWindowPos, ShowWindow,
    EN_CHANGE, ES_AUTOHSCROLL, GA_ROOT, GWLP_USERDATA, GWLP_WNDPROC, IDC_ARROW,
    LB_ADDSTRING, LB_ERR, LB_GETCURSEL, LB_RESETCONTENT, LB_SETCURSEL, LB_SETITEMDATA,
    LB_SETITEMHEIGHT, LBN_DBLCLK, LBN_SELCHANGE, LBS_NOINTEGRALHEIGHT, LBS_OWNERDRAWFIXED,
    SM_CXSCREEN, SM_CYSCREEN, SW_HIDE, SW_SHOWNORMAL, SWP_NOMOVE,
    SWP_NOZORDER, WM_CLOSE, WM_COMMAND, WM_CREATE, WM_DRAWITEM, WM_ERASEBKGND,
    WM_KEYDOWN, WM_KILLFOCUS, WM_NCDESTROY, WM_PAINT, WM_SETFONT, WNDCLASSEXW, WS_BORDER,
    WS_CHILD, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WS_TABSTOP, WS_VISIBLE,
};

const CLASS_NAME: &str = "AbdiPicker";
const EDIT_ID: usize = 1;
const LIST_ID: usize = 2;

// Ukuran logis (100% DPI), diskalakan dengan gdi::px.
const PAD: f32 = 10.0;
const EDIT_H: f32 = 34.0;
const GAP: f32 = 6.0;
const ITEM_H: f32 = 26.0;
const MIN_ROWS: usize = 4;
const MAX_ROWS: usize = 12;
const W: f32 = 480.0;

// Palet, senada jendela grafik (chart.rs).
const BG: gdi::Rgb = (0xF8, 0xFA, 0xFC);
const BORDER: gdi::Rgb = (0xE2, 0xE8, 0xF0);
const TEXT: gdi::Rgb = (0x1E, 0x29, 0x3B);
const MUTED: gdi::Rgb = (0x47, 0x55, 0x69);
const SEL_BG: gdi::Rgb = (0xDB, 0xEA, 0xFE);
const ACCENT: gdi::Rgb = (0x25, 0x63, 0xEB);

static CLASS_REG: AtomicIsize = AtomicIsize::new(0);
static PICKER_HWND: AtomicIsize = AtomicIsize::new(0);
static ENTRIES: Mutex<Vec<PickerEntry>> = Mutex::new(Vec::new());

/// Ganti snapshot daftar aksi untuk picker; dipanggil setiap config diterapkan.
pub fn set_entries(v: Vec<PickerEntry>) {
    *ENTRIES.lock().unwrap() = v;
}

/// Terbuka → tutup; tertutup → buka. HARUS dipanggil dari thread main-loop
/// (peristiwa hotkey picker / item menu tray), seperti `chart::open`.
pub fn toggle() {
    let hwnd = PICKER_HWND.load(Ordering::Acquire) as HWND;
    if !hwnd.is_null() {
        unsafe {
            PostMessageW(hwnd, WM_CLOSE, 0, 0);
        }
        return;
    }
    let entries = ENTRIES.lock().unwrap().clone();
    if entries.is_empty() {
        tracing::warn!("picker: belum ada aksi terdaftar (config belum diterapkan?)");
        return;
    }
    drop(entries);
    if let Err(e) = create_and_show() {
        tracing::error!("picker: {e:#}");
    }
}

fn ensure_class() {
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

fn create_and_show() -> anyhow::Result<()> {
    ensure_class();
    let class = gdi::wide(CLASS_NAME);
    let title = gdi::wide(crate::lang::t().picker_title);
    let hwnd = unsafe {
        CreateWindowExW(
            (WS_EX_TOOLWINDOW | WS_EX_TOPMOST) as u32,
            class.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_BORDER,
            0,
            0,
            gdi::px(W, 1.0),
            gdi::px(tinggi(MIN_ROWS), 1.0),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            gdi::hinstance(),
            std::ptr::null(),
        )
    };
    if hwnd.is_null() {
        anyhow::bail!("CreateWindowExW picker gagal");
    }
    // Posisi: tengah layar utama, sepertiga atas (seperti bilah pencarian).
    let s = gdi::scale_of(hwnd);
    let w = gdi::px(W, s);
    let h = gdi::px(tinggi(MIN_ROWS), s);
    let (sw, sh) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
    let x = ((sw - w) / 2).max(0);
    let y = ((sh - h) / 3).max(0);
    unsafe {
        SetWindowPos(hwnd, std::ptr::null_mut(), x, y, w, h, SWP_NOZORDER);
        if let Some(st) = pstate::<PickerState>(hwnd) {
            SendMessageW(st.edit, WM_SETFONT, st.font.0 as usize, 1);
        }
        ShowWindow(hwnd, SW_SHOWNORMAL);
        UpdateWindow(hwnd);
        SetForegroundWindow(hwnd);
        if let Some(st) = pstate::<PickerState>(hwnd) {
            SetFocus(st.edit);
        }
    }
    Ok(())
}

/// Tinggi jendela untuk sejumlah baris hasil.
fn tinggi(rows: usize) -> f32 {
    PAD + EDIT_H + GAP + rows as f32 * ITEM_H + PAD
}

struct PickerState {
    entries: Vec<PickerEntry>,
    filtered: Vec<PickerEntry>,
    edit: HWND,
    list: HWND,
    font: gdi::UiFont,
    item_font: gdi::UiFont,
    orig_edit_proc: isize,
    expander_was_on: bool,
    scale: f32,
}

unsafe fn pstate<'a, T>(hwnd: HWND) -> Option<&'a mut T> {
    let p = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut T;
    p.as_mut()
}

/// Ukuran ulang jendela + isi ulang listbox sesuai hasil filter terkini.
unsafe fn refill(hwnd: HWND) {
    let Some(st) = pstate::<PickerState>(hwnd) else { return };
    let mut buf = [0u16; 256];
    let n = GetWindowTextW(st.edit, buf.as_mut_ptr(), 256);
    let query = String::from_utf16_lossy(&buf[..n as usize]);
    st.filtered = filter(&st.entries, &query);

    let list = st.list;
    SendMessageW(list, LB_RESETCONTENT, 0, 0);
    for (i, e) in st.filtered.iter().enumerate() {
        let label = gdi::wide(&e.label);
        let idx = SendMessageW(list, LB_ADDSTRING, 0, label.as_ptr() as isize);
        SendMessageW(list, LB_SETITEMDATA, idx as usize, i as LPARAM);
    }
    let tampil = !st.filtered.is_empty();
    ShowWindow(list, if tampil { SW_SHOWNORMAL } else { SW_HIDE });
    if tampil {
        SendMessageW(list, LB_SETCURSEL, 0, 0);
    }

    let s = st.scale;
    let rows = st.filtered.len().clamp(MIN_ROWS, MAX_ROWS);
    let w = gdi::px(W, s);
    let h = gdi::px(tinggi(rows), s);
    SetWindowPos(hwnd, std::ptr::null_mut(), 0, 0, w, h, SWP_NOZORDER | SWP_NOMOVE);
    InvalidateRect(hwnd, std::ptr::null(), 0);
}

/// Jalankan aksi terpilih (atau baris pertama) lalu tutup picker.
unsafe fn run_selected(hwnd: HWND) {
    let Some(st) = pstate::<PickerState>(hwnd) else { return };
    let mut sel = SendMessageW(st.list, LB_GETCURSEL, 0, 0);
    if sel == LB_ERR as isize || sel < 0 {
        sel = 0;
    }
    let Some(action) = st.filtered.get(sel as usize).map(|e| e.action.clone()) else { return };
    PostMessageW(hwnd, WM_CLOSE, 0, 0);
    actions::dispatch(action);
}

/// Pindah pilihan listbox dari tombol panah di kotak filter.
unsafe fn move_selection(hwnd: HWND, down: bool) {
    let Some(st) = pstate::<PickerState>(hwnd) else { return };
    if st.filtered.is_empty() {
        return;
    }
    let cur = SendMessageW(st.list, LB_GETCURSEL, 0, 0);
    let cur = if cur == LB_ERR as isize || cur < 0 { 0 } else { cur as usize };
    let baru = if down { (cur + 1).min(st.filtered.len() - 1) } else { cur.saturating_sub(1) };
    SendMessageW(st.list, LB_SETCURSEL, baru, 0);
    InvalidateRect(st.list, std::ptr::null(), 0);
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            PICKER_HWND.store(hwnd as isize, Ordering::Release);
            let s = gdi::scale_of(hwnd);
            let edit_w = gdi::wide("EDIT");
            let list_w = gdi::wide("LISTBOX");
            let pad = gdi::px(PAD, s);
            let edit_h = gdi::px(EDIT_H, s);
            let w = gdi::px(W, s);
            let edit = CreateWindowExW(
                0,
                edit_w.as_ptr(),
                gdi::wide("").as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL as u32,
                pad,
                pad,
                w - pad * 2,
                edit_h,
                hwnd,
                EDIT_ID as *mut core::ffi::c_void,
                gdi::hinstance(),
                std::ptr::null(),
            );
            let gap = gdi::px(GAP, s);
            let item_h = gdi::px(ITEM_H, s);
            let rows_h = gdi::px(ITEM_H * MIN_ROWS as f32, s);
            let list = CreateWindowExW(
                0,
                list_w.as_ptr(),
                gdi::wide("").as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | LBS_OWNERDRAWFIXED as u32
                    | LBS_NOINTEGRALHEIGHT as u32,
                pad,
                pad + edit_h + gap,
                w - pad * 2,
                rows_h,
                hwnd,
                LIST_ID as *mut core::ffi::c_void,
                gdi::hinstance(),
                std::ptr::null(),
            );
            if edit.is_null() || list.is_null() {
                return -1; // gagal buat kontrol
            }
            SendMessageW(list, LB_SETITEMHEIGHT, 0, item_h as isize);
            let state = Box::new(PickerState {
                entries: ENTRIES.lock().unwrap().clone(),
                filtered: Vec::new(),
                edit,
                list,
                font: gdi::UiFont::new(15, 400),
                item_font: gdi::UiFont::new(13, 400),
                orig_edit_proc: 0,
                expander_was_on: expander::is_enabled(),
                scale: s,
            });
            let boxed = Box::into_raw(state);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, boxed as isize);
            let st = &mut *boxed;
            st.orig_edit_proc = SetWindowLongPtrW(edit, GWLP_WNDPROC, edit_proc as isize);
            // Text expander ditunda selama picker terbuka (pulih di WM_NCDESTROY).
            expander::set_enabled(false);
            refill(hwnd);
            0
        }
        WM_COMMAND => {
            let dari = lparam as HWND;
            let kode = (wparam >> 16) & 0xffff;
            let (edit, list) = match pstate::<PickerState>(hwnd) {
                Some(st) => (st.edit, st.list),
                None => return 0,
            };
            if dari == edit && kode as u32 == EN_CHANGE {
                refill(hwnd);
            } else if dari == list && kode as u32 == LBN_DBLCLK {
                run_selected(hwnd);
            } else if dari == list && kode as u32 == LBN_SELCHANGE {
                // Klik memindahkan fokus ke listbox; kembalikan ke filter agar
                // pengguna bisa langsung mengetik lagi.
                SetFocus(edit);
            }
            0
        }
        WM_DRAWITEM => {
            if lparam == 0 {
                return 0;
            }
            let dis = &*(lparam as *const DRAWITEMSTRUCT);
            if dis.CtlType != ODT_LISTBOX {
                return 0;
            }
            let Some(st) = pstate::<PickerState>(hwnd) else { return 0 };
            let Some(e) = st.filtered.get(dis.itemID as usize) else { return 0 };
            let rc = &dis.rcItem;
            let w = rc.right - rc.left;
            let h = rc.bottom - rc.top;
            let terpilih = dis.itemState & ODS_SELECTED != 0;
            if terpilih {
                gdi::fill_rect(dis.hDC, rc.left, rc.top, w, h, SEL_BG);
                gdi::fill_rect(dis.hDC, rc.left, rc.top, gdi::px(3.0, st.scale), h, ACCENT);
            } else {
                gdi::fill_rect(dis.hDC, rc.left, rc.top, w, h, BG);
            }
            gdi::text(dis.hDC, st.item_font.0, TEXT, rc.left + gdi::px(10.0, st.scale), rc.top + gdi::px(4.0, st.scale), &e.label);
            gdi::text_right(dis.hDC, st.item_font.0, MUTED, rc.right - gdi::px(10.0, st.scale), rc.top + gdi::px(4.0, st.scale), &e.keys);
            1
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = unsafe { std::mem::zeroed() };
            let hdc: HDC = unsafe { BeginPaint(hwnd, &mut ps) };
            let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            unsafe { GetClientRect(hwnd, &mut rc) };
            let w = rc.right - rc.left;
            let h = rc.bottom - rc.top;
            unsafe {
                gdi::fill_rect(hdc, 0, 0, w, h, BG);
                gdi::frame_rect(hdc, 0, 0, w, h, BORDER);
                if let Some(st) = pstate::<PickerState>(hwnd) {
                    if st.filtered.is_empty() {
                        let teks = crate::lang::t().picker_empty;
                        let tw = gdi::text_width(hdc, st.item_font.0, teks);
                        let y = rc.top + gdi::px(PAD + EDIT_H + GAP, st.scale) + gdi::px(ITEM_H * MIN_ROWS as f32 / 2.0, st.scale) - gdi::px(9.0, st.scale);
                        gdi::text(hdc, st.item_font.0, MUTED, (w - tw) / 2, y, teks);
                    }
                }
                EndPaint(hwnd, &ps);
            }
            0
        }
        WM_CLOSE => {
            unsafe { DestroyWindow(hwnd) };
            0
        }
        WM_NCDESTROY => {
            if PICKER_HWND.load(Ordering::Acquire) == hwnd as isize {
                PICKER_HWND.store(0, Ordering::Release);
            }
            let p = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PickerState;
            if !p.is_null() {
                let st = Box::from_raw(p);
                // Pulihkan text expander persis seperti keadaan sebelum picker terbuka.
                expander::set_enabled(st.expander_was_on);
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

/// Subclass EDIT: panah memilih, Enter menjalankan, Esc menutup; fokus yang
/// keluar jendela menutup picker (klik luar / Alt-Tab).
unsafe extern "system" fn edit_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let parent = GetParent(hwnd);
    if parent.is_null() {
        return 0;
    }
    if msg == WM_KEYDOWN {
        match wparam as u32 {
            v if v == VK_RETURN as u32 => {
                run_selected(parent);
                return 0;
            }
            v if v == VK_ESCAPE as u32 => {
                PostMessageW(parent, WM_CLOSE, 0, 0);
                return 0;
            }
            v if v == VK_UP as u32 => {
                move_selection(parent, false);
                return 0;
            }
            v if v == VK_DOWN as u32 => {
                move_selection(parent, true);
                return 0;
            }
            _ => {}
        }
    } else if msg == WM_KILLFOCUS {
        let ke = GetFocus();
        if ke.is_null() || GetAncestor(ke, GA_ROOT) != parent {
            PostMessageW(parent, WM_CLOSE, 0, 0);
        }
    }
    let st = GetWindowLongPtrW(parent, GWLP_USERDATA) as *mut PickerState;
    if st.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let prev = (*st).orig_edit_proc;
    let prev_fn: Option<unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT> =
        std::mem::transmute(prev);
    CallWindowProcW(prev_fn, hwnd, msg, wparam, lparam)
}

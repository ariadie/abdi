//! Dialog Pengaturan (0.4.3): hal-hal pokok diatur lewat form.
//!
//! TOML tetap satu-satunya sumber kebenaran — dialog hanya membaca dan menulis
//! `abdi.toml` + `netmon.toml` lewat [`patch_toml_keys`] (penggantian baris
//! presisi, komentar pengguna dan kunci yang tidak dikelola tetap utuh).
//! Setelah **Terapkan**, loop utama menjalankan urutan reload yang sama dengan
//! menu "Muat ulang konfigurasi" (lihat `take_apply_request`). Pola jendela
//! mengikuti dialog rentang kustom di `chart.rs`. Lihat
//! `docs/desain-0.4.3-settings.md`.

use crate::gdi;
use crate::lang;
use crate::netstore::{NetmonConfig, DEFAULT_NETMON_TOML};
use crate::{paths, sys};
use abdi_core::config::{patch_toml_keys, AbdiConfig, DEFAULT_ABDI_TOML};
use abdi_core::netmon::SpeedUnit;
use std::sync::atomic::{AtomicBool, Ordering};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{GetStockObject, DEFAULT_GUI_FONT, HDC};
use windows_sys::Win32::UI::HiDpi::GetDpiForSystem;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetSystemMetrics,
    GetWindowLongPtrW, GetWindowTextW, LoadCursorW, RegisterClassExW, SendMessageW,
    SetForegroundWindow, SetWindowLongPtrW, SetWindowTextW, ShowWindow,
    CREATESTRUCTW, SWP_NOZORDER, SM_CXSCREEN, SM_CYSCREEN, SW_SHOWNORMAL, WM_COMMAND, WM_CREATE,
    WM_ERASEBKGND, WM_NCCREATE, WM_NCDESTROY, WM_SETFONT, WNDCLASSEXW, WS_BORDER, WS_CAPTION,
    WS_CHILD, WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, GWLP_USERDATA, IDC_ARROW,
};

const DLG_CLASS: &str = "Abdi.SettingsDlg";
// Konstanta kontrol yang tidak diekspor modul windows-sys terpakai.
const CB_ADDSTRING: u32 = 0x0143;
// PENTING: CB_SETCURSEL = 0x014E. (0x0144 adalah CB_DELETESTRING — salah pakai
// konstanta ini membuat item justru TERHAPUS, combo tampak kosong.)
const CB_SETCURSEL: u32 = 0x014E;
const CB_GETCURSEL: u32 = 0x0147;
const BM_SETCHECK: u32 = 0x00F1;
const BM_GETCHECK: u32 = 0x00F2;
const BST_CHECKED: isize = 1;
const CBS_DROPDOWNLIST: u32 = 0x0003;
const BS_AUTOCHECKBOX: u32 = 0x0003;
const BS_DEFPUSHBUTTON: u32 = 0x0001;
const ES_AUTOHSCROLL: u32 = 0x0080;

static OPEN: AtomicBool = AtomicBool::new(false);
static APPLY_REQ: AtomicBool = AtomicBool::new(false);

struct SettingsState {
    // nilai awal (dibaca dari config saat dialog dibuka)
    lang_idx: usize,
    unit_bits: bool,
    show: bool,
    up_top: bool,
    spark: bool,
    font_size: u32,
    opacity: f64,
    record: bool,
    interval_ms: u32,
    retention_days: u32,
    // kontrol
    combo_lang: HWND,
    combo_unit: HWND,
    chk_show: HWND,
    chk_up: HWND,
    chk_spark: HWND,
    chk_record: HWND,
    ed_font: HWND,
    ed_opacity: HWND,
    ed_interval: HWND,
    ed_retention: HWND,
    btn_apply: HWND,
    btn_cancel: HWND,
    btn_hotkeys: HWND,
    btn_snippets: HWND,
}

/// Buka dialog (satu instance). Harus dipanggil dari thread loop utama.
pub fn open() {
    unsafe {
        if OPEN.load(Ordering::Acquire) {
            return;
        }
        OPEN.store(true, Ordering::Release);
        let abdi_cfg = AbdiConfig::load(&paths::abdi_file()).unwrap_or_default();
        let net = NetmonConfig::load(&paths::netmon_config_file()).unwrap_or_default();
        let st = Box::new(SettingsState {
            lang_idx: match abdi_cfg.lang {
                abdi_core::Lang::En => 0,
                abdi_core::Lang::Id => 1,
                abdi_core::Lang::Zh => 2,
            },
            unit_bits: matches!(net.unit, SpeedUnit::Bits),
            show: net.widget.show,
            up_top: net.widget.download_first,
            spark: net.widget.sparkline,
            font_size: net.widget.font_size,
            opacity: net.widget.opacity,
            record: net.enabled,
            interval_ms: net.interval_ms,
            retention_days: net.retention_days,
            combo_lang: std::ptr::null_mut(),
            combo_unit: std::ptr::null_mut(),
            chk_show: std::ptr::null_mut(),
            chk_up: std::ptr::null_mut(),
            chk_spark: std::ptr::null_mut(),
            chk_record: std::ptr::null_mut(),
            ed_font: std::ptr::null_mut(),
            ed_opacity: std::ptr::null_mut(),
            ed_interval: std::ptr::null_mut(),
            ed_retention: std::ptr::null_mut(),
            btn_apply: std::ptr::null_mut(),
            btn_cancel: std::ptr::null_mut(),
            btn_hotkeys: std::ptr::null_mut(),
            btn_snippets: std::ptr::null_mut(),
        });
        ensure_class();
        let class = gdi::wide(DLG_CLASS);
        let title = gdi::wide(lang::t().set_title);
        // Ukuran final sejak pembuatan (DPI layar utama) — tanpa resize belakangan,
        // agar tata letak kontrol di WM_CREATE selalu konsisten.
        let s = GetDpiForSystem() as f32 / 96.0;
        let w = gdi::px(420.0, s);
        let h = gdi::px(448.0, s);
        let x = (GetSystemMetrics(SM_CXSCREEN) - w) / 2;
        let y = (GetSystemMetrics(SM_CYSCREEN) - h) / 2;
        let dlg = CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_CAPTION | WS_SYSMENU,
            x,
            y,
            w,
            h,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            gdi::hinstance(),
            Box::into_raw(st) as *const std::ffi::c_void,
        );
        if dlg.is_null() {
            OPEN.store(false, Ordering::Release);
            return;
        }
        ShowWindow(dlg, SW_SHOWNORMAL);
        SetForegroundWindow(dlg);
    }
}

/// Permintaan reload dari tombol Terapkan (dikonsumsi loop utama sekali).
pub fn take_apply_request() -> bool {
    APPLY_REQ.swap(false, Ordering::AcqRel)
}

fn ensure_class() {
    static REG: AtomicBool = AtomicBool::new(false);
    if REG.swap(true, Ordering::AcqRel) {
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

unsafe fn pstate<'a, T>(hwnd: HWND) -> Option<&'a mut T> {
    let p = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut T;
    if p.is_null() {
        None
    } else {
        Some(&mut *p)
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

unsafe fn is_checked(hwnd: HWND) -> bool {
    SendMessageW(hwnd, BM_GETCHECK, 0, 0) == BST_CHECKED
}
unsafe fn selection(hwnd: HWND) -> i32 {
    SendMessageW(hwnd, CB_GETCURSEL, 0, 0) as i32
}

unsafe extern "system" fn dlg_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_NCCREATE => {
            let cs = &*(lparam as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_CREATE => {
            let s = gdi::scale_of(hwnd);
            let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            GetClientRect(hwnd, &mut rc);
            let cw = rc.right;
            let ch = rc.bottom;
            let font = GetStockObject(DEFAULT_GUI_FONT);
            let child = |class: &str, text: &str, style: u32, x: i32, y: i32, cw2: i32, ch2: i32| -> HWND {
                let cls = gdi::wide(class);
                let txt = gdi::wide(text);
                let hw = CreateWindowExW(
                    0,
                    cls.as_ptr(),
                    txt.as_ptr(),
                    style,
                    x,
                    y,
                    cw2,
                    ch2,
                    hwnd,
                    std::ptr::null_mut(),
                    gdi::hinstance(),
                    std::ptr::null(),
                );
                if !hw.is_null() {
                    SendMessageW(hw, WM_SETFONT, font as WPARAM, 1);
                }
                hw
            };
            let p = gdi::px(14.0, s);
            let ew = cw - p * 2;
            let lbl_h = gdi::px(16.0, s);
            let ed_h = gdi::px(22.0, s);
            let chk_h = gdi::px(20.0, s);
            let dt = lang::t();

            // ---- umum: bahasa ----
            let lbl_lang = child("STATIC", dt.set_lang, WS_CHILD | WS_VISIBLE, p, gdi::px(10.0, s), ew, lbl_h);
            let combo_lang = child(
                "COMBOBOX",
                "",
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | CBS_DROPDOWNLIST,
                p,
                gdi::px(28.0, s),
                gdi::px(220.0, s),
                gdi::px(110.0, s),
            );
            for nama in ["English", "Bahasa Indonesia", "简体中文"] {
                let w = gdi::wide(nama);
                SendMessageW(combo_lang, CB_ADDSTRING, 0, w.as_ptr() as LPARAM);
            }
            let lang_idx = pstate::<SettingsState>(hwnd).map(|st| st.lang_idx).unwrap_or(0) as usize;
            SendMessageW(combo_lang, CB_SETCURSEL, lang_idx, 0);

            // ---- widget kecepatan ----
            let y_grp1 = gdi::px(56.0, s);
            let lbl_g1 = child("STATIC", dt.set_grp_widget, WS_CHILD | WS_VISIBLE, p, y_grp1, ew, lbl_h);
            let y0 = gdi::px(74.0, s);
            let dy = gdi::px(22.0, s);
            let chk_style = WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_AUTOCHECKBOX;
            let chk_show = child("BUTTON", dt.set_widget_show, chk_style, p, y0, gdi::px(180.0, s), chk_h);
            let chk_up = child("BUTTON", dt.set_widget_up, chk_style, p + gdi::px(190.0, s), y0, gdi::px(160.0, s), chk_h);
            let chk_spark = child("BUTTON", dt.set_widget_spark, chk_style, p, y0 + dy, ew, chk_h);
            let lbl_font = child("STATIC", dt.set_widget_font, WS_CHILD | WS_VISIBLE, p, y0 + dy * 2 + gdi::px(4.0, s), gdi::px(200.0, s), lbl_h);
            let ed_font = child(
                "EDIT",
                "",
                WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP | ES_AUTOHSCROLL,
                p + gdi::px(210.0, s),
                y0 + dy * 2,
                gdi::px(90.0, s),
                ed_h,
            );
            let lbl_op = child("STATIC", dt.set_widget_opacity, WS_CHILD | WS_VISIBLE, p, y0 + dy * 3 + gdi::px(4.0, s), gdi::px(200.0, s), lbl_h);
            let ed_op = child(
                "EDIT",
                "",
                WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP | ES_AUTOHSCROLL,
                p + gdi::px(210.0, s),
                y0 + dy * 3,
                gdi::px(90.0, s),
                ed_h,
            );

            // ---- monitor jaringan ----
            let y_grp2 = y0 + dy * 4 + gdi::px(10.0, s);
            let lbl_g2 = child("STATIC", dt.set_grp_mon, WS_CHILD | WS_VISIBLE, p, y_grp2, ew, lbl_h);
            let y1 = y_grp2 + gdi::px(18.0, s);
            let chk_record = child("BUTTON", dt.set_record, chk_style, p, y1, ew, chk_h);
            let lbl_iv = child("STATIC", dt.set_interval, WS_CHILD | WS_VISIBLE, p, y1 + dy + gdi::px(4.0, s), gdi::px(220.0, s), lbl_h);
            let ed_iv = child(
                "EDIT",
                "",
                WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP | ES_AUTOHSCROLL,
                p + gdi::px(230.0, s),
                y1 + dy,
                gdi::px(90.0, s),
                ed_h,
            );
            let lbl_ret = child("STATIC", dt.set_retention, WS_CHILD | WS_VISIBLE, p, y1 + dy * 2 + gdi::px(4.0, s), gdi::px(220.0, s), lbl_h);
            let ed_ret = child(
                "EDIT",
                "",
                WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP | ES_AUTOHSCROLL,
                p + gdi::px(230.0, s),
                y1 + dy * 2,
                gdi::px(90.0, s),
                ed_h,
            );
            let lbl_unit = child("STATIC", dt.set_unit, WS_CHILD | WS_VISIBLE, p, y1 + dy * 3 + gdi::px(6.0, s), gdi::px(110.0, s), lbl_h);
            let combo_unit = child(
                "COMBOBOX",
                "",
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | CBS_DROPDOWNLIST,
                p + gdi::px(120.0, s),
                y1 + dy * 3 + gdi::px(2.0, s),
                gdi::px(180.0, s),
                gdi::px(90.0, s),
            );
            let w_bits = gdi::wide(dt.set_unit_bits);
            let w_bytes = gdi::wide(dt.set_unit_bytes);
            SendMessageW(combo_unit, CB_ADDSTRING, 0, w_bits.as_ptr() as LPARAM);
            SendMessageW(combo_unit, CB_ADDSTRING, 0, w_bytes.as_ptr() as LPARAM);

            // ---- tombol: dua baris, tidak mungkin bertumpuk ----
            // baris atas: pintasan editor (kiri); baris bawah: Batal + Terapkan (kanan).
            let bw = gdi::px(92.0, s);
            let bh = gdi::px(28.0, s);
            let by_apply = ch - bh - gdi::px(12.0, s);
            let by_edit = by_apply - bh - gdi::px(8.0, s);
            let btn_hotkeys = child(
                "BUTTON",
                dt.set_edit_hotkeys,
                WS_CHILD | WS_VISIBLE | WS_TABSTOP,
                p,
                by_edit,
                gdi::px(180.0, s),
                bh,
            );
            let btn_snippets = child(
                "BUTTON",
                dt.set_edit_snippets,
                WS_CHILD | WS_VISIBLE | WS_TABSTOP,
                p + gdi::px(190.0, s),
                by_edit,
                gdi::px(190.0, s),
                bh,
            );
            let btn_cancel = child(
                "BUTTON",
                dt.dlg_cancel,
                WS_CHILD | WS_VISIBLE | WS_TABSTOP,
                cw - p - bw * 2 - gdi::px(8.0, s),
                by_apply,
                bw,
                bh,
            );
            let btn_apply = child(
                "BUTTON",
                dt.dlg_apply,
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_DEFPUSHBUTTON,
                cw - p - bw,
                by_apply,
                bw,
                bh,
            );
            let _ = (lbl_lang, lbl_g1, lbl_g2, lbl_font, lbl_op, lbl_iv, lbl_ret, lbl_unit);

            // nilai awal dari config
            if let Some(st) = pstate::<SettingsState>(hwnd) {
                let set_chk = |h: HWND, v: bool| {
                    SendMessageW(h, BM_SETCHECK, usize::from(v), 0);
                };
                set_chk(chk_show, st.show);
                set_chk(chk_up, st.up_top);
                set_chk(chk_spark, st.spark);
                set_chk(chk_record, st.record);
                SendMessageW(combo_unit, CB_SETCURSEL, if st.unit_bits { 0 } else { 1 }, 0);
                let f = gdi::wide(&st.font_size.to_string());
                let o = gdi::wide(&format!("{}", st.opacity));
                let iv = gdi::wide(&st.interval_ms.to_string());
                let ret = gdi::wide(&st.retention_days.to_string());
                SetWindowTextW(ed_font, f.as_ptr());
                SetWindowTextW(ed_op, o.as_ptr());
                SetWindowTextW(ed_iv, iv.as_ptr());
                SetWindowTextW(ed_ret, ret.as_ptr());
                st.combo_lang = combo_lang;
                st.combo_unit = combo_unit;
                st.chk_show = chk_show;
                st.chk_up = chk_up;
                st.chk_spark = chk_spark;
                st.chk_record = chk_record;
                st.ed_font = ed_font;
                st.ed_opacity = ed_op;
                st.ed_interval = ed_iv;
                st.ed_retention = ed_ret;
                st.btn_apply = btn_apply;
                st.btn_cancel = btn_cancel;
                st.btn_hotkeys = btn_hotkeys;
                st.btn_snippets = btn_snippets;
            }
            0
        }
        WM_ERASEBKGND => {
            let dc = wparam as HDC;
            let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            GetClientRect(hwnd, &mut rc);
            gdi::fill_rect(dc, 0, 0, rc.right, rc.bottom, (0xF0, 0xF0, 0xF0));
            1
        }
        WM_COMMAND => {
            let ctrl = lparam as HWND;
            if let Some(st) = pstate::<SettingsState>(hwnd) {
                if ctrl == st.btn_apply {
                    apply(hwnd);
                    return 0;
                }
                if ctrl == st.btn_cancel {
                    DestroyWindow(hwnd);
                    return 0;
                }
                if ctrl == st.btn_hotkeys {
                    let _ = std::process::Command::new("notepad.exe").arg(paths::hotkeys_file()).spawn();
                    return 0;
                }
                if ctrl == st.btn_snippets {
                    let _ = std::process::Command::new("notepad.exe").arg(paths::snippets_file()).spawn();
                    return 0;
                }
            }
            0
        }
        WM_NCDESTROY => {
            let p = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SettingsState;
            if !p.is_null() {
                drop(Box::from_raw(p));
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            }
            OPEN.store(false, Ordering::Release);
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

/// Baca + validasi + tulis `abdi.toml` dan `netmon.toml`, lalu minta reload.
unsafe fn apply(hwnd: HWND) {
    let Some(st) = pstate::<SettingsState>(hwnd) else { return };
    let t = lang::t();

    let norm = |h: HWND| read_text(h).trim().replace(',', ".");
    let Some(font) = norm(st.ed_font).parse::<u32>().ok() else {
        sys::message_box(t.set_err_title, t.set_err_number);
        return;
    };
    let Some(opacity) = norm(st.ed_opacity).parse::<f64>().ok() else {
        sys::message_box(t.set_err_title, t.set_err_number);
        return;
    };
    let Some(interval) = norm(st.ed_interval).parse::<u32>().ok() else {
        sys::message_box(t.set_err_title, t.set_err_number);
        return;
    };
    let Some(retention) = norm(st.ed_retention).parse::<u32>().ok() else {
        sys::message_box(t.set_err_title, t.set_err_number);
        return;
    };
    let ok_range = (6..=32).contains(&font)
        && (0.2..=1.0).contains(&opacity)
        && (500..=5000).contains(&interval)
        && (1..=365).contains(&retention);
    if !ok_range {
        sys::message_box(t.set_err_title, t.set_err_range);
        return;
    }

    let lang_val = match selection(st.combo_lang) {
        0 => "\"en\"",
        1 => "\"id\"",
        _ => "\"zh\"",
    };
    let unit_val = if selection(st.combo_unit) == 0 { "\"bits\"" } else { "\"bytes\"" };
    let b = |v: bool| if v { "true" } else { "false" };

    // abdi.toml
    let abdi_src = std::fs::read_to_string(paths::abdi_file()).unwrap_or_else(|_| DEFAULT_ABDI_TOML.to_string());
    match patch_toml_keys(&abdi_src, &[("lang", lang_val)]) {
        Ok(out) => {
            if let Err(e) = std::fs::write(paths::abdi_file(), out) {
                tracing::error!("abdi.toml: {e}");
                sys::message_box(t.set_err_title, &format!("{e}"));
                return;
            }
        }
        Err(e) => {
            tracing::error!("abdi.toml: {e}");
            sys::message_box(t.set_err_title, &format!("{e}"));
            return;
        }
    }

    // netmon.toml
    let net_src = std::fs::read_to_string(paths::netmon_config_file()).unwrap_or_else(|_| DEFAULT_NETMON_TOML.to_string());
    let updates = [
        ("enabled", b(is_checked(st.chk_record))),
        ("interval_ms", &interval.to_string()),
        ("retention_days", &retention.to_string()),
        ("unit", unit_val),
        ("show", b(is_checked(st.chk_show))),
        ("download_first", b(is_checked(st.chk_up))),
        ("opacity", &format!("{}", opacity)),
        ("font_size", &font.to_string()),
        ("sparkline", b(is_checked(st.chk_spark))),
    ];
    let updates: Vec<(&str, &str)> = updates.iter().map(|(k, v)| (*k, *v)).collect();
    match patch_toml_keys(&net_src, &updates) {
        Ok(out) => {
            if let Err(e) = std::fs::write(paths::netmon_config_file(), out) {
                tracing::error!("netmon.toml: {e}");
                sys::message_box(t.set_err_title, &format!("{e}"));
                return;
            }
        }
        Err(e) => {
            tracing::error!("netmon.toml: {e}");
            sys::message_box(t.set_err_title, &format!("{e}"));
            return;
        }
    }

    tracing::info!(
        "pengaturan disimpan (bahasa idx {}, unit {}, interval {} ms, retensi {} hari)",
        selection(st.combo_lang),
        unit_val,
        interval,
        retention
    );
    APPLY_REQ.store(true, Ordering::Release);
    DestroyWindow(hwnd);
}

// IsWindow dipakai bila dialog dibuka ulang saat masih ada — dicegah lewat flag OPEN.
#[allow(dead_code)]
unsafe fn still_open(h: HWND) -> bool {
    windows_sys::Win32::UI::WindowsAndMessaging::IsWindow(h) != 0
}

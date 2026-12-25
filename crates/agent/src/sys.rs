//! Pembungkus tipis Win32 (windows-sys): single instance, injeksi input, message loop.

use std::mem::{size_of, zeroed};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ,
};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
    KEYEVENTF_UNICODE, VK_BACK, VK_CONTROL, VK_LWIN, VK_MENU, VK_RETURN, VK_RWIN, VK_SHIFT, VK_TAB,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, MessageBoxW, MsgWaitForMultipleObjects, PeekMessageW, TranslateMessage,
    IDOK, MB_DEFBUTTON1, MB_ICONINFORMATION, MB_ICONWARNING, MB_OK, MB_OKCANCEL,
    MB_SETFOREGROUND, MB_TOPMOST, MSG, PM_REMOVE, QS_ALLINPUT, WM_QUIT,
};

/// Penanda `dwExtraInfo` untuk input yang disuntikkan Abdi sendiri ("ADBI").
/// Modul text-expander (hook keyboard) nanti mengabaikan input bertanda ini.
pub const OWN_TAG: usize = 0x4144_4249;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Mutex bernama: hanya satu agen per sesi login.
pub struct SingleInstance(HANDLE);

impl SingleInstance {
    pub fn acquire(name: &str) -> Option<Self> {
        let name = wide(name);
        unsafe {
            let h = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
            if h.is_null() {
                return None;
            }
            if GetLastError() == ERROR_ALREADY_EXISTS {
                CloseHandle(h);
                return None;
            }
            Some(SingleInstance(h))
        }
    }
}

impl Drop for SingleInstance {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

/// Dialog pesan sederhana (memblokir; panggil dari thread terpisah bila perlu).
/// Selalu tampil paling depan: dipanggil dari thread latar belakang, dialog
/// default-nya bisa tersembunyi di balik jendela aktif.
pub fn message_box(title: &str, text: &str) {
    let (t, c) = (wide(title), wide(text));
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            c.as_ptr(),
            t.as_ptr(),
            MB_OK | MB_ICONINFORMATION | MB_TOPMOST | MB_SETFOREGROUND,
        );
    }
}

/// Dialog konfirmasi OK/Batal (ikon peringatan, OK = pilihan bawaan).
/// Mengembalikan `true` bila OK ditekan (Enter); Esc/Batal mengembalikan `false`.
/// MB_TOPMOST + MB_SETFOREGROUND wajib: saat komputer hang, dialog panik harus
/// muncul di atas aplikasi yang hang dan langsung menerima Enter.
pub fn message_box_confirm(title: &str, text: &str) -> bool {
    let (t, c) = (wide(title), wide(text));
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            c.as_ptr(),
            t.as_ptr(),
            MB_OKCANCEL | MB_ICONWARNING | MB_DEFBUTTON1 | MB_TOPMOST | MB_SETFOREGROUND,
        ) == IDOK
    }
}

/// Satu iterasi message loop: tunggu pesan hingga `timeout_ms`, lalu proses semuanya.
/// Mengembalikan `false` bila `WM_QUIT` diterima.
pub fn pump_messages(timeout_ms: u32) -> bool {
    unsafe {
        MsgWaitForMultipleObjects(0, std::ptr::null(), 0, timeout_ms, QS_ALLINPUT);
        let mut msg: MSG = zeroed();
        while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
            if msg.message == WM_QUIT {
                return false;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    true
}

fn is_down(vk: u16) -> bool {
    (unsafe { GetAsyncKeyState(vk as i32) } as u16 & 0x8000) != 0
}

/// Tunggu Ctrl/Shift/Alt/Win dilepas agar input yang disuntikkan tidak bercampur
/// dengan modifier fisik (mis. Ctrl+Shift+V alih-alih Ctrl+V). Berhenti setelah `timeout`.
pub fn wait_modifiers_released(timeout: Duration) {
    let start = Instant::now();
    while [VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN].iter().any(|&k| is_down(k)) {
        if start.elapsed() >= timeout {
            tracing::warn!("modifier belum dilepas setelah {:?}; lanjut", timeout);
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn key(vk: u16, scan: u16, flags: u32) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: OWN_TAG },
        },
    }
}

fn send(inputs: &[INPUT]) -> anyhow::Result<()> {
    if inputs.is_empty() {
        return Ok(());
    }
    let sent = unsafe { SendInput(inputs.len() as u32, inputs.as_ptr(), size_of::<INPUT>() as i32) };
    if sent as usize != inputs.len() {
        anyhow::bail!(
            "SendInput hanya mengirim {sent} dari {} event (jendela target mungkin berjalan sebagai admin)",
            inputs.len()
        );
    }
    Ok(())
}

/// Kirim Ctrl+V.
pub fn send_ctrl_v() -> anyhow::Result<()> {
    const VK_V: u16 = 0x56;
    send(&[
        key(VK_CONTROL, 0, 0),
        key(VK_V, 0, 0),
        key(VK_V, 0, KEYEVENTF_KEYUP),
        key(VK_CONTROL, 0, KEYEVENTF_KEYUP),
    ])
}

/// Kirim `n` tombol Backspace (dipakai text expander untuk menghapus keyword).
pub fn send_backspaces(n: usize) -> anyhow::Result<()> {
    let mut inputs = Vec::with_capacity(n * 2);
    for _ in 0..n {
        inputs.push(key(VK_BACK, 0, 0));
        inputs.push(key(VK_BACK, 0, KEYEVENTF_KEYUP));
    }
    send(&inputs)
}

/// Ketik teks langsung sebagai karakter Unicode. Baris baru -> Enter, Tab -> Tab.
pub fn type_text(text: &str) -> anyhow::Result<()> {
    let mut batch: Vec<INPUT> = Vec::new();
    for c in text.chars() {
        match c {
            '\r' => {}
            '\n' => {
                batch.push(key(VK_RETURN, 0, 0));
                batch.push(key(VK_RETURN, 0, KEYEVENTF_KEYUP));
            }
            '\t' => {
                batch.push(key(VK_TAB, 0, 0));
                batch.push(key(VK_TAB, 0, KEYEVENTF_KEYUP));
            }
            _ => {
                let mut buf = [0u16; 2];
                for unit in c.encode_utf16(&mut buf) {
                    batch.push(key(0, *unit, KEYEVENTF_UNICODE));
                    batch.push(key(0, *unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
                }
            }
        }
        if batch.len() >= 128 {
            send(&batch)?;
            batch.clear();
        }
    }
    send(&batch)
}

// ---------------------------------------------------------------------------
// Autostart: HKCU\Software\Microsoft\Windows\CurrentVersion\Run (tanpa admin)
// ---------------------------------------------------------------------------

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

fn open_run_key() -> Option<HKEY> {
    let sub = wide(RUN_KEY);
    let mut hkey: HKEY = std::ptr::null_mut();
    let rc = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            sub.as_ptr(),
            0,
            std::ptr::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE | KEY_QUERY_VALUE,
            std::ptr::null(),
            &mut hkey,
            std::ptr::null_mut(),
        )
    };
    (rc == 0).then_some(hkey)
}

pub fn autostart_enabled(name: &str) -> bool {
    let Some(hkey) = open_run_key() else { return false };
    let n = wide(name);
    let rc = unsafe {
        RegQueryValueExW(hkey, n.as_ptr(), std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut())
    };
    unsafe { RegCloseKey(hkey) };
    rc == 0
}

pub fn set_autostart(name: &str, exe_path: &str, enable: bool) -> anyhow::Result<()> {
    let hkey = open_run_key().ok_or_else(|| anyhow::anyhow!("tidak bisa membuka kunci Run di registry"))?;
    let n = wide(name);
    let rc = if enable {
        let value = wide(&format!("\"{exe_path}\""));
        unsafe {
            RegSetValueExW(hkey, n.as_ptr(), 0, REG_SZ, value.as_ptr() as *const u8, (value.len() * 2) as u32)
        }
    } else {
        unsafe { RegDeleteValueW(hkey, n.as_ptr()) }
    };
    unsafe { RegCloseKey(hkey) };
    // 2 = ERROR_FILE_NOT_FOUND: menghapus nilai yang memang tidak ada bukan galat
    if rc != 0 && !(rc == 2 && !enable) {
        anyhow::bail!("operasi registry gagal (kode {rc})");
    }
    Ok(())
}

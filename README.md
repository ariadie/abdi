# Abdi

Agen latar belakang (tray) untuk Windows 11, ditulis dengan Rust. Menggantikan
**AutoHotkey** (sejak v0.1) dan **Beeftext** (sejak v0.2); berikutnya **monitor file/folder dengan log terenkripsi**.

Status: **0.2.1** — hotkey global, transformasi clipboard, penyisipan teks bervariabel,
text expander (snippet), tombol panik Esc×5, tray, autostart.

## Isi workspace

```
abdi/
├─ crates/core/    # logika murni (diuji): transformasi teks, format tanggal, variabel, parser hotkey, config, snippet, importer Beeftext, tombol panik
└─ crates/agent/   # biner `abdi.exe` (tray, hotkey global, clipboard, SendInput, keyboard hook, tombol panik) + biner `import-beeftext.exe`
```

## Membangun dan menjalankan (di Windows 11)

Panduan lengkap: **[BUILDING.md](BUILDING.md)** (prasyarat, build, tes, autostart, distribusi portable, troubleshooting).

Prasyarat: Rust (rustup) dengan toolchain `stable-x86_64-pc-windows-msvc` dan Visual Studio Build Tools.

```powershell
cargo test -p abdi-core          # tes logika inti
cargo build --release            # menghasilkan D:\cargo-target\abdi\release\abdi.exe
D:\cargo-target\abdi\release\abdi.exe
```

Target build diarahkan ke luar folder mirror Google Drive lewat `.cargo/config.toml`
(`target-dir = "D:/cargo-target/abdi"`); lihat [BUILDING.md](BUILDING.md).

Saat pertama dijalankan, Abdi membuat `%APPDATA%\abdi\hotkeys.toml` berisi 13 hotkey hasil
terjemahan skrip AutoHotkey dan `%APPDATA%\abdi\snippets.toml` (text expander, kosong).
Log ada di `%LOCALAPPDATA%\abdi\logs\`.

**Penting:** tutup AutoHotkey dan Beeftext sebelum menjalankan Abdi.
Dua program tidak bisa mendaftarkan hotkey yang sama; Abdi akan menampilkan daftar hotkey yang gagal.

## Menu tray

| Menu | Fungsi |
|---|---|
| Jeda hotkey | melepas semua hotkey sementara (tombol kembali normal di semua aplikasi) |
| Muat ulang konfigurasi | baca ulang `hotkeys.toml` **dan** `snippets.toml`; bila ada galat, konfigurasi lama tetap dipakai |
| Edit hotkeys.toml | buka di Notepad |
| Buka folder konfigurasi | buka `%APPDATA%\abdi` di Explorer |
| Jalankan saat login | tulis/hapus `HKCU\...\Run` (tanpa hak admin) |
| Ekspansi otomatis (snippet) | nyalakan/matikan text expander tanpa keluar dari program |
| Tentang Abdi / Keluar | |

## Hotkey bawaan

| Hotkey | Fungsi |
|---|---|
| Ctrl+Shift+U / L | HURUF BESAR / huruf kecil (teks di clipboard, lalu ditempel) |
| Ctrl+Shift+K | Title Case (kata kecil seperti "and", "of" tetap kecil; kata pertama selalu kapital) |
| Ctrl+Shift+8 / 9 | spasi → `_` / `_` → spasi |
| Ctrl+Shift+S | `snake_case` |
| Ctrl+Shift+P | `spasi → underscore` |
| Ctrl+Shift+7 | buang prefix path proyek (`D:\GDrive\@ProjectA\moo-mrpp\`) |
| Ctrl+Shift+D / E / A | `2026-10-29` / `20261029` / `2026-10-29 14:30` |
| Ctrl+Shift+C | `Code 2026-10-29` |
| Ctrl+Shift+0 | Tentang Abdi |

Cara pakai transformasi: salin teks (Ctrl+C), tekan hotkey, hasilnya ditempel di kursor.
Hasil transformasi juga tertinggal di clipboard (sama seperti skrip AutoHotkey lama).

## Text expander (pengganti Beeftext)

Ketik kata kunci → langsung diganti teksnya (ekspansi *instant*, tanpa perlu spasi/Enter).
Kata kunci tidak membedakan huruf besar/kecil dan hanya diekspansi di awal kata
(karakter sebelum kata kunci bukan alfanumerik). Saat menekan Ctrl/Alt/Win, ekspansi tidak
pernah terjadi.

```toml
[[snippet]]
keyword = ":ass~"
text = "Assalamu'alaikum"
# name (opsional), enabled = true (bawaan), case_insensitive = true (bawaan)
```

* `text` boleh memakai variabel yang sama dengan aksi `insert` (`#{date:...}`, `#{clipboard}`, dst.).
* Import dari Beeftext:
  `import-beeftext "%LOCALAPPDATA%\beeftext.org\Beeftext\comboList.json" -o "%APPDATA%\abdi\snippets.toml"`
* Saklar: menu tray → **Ekspansi otomatis (snippet)**; perubahan file dibaca lewat
  **Muat ulang konfigurasi**.
* Batasan 0.2.0: snippet panjang (>120 karakter) ditempel lewat clipboard (isi clipboard
  sebelumnya dipulihkan); layout karakter OEM mengikuti AS; aplikasi yang berjalan sebagai
  Administrator menolak input suntikan; belum ada exclude per-aplikasi.

## Tombol panik (Esc×5) — melepas komputer dari kondisi hang

Tekan-lepas **Esc 5 kali** dengan jarak antar-tekan **kurang dari 1 detik** → muncul
dialog konfirmasi → **Enter** menghentikan SEMUA aplikasi berjendela; **Esc** membatalkan.
Dirancang untuk memaksa komputer keluar dari kondisi hang: `TerminateProcess` bekerja di
level kernel, aplikasi yang Not Responding sekalipun tetap mati tanpa perlu perhatiannya.

* Yang dihentikan: proses pemilik jendela yang benar-benar terlihat (bukan tool window,
  bukan jendela UWP tersembunyi/cloaked, tanpa judul dilewati).
* Yang dijaga: Abdi, shell `explorer.exe` (taskbar/desktop tetap hidup), dan seluruh
  proses latar belakang tanpa jendela (service, driver tray, dsb.).
* Selama dialog konfirmasi terbuka, Esc tambahan tidak menumpuk dialog baru.
* Catatan: data yang belum disimpan di aplikasi yang dihentikan hilang; hasil eksekusi
  tercatat di log (`tombol panik: N proses dihentikan`).

## Menulis hotkey sendiri

```toml
[[hotkey]]
keys = "Ctrl+Alt+J"
action = { type = "clipboard_transform", paste = true, pipeline = [
  { step = "trim" },
  { step = "regex", pattern = '\s+', to = " " },
  { step = "pascal" },
] }

[[hotkey]]
keys = "Ctrl+Alt+T"
action = { type = "insert", text = "Catatan #{date:dd MMMM yyyy}: " }
```

* Langkah pipeline: `upper lower title replace regex remove trim snake kebab camel pascal`.
* Variabel: `#{date:fmt}`, `#{time:fmt}`, `#{dateTime:fmt}`, `#{clipboard}`, `#{envVar:NAMA}`; tulis `##{` untuk literal `#{`.
* Token tanggal (sama dengan AutoHotkey): `yyyy yy MMMM MMM MM M dddd ddd dd d HH H hh h mm m ss s tt`; literal diapit `'...'`.
* Hotkey wajib memakai minimal Ctrl, Alt, atau Win.

## Batasan yang perlu diketahui

* Aplikasi yang berjalan sebagai **Administrator** tidak menerima input yang disuntikkan agen biasa (UIPI). Abdi mencatatnya di log.
* Nama bulan/hari (`MMMM`, `dddd`) saat ini berbahasa Inggris; lokal Indonesia menyusul.
* Hotkey global menimpa pintasan aplikasi untuk kombinasi yang sama (Ctrl+Shift+C/D/A dll. dipakai browser dan editor). Gunakan menu "Jeda hotkey" atau ubah kombinasinya.

## Peta jalan

1. ✅ MVP-A: hotkey, transformasi clipboard, variabel, tray, autostart
2. ✅ Text expander (hook keyboard, matcher, importer Beeftext) → Beeftext dimatikan (v0.2.0)
3. Modul `fsmon`: `notify` + log terenkripsi (X25519 + XChaCha20-Poly1305, kunci dibuka dengan password) + viewer
4. Picker, per-app exclude, UI editor, mode admin opsional (USN Journal, ETW)

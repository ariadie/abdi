# Abdi

Agen latar belakang (tray) untuk Windows 11, ditulis dengan Rust. Menggantikan
**AutoHotkey** (sejak v0.1), **Beeftext** (sejak v0.2), dan **NetSpeedMeter** (sejak v0.3);
berikutnya **monitor file/folder dengan log terenkripsi**.

Status: **0.4.1** — hotkey global, transformasi clipboard, penyisipan teks bervariabel,
text expander (snippet), tombol panik Esc×5, monitor kecepatan jaringan (widget, riwayat,
grafik trend), aksi `run` program eksternal, picker cari aksi (Ctrl+Alt+P), bahasa UI
Inggris/Indonesia (`abdi.toml`), tray, autostart.

## Isi workspace

```
abdi/
├─ crates/core/    # logika murni (diuji): transformasi teks, format tanggal, variabel, parser hotkey, config, snippet, importer Beeftext, tombol panik, picker (entri + filter), bahasa UI (EN/ID), netmon (format/CSV/agregasi)
└─ crates/agent/   # biner `abdi.exe` (tray, hotkey global, clipboard, SendInput, keyboard hook, tombol panik, picker cari-aksi, sampler + widget + grafik jaringan) + biner `import-beeftext.exe`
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

Saat pertama dijalankan, Abdi membuat `%APPDATA%\abdi\abdi.toml` (pengaturan umum: bahasa UI,
bawaan Inggris), `%APPDATA%\abdi\hotkeys.toml` berisi 14 hotkey (termasuk picker) sesuai bahasa
yang dipilih, `%APPDATA%\abdi\snippets.toml` (text expander, kosong), dan
`%APPDATA%\abdi\netmon.toml` (monitor kecepatan jaringan). Riwayat kecepatan ada di
`%LOCALAPPDATA%\abdi\netmon\`, log di `%LOCALAPPDATA%\abdi\logs\`.

**Penting:** tutup AutoHotkey dan Beeftext sebelum menjalankan Abdi.
Dua program tidak bisa mendaftarkan hotkey yang sama; Abdi akan menampilkan daftar hotkey yang gagal.

## Menu tray

| Menu | Fungsi |
|---|---|
| Jeda hotkey | melepas semua hotkey sementara (tombol kembali normal di semua aplikasi) |
| Cari aksi… (Ctrl+Alt+P) | buka picker: daftar semua aksi, ketik untuk menyaring, Enter menjalankan |
| Muat ulang konfigurasi | baca ulang `hotkeys.toml`, `snippets.toml`, **dan** `netmon.toml` (sampler jaringan dijalankan ulang); bila ada galat, konfigurasi lama tetap dipakai |
| Edit hotkeys.toml | buka di Notepad |
| Buka folder konfigurasi | buka `%APPDATA%\abdi` di Explorer |
| Jalankan saat login | tulis/hapus `HKCU\...\Run` (tanpa hak admin) |
| Ekspansi otomatis (snippet) | nyalakan/matikan text expander tanpa keluar dari program |
| Rekam kecepatan jaringan | nyalakan/matikan perekaman riwayat kecepatan (menulis `enabled` di `netmon.toml`) |
| Widget kecepatan jaringan | tampilkan/sembunyikan widget kecepatan di layar |
| Grafik kecepatan jaringan… | buka jendela grafik trend unduh/unggah (1 jam … 30 hari atau rentang tanggal kustom) |
| Buka folder riwayat kecepatan | buka `%LOCALAPPDATA%\abdi\netmon` di Explorer |
| Tentang Abdi / Keluar | |

## Hotkey bawaan

| Hotkey | Fungsi |
|---|---|
| Ctrl+Alt+P | Buka picker — cari & jalankan semua aksi tanpa menghafal |
| Ctrl+Shift+U / L | HURUF BESAR / huruf kecil (teks di clipboard, lalu ditempel) |
| Ctrl+Shift+K | Title Case (kata kecil seperti "and", "of" tetap kecil; kata pertama selalu kapital) |
| Ctrl+Shift+8 / 9 | spasi → `_` / `_` → spasi |
| Ctrl+Shift+S | `snake_case` |
| Ctrl+Shift+P | `spasi → underscore` |
| Ctrl+Shift+7 | buang prefix path proyek (`D:\Proyek\contoh\`) |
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

## Monitor kecepatan jaringan (pengganti dasar NetSpeedMeter)

Kecepatan unduh/unggah saat ini, riwayat tersimpan per menit, dan grafik trend untuk rentang
waktu tertentu.

* **Widget** kecil selalu-di-atas (kanan atas, bisa diseret; posisi diingat):
  baris atas `↑ 942 Kbps` hijau lalu baris bawah `↓ 3,15 Mbps` biru (bawaan
  `download_first = false`, seperti NetSpeedMeter; set `true` untuk unduh di atas).
  Bawaan v0.3.2 **hanya angka** (tanpa grafik mini); `[widget] sparkline = true`
  menampilkan lagi sparkline 60 detik dan melebarkan kotak. Klik ganda → buka
  grafik; klik kanan → Grafik / Sembunyikan widget. Satuan bawaan **bit/s** desimal
  (`Kbps`/`Mbps`, seperti NetSpeedMeter); `unit = "bytes"` mengganti ke `KB/s`/`MB/s`.
* **Tooltip tray** menampilkan kecepatan saat ini (diperbarui tiap 2 detik).
* **Sumber angka**: `GetIfTable2` tiap detik; hanya adaptor fisik aktif yang dihitung
  (bit `HardwareInterface`), adaptor virtual/VPN (Tailscale, ZeroTier, OpenVPN, Wintun, TAP,
  Hyper-V, VMware, VirtualBox) dibuang; bisa dipilih manual `adapters = ["Wi-Fi"]`.
* **Riwayat**: CSV harian `%LOCALAPPDATA%\abdi\netmon\YYYY-MM-DD.csv`, satu baris per menit
  (`minute,down_bytes,up_bytes,down_peak_bps,up_peak_bps,samples`), retensi 90 hari
  (±55 KB/hari). Menit tanpa data (PC mati/sleep) menjadi gap di grafik, bukan nol.
* **Grafik** (tray → **Grafik kecepatan jaringan…**): chip 1 jam / 6 jam / 24 jam / 7 hari /
  30 hari / **Kustom…** (tanggal `YYYY-MM-DD`, dibatasi retensi). Dua garis (unduh biru, unggah
  hijau) pada sumbu Y bersama, area gap diarsir, ringkasan total / rata-rata / puncak. Bucket
  otomatis: 1 menit (≤2 jam), 5 menit, 15 menit, 1 jam, 1 hari.

```toml
# %APPDATA%\abdi\netmon.toml
enabled = true            # rekam riwayat (menu tray: "Rekam kecepatan jaringan")
interval_ms = 1000        # 500..5000
retention_days = 90
unit = "bits"             # "bits" (Mbps/Kbps) atau "bytes" (MB/s, KB/s)
adapters = "auto"         # atau ["Wi-Fi"]
exclude = "(?i)vpn|tailscale|zerotier|wintun|wireguard|tap|tun|hyper-v|vmware|virtualbox|loopback"

[widget]
show = true
download_first = false    # false = unggah di atas (seperti NetSpeedMeter), true = unduh di atas
opacity = 0.92
font_size = 9
sparkline = false         # false = hanya angka (bawaan); true = angka + grafik mini
download_color = "#3B82F6"
upload_color = "#10B981"
```

* Pengukuran hanya berjalan saat Abdi hidup — bila PC mati/sleep atau Abdi tidak di-autostart,
  grafik menunjukkan gap. Traffic VPN terhitung pada adaptor fisik yang dipakainya (tidak dobel
  hitung). Perubahan `adapters`/`interval_ms` berlaku setelah **Muat ulang konfigurasi**.
* Detail rancangan: [docs/desain-0.3.0-netmeter.md](docs/desain-0.3.0-netmeter.md).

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

## Picker — cari aksi tanpa menghafal

Tekan **Ctrl+Alt+P** (atau menu tray → **Cari aksi…**) → jendela kecil berisi daftar SEMUA
aksi Abdi yang aktif, lengkap dengan nama dan kombinasinya. Ketik untuk menyaring (substring
pada nama atau tombol), `↑`/`↓` memilih, **Enter menjalankan**. Menutup: `Esc`, menekan
Ctrl+Alt+P lagi, atau fokus pindah ke jendela lain.

* Aksi apa pun bisa dijalankan dari picker — termasuk aksi pribadi di `hotkeys.toml` seperti
  menjalankan alat khusus laptop. Yang perlu dihafal tinggal satu kombinasi.
* `name = "…"` (opsional) per hotkey = label di picker; tanpa `name`, label diturunkan dari
  aksinya (mis. `jalankan: alat.cmd -GetFanLevel`).
* Selama picker terbuka, text expander ditunda sementara agar ketikan di kotak filter tidak
  memicu ekspansi; dipulihkan otomatis saat jendela ditutup.
* Picker hanya menampilkan hotkey yang berhasil didaftarkan; saat hotkey dijeda, picker kosong.

## Bahasa antarmuka (abdi.toml)

Teks UI aplikasi (menu tray, dialog, picker, tombol panik, widget, jendela grafik) bawaan
**bahasa Inggris**. Untuk mengganti ke bahasa Indonesia, buka `%APPDATA%\abdi\abdi.toml`
lalu ubah:

```toml
lang = "id"
```

Perubahan berlaku setelah Abdi **dijalankan ulang** (label menu tray dibangun sekali saat
start). `hotkeys.toml` bawaan dibuat sesuai bahasa yang dipilih saat pertama kali; label
turunan aksi di picker (mis. `type: "…"` / `ketik: "…"`) mengikuti bahasa UI aktif.

* Yang diterjemahkan: semua teks UI di atas beserta pemberitahuan (dialog konfigurasi rusak,
  hotkey gagal didaftarkan, dsb.).
* Yang **tidak** diterjemahkan (bukan teks UI): pesan log `tracing`, detail pesan galat
  validasi dari core, dan komentar di dalam file config. Nilai `name` yang Anda tulis sendiri
  di `hotkeys.toml` ditampilkan apa adanya.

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

[[hotkey]]
keys = "Ctrl+Alt+R"
action = { type = "run", program = 'C:\Alat\alat.cmd', args = ["--cepat"] }
```

* Langkah pipeline: `upper lower title replace regex remove trim snake kebab camel pascal`.
* Variabel: `#{date:fmt}`, `#{time:fmt}`, `#{dateTime:fmt}`, `#{clipboard}`, `#{envVar:NAMA}`; tulis `##{` untuk literal `#{`.
* Token tanggal (sama dengan AutoHotkey): `yyyy yy MMMM MMM MM M dddd ddd dd d HH H hh h mm m ss s tt`; literal diapit `'...'`.
* Hotkey wajib memakai minimal Ctrl, Alt, atau Win.
* `name = "…"` (opsional) memberi label yang tampil di picker; tanpa itu label diturunkan dari aksi.
* Aksi `run` menjalankan program seperti Win+R (`.exe`, `.cmd`/`.bat`, dokumen terasosiasi,
  pintasan `.lnk`); `admin = true` meminta elevasi (UAC). Alat yang spesifik ke satu komputer
  (mis. kontrol hardware laptop tertentu) cukup ditulis di `hotkeys.toml` milik pengguna itu —
  tidak ada dalam aplikasi, sehingga Abdi tetap generik dan bisa dipakai siapa saja.

## Batasan yang perlu diketahui

* Aplikasi yang berjalan sebagai **Administrator** tidak menerima input yang disuntikkan agen biasa (UIPI). Abdi mencatatnya di log.
* Nama bulan/hari (`MMMM`, `dddd`) saat ini berbahasa Inggris; lokal Indonesia menyusul.
* Hotkey global menimpa pintasan aplikasi untuk kombinasi yang sama (Ctrl+Shift+C/D/A dll. dipakai browser dan editor). Gunakan menu "Jeda hotkey" atau ubah kombinasinya.
* Monitor kecepatan jaringan hanya merekam saat Abdi berjalan; `adapters = ["Nama"]` yang dipilih manual tidak lagi disaring regex `exclude`.

## Peta jalan

1. ✅ MVP-A: hotkey, transformasi clipboard, variabel, tray, autostart
2. ✅ Text expander (hook keyboard, matcher, importer Beeftext) → Beeftext dimatikan (v0.2.0)
3. ✅ Monitor kecepatan jaringan: widget, riwayat CSV per menit, grafik trend → NetSpeedMeter dimatikan (v0.3.0)
4. Modul `fsmon`: `notify` + log terenkripsi (X25519 + XChaCha20-Poly1305, kunci dibuka dengan password) + viewer
5. ✅ Picker cari-aksi; per-app exclude, UI editor, mode admin opsional (USN Journal, ETW)

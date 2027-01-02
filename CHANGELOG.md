# Changelog

Semua perubahan penting pada Abdi didokumentasikan di berkas ini.
Format mengikuti [Keep a Changelog](https://keepachangelog.com/id/1.1.0/);
penomoran versi mengikuti [SemVer](https://semver.org/lang/id/).

## [0.4.4] – 2027-01-02

### Keamanan
- Fixture uji migrasi diganti seluruhnya dengan data rekaan (email contoh, jalur
  `D:\Proyek\contoh\…`, teks generik); tidak ada lagi data pribadi di repositori.

### Dihapus
- Hotkey bawaan `Ctrl+Shift+7` (buang prefix jalur proyek) dikeluarkan dari ketiga templat
  bahasa: jalur spesifik satu komputer bukan tempatnya di aplikasi generik. Bawaan kini
  16 hotkey; pengguna yang memerlukannya bisa menambahkan sendiri di `hotkeys.toml`.

### Diperbaiki
- Label turunan aksi `run` kini mengenali pemisah jalur `\` maupun `/` di semua OS —
  sebelumnya di Linux/macOS label memuat jalur utuh karena `Path::file_name` hanya
  mengenali pemisah OS yang berjalan.

### Diubah
- Hotkey bawaan `Ctrl+Shift+P` — sebelumnya duplikat persis dari `Ctrl+Shift+8`
  (spasi → underscore; label "keep case" menyesatkan karena `replace` tidak mengubah
  huruf) — diganti menjadi aksi **Pascal Case**, melengkapi `Ctrl+Shift+S` (snake_case).
- Dokumentasi: contoh hotkey README tidak lagi memakai kombinasi yang bentrok dengan
  bawaan (`Ctrl+Alt+T` dipakai stopwatch → contoh kini `Ctrl+Alt+N`), butir peta jalan
  picker dipisah dari rencana yang belum ada (per-app exclude, UI editor, mode admin),
  dan struktur workspace di BUILDING kini mencantumkan `crates/plugin-contoh`.

## [0.4.3] – 2027-01-02

### Ditambah
- **Dialog Pengaturan** (menu tray → "Pengaturan…"): bahasa UI (en/id/zh), widget kecepatan
  (tampilkan, unggah di atas, sparkline, ukuran font, opasitas), monitor jaringan (rekam
  riwayat, interval sampel, retensi, satuan bits/bytes), serta pintasan membuka
  `hotkeys.toml` dan `snippets.toml` di Notepad. Validasi rentang inline; galat → dialog
  berbahasa aktif, file tidak ditulis. Desain: `docs/desain-0.4.3-settings.md`.
- Menu tray **"Mulai ulang"**: restart sekali klik — instans baru menunggu instans lama
  melepas singleton (maks ~4 detik) sehingga tidak pernah muncul "Abdi sudah berjalan".
- Dialog **Tentang Abdi** kini mencantumkan pemelihara: ariadie (github.com/ariadie).
- `patch_toml_keys` di core: penulisan config presisi per baris — komentar pengguna dan
  kunci yang tidak dikelola dialog tetap utuh; kunci tidak ada/ambigu → galat, bukan ditulis.

### Diubah
- Urutan muat-ulang penuh diekstrak menjadi `reload_all()` dan kini dipakai bersama oleh
  menu "Muat ulang konfigurasi" dan tombol Terapkan dialog Pengaturan.

## [0.4.2] – 2027-01-02

### Ditambah
- Bahasa UI **Tionghoa Sederhana** (简体中文): `lang = "zh"` di `abdi.toml`, lengkap dengan
  `hotkeys.toml` bawaan berbahasa Mandarin (17 hotkey) dan label turunan picker.
- Tombol fungsi **F1–F24 boleh dipakai tanpa modifier** (`keys = "F6"`); huruf, digit, dan
  tombol lain tetap wajib minimal Ctrl/Alt/Win agar tidak menelan pengetikan biasa.
  `hotkeys.toml` bawaan kini menyertakan contoh aktif `F9` → picker (17 hotkey bawaan).
- **Stopwatch timer**: aksi `timer` per `id` (`op = "start"` / `"stop"`) — tombol stop
  menyisipkan durasi `mm:ss` (menjadi `h:mm:ss` bila ≥ 1 jam) di posisi kursor; pasangan
  bawaan `Ctrl+Alt+T` / `Ctrl+Alt+Y`.
- **Subsistem plugin eksternal** (Tingkat 1 — subprocess): program `.exe` apa pun bicara
  JSON-lines via stdio, didaftarkan lewat `plugins.toml`; dapat menyumbang baris data
  widget dan aksi yang masuk picker; plugin contoh baterai (`abdi-plugin-contoh.exe`)
  ikut dibangun.
- **Toast umpan balik** kecil di pojok layar untuk hasil aksi (timer mulai/ulang/stop,
  eksekusi plugin) — tanpa dialog, tanpa mengambil fokus.

### Diubah
- Biner utilitas impor combo di-rename menjadi **`import-combos.exe`** (nama lama biner
  memuat nama aplikasi pihak ketiga); modul core pendamping ikut di-rename (`combos`).
- Seluruh README, BUILDING, dokumen desain, dan komentar kode tidak lagi menyebut nama
  aplikasi pihak ketiga; pesan UI "hotkey gagal didaftarkan" kini generik di ketiga bahasa.
- Berkas referensi pribadi di folder `legacy/` dipindah keluar repositori (folder
  `abdi-legacy-privat` di samping repo); folder `legacy/` masuk `.gitignore`.

## [0.4.1] – 2026-12-27
- Bahasa UI: bawaan **Inggris**, dapat diganti ke **Indonesia** lewat `lang = "id"` di
  `abdi.toml` (berlaku setelah aplikasi dijalankan ulang); `hotkeys.toml` bawaan dibuat
  sesuai bahasa pilihan.

## [0.4.0] – 2026-12-27
- **Picker cari aksi** (Ctrl+Alt+P): daftar semua aksi aktif, filter dengan mengetik,
  Enter menjalankan; label turunan per aksi per bahasa.
- Aksi `run`: menjalankan program eksternal seperti Win+R (`.exe`, `.cmd`/`.bat`,
  dokumen terasosiasi, pintasan `.lnk`) dengan `args` dan `admin = true` (UAC).

## [0.3.2] – 2026-12-26
- Widget kecepatan bawaan **hanya angka** (`[widget] sparkline = false`); sparkline 60
  detik dapat diaktifkan kembali lewat konfigurasi.

## [0.3.1] – 2026-12-26
- Urutan baris widget dapat diatur lewat `[widget] download_first` (bawaan: unggah di atas).

## [0.3.0] – 2026-12-26
- **Monitor kecepatan jaringan**: widget selalu-di-atas, tooltip tray, riwayat CSV harian
  per menit (retensi 90 hari), dan grafik trend (1 jam – 30 hari + rentang tanggal kustom,
  bucket otomatis, ringkasan total/rata-rata/puncak). Adaptor fisik saja; virtual/VPN
  dibuang lewat regex `exclude`.

## [0.2.1] – 2026-12-26
- **Tombol panik Esc×5**: menekan-lepas Esc 5× (<1 detik antar-tekan) → dialog konfirmasi →
  menghentikan semua aplikasi berjendela untuk lepas dari kondisi hang; shell dan proses
  latar belakang dijaga.

## [0.2.0] – 2026-12-25
- **Text expander**: hook keyboard low-level, kata kunci → teks (ekspansi *instant*,
  case-insensitive, hanya di awal kata), saklar dari menu tray, dan utilitas
  `import-combos` untuk migrasi combo dari berkas ekspor `comboList.json` aplikasi lain.

## [0.1.0] – 2026-12-25
- MVP awal: hotkey global, transformasi clipboard (pipeline `upper lower title replace
  regex remove trim snake kebab camel pascal`), penyisipan teks dengan variabel
  (`#{date}`, `#{clipboard}`, `#{envVar}`, dst.), tray, dan autostart.

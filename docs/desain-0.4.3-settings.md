# Desain 0.4.3 — Dialog Pengaturan

## 1. Prinsip

**TOML tetap satu-satunya sumber kebenaran.** Dialog pengaturan tidak menyimpan state
terpisah; ia hanya *membaca* dan *menulis* file config yang sudah ada. Karena itu:

* tidak ada skema config kedua yang bisa saling bertentangan;
* kunci yang tidak dikelola dialog (warna, `exclude`, plugin, snippet) tetap utuh;
* pengguna tingkat lanjut tetap bisa mengedit file langsung — dialog hanyalah jalan pintas.

Penulisan nilai memakai [`patch_toml_keys`](../crates/core/src/config.rs): penggantian
baris `kunci = nilai` secara presisi, **komentar dan kunci lain tidak tersentuh**. Bila
kunci tidak ditemukan atau ambigu, tulis dibatalkan dan dialog menampilkan galat — file
tidak pernah setengah jadi.

## 2. Cakupan dialog (hal-hal pokok)

| Kelompok | Kontrol | Kunci tujuan |
|---|---|---|
| Umum | dropdown bahasa (en/id/zh) | `abdi.toml` → `lang` |
| Widget kecepatan | checkbox tampilkan, unggah-di-atas, sparkline; edit ukuran font, opasitas | `netmon.toml` → `show`, `download_first`, `sparkline`, `font_size`, `opacity` |
| Monitor jaringan | checkbox rekam; edit interval, retensi; dropdown satuan | `netmon.toml` → `enabled`, `interval_ms`, `retention_days`, `unit` |
| Tombol cepat | Edit hotkeys.toml… / Edit snippets.toml… | buka Notepad |

Di luar cakupan (tetap lewat file): `adapters`, `exclude`, warna, opacity plugin, hotkey
dan snippet (editor hotkey = kerjaan besar tersendiri; lihat §6).

## 3. Validasi

* angka: font 6–32 pt, opasitas 0,2–1,0, interval 500–5000 ms, retensi 1–365 hari;
  koma desimal diterima (lokal Indonesia) dan dinormalkan ke titik.
* galat → `MessageBox` bertema bahasa aktif, file **tidak** ditulis.

## 4. Alur terapkan

1. Dialog menulis `abdi.toml` dan `netmon.toml` (patch presisi) lalu menutup diri.
2. Dialog menandai permintaan (`take_apply_request`) — loop utama (thread yang sama
   dengan widget/tray, sesuai aturan jendela abdi) menjalankan **satu** urutan reload
   yang sama persis dengan menu "Muat ulang konfigurasi" (kini diekstrak menjadi
   `reload_all()`): hotkey, snippet, netmon (sampler dihidupkan ulang, widget
   diperbarui), plugin.
3. Bahasa UI baru berlaku setelah restart (label dialog menyebutkannya; menu tray
   dibangun sekali saat start — perilaku lama sengaja dipertahankan).

## 5. Teknis

* Pola jendela mengikuti dialog rentang kustom grafik (`chart.rs`): kelas sendiri +
  kontrol anak Win32 + state di `GWLP_USERDATA`, sadar DPI lewat `gdi::scale_of`.
* Satu instance: flag atomik; dibuka lagi → `SetForegroundWindow`.
* Semua teks lewat tabel `Texts` (EN/ID/ZH) — ±21 string baru.
* Dialog dibuka dari menu tray baru **"Pengaturan…"**.

## 6. Yang sengaja tidak masuk 0.4.3

* Editor hotkey dengan tombol capture (butuh hook dialog + deteksi konflik) — kandidat
  desain terpisah.
* First-run wizard.
* Per-app exclude untuk expander (sudah ada di roadmap picker).

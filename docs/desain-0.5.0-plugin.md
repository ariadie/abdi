# Desain Abdi 0.5.0 (nomor final mengikuti ritual rilis) — Plugin eksternal Tingkat 1

Status: **diimplementasikan (v1, non-admin)** · lanjutan analisis
[desain-modul-timer.md](desain-modul-timer.md) §3–§3a (kapan plugin penting; model TC)

## 1. Masalah dan tujuan

Dua kebutuhan nyata yang tidak bisa dijawab modul internal + config:

1. **Widget** saat ini hanya up/down — ingin ada plugin (mis. pembaca suhu) yang
   menampilkan datanya di **widget yang sama dengan layout tertentu**.
2. **OmenHwCtl** hari ini tergantung di path luar lewat aksi `run`: UAC tiap tekan,
   output harus dibaca lewat jendela `cmd /K`, tidak ada jalur balik ke Abdi — ingin
   menjadi **plugin yang ditempelkan ke Abdi**.

## 2. Keputusan tingkat: subprocess (Tingkat 1), bukan dylib (Tingkat 2)

* **Kebutuhan admin memaksa**: WMI `root\wmi` (OmenHwCtl, thermal zone ACPI) menolak
  tanpa elevasi — dibuktikan di mesin ini (`MSAcpi_ThermalZoneTemperature` →
  `Access denied`). DLL tidak bisa meng-elevasi host-nya; proses anak bisa
  (ShellExecuteEx `runas`) → jalur v1b §8.
* `panic = abort`: proses adalah satu-satunya batas isolasi yang nyata.
* Properti "pembuat cukup memberikan binary" tetap terpenuhi — bahasa plugin bebas.

## 3. Protokol v1 — JSON-lines via stdio

Satu pesan = **satu baris** JSON. Urutan: plugin start → tulis **handshake** → (bila ada
`data`) tulis sampel berkala → Abdi bisa menulis permintaan `exec` kapan saja.

```
plugin → {"v":1,"id":"batt","name":"Battery","data":{"period_ms":5000,
           "fields":[{"key":"batt","label":"Battery","unit":"%","decimals":0,"color":"#F59E0B"}]},
         "actions":[{"id":"detail","label":"Battery detail"}]}
plugin → {"sample":{"batt":100}}                      (tiap period_ms)
abdi   → {"exec":{"id":"detail","rid":7}}
plugin → {"exec_reply":{"rid":7,"ok":true,"text":"AC plugged in, 100%"}}
```

Aturan: stdin EOF = sinyal keluar bagi plugin; sampel memuat semua field (kunci hilang →
barisnya hilang sementara dari widget); id = `a-z0-9_-` maks 32; period 250..60000;
field 1..=8; warna `#RRGGBB` atau kosong. Validasi handshake hidup di
`core/src/plugin.rs` (teruji) supaya plugin bocor tidak bisa mengacaukan state agent.
Kontrak tampilan: **Abdi menjalankan plugin dengan `CREATE_NO_WINDOW`** — plugin tidak
boleh membuat jendela sendiri; komunikasi murni pipa stdio.

## 4. Arsitektur agent (`agent/src/plugins.rs`)

* **Satu thread supervisor per plugin**: spawn proses (stdin/stdout piped), baca
  handshake secara sinkron, daftarkan aksi + saluran exec, lalu melayani permintaan
  `exec` (tulis ke stdin, catat `rid` → saluran balasan).
* **Thread pembaca** (anak supervisor): `sample` → baris `PluginShared` (snapshot widget);
  `exec_reply` → dikirim ke peminta lewat peta `rid`.
* Plugin mati → baris widget dibersihkan, aksi didegister, log `warn`, respawn 30 detik.
  `Muat ulang konfigurasi` → `stop_all()` (kill semua) + spawn daftar baru + rebuild picker.
* `exec()` timeout 5 detik → toast hijau (ok) / kuning (gagal/timeout/tak tersedia).
* Konkurensi murni std (`mpsc` + `Mutex` + `OnceLock` + `Condvar`) — tanpa tokio/dep baru
  (kecuali `serde_json` yang memang sudah ada di core).

## 5. Widget

`PluginShared::snapshot()` dipakai thread paint: satu baris `label nilai` per field di
bawah kecepatan (font sama dengan baris kecepatan, warna dari spec field). `WM_TIMER`
(1 dtk) memeriksa jumlah baris dan mengubah tinggi/lebar kotak (`desired_size` menghitung
baris plugin; lebar terlebar dari teks baris plugin di mode tanpa sparkline).

## 6. Config

* `%APPDATA%\abdi\plugins.toml`: `[[plugin]] path/admin/enabled`; maks 8 plugin, path
  unik; bawaan dibuat saat start (semua contoh dikomentari — path mesin tidak pernah
  masuk kode/default, konsisten dengan aturan "Abdi generik").
* Aksi plugin dirujuk dari `hotkeys.toml`: `action = { type = "plugin", plugin = "batt",
  id = "detail" }`; aksi yang tidak diikat hotkey **tetap masuk picker** (tanpa tombol).

## 7. Plugin contoh: `abdi-plugin-contoh` (masuk repo)

Baterai via `GetSystemPowerStatus` — nyata, tanpa admin: field `batt` (amber) + aksi
`detail` ("AC plugged in, 100%"). ±110 baris Rust (std + `serde_json`) — sekaligus
**template pembuatan plugin** untuk siapa pun.

## 8. v1b — Admin (rancangan; belum dibangun)

`admin = true` di `plugins.toml` → Abdi membuat named pipe `\\.\pipe\abdi-plugin-<id>`,
menjalankan plugin via ShellExecuteEx `runas` (**satu UAC per boot**) dengan nama pipe
sebagai argumen; plugin yang elevated connect ke pipe (arah non-admin → elevated
diizinkan pada kernel objects) dan protokol yang sama mengalir di atas pipe.

* Use case langsung: plugin suhu/fan pembungkus **OmenHwCtl** — sampling berkala tanpa
  UAC per tekan; `SetFanLevel` juga tanpa dialog tambahan.
* Pembungkus OmenHwCtl bersifat machine-specific → **di luar repo Abdi**; Abdi tetap
  generik. setelah v1b, entri `run` lama bisa dipensiunkan.

## 9. Keputusan

1. Tingkat 1 (subprocess) sekarang; Tingkat 2 (dylib in-process) ditolak — admin, ABI,
   isolasi (§2 dan desain-modul-timer.md §3a).
2. Layout widget v1 = daftar field (label/unit/decimals/color); layout bebas menyusul
   hanya bila ada kebutuhan nyata kedua.
3. Plugin contoh (baterai) masuk repo karena generik; pembungkus OmenHwCtl di luar repo.
4. Tanpa file manifest: plugin mendeklarasikan diri lewat handshake (drop-in seperti TC,
   tanpa registrasi INI).

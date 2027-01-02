# Membangun Abdi

Panduan membangun, menguji, dan menjalankan Abdi dari kode sumber di Windows 11.
Untuk gambaran fitur dan cara pakai, lihat [README.md](README.md).

## Prasyarat

| Perangkat | Keterangan |
|---|---|
| Windows 11 | Crates `agent` memakai API Win32 (tray, hotkey global, clipboard, SendInput) dan **tidak** dibangun untuk OS lain |
| Rust via rustup | Toolchain `stable-x86_64-pc-windows-msvc` |
| Visual Studio Build Tools | Workload **Desktop development with C++** (menyediakan `link.exe` MSVC) |
| Git (opsional) | Untuk meng-clone repositori |

Instalasi toolchain dari nol:

```powershell
winget install Rustlang.Rustup
rustup default stable-x86_64-pc-windows-msvc
```

Bila rustup menunjuk VS Build Tools yang belum ada, unduh dari
<https://visualstudio.microsoft.com/downloads/> (bagian *Build Tools for Visual Studio*),
centang workload *Desktop development with C++*.

Verifikasi (versi yang dipakai saat dokumen ini ditulis: rustc/cargo **1.100.0**):

```powershell
rustc --version
cargo --version
```

## Struktur workspace

```
abdi/
├─ Cargo.toml          # workspace: edition 2021, profile.release (thin LTO, strip, panic=abort)
├─ crates/core/        # abdi-core : logika murni lintas-platform (transform teks, tanggal,
│                      #   variabel, parser hotkey, config) — tanpa I/O Windows
├─ crates/agent/       # abdi-agent: biner `abdi.exe` (tray, hotkey, clipboard, SendInput)
│                      #   dependensi Windows-only: tray-icon, global-hotkey, arboard, windows-sys
└─ crates/plugin-contoh/  # abdi-plugin-contoh: plugin eksternal contoh (data baterai untuk
                          #   widget + aksi detail; JSON-lines via stdio) — ikut `cargo build`
```

`core` disengaja murni agar bisa diuji cepat tanpa jendela/registry; semua
sentuhan OS dikumpulkan di `agent`.

## Membangun

Semua perintah dijalankan dari root repositori.

```powershell
# Build dev (debug) — hasil: D:\cargo-target\abdi\debug\abdi.exe (~7 MB)
cargo build

# Build rilis — hasil: D:\cargo-target\abdi\release\abdi.exe (~2,3 MB)
cargo build --release
```

### Target build di luar folder mirror Google Drive

Folder repositori ini ikut disinkronkan Google Drive, sedangkan `target/` berukuran
>1 GB dan berubah setiap kompilasi. Karena itu `.cargo/config.toml` di root proyek
mengarahkan Cargo ke luar Drive:

```toml
[build]
target-dir = "D:/cargo-target/abdi"
```

Semua `target\...` di dokumen ini berarti `D:\cargo-target\abdi\...` pada mesin ini.
Cargo membaca `.cargo/config.toml` otomatis (berlaku juga untuk `cargo test`,
`rust-analyzer`, dan VS Code), jadi tidak perlu variabel lingkungan. Alternatif
sementara per-shell: `$env:CARGO_TARGET_DIR = "D:/cargo-target/abdi"`; untuk semua
proyek: variabel pengguna `CARGO_TARGET_DIR`. Bila D: penuh, ubah path di
`.cargo/config.toml` (mis. ke `C:/cargo-target/abdi`) — direktori tidak harus di D:.
Ingat: path exe di autostart (lihat bagian *Menjalankan*) harus ikut diperbarui bila
`target-dir` berubah.

| Artefak | Ukuran | Catatan |
|---|---|---|
| `D:\cargo-target\abdi\debug\abdi.exe` | ~7 MB | untuk pengembangan; lebih lambat |
| `D:\cargo-target\abdi\release\abdi.exe` | ~2,3 MB | dipakai untuk pemakaian harian & autostart |
| `D:\cargo-target\abdi\release\import-combos.exe` | ~300 KB | utilitas impor combo text expander (`comboList.json`) → `snippets.toml` |

Waktu build kasar di laptop kelas menengah: release bersih ±1 menit,
inkremental ±20 detik.

> **Penting:** tutup Abdi yang sedang berjalan sebelum `cargo build`.
> Linker tidak bisa menimpa `abdi.exe` yang terkunci → galat
> `Access is denied (os error 5)`.

```powershell
taskkill /IM abdi.exe /F     # bila perlu
cargo build --release
```

## Menguji

```powershell
cargo test -p abdi-core   # tes logika inti (73 tes; cepat, tanpa UI)
cargo test                # seluruh workspace (+4 tes di agent; 1 diabaikan)
```

Tes di `core` antara lain mengunci perilaku pipeline bawaan dan migrasi
combo — `tests/migration.rs` memakai berkas ekspor JSON asli sebagai
fixture; ada juga tes tombol panik Esc×5 (`panic.rs`) dan tes netmon
(`netmon.rs`: format bit/byte per detik, CSV harian, bucket & agregasi, gap, sumbu,
rentang, `patch_enabled`). Di `crates/agent/src/netstore.rs` ada tes untuk
`netmon.toml` (bawaan, validasi, `unit` bits/bytes) serta tulis/baca/prune CSV.
Bila Anda mengubah pipeline/snippet bawaan, perbarui juga asersi tes tersebut.

## Menjalankan

```powershell
D:\cargo-target\abdi\release\abdi.exe
```

Saat pertama dijalankan Abdi membuat:

| Artefak | Lokasi |
|---|---|
| Konfigurasi hotkey | `%APPDATA%\abdi\hotkeys.toml` |
| Snippet text expander | `%APPDATA%\abdi\snippets.toml` |
| Konfigurasi monitor jaringan | `%APPDATA%\abdi\netmon.toml` |
| Riwayat kecepatan (CSV harian) | `%LOCALAPPDATA%\abdi\netmon\YYYY-MM-DD.csv` |
| Posisi/visibilitas widget | `%LOCALAPPDATA%\abdi\netmon\state.toml` |
| Log harian (rolling) | `%LOCALAPPDATA%\abdi\logs\abdi.log.YYYY-MM-DD` |

Verifikasi runtime lewat log: cari `Abdi <versi> mulai`,
`expander: N snippet aktif (ekspansi on)`, `keyboard hook terpasang`, `netmon: sampler mulai`,
dan `netmon: N adaptor dipantau`.

Abdi berjalan sebagai ikon tray. Klik kanan ikon untuk: jeda hotkey, muat
ulang konfigurasi, ekspansi otomatis (snippet), edit `hotkeys.toml`, dan
**Jalankan saat login** (menulis/
menghapus nilai `Abdi` di `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`
dengan path exe yang sedang berjalan — tanpa hak admin).

Bila Anda membangun ulang ke lokasi yang sama, autostart tidak perlu diubah;
bila membangun dari exe debug lalu beralih ke release, perbarui nilai tersebut
via menu tray atau:

```powershell
reg add "HKCU\Software\Microsoft\Windows\CurrentVersion\Run" /v Abdi /t REG_SZ /d "D:\cargo-target\abdi\release\abdi.exe" /f
```

## Distribusi (portable)

Abdi adalah satu file exe tanpa installer dan tanpa dependensi runtime tambahan:

1. Salin `D:\cargo-target\abdi\release\abdi.exe` ke mesin/lokasi tujuan.
2. Jalankan sekali → `hotkeys.toml` bawaan dibuat otomatis (16 hotkey sesuai bahasa pilihan).
3. Sesuaikan `hotkeys.toml` dan `snippets.toml` (impor combo aplikasi text expander lain bila ada:
   `import-combos "<folder-data-aplikasi-asal>\comboList.json" -o "%APPDATA%\abdi\snippets.toml"`), lalu pilih
   "Jalankan saat login" dari tray.

Konfigurasi dan log **tidak** ikut terkopot ke folder exe, jadi mengganti exe
tidak menghapus konfigurasi.

## Troubleshooting

| Gejala | Sebab & penanganan |
|---|---|
| `Access is denied (os error 5)` saat build | `abdi.exe` masih berjalan (file terkunci). `taskkill /IM abdi.exe /F` lalu build lagi |
| `link.exe not found` | VS Build Tools + workload C++ belum terpasang |
| Saat start: "Sebagian hotkey gagal didaftarkan" | Kombinasi tombol dipegang aplikasi lain yang juga memakai hotkey global. Tutup aplikasinya, lalu tray → "Muat ulang konfigurasi". Daftar hotkey yang gagal ada di log harian |
| Dialog "Abdi sudah berjalan" | Instance kedua ditolak oleh singleton (`Local\Abdi.Agent.Singleton`). Gunakan instance yang ada |
| Hotkey tidak bereaksi di aplikasi tertentu | Aplikasi itu berjalan sebagai Administrator (UIPI memblokir input yang disuntikkan agen biasa). Jalankan Abdi sebagai admin bila memang perlu |
| Konfigurasi salah, Abdi jalan tanpa hotkey | Perbaiki `hotkeys.toml`, lalu tray → "Muat ulang konfigurasi"; galat parse tercatat di log |

## Catatan build lanjutan

- `Cargo.lock` di-commit — build reproducible; perbarui dengan `cargo update` secara sadar.
- Profil release (`Cargo.toml` workspace): `lto = "thin"`, `codegen-units = 1`,
  `strip = true`, `panic = "abort"` — jangan diubah tanpa alasan ukuran/performa.
- Cross-compile ke non-Windows tidak didukung untuk `abdi-agent`
  (dependensi `[target.'cfg(windows)']`); `abdi-core` sendiri lintas-platform.
- Belum ada `rust-toolchain.toml`; toolchain mengikuti default rustup mesin.

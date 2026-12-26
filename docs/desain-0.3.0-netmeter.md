# Desain Abdi 0.3.0 — Pengganti dasar Net Speed Meter

Status: **diimplementasikan di 0.3.0** · Rilis: **0.3.0**

## 1. Tujuan

Abdi 0.3.0 mengambil alih tiga fungsi dasar **NetSpeedMeter Plus** (ZeroByte, Microsoft Store —
terpasang di mesin ini sebagai `4789ZeroByte.NetSpeedMeter_6.0.2.0`, trial/pra-bayar):

1. **Menampilkan kecepatan saat ini** — unduh (download) dan unggah (upload) diperbarui tiap
   detik, dalam **bit/s** bawaan (desimal: Kbps/Mbps/Gbps, seperti NetSpeedMeter) atau byte/s
   opsional (`unit = "bytes"` → KB/s/MB/s, basis 1024). Nilai internal selalu byte.
2. **Menyimpan data kecepatan** secara otomatis, hemat ruang, tahan crash, dengan retensi.
3. **Menampilkan grafik trend** unduh/unggah untuk rentang waktu yang diminta
   (1 jam / 6 jam / 24 jam / 7 hari / 30 hari / tanggal kustom).

Sifat yang dipertahankan dari Abdi: satu exe kecil tanpa installer, tanpa dependensi runtime,
tanpa hak admin, data lokal, konfigurasi berupa file teks yang bisa disunting.

**Bukan lingkup 0.3.0** (boleh menyusul): ambang alarm kecepatan, tema/posisi multi-monitor,
layout dua-baris yang bisa diatur, fade saat idle, sembunyi di fullscreen, statistik per-aplikasi,
toolbar di taskbar (DeskBand/COM), widget grafik mini di taskbar.

## 2. Kondisi nyata mesin ini (dasar keputusan filter)

```
Nama                        Deskripsi                                 Status        ifIndex
Wi-Fi                       Intel(R) Wi-Fi 6E AX210 160MHz            Up            4
Tailscale                   Tailscale Tunnel                          Up            10   (virtual, 108 KB rx)
ZeroTier One [8bd5…]        ZeroTier Virtual Port                     Up            14   (virtual)
OpenVPN Connect DCO Adapter OpenVPN Data Channel Offload             Disconnected  15
Local Area Connection 2     Wintun Userspace Tunnel                   Disconnected  13
Ethernet / Ethernet 3       Realtek GbE (built-in & USB)              Disconnected  19/25
```

Karena itu filter adaptor **harus** mengabaikan antarmuka virtual/VPN yang berstatus `Up`,
kalau tidak traffic Tailscale/ZeroTier ikut terhitung (dobel hitung dengan Wi-Fi) dan menunjukkan
kecepatan palsu saat VPN aktif.

## 3. Sumber data kecepatan (Win32)

`GetIfTable2()` dari `iphlpapi.dll` (Windows Vista+, tanpa hak admin, sama sumbernya dengan
`Get-NetAdapterStatistics` dan Task Manager). Sudah tersedia di `windows-sys 0.59` yang
dipakai Abdi sekarang — cukup menambah fitur crate:

```toml
windows-sys = { version = "0.59", features = [
  # yang sudah ada …
  "Win32_NetworkManagement_IpHelper",  # GetIfTable2, FreeMibTable
  "Win32_NetworkManagement_Ndis",      # IF_OPER_STATUS, NET_LUID_LH
  "Win32_Graphics_Gdi",                # gambar widget & grafik
  "Win32_System_LibraryLoader",        # GetModuleHandleW (hInstance)
  "Win32_UI_HiDpi",                    # SetProcessDpiAwarenessContext / GetDpiForWindow
] }
```

`MIB_IF_ROW2` per antarmuka memuat `InOctets`/`OutOctets` (u64, kumulatif sejak boot),
`OperStatus`, `InterfaceAndOperStatusFlags._bitfield` (bit 0 = HardwareInterface),
`Alias` dan `Description` (UTF-16 `[u16; 257]`), `Type`, `ReceiveLinkSpeed`/`TransmitLinkSpeed`.

### 3.1 Penyaringan adaptor (mode `adapters = "auto"`, bawaan)

Ikut dihitung bila **semua** syarat benar:
- `OperStatus == IfOperStatusUp` (1),
- `InterfaceAndOperStatusFlags._bitfield & 1 != 0` (HardwareInterface → membuang Wintun,
  Tailscale, ZeroTier, TAP, loopback),
- `Type` bukan loopback (24) / tunnel (131),
- `Alias` dan `Description` tidak cocok dengan regex `exclude` (bawaan:
  `(?i)vpn|tailscale|zerotier|wintun|wireguard|tap|tun|hyper-v|vmware|virtualbox|loopback`).

Alternatif yang didukung: `adapters = ["Wi-Fi"]` (hanya alias itu) — untuk pengguna yang ingin
satu kartu saja. Konsekuensi penting: traffic VPN yang lewat Wi-Fi tetap terhitung pada Wi-Fi
sebagai byte terenkripsi, tanpa dobel hitung.

Sudah diverifikasi di mesin ini (`Get-NetAdapter | select HardwareInterface,Virtual`):
`HardwareInterface = True` hanya untuk Wi-Fi dan Ethernet (fisik); Tailscale, ZeroTier,
OpenVPN, Wintun, dan Bluetooth = `False`/`Virtual = True`. Jadi bit itu cukup untuk membuang
adaptor virtual; regex `exclude` tetap dipasang sebagai jaring pengaman bila driver lain
melaporkan bit berbeda.

### 3.2 Sampling

- Thread sampler sendiri (`net.rs`), tick tetap **1 detik** (`interval_ms`, 500–5000).
- Setiap tick: `GetIfTable2`, jumlahkan `InOctets`/`OutOctets` semua antarmuka terpilih,
  hitung delta terhadap baseline tick sebelumnya, bagi dengan `elapsed` dari `Instant`
  (`bps = delta * 1000 / elapsed_ms`), lalu `FreeMibTable`.
- **Baseline per antarmuka** (kunci = LUID): antarmuka baru muncul → simpan baseline-nya,
  kontribusi tick itu 0 (tidak ada lonjakan dari counter historis). Antarmuka hilang → buang
  baseline-nya. Counter mundur (reset/driver reload) → kontribusi 0 + baseline baru.
- **Gap/sleep**: bila `elapsed_ms > 3 × interval_ms` (PC baru bangun dari sleep, hibernate,
  atau thread tersendat), tick dilewati sebagai gap — baseline diperbarui, tidak dihitung.
  Ini mencegah "lonjakan raksasa" akibat waktu tidur yang terbaca sebagai satu tick.
- Tick pertama setelah start selalu 0 (hanya baseline).
- Thread berhenti lewat `AtomicBool`; saat `Keluar` ia di-join dan menit berjalan di-flush.

Nilai "saat ini" (unduh/unggah dalam B/s; dikonversi saat ditampilkan sesuai `unit`) disimpan di `Latest` (dua `AtomicU64`) plus **ring buffer
60 detik terakhir** (`Mutex<Ring>`), dibaca oleh widget dan tooltip tray di thread utama.

## 4. Penyimpanan riwayat

### 4.1 Keputusan: CSV harian, agregasi per menit

| Opsi | Alasan ditolak/diterima |
|---|---|
| SQLite (rusqlite) | menerima: query mudah; ditolak: dependensi + ukuran exe membengkak, di luar gaya Abdi |
| Sampel 1 detik ke disk | ditolak: ±700 KB/hari, ±250 MB/tahun, tidak perlu |
| Biner per menit | hemat (~23 KB/hari) tapi tidak bisa diperiksa manusia |
| **CSV per menit, satu file per hari** | **diterima**: ±55 KB/hari (±5 MB untuk 90 hari), bisa dibaca/diedit/di-`grep`, tulis append 1 baris/menit, tahan crash |

Lokasi: `%LOCALAPPDATA%\abdi\netmon\YYYY-MM-DD.csv` (tanggal lokal). Data tidak pernah keluar
dari mesin; tidak ikut Google Drive/OneDrive.

```
# abdi netmon v1 interval_ms=1000
minute,down_bytes,up_bytes,down_peak_bps,up_peak_bps,samples
00:00,7340032,1048576,2140000,412000,60
00:01,1204402,98304,512000,48000,60
```

- Satu baris = satu menit **lengkap** (ditulis saat menit berganti; juga saat agen berhenti
  normal bila sudah ada sampel). Crash/listrik mati kehilangan ≤ 60 detik terakhir.
- `down_bytes`/`up_bytes` = total byte pada menit itu; `*_peak_bps` = puncak ke-1-detik;
  `samples` = jumlah tick valid; `interval_ms` di header agar laju rata-rata selalu bisa dihitung:
  `avg_bps = bytes / (samples × interval_ms / 1000)`.
- Baris atau header rusak (mis. terpotong saat crash) dilewati saat dibaca; file tidak pernah
  dianggap gagal total.
- Menit tanpa sampel (PC mati/sleep) = baris tidak ada → dibaca sebagai **gap**, bukan nol
  (grafik tidak menggambar garis melewati gap).

### 4.2 Retensi

- `retention_days` (bawaan 90): file `YYYY-MM-DD.csv` yang lebih tua dihapus saat start dan
  saat berganti hari lokal. Hari ini tidak pernah dihapus.
- Estimasi disk: ±55 KB/hari · 30 hari ±1,6 MB · 90 hari ±5 MB · 1 tahun ±20 MB.

### 4.3 State runtime terpisah dari konfigurasi

Konfigurasi (`%APPDATA%\abdi\netmon.toml`) tidak pernah ditulis ulang oleh agen, jadi komentar
pengguna aman. Posisi widget dsb. disimpan di `%LOCALAPPDATA%\abdi\netmon\state.toml`
(`widget_x`, `widget_y`, `widget_visible`).

## 5. Konfigurasi `netmon.toml`

Dibuat otomatis saat pertama jalan (seperti `hotkeys.toml`/`snippets.toml`):

```toml
# Abdi - monitor kecepatan jaringan
enabled = true            # rekam riwayat kecepatan (widget & tooltip tetap hidup)
interval_ms = 1000        # 500..5000
retention_days = 90
unit = "bits"             # "bits" (Mbps/Kbps, seperti NetSpeedMeter) | "bytes" (MB/s, KB/s)
adapters = "auto"         # "auto" | daftar alias: ["Wi-Fi"]
exclude = "(?i)vpn|tailscale|zerotier|wintun|wireguard|tap|tun|hyper-v|vmware|virtualbox|loopback"

[widget]
show = true
download_first = false    # false = unggah di atas (seperti NetSpeedMeter), true = unduh di atas
opacity = 0.92
font_size = 9             # pt, mengikuti skala DPI Windows
sparkline = false         # false = hanya angka (bawaan); true = angka + grafik mini 60 dtk
download_color = "#3B82F6"
upload_color = "#10B981"
```

Galat parse → pengaturan bawaan dipakai untuk netmon saja dan tercatat di log; hotkey/expander
tidak terpengaruh (pola yang sama dengan `snippets.toml`). "Muat ulang konfigurasi" ikut membaca
ulang `netmon.toml`.

## 6. UI

Prinsip: **tanpa dependensi GUI baru** — jendela Win32 biasa + GDI (`windows-sys`), mengikuti
cara Abdi menggambar ikon tray sendiri. Semua jendela dibuat di thread utama (pemilik message
loop); sampler hanya menaruh angka di `Latest`/ring buffer.

### 6.1 Widget kecepatan saat ini (menggantikan widget layar NetSpeedMeter)

Jendela kecil `WS_POPUP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED` (tanpa tombol
taskbar), 176×52 px × skala DPI, latar `#1A1D29`, opacity dari konfigurasi:

```
┌──────────────────────────────────────┐
│  ↑ 942 Kbps       ╲__╱  ╲___         │  ← teks kiri, sparkline 60 dtk kanan
│  ↓ 3,15 Mbps          ╱╲             │     (bawaan unggah di atas; download_first)
└──────────────────────────────────────┘
```

- Urutan baris: unggah di atas, unduh di bawah (bawaan, `[widget] download_first = false`);
  `download_first = true` membalik. Warna mengikuti data, bukan posisi: unduh biru, unggah
  hijau. Satuan mengikuti `unit` (bawaan **bits**:
  `bps → Kbps → Mbps → Gbps`, basis 1000, mis. `3,15 Mbps`, `942 Kbps`; `bytes`:
  `B/s → KB/s → MB/s → GB/s`, basis 1024, mis. `1,24 MB/s`). Tiga angka penting, desimal koma.
- Seluruh area `HTCAPTION` → bisa diseret; posisi disimpan di `state.toml` saat
  `WM_EXITSIZEMOVE`. Klik ganda → buka jendela grafik. Klik kanan → menu kecil
  (Grafik kecepatan…, Sembunyikan widget).
- **Mode angka saja** (bawaan sejak v0.3.2; `[widget] sparkline = false`): sparkline tidak
  digambar dan lebar jendela dihitung dari lebar teks terpanjang (`↑ 888,8 Mbps`) + padding,
  jadi kotak menyempit (lihat `widget::desired_size`); tinggi tetap. `sparkline = true`
  menampilkan sparkline dan melebarkan kotak lagi. "Muat ulang konfigurasi" menerapkan
  perubahan lebar tanpa restart (`widget::update_config`).
- `WM_TIMER` 1000 ms di thread utama: baca `Latest`, `InvalidateRect`; digambar dengan
  double-buffer (memory DC + `BitBlt`) agar tidak berkedip.
- `WM_DISPLAYCHANGE`/DPI berubah: lebar/tinggi & font dihitung ulang (`GetDpiForWindow`).
- Tampil/sembunyi: `widget_visible` di `state.toml` (diubah menu tray / klik kanan; nilai
  awal dari `[widget] show`). `enabled` hanya mengatur perekaman riwayat; sampler tetap
  berjalan agar widget & tooltip selalu menampilkan kecepatan terkini. `WM_TIMER` jindung
  memuat ulang grafik tiap 30 detik.

### 6.2 Tooltip tray

Diperbarui tiap 2 detik saat monitor aktif: `Abdi — ↓ 3,15 Mbps ↑ 942 Kbps` (dijeda: tetap
`Abdi - dijeda` seperti sekarang). Ini cadangan saat widget disembunyikan.

### 6.3 Menu tray (tambahan)

```
Jeda hotkey
Muat ulang konfigurasi
Ekspansi otomatis (snippet)
Rekam kecepatan jaringan          [✓]   ← sama dengan enabled, ditulis ke netmon.toml
Widget kecepatan jaringan         [✓]
Grafik kecepatan jaringan…
Buka folder riwayat kecepatan
──────────────────────────────
Edit hotkeys.toml (Notepad)
Buka folder konfigurasi
Jalankan saat login
──────────────────────────────
Tentang Abdi
Keluar
```

### 6.4 Jendela grafik trend

Jendela Win32 biasa (bisa di-resize, ukuran awal 920×540, minimum 640×400):

```
┌─ Abdi — Grafik kecepatan jaringan ──────────────────────────── _ □ ✕ ┐
│ [1 jam] [6 jam] [24 jam] [7 hari] [30 hari] [Kustom…]                 │
│ ┌──────────────────────────────────────────────────────────────────┐  │
│ │ 10 Mbps ┤                 ╱╲                                     │  │
│ │  1 Mbps ┤      ╱╲   ╱╲╱   ╲──╲     ╱╲                            │  │
│ │  0 bps  ┼──╱──╱──╲─╱────────╲────╱──╲───────────  ← biru unduh   │  │
│ │         ┤╲╱╲╱╲╲╱╲╱╲╱╲╱╲╱╲╲╱╲╱╲╱╲╱╲╱╲╱╲╱╲╱╲╱╲  ← hijau unggah  │  │
│ │         └┬────────┬────────┬────────┬────────┬───┘               │  │
│ │          09:00    10:00    11:00    12:00    13:00                │  │
│ └──────────────────────────────────────────────────────────────────┘  │
│ ■ Unduh  ■ Unggah     Unduh: 4,2 GB · rata² 9,2 Mbps · puncak 94 Mbps  │
│                        Unggah: 210 MB · rata² 430 Kbps · puncak 17 Mbps│
└────────────────────────────────────────────────────────────────────────┘
```

- Dua deret garis pada **sumbu Y bersama** (agar perbandingan jujur), warna dari konfigurasi.
  Sumbu Y "bulat" (1-2-5 × 10ⁿ) otomatis; label adaptif `B/s … GB/s`. Sumbu X waktu lokal
  (jam bila ≤ 2 hari, tanggal bila lebih).
- Deret diputus pada bucket yang hilang (jarak titik berurutan > lebar bucket); area gap diarsir.
- Catatan di bawah sumbu bila ada gap: `Data kosong 12:10–14:35 (PC mati/sleep)`.
- Klik chip rentang → muat ulang data dari file harian yang diperlukan saja, agregasi di
  `core`, gambar ulang. Chip aktif disorot. Rentang **Kustom…** membuka dialog kecil (dua kotak
  teks tanggal `YYYY-MM-DD`, bawaan 6 hari lalu s/d hari ini; validasi format, tanggal akhir
  ≥ awal, dibatasi retensi).
- Ringkasan bawah dihitung dari data yang ditampilkan (total byte, rata-rata, puncak).
- Hover (0.3.x, opsional): garis vertikal + nilai pada titik terdekat.

Pilihan bucket otomatis (di `core`, diuji):

| Rentang | Bucket | Jumlah titik maks. |
|---|---|---|
| ≤ 2 jam | 1 menit | 120 |
| ≤ 12 jam | 5 menit | 144 |
| ≤ 3 hari | 15 menit | 288 |
| ≤ 14 hari | 1 jam | 336 |
| > 14 hari | 1 hari | ≤ 366 (retensi 90 hari → 90) |

`avg_bps` tiap bucket = total byte / **waktu tercakup** (`samples × interval_ms`), bukan
panjang bucket penuh — sehingga menit kosong tidak menyeret rata-rata ke bawah; `peak_bps` =
puncak sampel 1 detik di dalam bucket.

## 7. Arsitektur & modul

```
                    ┌──────────────── thread utama (Win32 message loop) ─────────────────┐
                    │ tray + menu   widget (WM_TIMER 1 dtk)   jendela grafik (WM_PAINT) │
                    └───────▲─────────────────────▲──────────────────────▲───────────────┘
                            │ MenuEvent           │ Latest + ring        │ baca file
                            │                     │                      │
                 ┌──────────┴──────────┐    ┌─────┴──────┐      ┌────────┴─────────┐
                 │ app.rs (diperluas)  │    │ net.rs     │      │ netstore.rs      │
                 │ menu, toggle, buka  │    │ sampler    │─────▶│ tulis CSV/hari   │
                 └─────────────────────┘    │ 1 Hz, delta│      │ retensi, query   │
                                            └─────┬──────┘      └────────▲─────────┘
                                                  │ GetIfTable2            │ parse/agregasi
                                            iphlpapi.dll            ┌────┴────────┐
                                                                    │ core::netmon│ (murni, diuji)
                                                                    └─────────────┘
```

Berkas baru/berubah:

| Berkas | Isi |
|---|---|
| `crates/core/src/netmon.rs` (baru) | **murni**: `fmt_speed`, model `MinuteSample`, encode/parse baris CSV harian (toleran galat), `Range`, `Bucket`, `pick_bucket`, `aggregate` (avg/peak/total/gap), `nice_max`/skala sumbu, nama file tanggal → epoch |
| `crates/core/src/netmon_csv.rs` atau di modul yang sama | (digabung di `netmon.rs` agar sederhana) |
| `crates/agent/src/net.rs` (baru) | pembungkus `GetIfTable2` + filter adaptor + thread sampler + `Latest`/ring buffer + gap/sleep |
| `crates/agent/src/netstore.rs` (baru) | buka/tulis CSV harian, header, flush tiap menit, retensi, `load_range(from, to) -> Vec<TimedSample>`, state.toml |
| `crates/agent/src/widget.rs` (baru) | jendela widget GDI + sparkline + drag + menu klik kanan |
| `crates/agent/src/chart.rs` (baru) | jendela grafik GDI + chip rentang + dialog kustom |
| `crates/agent/src/gdi.rs` (baru) | util kecil: register kelas window, font DPI, double-buffer, konversi warna hex |
| `crates/agent/src/paths.rs` | `netmon_dir()`, `netmon_config_file()`, `netmon_state_file()`, `ensure_default_netmon_config()` |
| `crates/agent/src/app.rs` | item tray baru, start/stop sampler, tooltip, buka jendela grafik |
| `crates/core/src/lib.rs` | `pub mod netmon;` |
| `crates/agent/Cargo.toml` | tambah fitur `windows-sys` (bagian 3) |
| `Cargo.toml`, README, BUILDING | versi 0.3.0, dokumentasi fitur, artefak `%LOCALAPPDATA%\abdi\netmon\` |

### 7.1 API inti (`abdi_core::netmon`)

```rust
pub enum SpeedUnit { Bits, Bytes }                               // bawaan Bits
pub fn fmt_speed(bytes_per_sec: u64) -> String;                 // "1,24 MB/s" (basis 1024)
pub fn fmt_bits(bytes_per_sec: u64) -> String;                  // "3,15 Mbps" (basis 1000)
pub fn fmt_speed_unit(bytes_per_sec: u64, unit: SpeedUnit) -> String;
pub fn fmt_bytes(total: u64) -> String;                          // "4,2 GB"
pub fn fmt_span(secs: u64) -> String;                            // "2 jam 35 menit"

pub struct MinuteSample { pub minute: u16, pub down_bytes: u64, pub up_bytes: u64,
                          pub down_peak_bps: u32, pub up_peak_bps: u32, pub samples: u16 }
pub struct DayFile { pub date: NaiveDate, pub interval_ms: u32, pub samples: Vec<MinuteSample> }
pub fn parse_day(src: &str, date: NaiveDate) -> DayFile;         // baris rusak dilewati
pub fn day_to_csv(date: NaiveDate, interval_ms: u32, rows: &[MinuteSample]) -> String;

pub struct Sample { pub ts: i64 /*epoch detik lokal*/, pub down_bytes: u64, pub up_bytes: u64,
                    pub down_peak_bps: u32, pub up_peak_bps: u32, pub covered_ms: u64 }

#[derive(Clone, Copy)] pub enum Bucket { Min1, Min5, Min15, Hour1, Day1 }
pub fn pick_bucket(range_secs: i64) -> Bucket;
pub struct Point { pub start_ts: i64, pub down_avg_bps: u64, pub up_avg_bps: u64,
                   pub down_peak_bps: u32, pub up_peak_bps: u32,
                   pub down_bytes: u64, pub up_bytes: u64, pub covered_ms: u64 }
pub fn aggregate(samples: &[Sample], from_ts: i64, to_ts: i64, bucket: Bucket) -> Vec<Point>;
pub struct Gap { pub start_ts: i64, pub end_ts: i64 }
pub fn gaps(points: &[Point], bucket: Bucket) -> Vec<Gap>;
pub fn nice_axis_max(max_bps: u64) -> u64;                       // 1-2-5 × 10^n
```

### 7.2 Alur data

1. Sampler tiap detik → `Latest` + akumulator menit berjalan (`minute`, byte, puncak, samples).
2. Saat menit berganti (atau `Keluar`): 1 baris CSV di-append + flush; file dibuat bila belum
   ada (header). Bila tanggal berganti: file baru + prune retensi.
3. Widget/tooltip membaca `Latest`/ring buffer (tanpa I/O disk).
4. Pengguna memilih "Grafik…" atau chip rentang → `netstore::load_range(from, to)` membaca hanya
   file hari yang beririsan → `core::aggregate` → `chart` menggambar dari `Vec<Point>`.
5. "Rekam kecepatan jaringan" di menu tray: menyalakan/mematikan **perekaman** (`enabled`);
   sampler tetap jalan untuk widget/tooltip. Nilai `enabled` di `netmon.toml` ditulis ulang
   (hanya kunci itu yang diubah — baris lain dipertahankan; bila gagal, perubahan tetap
   berlaku untuk sesi ini). Saklar widget disimpan di `state.toml`.

## 8. Penanganan kasus tepi

| Kasus | Perilaku |
|---|---|
| Sleep/hibernate lalu bangun | tick dengan `elapsed > 3×interval` dianggap gap; tidak ada lonjakan |
| Ganti Wi-Fi → Ethernet | baseline per LUID; antarmuka baru mulai 0 kontribusi |
| VPN aktif (Tailscale/ZeroTier/OpenVPN) | adaptor virtual tidak dihitung; traffic VPN terlihat di kartu fisik |
| Counter reset / driver reload | delta negatif → 0, baseline diperbarui |
| Crash / listrik mati | hanya menit berjalan hilang; CSV yang ada tetap terbaca |
| Baris CSV terpotong | dilewati; sisa file dipakai |
| Jam mundur (NTP/koreksi) | menit berdasarkan waktu lokal; bila mundur, file hari lama di-append — data tetap, grafik kustom bisa tumpang tindih (dicatat di log) |
| Rentang melebihi retensi / file tidak ada | grafik kosong + pesan "Tidak ada data untuk rentang ini" |
| DPI 125/150%, multi-monitor | semua ukuran widget × `GetDpiForWindow`; posisi relatif terhadap monitor tempat widget berada |
| `abdi.exe` tidak di-autostart | data hanya terekam saat Abdi berjalan; grafik menunjukkan gap (jujur) |
| Dua instance | sudah dicegah singleton yang ada; hanya satu sampler |

## 9. Privasi & keamanan

- Semua data di `%LOCALAPPDATA%\abdi\netmon\` (lokal, tidak disinkronkan).
- Tidak ada koneksi jaringan keluar, tidak ada admin, tidak ada driver.
- Yang tersimpan hanya angka byte per menit — bukan nama aplikasi, alamat, atau isi traffic.
- "Buka folder riwayat kecepatan" memudahkan pengguna menghapus sendiri; tidak ada hapus
  otomatis selain retensi.

## 10. Rencana implementasi

| Tahap | Isi | Perkiraan |
|---|---|---|
| M1 | `core::netmon` lengkap + tes (format, CSV parse/encode, bucket, agregasi, gap, sumbu) | ±350 baris + 15 tes |
| M2 | `net.rs` (GetIfTable2 + filter + sampler) dan `netstore.rs` (CSV harian, retensi, query) | ±300 baris |
| M3 | Integrasi `app.rs`: `netmon.toml`, menu tray, tooltip, toggle, start/stop bersih | ±120 baris |
| M4 | `widget.rs` + `gdi.rs`: widget GDI, sparkline, drag, klik kanan, DPI | ±300 baris |
| M5 | `chart.rs`: jendela grafik, chip rentang, sumbu/label/gap, ringkasan, dialog kustom | ±350 baris |
| M6 | README, BUILDING, versi 0.3.0, `cargo test` + uji manual | dokumen |

## 11. Rencana verifikasi

**Otomatis (`cargo test -p abdi-core`)** — bagian murni:
- `fmt_speed`/`fmt_bits`/`fmt_speed_unit` di batas satuan (1023→1024 B/s; 999→1000 bps); `fmt_bytes`; `nice_axis_max`.
- CSV bolak-balik (encode → parse identik), header beda versi/interval, baris terpotong,
  baris duplikat menit, urutan menit tidak rapi.
- `pick_bucket` di setiap batas; `aggregate` dengan menit hilang (rata-rata memakai waktu
  tercakup), puncak, total; `gaps` mendeteksi lubang dan tidak menganggap awal rentang sebagai gap.
- Skenario counter (simulasi tick): start → baseline 0; delta normal; counter reset;
  sleep 1 jam; antarmuka muncul/hilang.

**Manual di mesin ini**:
1. Jalankan `abdi.exe` → widget muncul menampilkan ↓/↑; bandingkan dengan
   `Get-NetAdapterStatistics` (selisih selisih 2 hitungan dalam 10 detik ≈ angka widget).
2. Unduh file besar (mis. ISO/Stream) → angka melonjak; saat idle ≈ 0–beberapa KB/s.
3. Tunggu 2–3 menit → periksa `%LOCALAPPDATA%\abdi\netmon\YYYY-MM-DD.csv` berisi baris menit
   yang masuk akal; `samples` = 60.
4. Menu tray → **Grafik kecepatan jaringan…** → cek 1 jam menampilkan spike pengunduhan tadi;
   cek 24 jam/7 hari/kustom; cek pesan kosong pada rentang tanpa data.
5. Tailscale/ZeroTier aktif (seperti sekarang) → pastikan tidak muncul angka palsu; coba
   `adapters = ["Wi-Fi"]` lalu "Muat ulang konfigurasi".
6. Sleep/resume (tutup laptop sebentar) → tidak ada lonjakan; grafik menunjukkan gap.
7. `taskkill /F` saat berjalan → CSV tetap berisi menit-menit sebelumnya dan masih bisa dibaca.
8. Prune: buat file `2000-01-01.csv` → hilang setelah start berikutnya.
9. Toggle "Rekam kecepatan jaringan" dan "Widget kecepatan jaringan"; ukur ukuran exe rilis
   (target tetap ≤ 3 MB) dan pastikan fitur hotkey/expander tetap seperti 0.2.1.

## 12. Alternatif yang dipertimbangkan

- **Grafik lewat HTML+SVG yang dibuka di browser** — paling cepat dibuat dan interaktif, tanpa
  GDI; ditolak sebagai jalur utama karena terasa bukan aplikasi dan bergantung pada browser.
  Bisa menjadi opsi "Ekspor laporan HTML" di rilis berikutnya (SVG dirender `core`, siap tes).
- **`egui`/`eframe`** — UI modern cepat, tapi menambah belasan MB dan puluhan crate; bertentangan
  dengan Abdi sebagai exe 2–3 MB tanpa dependensi.
- **Performance counter (`Get-Counter`/PDH)** — perlu query path per adapter, lebih rapuh;
  `GetIfTable2` langsung, satu panggilan, sumber yang sama dengan Task Manager.
- **Taskbar DeskBand/toolbar** (seperti NetSpeedMonitor klasik) — butuh COM/ATL dan tidak
  didukung resmi di Windows 11; ditunda.
- **Satu file riwayat abadi** — tidak bisa prune per hari dan mudah rusak; file harian lebih
  tahan banting dan ramah diperiksa.

## 13. Risiko

| Risiko | Mitigasi |
|---|---|
| Bit `HardwareInterface` tidak konsisten untuk VPN tertentu | regex `exclude` + tes manual Tailscale/ZeroTier di mesin ini |
| Kode GDI/DirectWrite cukup panjang untuk DPI & font | `gdi.rs` kecil, font sistem `Segoe UI`, uji di 100%/125%/150% |
| Widget mengganggu (selalu di atas) | bisa disembunyikan dari menu tray & klik kanan; posisi diingat |
| Data hanya ada saat Abdi jalan | autostart sudah tersedia; gap ditampilkan jujur di grafik |
| Konsumsi CPU/disk sampler | 1 panggilan `GetIfTable2`/detik, tulis ±60 byte/menit, flush 1×/menit |

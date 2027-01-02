# Desain Abdi — modul vs plugin, dan contoh modul `timer`

Status: **diimplementasikan** (contoh modul `timer`; analisis konsep)

## 1. Latar

Pertanyaan yang diangkat ulang: *"abdi ini modular — kapan konsep modul/plugin penting,
dan bagaimana bentuknya?"* Jawabannya perlu dibedakan dulu, karena "modular" di Abdi
berarti dua hal yang berbeda sejak awal:

1. **Modul internal** — workspace `crates/core` (logika murni, teruji) + `crates/agent`
   (glue Windows), satu fitur satu modul: `netmon`, `picker`, `expander`, `panic`, dan
   sekarang `timer`. Inilah "desain modular" yang diingat (lihat
   [desain-0.3.0-netmeter.md](desain-0.3.0-netmeter.md) §7 *Arsitektur & modul*; peta jalan
   menyebut fitur berikutnya sebagai "Modul `fsmon`").
2. **Ekstensi pengguna lewat config** — aksi `insert`, `clipboard_transform`, `run`, dan
   snippet: perilaku baru tanpa menyentuh kode. Keputusan yang disengaja;
   [desain-0.4.0-picker.md](desain-0.4.0-picker.md) sudah menolak sistem plugin untuk
   masalah *penemuan* (plugin tidak mengurangi hafalan; picker yang menyelesaikannya).

## 2. Kapan modul internal penting (sudah terbukti)

* **Menambah fitur tanpa menyentuh fitur lain** — picker 0.4.0 masuk tanpa mengganggu
  netmon; timer 0.5.x masuk tanpa menyentuh keduanya. Boundary modul = boundary risiko.
* **Pengujian** — semua parser/format/filter hidup di core dan diuji tanpa Windows
  (preseden: `vars::Context` menyuntikkan jam/clipboard agar evaluator murni).
* **Batas desain** — kebutuhan satu mesin (OmenHwCtl) tidak pernah masuk kode atau
  `DEFAULT_*_TOML`; ia cukup menjadi entri `run` di `hotkeys.toml` milik pengguna.

## 3. Kapan sistem plugin runtime JADI penting

Plugin (dylib/subprocess yang dimuat saat runtime) mahal untuk alat pribadi: ABI,
versi compiler, pemuatan, keamanan. Bangun hanya bila salah satu pemicu ini benar-benar
terjadi — sebelum itu, modul internal + config selalu lebih murah:

| # | Pemicu | Contoh konkret | Status saat ini |
|---|--------|----------------|-----------------|
| 1 | Instalasi/kontributor eksternal: orang lain menambah aksi tanpa fork + kompilasi | Abdi dipakai kampus/teman tanpa toolchain Rust | pengguna utama punya toolchain; rebuild ±30 detik |
| 2 | Ritme rilis terpisah: satu fitur berubah jauh lebih cepat dari inti, rebuild terasa mahal | eksperimen harian yang sering berubah | perubahan pribadi ditampung config + program eksternal |
| 3 | Kelas fitur baru yang butuh integrasi dalam tapi tidak generik: hook/jendela/sampler sendiri per mesin | monitor hardware per model laptop | satu kasus (OmenHwCtl) cukup lewat `run` + `admin = true` |
| 4 | Isolasi crash: fitur eksperimental tidak boleh bisa mematikan agen | banyak modul pihak ketiga | release `panic = abort` memang membuat panic di thread aksi mematikan seluruh proses — tapi semua aksi bawaan teruji di core, dan `run` sudah memberi isolasi proses untuk alat luar |

Catatan untuk hari itu: bentuk yang layak adalah **registry trait di core**
(mis. `trait Module { fn actions(&self) -> … }`) dan **plugin sebagai proses terpisah**,
bukan dylib in-process — karena `panic = abort`, proses adalah satu-satunya batas isolasi
yang nyata.

### 3a. Referensi "plugin binary" ala Total Commander

Total Commander memuat DLL pihak ketiga saat runtime lewat ABI C tetap (WCX/WFX/WLX/WDX:
plugin mengekspor fungsi baku, pembuat cukup menyebarkan binary + registrasi di
`wincmd.ini`). Model ini memenuhi pemicu #1 sepenuhnya — tapi biayanya:

* **ABI dijaga selamanya**: struct/parameter harus flat-C, string lintas allocator butuh
  fungsi `free` milik host, versi antarmuka dinegosiasi; kompatibilitas mundur jadi janji
  jangka panjang yang membatasi refactor core.
* **Crash menular**: dylib berjalan in-process; satu plugin panik/bocor mematikan host
  (keluhan klasik pengguna TC). Di Abdi `panic = abort` membuat konsekuensinya lebih tajam.
* **Keamanan penuh kepercayaan**: DLL apa pun yang diletakkan di folder plugin berhak
  berjalan dengan hak pengguna.

Bila pemicu #1 benar-benar terjadi, bentuk yang direkomendasikan tetap **subprocess** dan
properti "pembuat cukup memberikan binary" justru tetap terpenuhi — bahkan lebih bebas:
plugin = program `.exe` apa pun (bahasa apa pun) yang bicara protokol kecil via
stdin/stdout JSON (pola LSP/MCP): handshake versi → daftar aksi (label + parameter) →
panggilan eksekusi. Abdi memasukkan aksinya ke picker/hotkey seperti aksi bawaan, crash
plugin tidak menyentuh agen, dan tidak ada ABI C untuk dipelihara. Dylib C-ABI ala TC baru
dipilih bila integrasi sedalam UI/latensi netmon-chart benar-benar dibutuhkan.

**Pembaruan: Tingkat 1 kini diimplementasikan (v1, non-admin)** — lihat
[desain-0.5.0-plugin.md](desain-0.5.0-plugin.md); jalur admin (suhu/fan) dirancang di §8
dokumen tersebut sebagai v1b.

## 4. Resep modul internal (yang diikuti contoh `timer`)

Checklist menambah satu modul fitur:

1. Logika murni → `crates/core/src/<fitur>.rs` + unit test; sumber eksternal (jam,
   clipboard, berkas) disuntik lewat parameter/trait, bukan dipanggil langsung.
2. Tipe config → varian baru di `Action` (`core/src/config.rs`) + validasi parse +
   `derived_label` untuk picker.
3. Teks UI → field baru di `Texts` (`core/src/lang.rs`), EN **dan** ID; tes "tidak ada
   string kosong" otomatis menjaga kelengkapannya.
4. Glue Windows → modul tipis di `crates/agent` (state global, jendela, hook) + satu arm
   di `actions::dispatch` — BUSY guard, thread latar, dan log galat datang gratis.
5. Default → `DEFAULT_HOTKEYS_TOML_EN` dan `_ID` diubah berdua; jumlah entri di tes
   diperbarui; komentar daftar aksi di kepala kedua konstanta ikut ditambah.
6. README → seksi baru + baris tabel hotkey bawaan + angka jumlah hotkey di pembuka.
7. Verifikasi → `cargo test -p abdi-core`, `cargo test -p abdi-agent` (filter nama tes
   baru agar yakin ikut berjalan), `cargo build --release`.
8. Ingatkan pengguna: perubahan kode butuh `abdi.exe` baru (restart penuh); perubahan
   config cukup "Muat ulang konfigurasi".

## 5. Contoh modul: `timer` (stopwatch)

Masalah: mencatat durasi (pemeriksaan per mahasiswa, lama sidang) tanpa buka aplikasi lain.

* **core** `timer.rs`: `Timers` (HashMap `id` → waktu mulai), `TimerOp { Start, Stop }`,
  `TimerOutcome { Started, Stopped(String) }`, `fmt_elapsed` (`mm:ss`, ≥1 jam → `h:mm:ss`).
  Jam disuntik → murni dan teruji: mulai/henti, restart dari nol, id paralel, stop tanpa
  start, jam melompat mundur.
* **config**: `action = { type = "timer", op = "start"|"stop", id = "…" }`; validasi `id`
  (wajib, maks 40 karakter); label turunan EN/ID (`start timer: cek` / `mulai timer: cek`).
* **agent** `timer.rs`: state global `Mutex<Timers>` di `OnceLock` (poisoned mutex tidak
  mengunci modul); arm dispatch menyisipkan durasi lewat jalur `insert_text` yang sama
  (menunggu modifier dilepas dulu) dan mencatat `info!`/`warn!`. Setiap hasil dijawab
  toast non-modal (`agent/src/toast.rs`; crate `tray-icon` tidak punya API balloon):
  bilah kiri hijau = mulai, kuning = diulang dari nol (`TimerOutcome::Restarted`),
  biru = berhenti + durasi, abu-abu = stop tanpa timer. Jendela toast dibuat tersembunyi
  sekali di main-loop saat start, `show()` dari thread aksi via `PostMessage`.
* **Semantik**: `id` sama = satu stopwatch (beberapa pasangan hotkey bisa memegang stopwatch
  berbeda secara paralel); start saat berjalan = ulang dari nol; stop tanpa start = tanpa
  efek selain log.
* **Batasan v1**: state tidak persisten; durasi disisipkan tanpa template; toast tidak
  mengambil fokus dan tidak masuk Action Center (bukan notifikasi Windows).
* **Bawaan**: `Ctrl+Alt+T` / `Ctrl+Alt+Y`, `id = "timer"` (16 hotkey bawaan).

## 6. Keputusan

1. Tetap **tanpa sistem plugin**; empat pemicu di §3 adalah syarat bangunnya.
2. Modul internal (resep §4) + aksi config adalah dua pintu ekstensi resmi Abdi;
   modul berikutnya (`fsmon`) mengikuti resep yang sama.

# Desain Abdi 0.4.0 — Picker: satu tombol untuk semua aksi

Status: **diimplementasikan** · Rilis: target 0.4.0 (nomor final mengikuti ritual rilis)

## 1. Masalah dan tujuan

Jumlah hotkey Abdi terus bertambah: 13 bawaan + aksi pribadi tiap pengguna (mis. `Ctrl+Alt+O`
OmenHwCtl). Menghafal kombinasi tidak membesar dengan baik — dan kombinasi baru hanya
mengurangi keterpaksaan.

**Tujuan:** satu kombinasi bawaan (**`Ctrl+Alt+P`**) membuka jendela kecil berisi SEMUA aksi
Abdi yang aktif, lengkap dengan nama yang terbaca dan kombinasinya; ketik untuk menyaring;
Enter menjalankan. Yang dihafal tinggal satu; sisanya dicari.

Ini adalah jawaban untuk masalah *penemuan*, bukan sistem plugin/module: plugin tidak
mengurangi hafalan (tiap modul tetap membawa kombinasinya), sedangkan picker membuat semua
aksi — bawaan maupun pribadi — terlihat dari satu tempat. Aksi pribadi tetap tidak masuk
aplikasi; ia tampil di picker lewat field `name` di `hotkeys.toml` milik pengguna.

```
┌─ Abdi ────────────────────────────────┐
│ fan█                                  │
│ ▸ Cek level fan (OMEN)  Ctrl+Alt+O    │
└───────────────────────────────────────┘
```

## 2. Prinsip

* Picker adalah **aksi hotkey biasa**: `action = { type = "picker" }` — pemakai bebas
  memindah kombinasinya di config. Bawaan: `Ctrl+Alt+P` di `DEFAULT_HOTKEYS_TOML`.
* Ditekan lagi saat terbuka → **menutup** (toggle). `Esc` dan klik di luar jendela juga menutup.
* Satu jalur eksekusi: picker menjalankan aksi lewat `dispatch()` yang sama dengan hotkey
  (BUSY guard + log galat tetap berlaku). `dispatch()` dipindah dari `app.rs` (privat) ke
  `actions::dispatch()` (publik) agar tray/hotkey/picker memakai jalur yang sama.

## 3. Perubahan model data (`crates/core`)

```toml
[[hotkey]]
keys = "Ctrl+Alt+O"
name = "Cek level fan (OMEN)"   # opsional, maks ±80 karakter; label di picker
action = { type = "run", program = "cmd", args = ["/K", …], admin = true }
```

* `Hotkey.name: Option<String>` (serde bawaan `None`), divalidasi panjangnya.
* `Action::Picker` — varian tanpa field.
* **Label turunan** bila `name` kosong (fungsi murni, diuji di core):
  * `insert` → potongan teks dengan `#{…}` dipangkas jadi `…`: `insert: "Catatan …: "`
  * `clipboard_transform` → langkah pertama: `clipboard: upper`
  * `run` → `jalankan: OmenHwCtl.cmd` (nama file + arg pertama bila ada)
  * `picker` → `Buka daftar aksi (picker)` · `about` → `Tentang Abdi`
* `DEFAULT_HOTKEYS_TOML`: 13 entri lama masing-masing diberi `name` Indonesia + entri baru
  `Ctrl+Alt+P → picker`.
* Uji tambahan: `name` tersimpan, label turunan tiap jenis aksi, picker parse, name >80 gagal.

## 4. Jendela picker (`crates/agent`, modul baru `picker.rs`)

Mengikuti preseden `chart.rs`: thread sendiri + message loop + kelas jendela + HiDpi.

* **Bentuk:** popup kecil selalu-di-atas tanpa jendela taskbar (`WS_POPUP` +
  `WS_EX_TOOLWINDOW`), di tengah monitor kursor; lebar ±480 px; tinggi mengikuti jumlah
  hasil (maks 12 baris + baris input).
* **Isi:** satu EDIT control (filter) + LISTBOX owner-draw dengan palet yang sama dengan
  widget/grafik (`gdi.rs` sudah punya polanya) — konsisten dengan tampilan Abdi saat ini.
* **Perilaku:**
  * Dibuka dengan snapshot `Vec<PickerEntry { label, keys, action }>` dari config yang
    terdaftar (hanya yang `enabled` dan berhasil diregistrasi).
  * Saring: substring tak-peduli-huruf pada label dan tombol; logika filter murni di core
    (`picker::filter`, teruji); urutan tetap mengikuti urutan config (stabil).
  * `↑`/`↓` memilih, `Enter` menjalankan lalu menutup, klik-ganda = `Enter`, `Esc` menutup,
    kehilangan fokus menutup.
  * Eksekusi pilihan: `actions::dispatch(action)` — thread picker tidak menyuntik input
    sendiri-sendiri; jalur dan proteksi sama dengan hotkey.
* **Jebakan yang sudah dikenali:**
  * Text expander (hook `WH_KEYBOARD_LL` global) akan melihat ketikan di kotak filter →
    saat picker terbuka, expander **ditunda** (`set_enabled(false)`) dan **dipulihkan** saat
    jendela ditutup (termasuk jalur penghancuran terpaksa) — sama seperti saklar tray, hanya
    sementara.
  * Toggle `Ctrl+Alt+P`: event diterima thread utama → `PostMessage(WM_CLOSE)` ke jendela
    picker yang sedang terbuka. Keputusan toggle ada di sisi agent, bukan di jendela.
  * Reload config saat picker terbuka: biarkan terbuka dengan snapshot lama (sederhana;
    menutup otomatis tidak wajib di v1).
* **Bukan lingkup v1** (boleh menyusul): prompt argumen dinamis (mis. `SetFanLevel <nilai>`),
  urut berdasarkan frekuensi pemakaian, multi-token filter ("fan level"), menjalankan
  snippet dari picker.

## 5. Interaksi komponen lain

* Tray menu: tambah item **"Cari aksi… (Ctrl+Alt+P)"** → buka picker yang sama.
* Bila kombinasi picker bentrok dengan aplikasi lain, dialog "Sebagian hotkey gagal
  didaftarkan" yang sudah ada yang melapor — tidak ada jalur khusus.
* Expander ditunda hanya selama picker terbuka; saklar tray dan `snippets.toml` tidak berubah.

## 6. Rencana implementasi & pengujian

1. **core:** `name` + `Action::Picker` + label turunan + `picker::filter` + semua tesnya.
2. **agent:** `actions::dispatch` publik; `picker.rs` (jendela, owner-draw, tunda/pulihkan
   expander); item tray; toggle.
3. **config & docs:** `DEFAULT_HOTKEYS_TOML` (name + entri picker); README (seksi baru +
   roadmap item 5 dicoret "Picker").
4. **Verifikasi:** `cargo test -p abdi-core` (termasuk `picker::filter`), `cargo test
   -p abdi-agent`, `cargo build --release`; uji manual: buka, ketik "fan" → Enter (UAC
   OmenHwCtl muncul), `Esc`, toggle `Ctrl+Alt+P`, ekspansi snippet tidak terpicu saat
   mengetik di filter.

## 7. Keputusan yang dimohon persetujuan

1. Kombinasi bawaan `Ctrl+Alt+P` dan picker masuk `DEFAULT_HOTKEYS_TOML` (semua pengguna).
2. Label bawaan berbahasa Indonesia; urutan daftar mengikuti urutan `hotkeys.toml`.
3. Filter v1: satu substring tak-peduli-huruf (multi-token menyusul bila perlu).
4. Tema: owner-draw gelap senada widget/grafik (bukan warna sistem).

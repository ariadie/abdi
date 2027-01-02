//! Subsistem plugin eksternal (v1, subprocess JSON-lines via stdio).
//!
//! * Satu thread supervisor per plugin (`plugins.toml`): menjalankan proses,
//!   membaca handshake, mendaftar aksi, lalu meneruskan `exec` ke stdin.
//! * Thread pembaca (anak supervisor) mengolah sampel → baris widget
//!   (`PluginShared`) dan meneruskan jawaban `exec` ke peminta.
//! * Plugin mati → barisnya hilang dari widget, dicatat di log, dicoba lagi
//!   setelah 30 detik. "Muat ulang konfigurasi" menghidupkan ulang semua.
//! * Murni std: tanpa tokio, tanpa crate baru.

use crate::gdi;
use crate::paths;
use abdi_core::plugin::{ExecReplyMsg, PluginEntry, PluginsFile, SampleMsg, fmt_field};
use abdi_core::plugin::Handshake;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::Duration;

/// Batas waktu satu eksekusi aksi plugin.
const EXEC_TIMEOUT: Duration = Duration::from_secs(5);
/// Jeda sebelum mencoba menjalankan ulang plugin yang mati.
const RESPAWN_DELAY: Duration = Duration::from_secs(30);
/// Batas menunggu handshake semua plugin saat start/reload.
const HANDSHAKE_WAIT: Duration = Duration::from_millis(1500);

/// Satu baris tambahan widget dari plugin (teks siap-gambar + warna).
#[derive(Clone)]
pub struct PluginRow {
    pub text: String,
    pub color: gdi::Rgb,
}

/// Snapshot baris widget semua plugin, dibaca thread main-loop saat paint.
pub struct PluginShared {
    rows: Mutex<Vec<(String, Vec<PluginRow>)>>,
}

impl PluginShared {
    fn new() -> Self {
        Self { rows: Mutex::new(Vec::new()) }
    }

    fn set(&self, id: &str, rows: Vec<PluginRow>) {
        let mut g = self.rows.lock().unwrap();
        match g.iter_mut().find(|(pid, _)| pid == id) {
            Some(entry) => entry.1 = rows,
            None => g.push((id.to_string(), rows)),
        }
    }

    fn clear(&self, id: &str) {
        self.rows.lock().unwrap().retain(|(pid, _)| pid != id);
    }

    fn clear_all(&self) {
        self.rows.lock().unwrap().clear();
    }

    /// Baris widget saat ini (urutan = urutan di plugins.toml).
    pub fn snapshot(&self) -> Vec<PluginRow> {
        self.rows.lock().unwrap().iter().flat_map(|(_, r)| r.clone()).collect()
    }
}

/// Info aksi plugin untuk picker (label dari handshake plugin).
#[derive(Clone)]
pub struct PluginActionInfo {
    pub plugin_id: String,
    pub action_id: String,
    pub label: String,
}

struct ExecJob {
    id: String,
    rid: u64,
    reply: Sender<Result<String, String>>,
}

struct Alive {
    stop: Arc<AtomicBool>,
    child: Mutex<Option<Child>>,
}

static SHARED: OnceLock<Arc<PluginShared>> = OnceLock::new();
static ALIVE: Mutex<Vec<Arc<Alive>>> = Mutex::new(Vec::new());
static ACTIONS: Mutex<Vec<PluginActionInfo>> = Mutex::new(Vec::new());
static PENDING_RID: AtomicU64 = AtomicU64::new(0);
static READY_COUNT: Mutex<usize> = Mutex::new(0);
static READY_CV: Condvar = Condvar::new();

fn exec_map() -> &'static Mutex<HashMap<(String, String), Sender<ExecJob>>> {
    static EXEC: OnceLock<Mutex<HashMap<(String, String), Sender<ExecJob>>>> = OnceLock::new();
    EXEC.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Snapshot widget plugin — dipanggil sekali saat startup, dibagikan ke widget.
pub fn shared() -> Arc<PluginShared> {
    SHARED.get_or_init(|| Arc::new(PluginShared::new())).clone()
}

/// Muat `plugins.toml` dan jalankan semua plugin aktif. Menunggu handshake
/// maks ±1,5 detik agar aksi plugin keburam terdaftar sebelum picker dibangun.
pub fn start() -> Arc<PluginShared> {
    let s = shared();
    let minimum = spawn_from_file();
    wait_ready(minimum);
    s
}

/// "Muat ulang konfigurasi": matikan semua proses plugin, jalankan ulang.
pub fn reload() {
    stop_all();
    let sebelum = *READY_COUNT.lock().unwrap();
    let minimum = spawn_from_file();
    wait_ready(sebelum + minimum);
}

/// Saat abdi keluar: matikan semua proses plugin.
pub fn stop_all() {
    let alive = std::mem::take(&mut *ALIVE.lock().unwrap());
    for a in &alive {
        a.stop.store(true, Ordering::Release);
        if let Ok(mut c) = a.child.lock() {
            if let Some(mut ch) = c.take() {
                let _ = ch.kill();
                let _ = ch.wait();
            }
        }
    }
    ACTIONS.lock().unwrap().clear();
    exec_map().lock().unwrap().clear();
    shared().clear_all();
}

/// Aksi yang sedang tersedia dari semua plugin hidup (untuk picker).
pub fn actions() -> Vec<PluginActionInfo> {
    ACTIONS.lock().unwrap().clone()
}

/// Jalankan aksi plugin; hasilnya teks untuk toast. Timeout 5 detik.
pub fn exec(plugin: &str, id: &str) -> Result<String, String> {
    let sender = {
        let map = exec_map().lock().unwrap();
        map.get(&(plugin.to_string(), id.to_string())).cloned()
    };
    let Some(sender) = sender else {
        return Err(format!("plugin '{plugin}': aksi '{id}' tidak tersedia"));
    };
    let (tx, rx) = mpsc::channel();
    let rid = PENDING_RID.fetch_add(1, Ordering::Relaxed) + 1;
    if sender.send(ExecJob { id: id.to_string(), rid, reply: tx }).is_err() {
        return Err(format!("plugin '{plugin}' tidak merespons"));
    }
    match rx.recv_timeout(EXEC_TIMEOUT) {
        Ok(r) => r,
        Err(_) => Err(format!("plugin '{plugin}': waktu tunggu habis untuk '{id}'")),
    }
}

// ---------------------------------------------------------------------------
// Internal
// ---------------------------------------------------------------------------

fn spawn_from_file() -> usize {
    let mut jumlah = 0;
    match PluginsFile::load(&paths::plugins_file()) {
        Ok(f) => {
            for entry in f.plugins.iter().filter(|p| p.enabled) {
                let alive = Arc::new(Alive {
                    stop: Arc::new(AtomicBool::new(false)),
                    child: Mutex::new(None),
                });
                ALIVE.lock().unwrap().push(alive.clone());
                let entry = entry.clone();
                std::thread::Builder::new()
                    .name(format!("plugin-{}", nama_file(&entry.path)))
                    .spawn(move || supervisor(entry, alive))
                    .map(|_| jumlah += 1)
                    .unwrap_or_else(|e| tracing::error!("plugin: gagal membuat thread: {e}"));
            }
        }
        Err(e) => tracing::warn!("{e}"),
    }
    jumlah
}

fn wait_ready(minimum: usize) {
    if minimum == 0 {
        return;
    }
    let g = READY_COUNT.lock().unwrap();
    let _ = READY_CV.wait_timeout_while(g, HANDSHAKE_WAIT, |c| *c < minimum);
}

fn nama_file(path: &str) -> String {
    std::path::Path::new(path)
        .file_name()
        .map(|f| f.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string())
}

/// Satu thread per plugin: jalankan → handshake → daftar → layani exec.
/// Proses mati → bersihkan jejak → tunggu → coba lagi (sampai `stop`).
fn supervisor(entry: PluginEntry, alive: Arc<Alive>) {
    loop {
        if alive.stop.load(Ordering::Acquire) {
            return;
        }
        match run_one(&entry, &alive) {
            Ok(Some(id)) => {
                exec_map().lock().unwrap().retain(|(pid, _), _| *pid != id);
                ACTIONS.lock().unwrap().retain(|a| a.plugin_id != id);
                shared().clear(&id);
                tracing::warn!("plugin '{id}' berhenti; dicoba lagi dalam 30 detik");
            }
            Ok(None) => {}
            Err(e) => tracing::warn!("plugin {}: {e:#}", nama_file(&entry.path)),
        }
        // tunggu RESPAWN_DELAY sambil memeriksa stop tiap 500 ms
        for _ in 0..(RESPAWN_DELAY.as_millis() / 500) {
            if alive.stop.load(Ordering::Acquire) {
                return;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    }
}

/// Satu masa hidup proses plugin. Mengembalikan id handshake-nya (bila sampai
/// tahap itu) supaya pemanggil bisa membersihkan jejaknya.
fn run_one(entry: &PluginEntry, alive: &Arc<Alive>) -> anyhow::Result<Option<String>> {
    // CREATE_NO_WINDOW: plugin tidak boleh menyisakan jendela console kosong —
    // ia bicara lewat pipa stdio, bukan layar (plugin GUI-subsystem pun aman).
    let mut cmd = Command::new(&entry.path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| anyhow::anyhow!("gagal menjalankan: {e}"))?;

    // Handshake: satu baris pertama stdout (reload mematikan proses → EOF).
    let stdout = child.stdout.take().ok_or_else(|| anyhow::anyhow!("stdout tertutup"))?;
    let mut reader = BufReader::new(stdout);
    let mut baris = String::new();
    reader.read_line(&mut baris).map_err(|e| anyhow::anyhow!("gagal membaca handshake: {e}"))?;
    let hs = Handshake::parse(baris.trim())
        .map_err(|e| anyhow::anyhow!("handshake: {e}"))?;
    tracing::info!(
        "plugin '{}' ({}): siap — {} aksi{}",
        hs.id,
        hs.name,
        hs.actions.len(),
        if hs.data.is_some() { ", data widget aktif" } else { "" }
    );

    // Daftarkan aksi + saluran exec milik supervisor ini.
    let (exec_tx, exec_rx) = mpsc::channel::<ExecJob>();
    {
        let mut ex = exec_map().lock().unwrap();
        let mut acts = ACTIONS.lock().unwrap();
        acts.retain(|a| a.plugin_id != hs.id);
        for a in &hs.actions {
            ex.insert((hs.id.clone(), a.id.clone()), exec_tx.clone());
            acts.push(PluginActionInfo {
                plugin_id: hs.id.clone(),
                action_id: a.id.clone(),
                label: a.label.clone(),
            });
        }
    }
    mark_ready();

    // Serahkan Child ke Alive (agar reload bisa membunuh), ambil stdin dulu.
    let mut stdin = child.stdin.take();
    *alive.child.lock().unwrap() = Some(child);

    // Thread pembaca: sampel → baris widget; jawaban exec → peminta.
    let pending: Arc<Mutex<HashMap<u64, Sender<Result<String, String>>>>> =
        Arc::new(Mutex::new(HashMap::new()));
    let (reader_stop, reader) = {
        let spec = hs.data.clone();
        let pid = hs.id.clone();
        let pending = pending.clone();
        let rows_arc = shared();
        let stop = alive.stop.clone();
        let stop_untuk_reader = stop.clone();
        let h = std::thread::Builder::new()
            .name(format!("plugin-read-{}", hs.id))
            .spawn(move || {
                for line in reader.lines() {
                    if stop.load(Ordering::Acquire) {
                        break;
                    }
                    let Ok(line) = line else { break };
                    let line = line.trim();
                    if line.is_empty() {
                        continue;
                    }
                    if let Ok(m) = serde_json::from_str::<SampleMsg>(line) {
                        if let Some(spec) = &spec {
                            let rows: Vec<PluginRow> = spec
                                .fields
                                .iter()
                                .filter_map(|f| {
                                    m.sample.get(&f.key).map(|v| PluginRow {
                                        text: fmt_field(f, *v),
                                        color: gdi::parse_hex(&f.color, (0x94, 0xA3, 0xB8)),
                                    })
                                })
                                .collect();
                            rows_arc.set(&pid, rows);
                        }
                    } else if let Ok(r) = serde_json::from_str::<ExecReplyMsg>(line) {
                        let reply = r.exec_reply;
                        if let Some(tx) = pending.lock().unwrap().remove(&reply.rid) {
                            let hasil = if reply.ok {
                                Ok(reply.text)
                            } else {
                                Err(if reply.text.is_empty() { "aksi gagal".into() } else { reply.text })
                            };
                            let _ = tx.send(hasil);
                        }
                    } else {
                        tracing::warn!("plugin '{pid}': baris tidak dikenal: {line}");
                    }
                }
                rows_arc.clear(&pid);
            })
            .map_err(|e| anyhow::anyhow!("gagal membuat thread pembaca: {e}"))?;
        (stop_untuk_reader, h)
    };

    // Supervisor: teruskan permintaan exec ke stdin sampai berhenti/mati.
    let id_hasil: Option<String> = Some(hs.id.clone());
    loop {
        match exec_rx.recv_timeout(Duration::from_millis(200)) {
            Ok(job) => match stdin.as_mut() {
                Some(inp) => {
                    let req = serde_json::json!({ "exec": { "id": job.id, "rid": job.rid } });
                    let ok = inp.write_all(req.to_string().as_bytes()).is_ok()
                        && inp.write_all(b"\n").is_ok()
                        && inp.flush().is_ok();
                    if ok {
                        pending.lock().unwrap().insert(job.rid, job.reply);
                    } else {
                        let _ = job.reply.send(Err(format!("plugin '{}' tidak merespons", hs.id)));
                    }
                }
                None => {
                    let _ = job.reply.send(Err(format!("plugin '{}' tidak merespons", hs.id)));
                }
            },
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        if reader_stop.load(Ordering::Acquire) || alive.stop.load(Ordering::Acquire) {
            break;
        }
    }

    // Matikan proses + tunggu thread pembaca selesai.
    drop(stdin); // stdin EOF adalah sinyal keluar bagi plugin (dokumen protokol)
    if let Ok(mut c) = alive.child.lock() {
        if let Some(mut ch) = c.take() {
            let _ = ch.kill();
            let _ = ch.wait();
        }
    }
    let _ = reader.join();
    Ok(id_hasil)
}

fn mark_ready() {
    *READY_COUNT.lock().unwrap() += 1;
    READY_CV.notify_all();
}

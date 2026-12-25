//! Log agen ke file harian. Log HANYA berisi peristiwa agen (mulai, reload, galat),
//! tidak pernah isi clipboard atau ketikan.

use tracing_appender::non_blocking::WorkerGuard;

pub fn init() -> anyhow::Result<WorkerGuard> {
    let dir = crate::paths::log_dir();
    std::fs::create_dir_all(&dir)?;
    let appender = tracing_appender::rolling::daily(dir, "abdi.log");
    let (writer, guard) = tracing_appender::non_blocking(appender);
    tracing_subscriber::fmt().with_writer(writer).with_ansi(false).init();
    Ok(guard)
}

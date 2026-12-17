//! `MERLIN_STARTUP_TRACE=<file>` appends "<event> <ms since process start>"
//! lines, as the React Native host did, so benchmarks see where launch time
//! goes (`scripts/final_bench` reads `content-appeared`).

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::sync::{Mutex, OnceLock};

fn file() -> Option<&'static Mutex<File>> {
    static FILE: OnceLock<Option<Mutex<File>>> = OnceLock::new();
    FILE.get_or_init(|| {
        let path = std::env::var_os("MERLIN_STARTUP_TRACE").filter(|path| !path.is_empty())?;
        OpenOptions::new().append(true).create(true).open(path).ok().map(Mutex::new)
    })
    .as_ref()
}

/// Records `event` with the time since the process started.
pub fn mark(event: &str) {
    let Some(file) = file() else {
        return;
    };
    let ms = merlin_abi::time::ms_since_process_start().unwrap_or(0.0);
    if let Ok(mut file) = file.lock() {
        let _ = writeln!(file, "{event} {ms:.1}");
        let _ = file.flush();
    }
}

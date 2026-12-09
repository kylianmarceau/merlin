//! The process's own clock, for the startup trace.

/// Milliseconds since the kernel started this process, as the React host's
/// `MERLIN_STARTUP_TRACE` reports them. `None` if the kernel won't say.
pub fn ms_since_process_start() -> Option<f64> {
    let start = process_start_ms()?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs_f64()
        * 1000.0;
    Some(now - start)
}

fn process_start_ms() -> Option<f64> {
    static START: std::sync::OnceLock<Option<f64>> = std::sync::OnceLock::new();
    *START.get_or_init(|| {
        // SAFETY: `proc_bsdinfo` is plain data, valid when zeroed.
        let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
        let size = size_of::<libc::proc_bsdinfo>() as libc::c_int;
        // SAFETY: getpid has no preconditions; `info` is a buffer of `size`
        // bytes for PROC_PIDTBSDINFO's answer about this process.
        let written = unsafe {
            libc::proc_pidinfo(
                libc::getpid(),
                libc::PROC_PIDTBSDINFO,
                0,
                (&raw mut info).cast(),
                size,
            )
        };
        if written != size {
            return None;
        }
        Some(info.pbi_start_tvsec as f64 * 1000.0 + info.pbi_start_tvusec as f64 / 1000.0)
    })
}

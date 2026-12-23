/// Unix limits apply for the rest of this worker process. Unlike the Windows
/// job handle, the limit token does not need to own an OS resource.
pub struct Limit;

pub fn memory_limit() -> Result<Limit, String> {
    // Inherited by Poppler. Decoder lifetime is also capped by the watchdog above.
    for (resource, soft, hard) in [
        #[cfg(target_os = "linux")]
        (libc::RLIMIT_AS, 768 * 1024 * 1024, 768 * 1024 * 1024),
        (libc::RLIMIT_FSIZE, 80 * 1024 * 1024, 80 * 1024 * 1024),
        (libc::RLIMIT_CPU, 18, 20),
        (libc::RLIMIT_CORE, 0, 0),
    ] {
        let limit = libc::rlimit {
            rlim_cur: soft,
            rlim_max: hard,
        };
        // SAFETY: a valid rlimit structure; limits apply only to this disposable process.
        if unsafe { libc::setrlimit(resource, &limit) } != 0 {
            return Err(format!(
                "Cannot limit decoder resources: {}",
                std::io::Error::last_os_error()
            ));
        }
    }
    #[cfg(target_os = "macos")]
    crate::macos::watch_decoder_memory()?;
    Ok(Limit)
}

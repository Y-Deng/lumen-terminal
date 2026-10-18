//! Disposable file decoder. No shell commands, HTTP requests or external converters.
use std::{path::PathBuf, time::Duration};
fn main() {
    // Bound a stuck OS decoder too; the parent also cancels superseded requests.
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(20));
        std::process::exit(124);
    });
    let result = (|| -> Result<serde_json::Value, String> {
        let _limit = memory_limit()?;
        let mut args = std::env::args_os().skip(1);
        let path = PathBuf::from(args.next().ok_or("Missing local file")?);
        let page = match args.next() {
            Some(arg) => arg
                .to_str()
                .and_then(|s| s.parse::<u32>().ok())
                .ok_or("Invalid page number")?,
            None => 1,
        };
        let root = PathBuf::from(
            std::env::var_os("LUMEN_MEDIA_DIR").ok_or("Missing private preview directory")?,
        );
        if path.to_string_lossy().starts_with("\\\\") {
            return Err("Network paths are not supported".into());
        }
        let media = lumen_iced::media::decode(&path, page)?;
        let id = lumen_iced::media::save_cache(&root, &media)?;
        Ok(serde_json::json!({"id":id,"info":media.info}))
    })();
    match result {
        Ok(value) => println!("{value}"),
        Err(error) => {
            println!("{}", serde_json::json!({"error":error}));
            std::process::exit(1);
        }
    }
}

#[cfg(windows)]
struct Limit(windows_sys::Win32::Foundation::HANDLE);
#[cfg(windows)]
impl Drop for Limit {
    fn drop(&mut self) {
        unsafe {
            windows_sys::Win32::Foundation::CloseHandle(self.0);
        }
    }
}
#[cfg(windows)]
fn memory_limit() -> Result<Limit, String> {
    use windows_sys::Win32::System::{JobObjects::*, Threading::GetCurrentProcess};
    unsafe {
        let job = Limit(CreateJobObjectW(std::ptr::null(), std::ptr::null()));
        if job.0.is_null() {
            return Err("Cannot create decoder memory limit".into());
        }
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_PROCESS_MEMORY;
        info.ProcessMemoryLimit = 768 * 1024 * 1024;
        if SetInformationJobObject(
            job.0,
            JobObjectExtendedLimitInformation,
            (&info as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
            std::mem::size_of_val(&info) as u32,
        ) == 0
            || AssignProcessToJobObject(job.0, GetCurrentProcess()) == 0
        {
            return Err(format!(
                "Cannot limit decoder memory: {}",
                std::io::Error::last_os_error()
            ));
        }
        Ok(job)
    }
}
#[cfg(not(windows))]
fn memory_limit() -> Result<(), String> {
    Ok(())
}

//! Disposable file decoder. Linux PDF uses Poppler via argv, never a shell.
use std::{io::Read, path::PathBuf, time::Duration};
fn main() {
    // Bound a stuck OS decoder too; the parent also cancels superseded requests.
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(20));
        std::process::exit(124);
    });
    let result = (|| -> Result<serde_json::Value, String> {
        #[cfg(windows)]
        let _limit = memory_limit()?;
        #[cfg(unix)]
        memory_limit()?;
        let mut args = std::env::args_os().skip(1);
        let path = PathBuf::from(args.next().ok_or("Missing local file")?);
        let root = PathBuf::from(
            std::env::var_os("LUMEN_MEDIA_DIR").ok_or("Missing private preview directory")?,
        );
        if path.as_os_str() == "--math" {
            // Source travels over stdin, never a command line or a shell expansion.
            let mut input = Vec::new();
            std::io::stdin()
                .take(100_001)
                .read_to_end(&mut input)
                .map_err(|e| e.to_string())?;
            if input.len() > 100_000 {
                return Err("Math batch byte limit".into());
            }
            return render_math(&root, &input);
        }
        let page = match args.next() {
            Some(arg) => arg
                .to_str()
                .and_then(|s| s.parse::<u32>().ok())
                .ok_or("Invalid page number")?,
            None => 1,
        };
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

fn render_math(root: &std::path::Path, input: &[u8]) -> Result<serde_json::Value, String> {
    let owner = std::env::var("LUMEN_MATH_OWNER").unwrap_or_default();
    #[derive(serde::Deserialize)]
    struct Request {
        source: String,
        foreground: String,
        compact: bool,
        #[serde(default)]
        format: Option<String>,
    }
    let requests: Vec<Request> = serde_json::from_slice(input).map_err(|e| e.to_string())?;
    if requests.is_empty() || requests.len() > 24 {
        return Err("Math batch count limit".into());
    }
    let results: Vec<_> = requests
        .into_iter()
        .map(|r| {
            let result = (|| {
                let (rgba, baseline) = match r.format.as_deref() {
                    None | Some("math") => {
                        let m =
                            lumen_iced::math::render_measured(&r.source, &r.foreground, r.compact)?;
                        (m.rgba, Some(m.baseline))
                    }
                    Some("table") => (
                        lumen_iced::math::render_table(&r.source, &r.foreground)?,
                        None,
                    ),
                    _ => return Err("Unknown preview format".into()),
                };
                let size = rgba.dimensions();
                let media = lumen_iced::media::single(rgba, size, 1, 1);
                let id = lumen_iced::media::save_owned_cache(root, &media, &owner)?;
                Ok::<_, String>(
                    serde_json::json!({"id":id,"width":size.0,"height":size.1,"baseline":baseline}),
                )
            })();
            result.unwrap_or_else(|error| serde_json::json!({"error":error}))
        })
        .collect();
    Ok(serde_json::json!({"results":results}))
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
#[cfg(unix)]
fn memory_limit() -> Result<(), String> {
    // Inherited by Poppler. Decoder lifetime is also capped by the watchdog above.
    for (resource, soft, hard) in [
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
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn math_batch_is_bounded_and_errors_are_per_item() {
        let dir = tempfile::tempdir().unwrap();
        assert!(super::render_math(dir.path(), b"[]").is_err());
        let batch = serde_json::json!([
            {"source":"\\pi^+\\pi^-","foreground":"#ffffff","compact":true},
            {"source":"\\input{secret}","foreground":"#ffffff","compact":true}
        ]);
        let result = super::render_math(dir.path(), &serde_json::to_vec(&batch).unwrap()).unwrap();
        let id = result["results"][0]["id"].as_str().unwrap();
        assert!(lumen_iced::media::read_cache(dir.path(), id).is_ok());
        assert!(result["results"][1]["error"].is_string());
    }
}

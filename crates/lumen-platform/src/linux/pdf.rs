//! Poppler PDF backend. Runs inside the disposable, resource-limited helper.
//! Only fixed executables + argv; untrusted paths never become shell commands.
use crate::PdfPage;
use std::{
    io::{Read, Write},
    process::{Command, Stdio},
};

fn poppler(
    name: &str,
    args: &[&std::ffi::OsStr],
    input: &[u8],
    limit: u64,
) -> Result<Vec<u8>, String> {
    let mut command = Command::new(name);
    command
        .args(args)
        .env("LC_ALL", "C")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::process::CommandExt;
        let parent = std::process::id() as libc::pid_t;
        // Superseded requests/watchdog may kill lumen-media, so Poppler must
        // not outlive it. Close the fork->prctl race by rechecking the parent.
        unsafe {
            command.pre_exec(move || {
                if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
                if libc::getppid() != parent {
                    return Err(std::io::Error::other("PDF helper exited"));
                }
                Ok(())
            });
        }
    }
    let mut child = command
        .spawn()
        .map_err(|e| format!("PDF preview: {name}: {e}. Install poppler-utils."))?;
    let mut stdin = child.stdin.take().unwrap();
    let bytes = input.to_vec();
    let writer = std::thread::spawn(move || stdin.write_all(&bytes));
    let stderr = child.stderr.take().unwrap();
    let errors = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stderr.take(4096).read_to_end(&mut bytes);
        bytes
    });
    let mut output = Vec::new();
    let read = child
        .stdout
        .take()
        .unwrap()
        .take(limit + 1)
        .read_to_end(&mut output);
    if read.is_err() || output.len() as u64 > limit {
        let _ = child.kill();
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    let _ = writer.join();
    let stderr = errors.join().unwrap_or_default();
    read.map_err(|e| e.to_string())?;
    if output.len() as u64 > limit {
        return Err("PDF output limit".into());
    }
    if !status.success() {
        return Err(format!(
            "PDF preview: {name} failed: {}",
            String::from_utf8_lossy(&stderr)
                .chars()
                .take(400)
                .collect::<String>()
        ));
    }
    Ok(output)
}

pub fn render(bytes: &[u8], page: u32) -> Result<PdfPage, String> {
    if page == 0 {
        return Err("PDF page out of range".into());
    }
    // Pipes avoid orphaned PDF/raster scratch files when a request is killed.
    let page_arg = page.to_string();
    let metadata = poppler(
        "/usr/bin/pdfinfo",
        &[
            "-f".as_ref(),
            page_arg.as_ref(),
            "-l".as_ref(),
            page_arg.as_ref(),
            "-".as_ref(),
        ],
        bytes,
        65536,
    )?;
    let metadata = String::from_utf8_lossy(&metadata);
    let pages = metadata
        .lines()
        .find_map(|line| {
            line.strip_prefix("Pages:")
                .and_then(|v| v.trim().parse::<u32>().ok())
        })
        .filter(|n| *n > 0)
        .ok_or("PDF page count unavailable")?;
    if page > pages {
        return Err("PDF page out of range".into());
    }
    let mut dimensions = metadata
        .lines()
        .find_map(|line| {
            let (_, size) = line.split_once("size:")?;
            let mut values = size.split_whitespace();
            let width = values.next()?.parse::<f64>().ok()?;
            if values.next()? != "x" {
                return None;
            }
            let height = values.next()?.parse::<f64>().ok()?;
            // Match Windows PDF's 96-DPI logical source dimensions (PDF uses 72 pt).
            (width.is_finite()
                && height.is_finite()
                && width > 0.
                && height > 0.
                && width <= 1_000_000.
                && height <= 1_000_000.)
                .then_some((
                    (width * 96. / 72.).round() as u32,
                    (height * 96. / 72.).round() as u32,
                ))
        })
        .ok_or("PDF page dimensions unavailable")?;
    let rotation = metadata
        .lines()
        .find_map(|line| {
            line.split_once("rot:")
                .and_then(|(_, value)| value.trim().parse::<i32>().ok())
        })
        .unwrap_or(0);
    if rotation.rem_euclid(180) == 90 {
        dimensions = (dimensions.1, dimensions.0);
    }
    let encoded = poppler(
        "/usr/bin/pdftoppm",
        &[
            "-f".as_ref(),
            page_arg.as_ref(),
            "-l".as_ref(),
            page_arg.as_ref(),
            "-scale-to".as_ref(),
            "2048".as_ref(),
            "-singlefile".as_ref(),
            "-png".as_ref(),
            "-".as_ref(),
        ],
        bytes,
        32 * 1024 * 1024,
    )?;
    let mut reader =
        image::ImageReader::with_format(std::io::Cursor::new(encoded), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(2048);
    limits.max_image_height = Some(2048);
    limits.max_alloc = Some(32 * 1024 * 1024);
    reader.limits(limits);
    let rgba = reader.decode().map_err(|e| e.to_string())?.into_rgba8();
    Ok(PdfPage {
        rgba,
        source_size: dimensions,
        page,
        pages,
    })
}

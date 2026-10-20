//! Poppler PDF backend. Runs inside the disposable, resource-limited helper.
//! Only fixed executables + argv; untrusted paths never become shell commands.
use crate::media::{single, Media};
use std::{
    io::Write,
    process::{Command, Stdio},
};

fn poppler(name: &str, args: &[&std::ffi::OsStr]) -> Result<Vec<u8>, String> {
    let output = Command::new(name)
        .args(args)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("PDF preview: {name}: {e}. Install poppler-utils."))?;
    if !output.status.success() {
        return Err(format!(
            "PDF preview: {name} failed: {}",
            String::from_utf8_lossy(&output.stderr)
                .chars()
                .take(400)
                .collect::<String>()
        ));
    }
    if output.stdout.len() > 65536 {
        return Err("PDF metadata limit".into());
    }
    Ok(output.stdout)
}

pub fn render(bytes: &[u8], page: u32) -> Result<Media, String> {
    if page == 0 {
        return Err("PDF page out of range".into());
    }
    let dir = tempfile::Builder::new()
        .prefix("lumen-pdf-")
        .tempdir()
        .map_err(|e| e.to_string())?;
    let source = dir.path().join("input.pdf");
    std::fs::File::create(&source)
        .and_then(|mut f| f.write_all(bytes))
        .map_err(|e| e.to_string())?;
    let metadata = poppler("/usr/bin/pdfinfo", &[source.as_os_str()])?;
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
    let output = dir.path().join("page");
    let page_arg = page.to_string();
    poppler(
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
            source.as_os_str(),
            output.as_os_str(),
        ],
    )?;
    let file = output.with_extension("png");
    if std::fs::metadata(&file).map_err(|e| e.to_string())?.len() > 32 * 1024 * 1024 {
        return Err("PDF raster limit".into());
    }
    let mut reader = image::ImageReader::open(&file).map_err(|e| e.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(2048);
    limits.max_image_height = Some(2048);
    limits.max_alloc = Some(32 * 1024 * 1024);
    reader.limits(limits);
    let rgba = reader.decode().map_err(|e| e.to_string())?.into_rgba8();
    let dimensions = rgba.dimensions();
    Ok(single(rgba, dimensions, page, pages))
}

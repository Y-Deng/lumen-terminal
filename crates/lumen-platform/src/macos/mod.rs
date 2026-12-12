//! macOS extension point. Basic portable PTY support; no parity claim.
use std::{env, path::PathBuf};
pub const DEFAULT_SHELL: &str = "default";
pub fn state_home(home: Option<PathBuf>) -> Result<PathBuf, String> {
    home.filter(|p| p.is_absolute())
        .map(|p| p.join("Library/Application Support/LumenIced"))
        .ok_or("HOME unavailable; cannot create isolated state".into())
}
pub fn render_pdf(bytes: &[u8], page: u32) -> Result<crate::PdfPage, String> {
    let path = env::var_os("PATH").unwrap_or_default();
    let directory = env::split_paths(&path)
        .chain(["/opt/homebrew/bin", "/usr/local/bin", "/opt/local/bin"].map(PathBuf::from))
        .find(|directory| {
            directory.is_absolute()
                && directory.join("pdfinfo").is_file()
                && directory.join("pdftoppm").is_file()
        })
        .ok_or("PDF preview needs Poppler (pdfinfo and pdftoppm)")?;
    crate::poppler::render(&directory, bytes, page)
}
pub fn process_running(pid: u32) -> bool {
    // Read-only probe, not process-tree ownership or cancellation.
    unsafe {
        libc::kill(pid as libc::pid_t, 0) == 0
            || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
    }
}

pub const MONOSPACE_FONT: &str = "Menlo";
pub const POSIX_SHELL: &str = "/bin/zsh";

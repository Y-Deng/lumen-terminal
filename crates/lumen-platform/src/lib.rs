//! OS boundary. No dependency on the terminal model, media cache, or GUI.
pub mod fonts;
#[cfg(target_os = "linux")]
pub(crate) mod linux;
#[cfg(target_os = "macos")]
pub(crate) mod macos;
pub mod paths;
#[cfg(any(target_os = "linux", test))]
mod poppler;
pub mod session;
mod shell;
#[cfg(unix)]
mod unix;
#[cfg(windows)]
pub(crate) mod windows;

#[cfg(target_os = "linux")]
pub use linux::{process_running, render_pdf, DEFAULT_SHELL, MONOSPACE_FONT, POSIX_SHELL};
#[cfg(target_os = "macos")]
pub use macos::{process_running, render_pdf, DEFAULT_SHELL, MONOSPACE_FONT, POSIX_SHELL};
#[cfg(unix)]
pub use unix::limits::memory_limit;
#[cfg(windows)]
pub use windows::process_job::ProcessJob;
#[cfg(windows)]
pub use windows::{memory_limit, process_running, render_pdf, DEFAULT_SHELL, MONOSPACE_FONT};

/// Platform PDF adapters return pixels, not GUI textures or cache identifiers.
pub struct PdfPage {
    pub rgba: image::RgbaImage,
    pub source_size: (u32, u32),
    pub page: u32,
    pub pages: u32,
}

/// Query the current PTY at the time the program is run, after any pane resize.
pub fn output_dimensions() -> Option<(u16, u16)> {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Console::{
            GetConsoleScreenBufferInfo, GetStdHandle, CONSOLE_SCREEN_BUFFER_INFO, STD_OUTPUT_HANDLE,
        };
        let mut info: CONSOLE_SCREEN_BUFFER_INFO = std::mem::zeroed();
        if GetConsoleScreenBufferInfo(GetStdHandle(STD_OUTPUT_HANDLE), &mut info) == 0 {
            return None;
        }
        let r = info.srWindow;
        Some(((r.Right - r.Left + 1) as u16, (r.Bottom - r.Top + 1) as u16))
    }
    #[cfg(unix)]
    unsafe {
        let mut size: libc::winsize = std::mem::zeroed();
        (libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut size) == 0)
            .then_some((size.ws_col, size.ws_row))
    }
}

/// Shared 128-bit nonce for pane and invocation lifetimes.
pub fn nonce() -> Result<String, String> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).map_err(|e| e.to_string())?;
    Ok(format!("{:032x}", u128::from_le_bytes(bytes)))
}

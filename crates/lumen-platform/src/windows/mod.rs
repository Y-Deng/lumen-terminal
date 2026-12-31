pub(crate) mod conpty_runtime;
pub(crate) mod handshake;
mod limits;
mod pdf;
pub(crate) mod plugin_watch;
pub(crate) mod process_job;
pub(crate) mod shell;
pub use limits::memory_limit;
pub use pdf::render as render_pdf;
pub const DEFAULT_SHELL: &str = "powershell";

pub fn process_running(pid: u32) -> bool {
    unsafe {
        use windows_sys::Win32::{
            Foundation::{CloseHandle, WAIT_TIMEOUT},
            System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE},
        };
        let handle = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if handle.is_null() {
            return false;
        }
        let running = WaitForSingleObject(handle, 0) == WAIT_TIMEOUT;
        CloseHandle(handle);
        running
    }
}

pub const MONOSPACE_FONT: &str = "Cascadia Mono";

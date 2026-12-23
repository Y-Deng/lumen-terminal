//! Acceptance dispatch; never run PowerShell fixtures on another OS.
#[cfg(windows)]
#[path = "acceptance/windows.rs"]
mod implementation;
#[cfg(target_os = "macos")]
#[path = "acceptance/macos.rs"]
mod implementation;
#[cfg(not(any(windows, target_os = "macos")))]
#[path = "acceptance/unavailable.rs"]
mod implementation;
pub use implementation::*;

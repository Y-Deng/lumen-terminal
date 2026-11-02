//! Acceptance dispatch; never run PowerShell fixtures on another OS.
#[cfg(windows)]
#[path = "acceptance/windows.rs"]
mod implementation;
#[cfg(not(windows))]
#[path = "acceptance/unavailable.rs"]
mod implementation;
pub use implementation::*;

//! Imported from the Linux preview branch; revalidate after workspace integration.
mod pdf;
pub(crate) mod process_session;
pub use pdf::render as render_pdf;
pub use process_session::running as process_running;
pub const DEFAULT_SHELL: &str = "default";

pub const MONOSPACE_FONT: &str = "Noto Sans Mono CJK SC";
pub const POSIX_SHELL: &str = "/bin/bash";

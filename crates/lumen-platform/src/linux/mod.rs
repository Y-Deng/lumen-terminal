//! Imported from the Linux preview branch; revalidate after workspace integration.
pub(crate) mod process_session;
pub use process_session::running as process_running;
pub const DEFAULT_SHELL: &str = "default";

pub const MONOSPACE_FONT: &str = "Noto Sans Mono CJK SC";
pub const POSIX_SHELL: &str = "/bin/bash";

pub fn render_pdf(bytes: &[u8], page: u32) -> Result<crate::PdfPage, String> {
    crate::poppler::render(std::path::Path::new("/usr/bin"), bytes, page)
}

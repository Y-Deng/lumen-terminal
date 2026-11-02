//! The latest GUI scenarios have not yet been ported from Windows.
use std::path::{Path, PathBuf};
#[derive(Default)]
pub struct Smoke {
    pub screenshot_error: Option<String>,
    pub colored_pixels: usize,
    pub green_pixels: usize,
}
impl Smoke {
    pub fn new(_: PathBuf) -> Self {
        Self::default()
    }
    pub fn step(&mut self, _: &mut crate::app::App) -> iced::Task<crate::app::Message> {
        iced::exit()
    }
}
pub fn prepare(_: &Path) -> Result<(), String> {
    Err("This workspace's GUI acceptance runner is Windows-only. Port and revalidate the Linux/macOS scenarios before enabling --self-test.".into())
}

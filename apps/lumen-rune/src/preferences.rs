//! Rune keeps its own settings. Import only the two Iced appearance fields once.
use crate::{Config, Waker, surface::DEFAULT_FONT};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::mpsc,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Display {
    pub scale: f32,
    pub chinese_font: String,
    pub accent: usize,
    pub lines: u8,
    pub status: bool,
    pub low_latency: bool,
    pub restore_layout: bool,
}
impl Default for Display {
    fn default() -> Self {
        Self {
            scale: 1.,
            chinese_font: String::new(),
            accent: 0,
            lines: 3,
            status: true,
            low_latency: true,
            restore_layout: false,
        }
    }
}
impl Display {
    pub fn normalize(&mut self) {
        self.scale = if self.scale.is_finite() {
            (self.scale * 100.).round().clamp(70., 250.) / 100.
        } else {
            1.
        };
        self.lines = self.lines.clamp(1, 12);
        if self.accent >= COLORS.len() {
            self.accent = 0;
        }
        if self.chinese_font.len() > 160 || self.chinese_font.chars().any(char::is_control) {
            self.chinese_font.clear();
        }
    }
    pub fn read(file: &Path) -> Self {
        let mut d = fs::read(file)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Self>(&bytes).ok())
            .unwrap_or_default();
        d.normalize();
        d
    }
    pub fn zoom(&mut self, dir: i8) {
        self.scale = if dir == 0 {
            1.
        } else {
            self.scale + dir as f32 * 0.1
        };
        self.normalize();
    }
}
pub const COLORS: [(u32, &str); 4] = [
    (0x85e1c2, "青瓷"),
    (0x9ebaff, "雾蓝"),
    (0xc7acf8, "紫藤"),
    (0xf8c987, "琥珀"),
];
pub struct Preferences {
    pub display: Display,
    pub root: PathBuf,
    pub fonts: Option<&'static [&'static str]>,
    pending: Option<mpsc::Receiver<&'static [&'static str]>>,
    pub error: Option<String>,
    pub initial_latency: bool,
}
impl Preferences {
    pub fn new(c: &Config) -> Self {
        let base = lumen_platform::paths::state_home().ok();
        let root = if c.testing {
            c.cwd.join("RuneSettings")
        } else {
            base.as_ref()
                .map(|p| p.with_file_name("LumenRune"))
                .unwrap_or_else(|| c.root.join("RuneSettings"))
        };
        let path = root.join("display.json");
        let display = if !c.testing
            && !path.exists()
            && let Some(dir) = base
        {
            Display::read(&dir.join("display.json"))
        } else {
            Display::read(&path)
        };
        Self {
            root,
            fonts: None,
            pending: None,
            error: None,
            initial_latency: display.low_latency,
            display,
        }
    }
    pub fn family(&self) -> &'static str {
        self.fonts
            .and_then(|f| f.iter().copied().find(|n| *n == self.display.chinese_font))
            .unwrap_or(DEFAULT_FONT)
    }
    pub fn load_fonts(&mut self, wake: Waker) {
        if self.pending.is_some() || self.fonts.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(lumen_platform::fonts::chinese_families());
            wake();
        });
    }
    pub fn poll(&mut self) -> bool {
        let Some(rx) = &self.pending else {
            return false;
        };
        match rx.try_recv() {
            Ok(fonts) => self.fonts = Some(fonts),
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(_) => self.error = Some("无法读取系统字体".into()),
        }
        self.pending = None;
        true
    }
    pub fn save(&mut self) {
        self.display.normalize();
        self.error = save(&self.root.join("display.json"), &self.display)
            .err()
            .map(|_| "保存失败，请检查配置目录的写入权限".into());
    }
}
pub fn save(path: &Path, value: &impl Serialize) -> std::io::Result<()> {
    fs::create_dir_all(path.parent().unwrap())?;
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&tmp, serde_json::to_vec_pretty(value)?)?;
    fs::rename(tmp, path)
}

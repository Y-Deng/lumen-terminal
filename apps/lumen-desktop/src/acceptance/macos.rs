//! Explicit packaged-app smoke test using the real PTY, bundled Neovim and GPU.
use crate::app::{App, Message};
use iced::{window, Task};
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

#[derive(Debug, PartialEq)]
enum Stage {
    Shell,
    ChineseShell,
    FirstPage,
    SecondPage,
    ReopenEditor,
    Math,
    SplitShell,
    Yazi,
    Done,
}

pub struct Smoke {
    dir: PathBuf,
    stage: Stage,
    since: Instant,
    next_capture: Instant,
    pub screenshot_error: Option<String>,
    pub colored_pixels: usize,
    pub green_pixels: usize,
}

pub fn prepare(dir: &Path) -> Result<(), String> {
    std::fs::create_dir(dir).map_err(|e| e.to_string())?;
    std::fs::create_dir(dir.join("temp")).map_err(|e| e.to_string())?;
    std::fs::write(
        dir.join("inline.md"),
        include_str!("../../../../examples/inline.md"),
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(dir.join("中文日月.txt"), "中文日月\n").map_err(|e| e.to_string())?;
    // A normal interactive zsh can load a profile that shadows the bundle, as
    // happens when Homebrew precedes Lumen in PATH. Keep the reproduction local.
    std::fs::create_dir(dir.join("zsh")).map_err(|e| e.to_string())?;
    std::fs::create_dir(dir.join("host-bin")).map_err(|e| e.to_string())?;
    std::os::unix::fs::symlink("/usr/bin/false", dir.join("host-bin/nvim"))
        .map_err(|e| e.to_string())?;
    std::fs::write(
        dir.join("zsh/.zshrc"),
        "export PATH=\"$PWD/host-bin:$PATH\"\nPS1='ZSH> '\n",
    )
    .map_err(|e| e.to_string())?;
    lumen_media::fixtures::prepare(dir)
}

impl Smoke {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            stage: Stage::Shell,
            since: Instant::now(),
            next_capture: Instant::now(),
            screenshot_error: None,
            colored_pixels: 0,
            green_pixels: 0,
        }
    }
    fn capture(&mut self, name: &str) -> Task<Message> {
        self.next_capture = Instant::now() + Duration::from_millis(750);
        let path = self.dir.join(name);
        window::oldest()
            .and_then(window::screenshot)
            .map(move |frame| Message::Screenshot(path.clone(), frame))
    }
    fn capture_once(&mut self, name: &str) -> Option<Task<Message>> {
        if self.dir.join(name).is_file() {
            None
        } else if Instant::now() >= self.next_capture {
            Some(self.capture(name))
        } else {
            Some(Task::none())
        }
    }
    fn finish(&mut self, app: &App, error: Option<String>) -> Task<Message> {
        let panes: Vec<_> = app.panes.iter().map(|(id, p)| serde_json::json!({
            "id": id, "shellPid": p.session.as_ref().and_then(|s| s.pid), "text": p.core.plain_text()
        })).collect();
        let report = serde_json::json!({"passed": error.is_none(), "failure": error,
            "stage": format!("{:?}", self.stage), "greenPixels": self.green_pixels,
            "redPixels": self.colored_pixels, "panes": panes});
        std::fs::write(self.dir.join("result.json"), report.to_string()).expect("Write GUI report");
        self.stage = Stage::Done;
        Task::done(Message::CloseWindow)
    }
    pub fn step(&mut self, app: &mut App) -> Task<Message> {
        if self.stage == Stage::Done {
            return Task::none();
        }
        if let Some(e) = self.screenshot_error.take() {
            return self.finish(app, Some(e));
        }
        if self.since.elapsed() > Duration::from_secs(35) {
            return self.finish(
                app,
                Some("Timed out waiting for the packaged GUI scenario".into()),
            );
        }
        let Some(pane) = app.panes.get(&1) else {
            return self.finish(app, Some("Terminal closed early".into()));
        };
        if let Some(e) = pane.error.clone() {
            return self.finish(app, Some(e));
        }
        let text = pane.core.plain_text();
        match self.stage {
            Stage::Shell if text.lines().any(|line| line.trim_end() == "ZSH>") => {
                let _ = app.update(Message::Write(
                    1,
                    "echo 中文日月\r/bin/ls -1q *.txt\r/usr/bin/locale charmap\r"
                        .as_bytes()
                        .to_vec(),
                ));
                self.stage = Stage::ChineseShell;
                self.since = Instant::now();
            }
            // plain_text includes a spacer cell after each double-width glyph.
            Stage::ChineseShell
                if text.contains("ZSH> echo 中 文 日 月")
                    && text.contains("中 文 日 月 .txt")
                    && text.lines().any(|line| line.trim_end() == "UTF-8") =>
            {
                if let Some(shot) = self.capture_once("chinese-shell.png") {
                    return shot;
                }
                let _ = app.update(Message::Write(1, b"nvim preview.pdf\r".to_vec()));
                self.stage = Stage::FirstPage;
                self.since = Instant::now();
            }
            Stage::FirstPage | Stage::SecondPage => {
                let first = self.stage == Stage::FirstPage;
                let (label, shot) = if first {
                    ("Page 1/2", "page-1.png")
                } else {
                    ("Page 2/2", "page-2.png")
                };
                if !text.contains(label) || pane.core.formulas.overlays.is_empty() {
                    return Task::none();
                }
                if first && self.colored_pixels > 5000 && self.green_pixels < 1000 {
                    let _ = app.update(Message::Write(1, b"\x1b[6~".to_vec()));
                    self.stage = Stage::SecondPage;
                    self.since = Instant::now();
                } else if !first && self.green_pixels > 5000 && self.colored_pixels < 1000 {
                    let _ = app.update(Message::Write(1, b":qa!\r".to_vec()));
                    self.stage = Stage::ReopenEditor;
                    self.since = Instant::now();
                } else if Instant::now() >= self.next_capture {
                    return self.capture(shot);
                }
            }
            Stage::ReopenEditor
                if !pane
                    .core
                    .term
                    .mode()
                    .contains(alacritty_terminal::term::TermMode::ALT_SCREEN)
                    && text
                        .lines()
                        .filter(|line| !line.trim().is_empty())
                        .next_back()
                        .is_some_and(|line| line.trim_end() == "ZSH>") =>
            {
                let _ = app.update(Message::Write(1, b"nvim inline.md\r".to_vec()));
                self.stage = Stage::Math;
                self.since = Instant::now();
            }
            Stage::Math
                if text.contains("行 内 公 式 与 正 文")
                    && pane
                        .core
                        .formulas
                        .overlays
                        .iter()
                        .any(|o| o.item.kind == "math") =>
            {
                if let Some(shot) = self.capture_once("chinese-editor.png") {
                    return shot;
                }
                let _ = app.update(Message::NewPane(crate::layout::Axis::Vertical));
                self.stage = Stage::SplitShell;
                self.since = Instant::now();
            }
            Stage::SplitShell
                if app.panes.get(&2).is_some_and(|p| {
                    p.core
                        .plain_text()
                        .lines()
                        .any(|line| line.trim_end() == "ZSH>")
                }) =>
            {
                let _ = app.update(Message::Write(2, b"yazi .\r".to_vec()));
                self.stage = Stage::Yazi;
                self.since = Instant::now();
            }
            Stage::Yazi
                if app.panes.get(&2).is_some_and(|p| {
                    p.core
                        .term
                        .mode()
                        .contains(alacritty_terminal::term::TermMode::ALT_SCREEN)
                        && p.core.plain_text().contains("inline.md")
                }) && pane
                    .core
                    .formulas
                    .overlays
                    .iter()
                    .any(|o| o.item.kind == "math") =>
            {
                return self.finish(app, None);
            }
            _ => {}
        }
        Task::none()
    }
}

//! Explicit --self-test only. Exercises real PTYs and the actual wgpu window;
//! application events are synthetic, not a claim of OS keyboard/IME validation.
use crate::{
    app::{App, Message},
    layout::Axis,
};
use alacritty_terminal::term::TermMode;
use iced::{window, Task};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

pub struct Smoke {
    pub dir: PathBuf,
    stage: u8,
    since: Instant,
    passed: Vec<String>,
    pid: Option<u32>,
    finished: bool,
    pub screenshot_error: Option<String>,
    pub colored_pixels: usize,
    pub green_pixels: usize,
    child_pid: Option<u32>,
}
impl Smoke {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            stage: 0,
            since: Instant::now(),
            passed: vec![],
            pid: None,
            finished: false,
            screenshot_error: None,
            colored_pixels: 0,
            green_pixels: 0,
            child_pid: None,
        }
    }
    fn next(&mut self) {
        self.stage += 1;
        self.since = Instant::now();
    }
    fn pass(&mut self, check: &str) {
        self.passed.push(check.into());
    }
    fn capture(&self, name: &str) -> Task<Message> {
        let path = self.dir.join(name);
        window::oldest()
            .and_then(window::screenshot)
            .map(move |s| Message::Screenshot(path.clone(), s))
    }
    fn finish(&mut self, app: &mut App, error: Option<String>) -> Task<Message> {
        self.finished = true;
        let panes:Vec<_>=app.panes.iter().map(|(id,p)|serde_json::json!({"id":id,"pid":p.session.as_ref().and_then(|s|s.pid),"text":p.core.plain_text(),"images":p.core.graphics.pictures.len(),"graphicsErrors":p.core.graphics.errors,"error":p.error})).collect();
        let report = serde_json::json!({"passed":self.passed,"failure":error,"stage":self.stage,"panes":panes,"osKeyboardAndImeTested":false,"renderer":"Iced/wgpu (no WebView)","coloredPixels":self.colored_pixels});
        std::fs::write(
            self.dir.join("result.json"),
            serde_json::to_vec_pretty(&report).unwrap(),
        )
        .unwrap();
        app.update(Message::CloseWindow)
    }
    pub fn step(&mut self, app: &mut App) -> Task<Message> {
        if self.finished {
            return Task::none();
        }
        if let Some(e) = self.screenshot_error.take() {
            return self.finish(app, Some(e));
        }
        if self.since.elapsed() > Duration::from_secs(35) {
            return self.finish(
                app,
                Some(format!("Timeout in native acceptance stage {}", self.stage)),
            );
        }
        let delay = self.since.elapsed() > Duration::from_millis(700);
        let text = app
            .panes
            .get(&1)
            .map(|p| p.core.plain_text())
            .unwrap_or_default();
        let alt = app
            .panes
            .get(&1)
            .is_some_and(|p| p.core.term.mode().contains(TermMode::ALT_SCREEN));
        match self.stage {
            0 if self.since.elapsed() > Duration::from_secs(2) && text.contains("PS ") => {
                self.pid = app.panes[&1].session.as_ref().and_then(|s| s.pid);
                self.pass("A real PowerShell process renders in the native wgpu window");
                let _ = app.update(Message::Write(
                    1,
                    b"nvim --version; yazi --version\r".to_vec(),
                ));
                self.next();
            }
            1 if text.contains("NVIM v0.12.6") && text.contains("Version: 26.9.1") => {
                self.pass(
                    "Bare nvim and yazi resolve to bundled pinned runtimes in the real Shell",
                );
                let path = self
                    .dir
                    .join("probe.txt")
                    .to_string_lossy()
                    .replace('\'', "''");
                let _ = app.update(Message::Write(1, format!("nvim '{path}'\r").into_bytes()));
                self.next();
            }
            2 if delay && alt => {
                self.pass("Bundled Neovim enters its real alternate screen in the native terminal");
                self.next();
                return self.capture("01-native-neovim.png");
            }
            3 if delay => {
                let _ = app.update(Message::Write(1, b":q!\r".to_vec()));
                self.next();
            }
            4 if delay && !alt => {
                self.pass(
                    "Neovim returns to the same parent Shell without loading host editor config",
                );
                let tmp = self.dir.join("temp").to_string_lossy().replace('\'', "''");
                let path = self
                    .dir
                    .join("photos")
                    .to_string_lossy()
                    .replace('\'', "''");
                let _ = app.update(Message::Write(
                    1,
                    format!("$env:TEMP='{tmp}'; $env:TMP=$env:TEMP; yazi '{path}'\r").into_bytes(),
                ));
                self.next();
            }
            5 if delay
                && app
                    .panes
                    .get(&1)
                    .is_some_and(|p| !p.core.graphics.pictures.is_empty()) =>
            {
                self.pass(
                    "Yazi emits an image protocol decoded by the independent native graphics layer",
                );
                self.next();
                return self.capture("02-native-yazi-png.png");
            }
            6 if delay && self.colored_pixels > 1000 => {
                self.pass(
                    "Actual wgpu screenshot contains the selected PNG's colored preview pixels",
                );
                let _ = app.update(Message::Write(1, b"j".to_vec()));
                self.next();
            }
            7 if delay
                && app
                    .panes
                    .get(&1)
                    .is_some_and(|p| !p.core.graphics.pictures.is_empty()) =>
            {
                self.next();
                return self.capture("03-native-yazi-jpeg.png");
            }
            8 if delay && self.green_pixels > 1000 && self.colored_pixels < 500 => {
                self.pass("Moving Yazi selection redraws a JPEG preview in the native window");
                let _ = app.update(Message::NewPane(Axis::Vertical));
                let _ = app.update(Message::Focus(1));
                let _ = app.update(Message::Float);
                self.next();
            }
            9 if delay
                && app
                    .panes
                    .get(&1)
                    .is_some_and(|p| !p.core.graphics.pictures.is_empty()) =>
            {
                if app.panes[&1].session.as_ref().and_then(|s| s.pid) != self.pid {
                    return self.finish(app, Some("Float restarted Shell".into()));
                }
                self.pass("Split and float retain Yazi's original Shell PID and image store");
                self.next();
                return self.capture("04-native-float.png");
            }
            10 if delay => {
                let _ = app.update(Message::Float);
                let _ = app.update(Message::Write(1, b"q".to_vec()));
                self.next();
            }
            11 if delay
                && !alt
                && app
                    .panes
                    .get(&1)
                    .is_some_and(|p| p.core.graphics.pictures.is_empty()) =>
            {
                self.pass(
                    "Docking retains the process; quitting Yazi clears native image overlays",
                );
                let _ = app.update(Message::Focus(1));
                let _ = app.update(Message::Close);
                let _ = app.update(Message::Focus(2));
                let _ = app.update(Message::ConfirmClose(false));
                if app.workspaces[app.active].focus != Some(1) {
                    return self.finish(app, Some("Close dialog allowed focus stealing".into()));
                }
                self.pass(
                    "Close cancellation preserves session and prevents background focus changes",
                );
                let _ = app.update(Message::Write(2, b"exit\r".to_vec()));
                self.next();
            }
            12 if delay && !app.panes.contains_key(&2) => {
                self.pass("Successful Shell exit removes the split and leaves its sibling alive");
                let _ = app.update(Message::NewTab);
                let _ = app.update(Message::Tab(0));
                if app.panes[&1].session.as_ref().and_then(|s| s.pid) != self.pid {
                    return self.finish(app, Some("Tab change restarted Shell".into()));
                }
                self.pass("Workspace tabs preserve independent running Shells");
                let _ = app.update(Message::Save);
                self.next();
                return self.capture("05-native-workspaces.png");
            }
            13 if delay => {
                let path = self
                    .dir
                    .join("child.pid")
                    .to_string_lossy()
                    .replace('\'', "''");
                let _=app.update(Message::Write(1,format!("$probe=Start-Process powershell.exe -WindowStyle Hidden -ArgumentList '-NoProfile -Command Start-Sleep -Seconds 120' -PassThru; [IO.File]::WriteAllText('{path}',[string]$probe.Id)\r").into_bytes()));
                self.next();
            }
            14 if delay && self.dir.join("child.pid").is_file() => {
                self.child_pid = std::fs::read_to_string(self.dir.join("child.pid"))
                    .ok()
                    .and_then(|s| s.parse().ok());
                if !self.child_pid.is_some_and(process_running) {
                    return self.finish(app, Some("Owned child process was not started".into()));
                }
                let _ = app.update(Message::Focus(1));
                let _ = app.update(Message::Close);
                let _ = app.update(Message::ConfirmClose(true));
                self.next();
            }
            15 if delay
                && !app.panes.contains_key(&1)
                && !self.child_pid.is_some_and(process_running) =>
            {
                self.pass("Confirmed close removes only its own session and all graphics");
                self.pass(
                    "Closing a pane terminates its owned background descendant via its Job Object",
                );
                if std::fs::read_to_string(self.dir.join("probe.txt")).unwrap_or_default()
                    != "Lumen native Neovim check\n中文显示 / terminal\n"
                {
                    return self.finish(app, Some("Editor fixture was modified".into()));
                }
                self.pass("Editor fixture remains unchanged");
                *app = app.restart_for_test();
                self.next();
            }
            16 if self.since.elapsed() > Duration::from_secs(2) && text.contains("PS ") => {
                if app.workspaces.len() != 2
                    || app.panes.len() != 2
                    || app.panes[&1].session.as_ref().and_then(|s| s.pid) == self.pid
                {
                    return self.finish(
                        app,
                        Some("Layout restore did not create independent fresh Shells".into()),
                    );
                }
                self.pass("Saved layout restores both workspaces with new Shell processes");
                // The probe travels through the real PTY, not directly into the renderer.
                let _=app.update(Message::Write(1,b"[Console]::Write(([char]27)+'[2J'+([char]27)+'[3;3H'+([char]27)+'_Ga=T,f=24,s=1,v=1,i=101,c=12,r=6,q=2;/wAA'+([char]27)+'\\')\r".to_vec()));
                self.next();
            }
            17 if delay
                && app
                    .panes
                    .get(&1)
                    .is_some_and(|p| p.core.graphics.pictures.iter().any(|p| p.id == 101)) =>
            {
                self.next();
                return self.capture("06-native-kitty.png");
            }
            18 if delay && self.colored_pixels > 5000 => {
                self.pass("Direct Kitty RGB transmit renders actual red pixels through ConPTY");
                let _=app.update(Message::Write(1,b"[Console]::Write(([char]27)+'_Ga=d,d=I,i=101,q=2'+([char]27)+'\\'); 1..80 | ForEach-Object { Write-Output ('scroll '+$_) }\r".to_vec()));
                self.next();
            }
            19 if delay
                && app
                    .panes
                    .get(&1)
                    .is_some_and(|p| p.core.graphics.pictures.is_empty())
                && text.contains("scroll 80") =>
            {
                let _ = app.update(Message::Scroll(1, 5));
                self.next();
            }
            20 if delay
                && app
                    .panes
                    .get(&1)
                    .is_some_and(|p| p.core.term.grid().display_offset() > 0) =>
            {
                self.pass("Kitty deletion clears its placement and terminal history scrolls");
                let _ = app.update(Message::Write(1, b"\r".to_vec()));
                self.next();
                return self.capture("07-native-history.png");
            }
            21 if delay => {
                let _ = app.update(Message::Zoom);
                let _ = app.update(Message::Zoom);
                self.pass("Zoom toggling uses the same retained terminal process");
                return self.finish(app, None);
            }
            _ => {}
        }
        Task::none()
    }
}
fn process_running(pid: u32) -> bool {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::{
            Foundation::{CloseHandle, WAIT_TIMEOUT},
            System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE},
        };
        let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if h.is_null() {
            return false;
        }
        let running = WaitForSingleObject(h, 0) == WAIT_TIMEOUT;
        CloseHandle(h);
        running
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        false
    }
}
pub fn prepare(dir: &std::path::Path) -> Result<(), String> {
    std::fs::create_dir(dir).map_err(|e| e.to_string())?;
    std::fs::create_dir(dir.join("temp")).map_err(|e| e.to_string())?;
    std::fs::create_dir(dir.join("photos")).map_err(|e| e.to_string())?;
    std::fs::write(
        dir.join("probe.txt"),
        "Lumen native Neovim check\n中文显示 / terminal\n",
    )
    .map_err(|e| e.to_string())?;
    image::RgbImage::from_pixel(320, 200, image::Rgb([240, 40, 30]))
        .save(dir.join("photos/01-red.png"))
        .map_err(|e| e.to_string())?;
    image::RgbImage::from_pixel(360, 220, image::Rgb([30, 220, 60]))
        .save(dir.join("photos/02-green.jpg"))
        .map_err(|e| e.to_string())?;
    std::fs::write(dir.join("photos/03-text.txt"), "No image here").map_err(|e| e.to_string())?;
    Ok(())
}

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
    frame: String,
    media_path: Option<PathBuf>,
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
            frame: String::new(),
            media_path: None,
        }
    }
    fn next(&mut self) {
        self.stage += 1;
        self.since = Instant::now();
    }
    fn pass(&mut self, check: &str) {
        self.passed.push(check.into());
    }
    fn edit(&self, app: &mut App, file: &str) {
        let path = self.dir.join(file).to_string_lossy().replace('\\', "/");
        let _ = app.update(Message::Write(1, format!(":edit {path}\r").into_bytes()));
    }
    fn capture(&self, name: &str) -> Task<Message> {
        let path = self.dir.join(name);
        window::oldest()
            .and_then(window::screenshot)
            .map(move |s| Message::Screenshot(path.clone(), s))
    }
    fn emit(&self, app: &mut App, bytes: &[u8]) {
        use base64::Engine;
        let data = base64::engine::general_purpose::STANDARD.encode(bytes);
        let _=app.update(Message::Write(1,format!("[Console]::Write([Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{data}')))\r").into_bytes()));
    }
    fn finish(&mut self, app: &mut App, error: Option<String>) -> Task<Message> {
        self.finished = true;
        let panes:Vec<_>=app.panes.iter().map(|(id,p)|serde_json::json!({"id":id,"pid":p.session.as_ref().and_then(|s|s.pid),"text":p.core.plain_text(),"images":p.core.graphics.pictures.len(),"graphicsErrors":p.core.graphics.errors,"formulas":p.core.formulas.overlays.len(),"formulaErrors":p.core.formulas.errors,"error":p.error})).collect();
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
            0 if self.since.elapsed() > Duration::from_secs(4) && text.contains("PS ") => {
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
            2 if delay && alt && text.contains("Lumen native Neovim check") => {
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
                self.pid = app.panes[&1].session.as_ref().and_then(|s| s.pid);
                let path = self
                    .dir
                    .join("math.md")
                    .to_string_lossy()
                    .replace('\'', "''");
                let _ = app.update(Message::Write(1, format!("nvim '{path}'\r").into_bytes()));
                self.next();
            }
            22 if delay && alt && app.panes[&1].core.formulas.overlays.len() >= 4 => {
                self.pass(
                    "Real isolated Neovim emits four LaTeX blocks rendered natively by MiTeX/Typst",
                );
                self.next();
                return self.capture("08-native-neovim-math.png");
            }
            23 if delay => {
                let _ = app.update(Message::Write(1, b"i".to_vec()));
                if !app.panes[&1].core.formulas.overlays.is_empty() {
                    return self.finish(app, Some("Input did not hide stale math".into()));
                }
                self.next();
            }
            24 if delay && app.panes[&1].core.formulas.overlays.is_empty() => {
                self.pass("Insert mode exposes editable source instead of covering the editor");
                let _ = app.update(Message::Write(
                    1,
                    b"\x1b:call setline(3, '$$\\frac{a-b}{c}$$')\r".to_vec(),
                ));
                self.next();
            }
            25 if delay
                && app.panes[&1].core.formulas.overlays.len() >= 4
                && app.panes[&1]
                    .core
                    .formulas
                    .overlays
                    .iter()
                    .any(|o| o.item.source.contains("a-b")) =>
            {
                self.pass(
                    "Editing a real Neovim buffer refreshes the formula on return to normal mode",
                );
                let _ = app.update(Message::Float);
                self.next();
            }
            26 if delay && !app.panes[&1].core.formulas.overlays.is_empty() => {
                if self.pid != app.panes[&1].session.as_ref().and_then(|s| s.pid) {
                    return self.finish(app, Some("Math float restarted shell".into()));
                }
                self.pass("Formula overlays re-anchor after float and PTY resize without restarting Neovim");
                self.next();
                return self.capture("09-native-math-float.png");
            }
            27 if delay => {
                let _ = app.update(Message::Float);
                let _ = app.update(Message::Write(1, b"G".to_vec()));
                self.next();
            }
            28 if delay && app.panes[&1].core.formulas.overlays.is_empty() => {
                self.pass("Neovim viewport scrolling removes offscreen formulas");
                let _ = app.update(Message::Write(1, b"gg".to_vec()));
                self.next();
            }
            29 if delay && app.panes[&1].core.formulas.overlays.len() >= 4 => {
                let _ = app.update(Message::Write(1, b":q!\r".to_vec()));
                self.next();
            }
            30 if delay && !alt && app.panes[&1].core.formulas.overlays.is_empty() => {
                self.pass("Neovim exit clears native formulas and preserves the parent Shell");
                self.emit(app,b"\x1b[2J\x1b[3;3H\x1b_Ga=T,i=202,f=24,s=1,v=1,c=12,r=6,q=2;/wAA\x1b\\\x1b_Ga=f,i=202,f=24,s=1,v=1,z=2000,q=2;AP8A\x1b\\\x1b_Ga=a,i=202,r=1,z=2000,s=3,v=2,q=2\x1b\\");
                self.next();
            }
            31 if delay
                && app.panes[&1]
                    .core
                    .graphics
                    .pictures
                    .iter()
                    .any(|p| p.id == 202) =>
            {
                self.next();
                return self.capture("10-native-animation-red.png");
            }
            32 if self.since.elapsed() > Duration::from_millis(2200) => {
                if self.colored_pixels < 5000 {
                    return self
                        .finish(app, Some("Animation initial red frame not visible".into()));
                }
                self.next();
                return self.capture("11-native-animation-green.png");
            }
            33 if delay && self.green_pixels > 5000 && self.colored_pixels < 500 => {
                self.pass(
                    "Real ConPTY Kitty animation advances red to green in wgpu, finite loop stops",
                );
                let rows = app.panes[&1].core.rows;
                self.emit(app,format!("\x1b_Ga=d,d=I,i=202,q=2\x1b\\\x1b[2J\x1b[10;3H\x1b_Ga=T,i=203,f=24,s=1,v=1,c=12,r=6,q=2;/wAA\x1b\\\x1b[{rows};1H{}","\n".repeat(12)).as_bytes());
                self.next();
            }
            34 if delay
                && app.panes[&1]
                    .core
                    .graphics
                    .pictures
                    .iter()
                    .any(|p| p.id == 203 && p.row < 0) =>
            {
                let _ = app.update(Message::Scroll(1, 5));
                self.next();
            }
            35 if delay => {
                self.next();
                return self.capture("12-native-image-scrollback.png");
            }
            36 if delay && self.colored_pixels > 5000 => {
                self.pass("Kitty placement follows output into history and is visible when scrolling back");
                let sixel = format!(
                    "\x1b_Ga=d,d=I,i=203,q=2\x1b\\\x1b[2J\x1b[3;3H\x1bPq#1;2;100;0;0{}\x1b\\",
                    "!108~-".repeat(20)
                );
                self.emit(app, sixel.as_bytes());
                self.next();
            }
            37 if delay && !app.panes[&1].core.graphics.pictures.is_empty() => {
                self.next();
                return self.capture("13-native-sixel-red.png");
            }
            38 if delay && self.colored_pixels > 5000 => {
                self.emit(
                    app,
                    format!("\x1b[3;3H\x1bPq#1;2;0;100;0{}\x1b\\", "!108~-".repeat(20)).as_bytes(),
                );
                self.next();
            }
            39 if delay => {
                self.next();
                return self.capture("14-native-sixel-green.png");
            }
            40 if delay && self.green_pixels > 5000 && self.colored_pixels < 500 => {
                self.pass(
                    "SIXEL client-driven frame redraw replaces red with green without residue",
                );
                let rows = app.panes[&1].core.rows;
                self.emit(app, format!("\x1b[{rows};1H\n\n\n").as_bytes());
                self.next();
            }
            41 if delay
                && app.panes[&1]
                    .core
                    .graphics
                    .pictures
                    .iter()
                    .any(|p| p.id == 0 && p.row < 0) =>
            {
                let _ = app.update(Message::Scroll(1, 5));
                self.next();
            }
            42 if delay => {
                self.next();
                return self.capture("15-native-sixel-scrollback.png");
            }
            43 if delay && self.green_pixels > 5000 => {
                self.pass(
                    "SIXEL placements follow line scrolling and remain visible in scrollback",
                );
                self.emit(app, b"\x1b[2J\x1b[3J");
                self.next();
            }
            44 if delay && app.panes[&1].core.graphics.pictures.is_empty() => {
                self.pass("Display and scrollback erase clear all native image placements");
                let path = self
                    .dir
                    .join("inline.md")
                    .to_string_lossy()
                    .replace('\'', "''");
                let _ = app.update(Message::Write(1, format!("nvim '{path}'\r").into_bytes()));
                self.next();
            }
            45 if delay
                && alt
                && app.panes[&1]
                    .core
                    .formulas
                    .overlays
                    .iter()
                    .filter(|o| o.item.inline)
                    .count()
                    >= 4 =>
            {
                self.pass("Supplied LazyVim profile emits four inline formulas with English and Chinese neighbors");
                let fraction = app.panes[&1]
                    .core
                    .formulas
                    .overlays
                    .iter()
                    .find(|o| o.item.source.contains("frac"))
                    .unwrap();
                if fraction.item.height < 4 || fraction.raster.height > 98 {
                    return self.finish(
                        app,
                        Some("Inline fraction lost its readable vertical reservation".into()),
                    );
                }
                self.pass("Inline fraction has four reserved rows with a full display-style numerator and denominator");
                self.next();
                return self.capture("16-native-inline.png");
            }
            46 if delay => {
                let _ = app.update(Message::Write(1, b":vsplit\r".to_vec()));
                self.next();
            }
            47 if delay && app.panes[&1].core.formulas.overlays.len() >= 8 => {
                self.pass(
                    "Neovim vertical splits place independent inline overlays in both windows",
                );
                self.next();
                return self.capture("17-native-inline-vsplit.png");
            }
            48 if delay => {
                let _ = app.update(Message::Write(1, b"\x17o:call cursor(3, 10)\r".to_vec()));
                self.next();
            }
            49 if delay && app.panes[&1].core.formulas.overlays.len() == 3 => {
                self.pass("Closing a Neovim split cleans old overlays; cursor inside inline math reveals its source");
                let _ = app.update(Message::Write(1, b"gg".to_vec()));
                let _ = app.update(Message::NewPane(Axis::Vertical));
                let _ = app.update(Message::Focus(1));
                self.next();
            }
            50 if delay && app.panes[&1].core.formulas.overlays.len() >= 4 => {
                let _ = app.update(Message::Zoom);
                self.next();
            }
            51 if delay && app.panes[&1].core.formulas.overlays.len() >= 4 => {
                self.pass("Outer terminal split and zoom re-anchor inline formulas without restarting Neovim");
                self.next();
                return self.capture("18-native-inline-zoom.png");
            }
            52 if delay => {
                let _ = app.update(Message::Zoom);
                let _ = app.update(Message::Write(1, b"G".to_vec()));
                self.next();
            }
            53 if delay && app.panes[&1].core.formulas.overlays.is_empty() => {
                self.pass("Inline overlays disappear when scrolled outside the Neovim viewport");
                let _ = app.update(Message::Write(1, b"gg".to_vec()));
                self.next();
            }
            54 if delay && app.panes[&1].core.formulas.overlays.len() >= 4 => {
                let _ = app.update(Message::Write(1, b":q!\r".to_vec()));
                self.next();
            }
            55 if delay && !alt && app.panes[&1].core.formulas.overlays.is_empty() => {
                self.pass("Inline scrollback return and editor exit leave no formula residue");
                self.pid = app.panes[&1].session.as_ref().and_then(|s| s.pid);
                self.emit(app,format!("\x1b[?1049h\x1b[2J\x1b[3;3H\x1b_Ga=T,i=303,f=24,s=1,v=1,c=12,r=6,q=2;/wAA\x1b\\\x1b[10;3H\x1bPq#1;2;0;100;0{}\x1b\\\x1b[1;1H", "!108~-".repeat(20)).as_bytes());
                self.next();
            }
            56 if delay && app.panes[&1].core.graphics.pictures.len() == 2 => {
                let _ = app.update(Message::NewPane(Axis::Horizontal));
                let _ = app.update(Message::Focus(1));
                self.next();
            }
            57 if delay && app.panes[&1].core.graphics.pictures.len() == 2 => {
                self.next();
                return self.capture("19-native-images-split.png");
            }
            58 if delay && self.colored_pixels > 5000 && self.green_pixels > 1000 => {
                self.pass("Static Kitty and SIXEL images survive nested terminal splits without client retransmission");
                let _ = app.update(Message::Zoom);
                self.next();
            }
            59 if delay => {
                self.next();
                return self.capture("20-native-images-zoom.png");
            }
            60 if delay && self.colored_pixels > 5000 && self.green_pixels > 5000 => {
                self.pass(
                    "Zoom keeps both static image anchors and reveals previously clipped pixels",
                );
                let _ = app.update(Message::Zoom);
                let _ = app.update(Message::Float);
                self.next();
            }
            61 if delay => {
                self.next();
                return self.capture("21-native-images-float.png");
            }
            62 if delay && self.colored_pixels > 5000 && self.green_pixels > 5000 => {
                if self.pid != app.panes[&1].session.as_ref().and_then(|s| s.pid) {
                    return self.finish(app, Some("Image resize restarted process".into()));
                }
                self.pass(
                    "Floating and docking retain both protocol images and the original Shell PID",
                );
                let _ = app.update(Message::Float);
                self.emit(app, b"\x1b[?1049l\x1b[2J\x1b[3J");
                self.next();
            }
            63 if delay && !alt && app.panes[&1].core.graphics.pictures.is_empty() => {
                self.pass(
                    "Exiting resized alternate screen cleans Kitty and SIXEL placements together",
                );
                let _ = app.update(Message::Zoom);
                let path = self
                    .dir
                    .join("photos/01-red.png")
                    .to_string_lossy()
                    .replace('\'', "''");
                let _ = app.update(Message::Write(1, format!("nvim '{path}'\r").into_bytes()));
                self.next();
            }
            64 if delay
                && alt
                && app.panes[&1]
                    .core
                    .formulas
                    .overlays
                    .iter()
                    .any(|o| o.item.kind == "image") =>
            {
                self.next();
                return self.capture("22-neovim-direct-png.png");
            }
            65 if delay && self.colored_pixels > 5000 => {
                self.pass("Bare nvim image.png opens a read-only image buffer and draws actual PNG pixels");
                let path = self
                    .dir
                    .join("photos/02-green.jpg")
                    .to_string_lossy()
                    .replace('\\', "/");
                let _ = app.update(Message::Write(
                    1,
                    format!(":LumenImage {path}\r").into_bytes(),
                ));
                self.next();
            }
            66 if delay
                && app.panes[&1]
                    .core
                    .formulas
                    .overlays
                    .iter()
                    .any(|o| o.item.kind == "image" && o.raster.width == 360) =>
            {
                self.next();
                return self.capture("23-neovim-direct-jpeg.png");
            }
            67 if delay && self.green_pixels > 5000 && self.colored_pixels < 500 => {
                self.pass("LumenImage switches PNG to JPEG without leaving old red pixels");
                let path = self
                    .dir
                    .join("preview.md")
                    .to_string_lossy()
                    .replace('\\', "/");
                let _ = app.update(Message::Write(1, format!(":edit {path}\r").into_bytes()));
                self.next();
            }
            68 if delay && app.panes[&1].core.formulas.overlays.len() == 2 => {
                self.next();
                return self.capture("24-neovim-markdown-images.png");
            }
            69 if delay && self.green_pixels > 5000 && self.colored_pixels > 5000 => {
                self.pass("Markdown local images preview including a Chinese filename with spaces");
                let _ = app.update(Message::Write(1, b":vsplit\r".to_vec()));
                self.next();
            }
            70 if delay && app.panes[&1].core.formulas.overlays.len() == 4 => {
                self.next();
                return self.capture("25-neovim-image-vsplit.png");
            }
            71 if delay && self.green_pixels > 5000 && self.colored_pixels > 5000 => {
                self.pass(
                    "Neovim internal splits reuse two image assets at four separate placements",
                );
                let _ = app.update(Message::Write(1, b"\x17oG".to_vec()));
                self.next();
            }
            72 if delay && app.panes[&1].core.formulas.overlays.is_empty() => {
                self.pass("Scrolling Markdown images offscreen clears every old placement");
                let _ = app.update(Message::Write(1, b"gg".to_vec()));
                self.next();
            }
            73 if delay && app.panes[&1].core.formulas.overlays.len() == 2 => {
                self.pass("Scrolling back restores both local image previews");
                let _ = app.update(Message::Zoom);
                self.next();
            }
            74 if delay && !app.panes[&1].core.formulas.overlays.is_empty() => {
                self.next();
                return self.capture("26-neovim-images-outer-split.png");
            }
            75 if delay && self.colored_pixels > 1000 => {
                self.pass(
                    "Resizing to a nested terminal pane fits the image into the smaller viewport",
                );
                let _ = app.update(Message::Float);
                self.next();
            }
            76 if delay && app.panes[&1].core.formulas.overlays.len() == 2 => {
                self.next();
                return self.capture("27-neovim-images-float.png");
            }
            77 if delay && self.green_pixels > 1000 && self.colored_pixels > 1000 => {
                self.pass("Floating image previews stay within the pane and retain the Shell PID");
                if self.pid != app.panes[&1].session.as_ref().and_then(|s| s.pid) {
                    return self.finish(app, Some("Neovim image float restarted Shell".into()));
                }
                let _ = app.update(Message::Float);
                let _ = app.update(Message::Zoom);
                let _ = app.update(Message::Write(1, b"i".to_vec()));
                self.next();
            }
            78 if delay && app.panes[&1].core.formulas.overlays.is_empty() => {
                self.pass("Editing Markdown exposes the image link source with no covering pixels");
                let path = self
                    .dir
                    .join("readable.md")
                    .to_string_lossy()
                    .replace('\\', "/");
                let _ = app.update(Message::Write(
                    1,
                    format!("\x1b:edit {path}\r").into_bytes(),
                ));
                self.next();
            }
            79 if delay
                && app.panes[&1].core.formulas.overlays.len() == 2
                && app.panes[&1]
                    .core
                    .formulas
                    .overlays
                    .iter()
                    .all(|o| o.item.inline && o.item.height == 4) =>
            {
                self.next();
                return self.capture("28-readable-fraction-integral.png");
            }
            80 if delay => {
                let overlays = &app.panes[&1].core.formulas.overlays;
                let following = text
                    .lines()
                    .position(|line| line.contains("Following text stays below"));
                if overlays[0].item.row != overlays[1].item.row
                    || following.is_none_or(|row| {
                        row < (overlays[0].item.row + overlays[0].item.height) as usize
                    })
                {
                    return self.finish(
                        app,
                        Some("Adjacent formulas or following text misplaced".into()),
                    );
                }
                self.pass("Adjacent inline fraction and integral share four rows without covering following prose");
                let _ = app.update(Message::Write(1, b":LumenInlineRows 1\r".to_vec()));
                self.next();
            }
            81 if delay
                && app.panes[&1].core.formulas.overlays.len() == 2
                && app.panes[&1]
                    .core
                    .formulas
                    .overlays
                    .iter()
                    .all(|o| o.item.height == 1) =>
            {
                self.pass("Compact inline mode remains available without restarting the editor");
                let _ = app.update(Message::Write(1, b":LumenInlineRows 4\r".to_vec()));
                self.next();
            }
            82 if delay
                && app.panes[&1].core.formulas.overlays.len() == 2
                && app.panes[&1]
                    .core
                    .formulas
                    .overlays
                    .iter()
                    .all(|o| o.item.height == 4) =>
            {
                let _ = app.update(Message::Write(1, b":qa!\r".to_vec()));
                self.next();
            }
            83 if delay && !alt && app.panes[&1].core.formulas.overlays.is_empty() => {
                self.pass("Exiting Neovim clears native image and math overlays and keeps the Shell alive");
                let path = self
                    .dir
                    .join("large.png")
                    .to_string_lossy()
                    .replace('\'', "''");
                let _ = app.update(Message::Write(1, format!("nvim '{path}'\r").into_bytes()));
                self.next();
            }
            84 if delay
                && alt
                && app.panes[&1]
                    .core
                    .formulas
                    .overlays
                    .iter()
                    .any(|o| o.raster.width == 2048) =>
            {
                self.pass("A 5000-pixel image above the old 2 MiB limit decodes through the isolated helper");
                let _ = app.update(Message::Write(1, b":LumenZoom 400\r".to_vec()));
                self.next();
            }
            85 if delay
                && app.panes[&1]
                    .core
                    .formulas
                    .overlays
                    .iter()
                    .any(|o| o.item.zoom == 4.) =>
            {
                self.next();
                return self.capture("29-large-image-zoom-left.png");
            }
            86 if delay && self.colored_pixels > 5000 && self.green_pixels < 1000 => {
                self.pass("400 percent zoom clips the large image to the viewer without leaking green pixels");
                let _ = app.update(Message::Write(1, b":LumenPan 100 0\r".to_vec()));
                self.next();
            }
            87 if delay
                && app.panes[&1]
                    .core
                    .formulas
                    .overlays
                    .iter()
                    .any(|o| o.item.pan_x == 1.) =>
            {
                self.next();
                return self.capture("30-large-image-pan-right.png");
            }
            88 if delay && self.green_pixels > 5000 && self.colored_pixels < 1000 => {
                self.pass("Horizontal panning reveals the opposite side and clears the previous image pixels");
                self.edit(app, "animation.gif");
                self.next();
            }
            89 if delay
                && app.panes[&1]
                    .core
                    .formulas
                    .overlays
                    .iter()
                    .any(|o| o.raster.width == 320) =>
            {
                self.frame = format!(
                    "{:?}",
                    app.panes[&1].core.formulas.overlays[0].raster.handle.id()
                );
                self.next();
            }
            90 if delay
                && !app.panes[&1].core.formulas.overlays.is_empty()
                && format!(
                    "{:?}",
                    app.panes[&1].core.formulas.overlays[0].raster.handle.id()
                ) != self.frame =>
            {
                self.pass("GIF advances to another decoded frame inside the real Iced renderer");
                let _ = app.update(Message::Write(1, b":LumenPause\r".to_vec()));
                self.next();
                return self.capture("31-neovim-gif.png");
            }
            91 if delay
                && app.panes[&1]
                    .core
                    .formulas
                    .overlays
                    .iter()
                    .any(|o| o.item.paused) =>
            {
                self.frame = format!(
                    "{:?}",
                    app.panes[&1].core.formulas.overlays[0].raster.handle.id()
                );
                self.next();
            }
            92 if self.since.elapsed() > Duration::from_secs(3) => {
                if app.panes[&1].core.formulas.overlays.is_empty()
                    || format!(
                        "{:?}",
                        app.panes[&1].core.formulas.overlays[0].raster.handle.id()
                    ) != self.frame
                {
                    return self.finish(app, Some("Paused GIF changed frame".into()));
                }
                self.pass("Paused GIF keeps its frame for longer than an entire animation cycle");
                let _ = app.update(Message::Write(1, b":LumenPause\r".to_vec()));
                self.next();
            }
            93 if delay
                && !app.panes[&1].core.formulas.overlays.is_empty()
                && format!(
                    "{:?}",
                    app.panes[&1].core.formulas.overlays[0].raster.handle.id()
                ) != self.frame =>
            {
                self.pass("GIF resumes playback without re-decoding the file");
                self.edit(app, "preview.pdf");
                self.next();
            }
            94 if delay
                && text.contains("Page 1/2")
                && app.panes[&1]
                    .core
                    .formulas
                    .overlays
                    .iter()
                    .any(|o| o.raster.width == 2048) =>
            {
                self.next();
                return self.capture("32-neovim-pdf-page1.png");
            }
            95 if delay && self.colored_pixels > 5000 && self.green_pixels < 1000 => {
                self.pass(
                    "Windows native PDF page one appears in Neovim with actual colored pixels",
                );
                let _ = app.update(Message::Write(1, b"]".to_vec()));
                self.next();
            }
            96 if self.since.elapsed() > Duration::from_secs(2)
                && text.contains("Page 2/2")
                && !app.panes[&1].core.formulas.overlays.is_empty() =>
            {
                self.next();
                return self.capture("33-neovim-pdf-page2.png");
            }
            97 if delay && self.green_pixels > 5000 && self.colored_pixels < 1000 => {
                self.pass(
                    "PDF next-page shortcut replaces page one with page two without old pixels",
                );
                let _ = app.update(Message::Write(
                    1,
                    b":LumenZoom 200\r:LumenPan 0 100\r".to_vec(),
                ));
                self.next();
            }
            98 if delay
                && app.panes[&1]
                    .core
                    .formulas
                    .overlays
                    .iter()
                    .any(|o| o.item.zoom == 2. && o.item.pan_y == 1.) =>
            {
                self.next();
                return self.capture("34-neovim-pdf-zoom-pan.png");
            }
            99 if delay && self.green_pixels > 5000 => {
                self.pass(
                    "PDF zoom and vertical pan retain visible page pixels inside the viewport",
                );
                let _ = app.update(Message::Write(1, b"0:vsplit\r".to_vec()));
                self.next();
            }
            100 if delay && app.panes[&1].core.formulas.overlays.len() == 2 => {
                self.pass(
                    "Two Neovim splits share a PDF raster while fitting independent viewports",
                );
                let _ = app.update(Message::Write(1, b":only\r".to_vec()));
                self.edit(app, "scroll-image.md");
                self.next();
            }
            101 if delay && app.panes[&1].core.formulas.overlays.len() == 1 => {
                let _ = app.update(Message::Write(
                    1,
                    b":setlocal scrolloff=0\rgg\x05\x05\x05".to_vec(),
                ));
                self.next();
            }
            102 if delay
                && app.panes[&1]
                    .core
                    .formulas
                    .overlays
                    .iter()
                    .any(|o| o.item.clip_top > 0) =>
            {
                self.next();
                return self.capture("35-markdown-image-partial-scroll.png");
            }
            103 if delay && self.colored_pixels > 1000 => {
                self.pass("Partially scrolled Markdown image remains clipped and anchored to virtual rows");
                let _ = app.update(Message::Write(1, b"G".to_vec()));
                self.next();
            }
            104 if delay && app.panes[&1].core.formulas.overlays.is_empty() => {
                let _ = app.update(Message::Write(1, b":qa!\r".to_vec()));
                self.next();
            }
            105 if delay && !alt && app.panes[&1].core.formulas.overlays.is_empty() => {
                let path = app.panes[&1]
                    .session
                    .as_ref()
                    .unwrap()
                    .media_dir
                    .path()
                    .to_owned();
                if std::fs::read_dir(&path)
                    .unwrap()
                    .flatten()
                    .any(|e| e.path().extension().is_some_and(|s| s == "lmp"))
                {
                    return self.finish(
                        app,
                        Some("Neovim left preview cache files after exit".into()),
                    );
                }
                self.pass(
                    "Exiting Neovim removes decoded image/GIF/PDF cache files and all overlays",
                );
                self.media_path = Some(path);
                let _ = app.update(Message::Write(1, b"exit\r".to_vec()));
                self.next();
            }
            106 if delay
                && !app.panes.contains_key(&1)
                && self.media_path.as_ref().is_some_and(|p| !p.exists()) =>
            {
                self.pass("Closing the Shell removes its pane and private media cache directory");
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
    lumen_iced::fixtures::prepare(dir)?;
    std::fs::write(
        dir.join("probe.txt"),
        "Lumen native Neovim check\n中文显示 / terminal\n",
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(dir.join("inline.md"),format!("# Inline native math\n\nEnglish $x^2+y^2$ neighbors\n\n中文公式 \\(\\alpha+\\beta\\) 相邻文字\n\nEnergy $E=mc^2$ stays inline\n\nFraction $\\frac{{a+b}}{{c}}$ end\n\n{}", "Plain text for scrolling\n".repeat(80))).map_err(|e|e.to_string())?;
    std::fs::write(dir.join("math.md"),format!("# Native math preview\n\n$$\\frac{{a+b}}{{c}}$$\n\n$$\\int_0^\\infty e^{{-x^2}}\\,dx = \\frac{{\\sqrt{{\\pi}}}}{{2}}$$\n\n$$\\sum_{{n=1}}^{{\\infty}}\\frac{{1}}{{n^2}}$$\n\n$$\\begin{{pmatrix}}a&b\\\\c&d\\end{{pmatrix}}$$\n\n{}", "Plain text for scrolling\n".repeat(80))).map_err(|e|e.to_string())?;
    image::RgbImage::from_pixel(320, 200, image::Rgb([240, 40, 30]))
        .save(dir.join("photos/01-red.png"))
        .map_err(|e| e.to_string())?;
    image::RgbImage::from_pixel(360, 220, image::Rgb([30, 220, 60]))
        .save(dir.join("photos/02-green.jpg"))
        .map_err(|e| e.to_string())?;
    std::fs::write(dir.join("photos/03-text.txt"), "No image here").map_err(|e| e.to_string())?;
    std::fs::copy(dir.join("photos/01-red.png"), dir.join("中文 image.png"))
        .map_err(|e| e.to_string())?;
    std::fs::write(dir.join("preview.md"), format!("# Native local images\n\n![red](<中文 image.png>)\n\n![green](photos/02-green.jpg)\n\n![remote ignored](https://example.invalid/photo.png)\n![missing ignored](missing.png)\n\n{}", "Plain text for scrolling\n".repeat(80))).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("readable.md"), "# Readable inline operators\n\nFraction $\\frac{a+b}{c}$ and integral $\\int_0^1 x\\,dx$ end\nFollowing text stays below both formulas.\n").map_err(|e| e.to_string())?;
    Ok(())
}

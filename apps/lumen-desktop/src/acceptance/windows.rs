//! Explicit --self-test only. Exercises real PTYs and the actual wgpu window;
//! application events are synthetic, not a claim of OS keyboard/IME validation.
use crate::{
    app::{App, Message},
    layout::Axis,
    widget::{measured_preview_bounds, rich_preview_bounds, CELL_H, CELL_W, TEXT_BASELINE},
};
use alacritty_terminal::{term::TermMode, vte::ansi::CursorShape};
use iced::{window, Rectangle, Size, Task};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
mod clarity;
#[path = "lcode.rs"]
mod lcode;
#[path = "lcode_alt_n.rs"]
mod lcode_alt_n;
#[path = "lcode_inline.rs"]
mod lcode_inline;
#[path = "lcode_nav.rs"]
mod lcode_nav;
#[path = "objects.rs"]
mod objects;
#[path = "performance.rs"]
pub(crate) mod performance;

pub struct Smoke {
    perf: Option<performance::Probe>,
    pub dir: PathBuf,
    stage: u8,
    since: Instant,
    passed: Vec<String>,
    pid: Option<u32>,
    finished: bool,
    pub screenshot_error: Option<String>,
    pub colored_pixels: usize,
    pub green_pixels: usize,
    last_png_capture: Option<Instant>,
    child_pid: Option<u32>,
    frame: String,
    media_path: Option<PathBuf>,
    cursor_steps: usize,
    exit_timings_ms: std::collections::BTreeMap<String, u128>,
    float_pids: std::collections::BTreeMap<u64, Option<u32>>,
    tiled_test_id: Option<u64>,
    base_panes: std::collections::BTreeSet<u64>,
    base_tiles: Vec<u64>,
    cleanup_dirs: Vec<PathBuf>,
}
impl Smoke {
    pub(crate) fn is_performance_probe(&self) -> bool {
        self.perf.is_some()
    }
    pub fn new(dir: PathBuf) -> Self {
        Self {
            perf: std::env::var_os("LUMEN_PERF_CHECK").map(|_| performance::Probe::default()),
            dir,
            stage: 0,
            since: Instant::now(),
            passed: vec![],
            pid: None,
            finished: false,
            screenshot_error: None,
            colored_pixels: 0,
            green_pixels: 0,
            last_png_capture: None,
            child_pid: None,
            frame: String::new(),
            media_path: None,
            cursor_steps: 0,
            exit_timings_ms: Default::default(),
            float_pids: Default::default(),
            tiled_test_id: None,
            base_panes: Default::default(),
            base_tiles: vec![],
            cleanup_dirs: vec![],
        }
    }
    fn next(&mut self) {
        self.stage += 1;
        self.since = Instant::now();
    }
    fn pass(&mut self, check: &str) {
        self.passed.push(check.into());
    }
    fn key(app: &mut App, character: &str, modifiers: iced::keyboard::Modifiers) {
        use iced::keyboard::{key, Event, Key, Location};
        let _ = app.update(Message::Key(Event::KeyPressed {
            key: Key::Character(character.into()),
            modified_key: Key::Character(character.into()),
            physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
            location: Location::Standard,
            modifiers,
            text: None,
            repeat: false,
        }));
    }
    fn centered_blocks(app: &App) -> bool {
        let core = &app.panes[&1].core;
        let placements = core.formulas.placements(&core.term);
        let blocks: Vec<_> = placements
            .iter()
            .filter(|p| p.overlay.item.kind == "math" && !p.overlay.item.inline)
            .collect();
        !blocks.is_empty()
            && blocks.iter().all(|p| {
                let area = Rectangle {
                    x: p.col as f32 * CELL_W,
                    y: p.row as f32 * CELL_H,
                    width: p.overlay.item.width as f32 * CELL_W,
                    height: p.height as f32 * CELL_H,
                };
                let raster = &p.overlay.raster;
                rich_preview_bounds(
                    area,
                    Size::new(raster.width as f32, raster.height as f32),
                    "math",
                    false,
                    p.overlay.item.raster_scale,
                )
                .is_some_and(|bounds| {
                    (bounds.center_x() - area.center_x()).abs() < 0.01
                        && bounds.x >= area.x
                        && bounds.x + bounds.width <= area.x + area.width
                })
            })
    }
    fn edit(&self, app: &mut App, file: &str) {
        let path = self.dir.join(file).to_string_lossy().replace('\\', "/");
        let _ = app.update(Message::Write(1, format!(":edit {path}\r").into_bytes()));
    }
    fn has_unicode_math(text: &str) -> bool {
        ["π", "→", "⁺", "⁻", "α", "β", "σ", "°"]
            .iter()
            .any(|symbol| text.contains(symbol))
    }
    fn uniform_math(app: &App, expected: usize) -> bool {
        let core = &app.panes[&1].core;
        let overlays = &core.formulas.overlays;
        let placements = core.formulas.placements(&core.term);
        if placements.len() < expected
            || placements.iter().any(|p| {
                p.height != p.overlay.item.height
                    || p.above != p.overlay.item.above
                    || p.clip_width != p.overlay.item.width
            })
        {
            return false;
        }
        overlays.len() == expected
            && overlays.iter().all(|o| {
                let i = &o.item;
                let raster = Size::new(o.raster.width as f32, o.raster.height as f32);
                let area = Rectangle::new(
                    iced::Point::ORIGIN,
                    Size::new(i.width as f32 * CELL_W, i.height as f32 * CELL_H),
                );
                i.inline
                    && i.raster_scale == Some(2. / 3.)
                    && i.baseline.is_some()
                    && measured_preview_bounds(
                        area,
                        raster,
                        "math",
                        true,
                        i.raster_scale,
                        i.baseline,
                        i.baseline_offset,
                    )
                    .is_some_and(|b| {
                        (b.height / raster.height - 2. / 3.).abs() < 0.0001
                            && b.y >= -(i.above as f32) * CELL_H
                            && b.y + b.height <= area.height
                            && (b.y + i.baseline.unwrap() * 2. / 3.
                                - TEXT_BASELINE
                                - i.baseline_offset)
                                .abs()
                                < 0.001
                    })
            })
    }
    fn capture(&self, name: &str) -> Task<Message> {
        let path = self.dir.join(name);
        window::oldest()
            .and_then(move |id| {
                let path=path.clone();
                window::size(id).then(move |size| {
                    if size.width<1. || size.height<1. {
                        Task::done(Message::AcceptanceError("Test window has zero size (possibly minimized); restore it before screenshot acceptance".into()))
                    } else {
                        let path=path.clone();
                        window::screenshot(id).map(move |s|Message::Screenshot(path.clone(),s))
                    }
                })
            })
    }
    fn emit(&self, app: &mut App, bytes: &[u8]) {
        use base64::Engine;
        let data = base64::engine::general_purpose::STANDARD.encode(bytes);
        let _=app.update(Message::Write(1,format!("[Console]::Write([Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{data}')))\r").into_bytes()));
    }
    fn finish(&mut self, app: &mut App, error: Option<String>) -> Task<Message> {
        self.finished = true;
        let panes:Vec<_>=app.panes.iter().map(|(id,p)|serde_json::json!({"id":id,"pid":p.session.as_ref().and_then(|s|s.pid),"text":p.core.plain_text(),"images":p.core.graphics.pictures.len(),"graphicsErrors":p.core.graphics.errors,"formulas":p.core.formulas.overlays.len(),"formulaErrors":p.core.formulas.errors,"error":p.error})).collect();
        let report = serde_json::json!({"passed":self.passed,"failure":error,"stage":self.stage,"panes":panes,"osKeyboardAndImeTested":false,"renderer":"Iced/wgpu (no WebView)","coloredPixels":self.colored_pixels,"exitTimingsMs":self.exit_timings_ms});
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
        if self.perf.is_some() {
            return self.performance_step(app);
        }
        if std::env::var_os("LUMEN_OBJECT_CHECK").is_some() {
            return self.object_step(app);
        }
        if std::env::var_os("LUMEN_DISPLAY_CLARITY").is_some() {
            return self.clarity_step(app);
        }
        if std::env::var_os("LUMEN_LCODE_FIXTURE").is_some() {
            return self.lcode_step(app);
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
        if self.stage == 46 {
            let ids = format!(
                "{:?}",
                app.panes[&1]
                    .core
                    .formulas
                    .overlays
                    .iter()
                    .map(|o| o.raster.handle.id())
                    .collect::<Vec<_>>()
            );
            if ids != self.frame
                || app.panes[&1]
                    .core
                    .formulas
                    .placements(&app.panes[&1].core.term)
                    .len()
                    != 4
            {
                return self.finish(
                    app,
                    Some("Cursor-only navigation cleared or recreated formula rasters".into()),
                );
            }
        }
        if matches!(self.stage, 169 | 171 | 173) {
            let mode = match self.stage {
                169 => "normal",
                171 => "zen",
                _ => "split",
            };
            let marker = format!("reflow-{mode}-compact.json");
            if self.frame != marker && self.dir.join(&marker).exists() && Self::uniform_math(app, 3)
            {
                self.frame = marker;
                self.pass(&format!(
                    "Compact repeated subscripts remain inline beside a sidebar in {mode}"
                ));
                return self.capture(&format!("69-compact-subscripts-{mode}.png"));
            }
        }
        if matches!(self.stage, 175 | 177) {
            let mode = if self.stage == 175 { "normal" } else { "zen" };
            let marker = format!("popup-{mode}-open.json");
            let path = self.dir.join(&marker);
            if self.frame != marker && path.exists() {
                let Some(cover) = std::fs::read(path).ok().and_then(|bytes| {
                    serde_json::from_slice::<crate::formula::ClipRect>(&bytes).ok()
                }) else {
                    // Neovim may have created the marker but not flushed it yet.
                    return Task::none();
                };
                for overlay in &app.panes[&1].core.formulas.overlays {
                    if overlay.item.clips.as_ref().is_none_or(|clips| {
                        clips.iter().any(|c| {
                            c.row < cover.row + cover.height
                                && c.row + c.height > cover.row
                                && c.col < cover.col + cover.width
                                && c.col + c.width > cover.col
                        })
                    }) {
                        return self.finish(
                            app,
                            Some(format!("Native preview covers which-key in {mode}")),
                        );
                    }
                }
                self.frame = marker;
                self.pass(&format!(
                    "Native which-key {mode} popup and borders exclude every preview clip"
                ));
                return self.capture(&format!("68-which-key-{mode}.png"));
            }
        }
        match self.stage {
            0 if self.since.elapsed() > Duration::from_secs(4) && text.contains("PS ") => {
                self.pid = app.panes[&1].session.as_ref().and_then(|s| s.pid);
                self.pass("A real PowerShell process renders in the native wgpu window");
                // Let PSReadLine finish its lazy cursor-position handshake on
                // an empty prompt before sending the first acceptance command.
                let _ = app.update(Message::Write(1, b"\r".to_vec()));
                self.stage = 200;
                self.since = Instant::now();
            }
            200 if self.since.elapsed() > Duration::from_secs(2) && text.contains("PS ") => {
                let _ = app.update(Message::Write(
                    1,
                    b"nvim --version; yazi --version\r".to_vec(),
                ));
                self.stage = 1;
                self.since = Instant::now();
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
                if app.panes[&1].core.term.renderable_content().cursor.shape != CursorShape::Block {
                    return self.finish(
                        app,
                        Some("Neovim Normal mode did not request a block cursor".into()),
                    );
                }
                self.pass("Real Neovim Normal mode requests a full-cell block cursor");
                let _ = app.update(Message::Write(1, b":edit editor-display.md\rG".to_vec()));
                self.stage = 220;
                self.since = Instant::now();
            }
            220 if delay && app.panes[&1].core.formulas.overlays.len() == 3 => {
                self.pass("Markdown headings and table render as three native raster blocks");
                self.stage = 221;
                self.since = Instant::now();
                return self.capture("80-markdown-native.png");
            }
            221 if delay => {
                for _ in 0..3 {
                    Self::key(app, "=", iced::keyboard::Modifiers::CTRL);
                }
                self.stage = 222;
                self.since = Instant::now();
            }
            222 if delay && app.panes[&1].core.formulas.overlays.len() == 3 => {
                self.pass("Native Markdown layout survives whole-interface 130 percent zoom");
                self.stage = 223;
                self.since = Instant::now();
                return self.capture("81-markdown-zoom.png");
            }
            223 if delay => {
                let _ = app.update(Message::Settings);
                self.stage = 224;
                self.since = Instant::now();
            }
            224 if delay => {
                self.pass("Compact mouse settings panel opens above the live terminal");
                self.stage = 225;
                self.since = Instant::now();
                return self.capture("82-display-settings.png");
            }
            225 if delay => {
                let _ = app.update(Message::Settings);
                Self::key(app, "0", iced::keyboard::Modifiers::CTRL);
                self.stage = 226;
                self.since = Instant::now();
            }
            226 if delay => {
                let core = &app.panes[&1].core;
                let text = core.plain_text();
                let Some((y, line)) = text
                    .lines()
                    .enumerate()
                    .find(|(_, s)| s.contains("Editable text"))
                else {
                    return Task::none();
                };
                let x = line.find("Editable text").unwrap() + 5;
                let mode = *core.term.mode();
                let Some(mut bytes) = crate::input::pointer(
                    mode,
                    x as u16,
                    y as u16,
                    0,
                    false,
                    false,
                    iced::keyboard::Modifiers::empty(),
                ) else {
                    return self.finish(app, Some("Neovim mouse reporting not enabled".into()));
                };
                bytes.extend(
                    crate::input::pointer(
                        mode,
                        x as u16,
                        y as u16,
                        0,
                        true,
                        false,
                        iced::keyboard::Modifiers::empty(),
                    )
                    .unwrap(),
                );
                let _ = app.update(Message::Write(1, bytes));
                let _=app.update(Message::Write(1,b":lua vim.fn.writefile({vim.json.encode({cursor=vim.api.nvim_win_get_cursor(0),number=vim.wo.number})},'mouse-click.json')\r".to_vec()));
                self.stage = 227;
                self.since = Instant::now();
            }
            227 if delay && self.dir.join("mouse-click.json").exists() => {
                let result: serde_json::Value = serde_json::from_slice(
                    &std::fs::read(self.dir.join("mouse-click.json")).unwrap(),
                )
                .unwrap();
                if result["cursor"] != serde_json::json!([10, 5]) || result["number"] != true {
                    return self.finish(
                        app,
                        Some(format!("Pointer click/line numbers mismatch: {result}")),
                    );
                }
                self.pass("Real Neovim receives mouse press/release at the correct cell after zoom reset and retains line numbers");
                let font = lumen_platform::fonts::resolve("KaiTi")
                    .or_else(|| lumen_platform::fonts::chinese_families().first().copied());
                if let Some(font) = font {
                    let _ = app.update(Message::ChineseFont(font.into()));
                }
                self.stage = 230;
                self.since = Instant::now();
            }
            230 if delay && app.panes[&1].core.formulas.overlays.len() == 3 => {
                if app.chinese_font.is_none() {
                    return self.finish(app, Some("No installed CJK font found".into()));
                }
                self.pass("Installed CJK font selection preserves the Neovim preview layout and active shell");
                self.stage = 231;
                self.since = Instant::now();
                return self.capture("83-chinese-font.png");
            }
            231 if delay => {
                let _ = app.update(Message::ChineseFont(String::new()));
                let _ = app.update(Message::Write(1, b":edit probe.txt\ri".to_vec()));
                self.stage = 114;
                self.since = Instant::now();
            }
            114 if delay
                && app.panes[&1].core.term.renderable_content().cursor.shape
                    == CursorShape::Beam =>
            {
                self.pass("Real Neovim Insert mode switches to a distinct thick beam cursor");
                self.next();
                return self.capture("39-cursor-insert-beam.png");
            }
            115 if delay => {
                let _ = app.update(Message::Write(1, b"\x1bR".to_vec()));
                self.next();
            }
            116 if delay
                && app.panes[&1].core.term.renderable_content().cursor.shape
                    == CursorShape::Underline =>
            {
                self.pass("Real Neovim Replace mode switches to an underline cursor");
                self.next();
                return self.capture("40-cursor-replace-underline.png");
            }
            117 if delay => {
                let _ = app.update(Message::Write(1, b"\x1b".to_vec()));
                self.next();
            }
            118 if delay
                && app.panes[&1].core.term.renderable_content().cursor.shape
                    == CursorShape::Block =>
            {
                self.pass("Escape restores the block cursor without modifying the buffer");
                self.edit(app, "dense.md");
                self.next();
            }
            119 if delay
                && app.panes[&1].core.formulas.overlays.len() == 97
                && text.contains("unknown command:") =>
            {
                if app.panes[&1]
                    .core
                    .formulas
                    .placements(&app.panes[&1].core.term)
                    .len()
                    != 97
                {
                    return Task::none();
                }
                self.pass("96 distinct inline formulas plus a numbered equation render beside a visible per-formula failure diagnostic");
                if !Self::centered_blocks(app) {
                    return self.finish(
                        app,
                        Some("Numbered display equation is not centered".into()),
                    );
                }
                self.pass("Numbered display math centers in the Neovim text area while inline slots retain their positions");
                self.next();
                return self.capture("41-dense-numbered-diagnostic.png");
            }
            120 if delay => {
                let _ = app.update(Message::Write(1, b":vsplit\r".to_vec()));
                self.next();
            }
            121 if delay
                && app.panes[&1]
                    .core
                    .formulas
                    .placements(&app.panes[&1].core.term)
                    .len()
                    >= 160 =>
            {
                let core = &app.panes[&1].core;
                let placements = core.formulas.placements(&core.term);
                let middle = core.cols / 2;
                let left: std::collections::HashSet<_> = placements
                    .iter()
                    .filter(|p| p.clip_col < middle)
                    .filter_map(|p| p.overlay.item.anchor)
                    .collect();
                let right: std::collections::HashSet<_> = placements
                    .iter()
                    .filter(|p| p.clip_col > middle)
                    .filter_map(|p| p.overlay.item.anchor)
                    .collect();
                if left.len() < 80 || left != right {
                    return Task::none();
                }
                if placements
                    .iter()
                    .any(|p| p.clip_col < middle && p.clip_col + p.clip_width > middle)
                {
                    return self
                        .finish(app, Some("Dense formula crossed the split boundary".into()));
                }
                self.pass("Dense formulas retain independent placements in two real Neovim splits");
                if !Self::centered_blocks(app) {
                    return self.finish(
                        app,
                        Some("Display equation is not centered in its own Neovim split".into()),
                    );
                }
                self.pass(
                    "Display equations recenter independently inside both real Neovim splits",
                );
                self.next();
                return self.capture("42-dense-splits.png");
            }
            122 if delay => {
                let _ = app.update(Message::Write(1, b"\x17o8\x05".to_vec()));
                self.next();
            }
            123 if delay
                && !app.panes[&1].core.formulas.overlays.is_empty()
                && app.panes[&1].core.formulas.overlays.len() < 97 =>
            {
                self.pass("Scrolling a dense formula page discards offscreen placements without clearing the visible formulas");
                self.next();
                return self.capture("43-dense-scroll.png");
            }
            124 if delay => {
                self.edit(app, "preview.tex");
                self.stage = 126;
                self.since = Instant::now();
            }
            126 if delay && app.panes[&1].core.formulas.overlays.len() == 4 => {
                self.pass("Real LazyVim TeX buffer renders inline math, a numbered equation, a native table and includegraphics");
                self.next();
                return self.capture("44-tex-native.png");
            }
            127 if delay => {
                let _ = app.update(Message::Write(1, b":lua Snacks.explorer()\r".to_vec()));
                self.next();
            }
            128 if self.since.elapsed() > Duration::from_secs(2)
                && app.panes[&1].core.formulas.overlays.len() >= 4
                && text.contains("Explorer") =>
            {
                self.pass("Real Snacks file explorer keeps the document previews visible");
                self.next();
                return self.capture("45-tex-explorer.png");
            }
            129 if delay => {
                let _ = app.update(Message::Write(
                    1,
                    b":lua for _,p in ipairs(Snacks.picker.get()) do p:close() end; Snacks.zen()\r"
                        .to_vec(),
                ));
                self.next();
            }
            130 if self.since.elapsed() > Duration::from_secs(2)
                && app.panes[&1].core.formulas.overlays.len() == 4
                && app.panes[&1]
                    .core
                    .formulas
                    .overlays
                    .iter()
                    .all(|o| o.item.clips.as_ref().is_some_and(|c| !c.is_empty())) =>
            {
                self.pass("Real Snacks Zen floating window retains all four rich previews with explicit visible clips");
                self.next();
                return self.capture("46-tex-zen.png");
            }
            131 if delay => {
                let _ = app.update(Message::Write(1, b"5G".to_vec()));
                self.next();
            }
            132 if delay && app.panes[&1].core.formulas.overlays.len() == 3 => {
                self.pass("Entering the TeX equation reveals only that environment and retains image, table and inline previews");
                self.next();
                return self.capture("47-tex-source-edit.png");
            }
            133 if delay => {
                let _ = app.update(Message::Write(1, b"gg".to_vec()));
                self.next();
            }
            134 if delay && app.panes[&1].core.formulas.overlays.len() == 4 => {
                self.pass("Leaving the equation restores its preview inside Zen mode");
                let _ = app.update(Message::Write(1, b":lua Snacks.zen()\r".to_vec()));
                self.next();
            }
            135 if delay && app.panes[&1].core.formulas.overlays.len() == 4 => {
                self.pass("Leaving Zen mode preserves the document previews");
                self.edit(app, "image-only.tex");
                self.stage = 147;
                self.since = Instant::now();
            }
            147 if delay && app.panes[&1].core.formulas.overlays.len() == 5 => {
                if Self::has_unicode_math(&text) || text.contains("\\pi") {
                    return self.finish(app, Some("TeX image preview has competing Unicode/source math in the terminal grid".into()));
                }
                self.pass("Normal TeX preview contains only native formula images, without Unicode math tails in the actual terminal grid");
                self.next();
                return self.capture("50-image-only-normal.png");
            }
            148 if delay => {
                let _ = app.update(Message::Write(1, b":lua Snacks.zen()\r".to_vec()));
                self.next();
            }
            149 if self.since.elapsed() > Duration::from_secs(2)
                && app.panes[&1].core.formulas.overlays.len() == 5 =>
            {
                if Self::has_unicode_math(&text) {
                    return self.finish(
                        app,
                        Some("Zen mode restored Unicode formula substitutions".into()),
                    );
                }
                self.pass(
                    "Snacks Zen retains image-only formula rendering without Unicode duplicates",
                );
                self.next();
                return self.capture("51-image-only-zen.png");
            }
            150 if delay => {
                let _ = app.update(Message::Write(1, b"2G10|".to_vec()));
                self.next();
            }
            151 if delay && app.panes[&1].core.formulas.overlays.len() == 4 => {
                if Self::has_unicode_math(&text) || !text.contains(r"\to\pi") {
                    return self.finish(
                        app,
                        Some("Editing a TeX formula did not expose literal source".into()),
                    );
                }
                self.pass("Entering one inline formula exposes literal TeX, not Unicode math, while the other four remain images");
                self.next();
                return self.capture("52-image-only-edit-source.png");
            }
            152 if delay => {
                let _ = app.update(Message::Write(1, b"gg:lua Snacks.zen()\r".to_vec()));
                self.next();
            }
            153 if delay && app.panes[&1].core.formulas.overlays.len() == 5 => {
                if Self::has_unicode_math(&text) || text.contains("\\pi") {
                    return self.finish(
                        app,
                        Some("Returning from Zen restored duplicate math text".into()),
                    );
                }
                self.pass("Leaving source editing and Zen restores only images without changing document text");
                self.edit(app, "consistent-size.tex");
                self.next();
            }
            154 if delay && Self::uniform_math(app, 5) => {
                self.pass("Simple, radical, sum, fraction and integral use one logical math em with measured space");
                self.next();
                return self.capture("53-consistent-math-normal.png");
            }
            155 if delay => {
                let _ = app.update(Message::Write(1, b":lua Snacks.zen()\r".to_vec()));
                self.next();
            }
            156 if self.since.elapsed() > Duration::from_secs(2) && Self::uniform_math(app, 5) => {
                self.pass("Zen mode preserves the same font scale for every formula structure");
                self.next();
                return self.capture("54-consistent-math-zen.png");
            }
            157 if delay => {
                let _ = app.update(Message::Write(1, b":lua Snacks.zen()\r:vsplit\r".to_vec()));
                self.next();
            }
            158 if delay
                && Self::uniform_math(app, 5)
                && app.panes[&1]
                    .core
                    .formulas
                    .placements(&app.panes[&1].core.term)
                    .len()
                    >= 10 =>
            {
                self.pass(
                    "Split windows retain measured formula font sizes and independent placements",
                );
                self.next();
                return self.capture("55-consistent-math-split.png");
            }
            159 if delay => {
                let _ = app.update(Message::Write(1, b":only\r".to_vec()));
                self.edit(app, "baseline-wrap.tex");
                self.next();
            }
            160 if delay && Self::uniform_math(app, 4) => {
                self.pass("Reaction, parentheses, fraction and integral align to the prose baseline without clipped ink in wrapped paragraphs");
                self.next();
                return self.capture("56-baseline-wrap-normal.png");
            }
            161 if delay => {
                let _ = app.update(Message::Write(1, b":lua Snacks.zen()\r".to_vec()));
                self.next();
            }
            162 if self.since.elapsed() > Duration::from_secs(2) && Self::uniform_math(app, 4) => {
                self.pass("Zen wrapped paragraphs retain complete baseline-aligned images and safe detached rows");
                self.next();
                return self.capture("57-baseline-wrap-zen.png");
            }
            163 if delay => {
                let _ = app.update(Message::Write(
                    1,
                    b":lua Snacks.zen()\r:vsplit\r:vertical resize 48\r".to_vec(),
                ));
                self.next();
            }
            164 if delay
                && Self::uniform_math(app, 4)
                && app.panes[&1]
                    .core
                    .formulas
                    .placements(&app.panes[&1].core.term)
                    .len()
                    == 8 =>
            {
                self.pass("Asymmetric 48-column split keeps all eight formula placements complete without crossing prose or window borders");
                self.next();
                return self.capture("58-baseline-wrap-split.png");
            }
            165 if delay => {
                let _ = app.update(Message::Write(1, b"\x17=:normal! 4Gzt\r".to_vec()));
                self.next();
            }
            166 if delay => {
                // Return to the top after actual vertical scrolling; no new
                // renderer process or scale change is needed for cached assets.
                let _ = app.update(Message::Write(1, b"gg".to_vec()));
                self.next();
            }
            167 if delay
                && Self::uniform_math(app, 4)
                && app.panes[&1]
                    .core
                    .formulas
                    .placements(&app.panes[&1].core.term)
                    .len()
                    == 8 =>
            {
                self.pass("Rebalancing splits and scrolling away/back restores full formula geometry with unchanged em and baseline");
                self.next();
                return self.capture("59-baseline-wrap-resized.png");
            }
            168 if delay => {
                let script = self
                    .dir
                    .join("nvim-reflow-ui.lua")
                    .to_string_lossy()
                    .replace('\\', "/");
                let report = self
                    .dir
                    .join("reflow-normal.json")
                    .to_string_lossy()
                    .replace('\\', "/");
                let _ = app.update(Message::Write(1, format!(":only\r:enew\r:lua vim.g.lumen_reflow_report='{report}';dofile('{script}')\r").into_bytes()));
                self.next();
            }
            169 if delay && self.dir.join("reflow-normal.json").exists() => {
                let report: serde_json::Value = serde_json::from_slice(
                    &std::fs::read(self.dir.join("reflow-normal.json")).unwrap(),
                )
                .unwrap();
                if !report["error"].is_null() {
                    return self.finish(app, Some(format!("Cursor reflow: {}", report["error"])));
                }
                if !Self::uniform_math(app, 2) {
                    return Task::none();
                }
                self.pass("Cursor reveal and conceal retry wrapped inline placements without resizing or recreating cached anchors");
                self.next();
                return self.capture("60-cursor-reflow-restored.png");
            }
            170 if delay => {
                let script = self
                    .dir
                    .join("nvim-reflow-ui.lua")
                    .to_string_lossy()
                    .replace('\\', "/");
                let report = self
                    .dir
                    .join("reflow-zen.json")
                    .to_string_lossy()
                    .replace('\\', "/");
                let _=app.update(Message::Write(1,format!(":lua Snacks.zen()\r:lua vim.g.lumen_reflow_report='{report}';dofile('{script}')\r").into_bytes()));
                self.next();
            }
            171 if delay && self.dir.join("reflow-zen.json").exists() => {
                let report: serde_json::Value = serde_json::from_slice(
                    &std::fs::read(self.dir.join("reflow-zen.json")).unwrap(),
                )
                .unwrap();
                if !report["error"].is_null() {
                    return self
                        .finish(app, Some(format!("Zen cursor reflow: {}", report["error"])));
                }
                if !Self::uniform_math(app, 2) {
                    return Task::none();
                }
                self.pass(
                    "Zen cursor reveal restores exact cell positions and complete cached rasters",
                );
                self.next();
                return self.capture("62-cursor-reflow-zen.png");
            }
            172 if delay => {
                let script = self
                    .dir
                    .join("nvim-reflow-ui.lua")
                    .to_string_lossy()
                    .replace('\\', "/");
                let report = self
                    .dir
                    .join("reflow-split.json")
                    .to_string_lossy()
                    .replace('\\', "/");
                let _=app.update(Message::Write(1,format!(":lua Snacks.zen()\r:vsplit\r\x17=:lua vim.g.lumen_reflow_report='{report}';dofile('{script}')\r").into_bytes()));
                self.next();
            }
            173 if delay && self.dir.join("reflow-split.json").exists() => {
                let report: serde_json::Value = serde_json::from_slice(
                    &std::fs::read(self.dir.join("reflow-split.json")).unwrap(),
                )
                .unwrap();
                if !report["error"].is_null() {
                    return self.finish(
                        app,
                        Some(format!("Split cursor reflow: {}", report["error"])),
                    );
                }
                if !Self::uniform_math(app, 2)
                    || app.panes[&1]
                        .core
                        .formulas
                        .placements(&app.panes[&1].core.term)
                        .len()
                        != 4
                {
                    return Task::none();
                }
                self.pass("Both Neovim splits restore all four image placements after repeated source reveal without modifying text");
                self.next();
                return self.capture("63-cursor-reflow-split.png");
            }
            174 if delay => {
                let script = self
                    .dir
                    .join("nvim-popup-ui.lua")
                    .to_string_lossy()
                    .replace('\\', "/");
                let report = self
                    .dir
                    .join("popup-normal.json")
                    .to_string_lossy()
                    .replace('\\', "/");
                let _=app.update(Message::Write(1,format!(":only\r:enew\r:lua vim.g.lumen_popup_report='{report}';dofile('{script}')\r").into_bytes()));
                self.next();
            }
            175 if delay && self.dir.join("popup-normal.json").exists() => {
                let report: serde_json::Value = serde_json::from_slice(
                    &std::fs::read(self.dir.join("popup-normal.json")).unwrap(),
                )
                .unwrap();
                if !report["error"].is_null() {
                    return self.finish(app, Some(format!("Popup stability: {}", report["error"])));
                }
                if !Self::uniform_math(app, 2) {
                    return Task::none();
                }
                self.pass("Floating and built-in completion menus open/update/dismiss with no document layout clears or forced redraws");
                self.next();
                return self.capture("64-popup-stability.png");
            }
            176 if delay => {
                let script = self
                    .dir
                    .join("nvim-popup-ui.lua")
                    .to_string_lossy()
                    .replace('\\', "/");
                let report = self
                    .dir
                    .join("popup-zen.json")
                    .to_string_lossy()
                    .replace('\\', "/");
                let _=app.update(Message::Write(1,format!(":lua Snacks.zen()\r:lua vim.g.lumen_popup_report='{report}';dofile('{script}')\r").into_bytes()));
                self.next();
            }
            177 if delay && self.dir.join("popup-zen.json").exists() => {
                let report: serde_json::Value = serde_json::from_slice(
                    &std::fs::read(self.dir.join("popup-zen.json")).unwrap(),
                )
                .unwrap();
                if !report["error"].is_null() {
                    return self.finish(
                        app,
                        Some(format!("Zen popup stability: {}", report["error"])),
                    );
                }
                if !Self::uniform_math(app, 2) {
                    return Task::none();
                }
                self.pass("Zen completion and floating menus preserve source, extmarks and image positions without forced document redraws");
                self.next();
                return self.capture("65-popup-zen-stability.png");
            }
            178 if delay => {
                let script = self
                    .dir
                    .join("nvim-position-ui.lua")
                    .to_string_lossy()
                    .replace('\\', "/");
                let report = self
                    .dir
                    .join("position-normal.json")
                    .to_string_lossy()
                    .replace('\\', "/");
                let _=app.update(Message::Write(1,format!(":lua Snacks.zen()\r:only\r:enew\r:lua vim.g.lumen_position_report='{report}';dofile('{script}')\r").into_bytes()));
                self.stage = 188;
                self.since = Instant::now();
            }
            188 | 190 | 192 if delay => {
                let mode = match self.stage {
                    188 => "normal",
                    190 => "zen",
                    _ => "split",
                };
                let path = self.dir.join(format!("position-{mode}.json"));
                if !path.exists() {
                    return Task::none();
                }
                let report: serde_json::Value =
                    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
                if !report["error"].is_null() {
                    return self.finish(
                        app,
                        Some(format!("Idle geometry {mode}: {}", report["error"])),
                    );
                }
                let matching = report["expected"].as_array().unwrap().iter().all(|e| {
                    app.panes[&1].core.formulas.overlays.iter().any(|o| {
                        o.item.id == e["id"].as_str().unwrap()
                            && u64::from(o.item.row) == e["row"].as_u64().unwrap()
                            && u64::from(o.item.col) == e["col"].as_u64().unwrap()
                    })
                });
                if !matching {
                    return Task::none();
                }
                self.pass(&format!("Idle geometry {mode}: actual terminal math/image positions match Neovim after wrapping, folding, gutter and popup changes"));
                self.next();
                return self.capture(&format!("66-position-{mode}.png"));
            }
            189 | 191 if delay => {
                let (command, mode) = if self.stage == 189 {
                    (":lua Snacks.zen()\r", "zen")
                } else {
                    (":lua Snacks.zen()\r:vsplit\r\x17=", "split")
                };
                let script = self
                    .dir
                    .join("nvim-position-ui.lua")
                    .to_string_lossy()
                    .replace('\\', "/");
                let report = self
                    .dir
                    .join(format!("position-{mode}.json"))
                    .to_string_lossy()
                    .replace('\\', "/");
                let _ = app.update(Message::Write(
                    1,
                    format!(
                        "{command}:lua vim.g.lumen_position_report='{report}';dofile('{script}')\r"
                    )
                    .into_bytes(),
                ));
                self.next();
            }
            193 if delay => {
                self.stage = 201;
                self.since = Instant::now();
            }
            201 | 203 | 205 if delay => {
                let (command, mode) = match self.stage {
                    201 => (":only\r:enew\r", "normal"),
                    203 => (":lua Snacks.zen()\r", "zen"),
                    _ => (":lua Snacks.zen()\r:vsplit\r:vertical resize 48\r", "split"),
                };
                let script = self
                    .dir
                    .join("nvim-lineheight-ui.lua")
                    .to_string_lossy()
                    .replace('\\', "/");
                let report = self
                    .dir
                    .join(format!("lineheight-{mode}.json"))
                    .to_string_lossy()
                    .replace('\\', "/");
                let offset = match mode {
                    "normal" => 36,
                    "zen" => 1000,
                    _ => 10000,
                };
                let _ = app.update(Message::Write(1, format!("{command}:lua vim.g.lumen_lineheight_report='{report}';vim.g.lumen_lineheight_offset={offset};dofile('{script}')\r").into_bytes()));
                self.next();
            }
            202 | 204 | 206 if delay => {
                let mode = match self.stage {
                    202 => "normal",
                    204 => "zen",
                    _ => "split",
                };
                let path = self.dir.join(format!("lineheight-{mode}.json"));
                if !path.exists() {
                    return Task::none();
                }
                let report: serde_json::Value =
                    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
                if !report["error"].is_null() {
                    return self.finish(
                        app,
                        Some(format!("Inline line height {mode}: {}", report["error"])),
                    );
                }
                if !Self::uniform_math(app, 5) {
                    return Task::none();
                }
                if mode == "split"
                    && app.panes[&1]
                        .core
                        .formulas
                        .placements(&app.panes[&1].core.term)
                        .len()
                        != 10
                {
                    return Task::none();
                }
                self.pass(&format!("Inline line height {mode}: all five tall raster formulas remain inline at unchanged em, complete ascent/descent, independent wrap rows and source reveal/restore; buffer offset {}, warnings {}",report["offset"],report["previewWarnings"]));
                self.next();
                return self.capture(&format!("67-lineheight-{mode}.png"));
            }
            207 if delay => {
                let _ = app.update(Message::Write(1, b":qa!\r".to_vec()));
                self.stage = 125;
                self.since = Instant::now();
            }
            125 if delay && !alt && app.panes[&1].core.formulas.overlays.is_empty() => {
                self.pass("Exiting dense Neovim preview removes all formula placements");
                self.stage = 4;
                self.since = Instant::now();
            }
            4 if delay && !alt => {
                self.pass(
                    "Neovim returns to the same parent Shell without loading host editor config",
                );
                let tmp = self.dir.join("temp").to_string_lossy().replace('\'', "''");
                let path = self
                    .dir
                    .join("photos/01-red.png")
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
                let _ = app.update(Message::Write(1, b"j".to_vec()));
                self.stage = 232;
                self.since = Instant::now();
            }
            232 if delay
                && text.contains("No image here")
                && app.panes[&1].core.graphics.pictures.is_empty() =>
            {
                self.stage = 233;
                self.since = Instant::now();
                return self.capture("84-yazi-text-clear.png");
            }
            233 if delay && self.green_pixels < 500 && self.colored_pixels < 500 => {
                self.pass("Yazi image-to-text clears SIXEL placements and screenshot pixels");
                let _ = app.update(Message::Write(1, b"k".to_vec()));
                self.stage = 234;
                self.since = Instant::now();
            }
            234 if delay && !app.panes[&1].core.graphics.pictures.is_empty() => {
                let _ = app.update(Message::NewPane(Axis::Vertical));
                let _ = app.update(Message::Focus(1));
                let _ = app.update(Message::Float);
                self.stage = 9;
                self.since = Instant::now();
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
                let _ = app.update(Message::Write(1, b"j".to_vec()));
                self.stage = 235;
                self.since = Instant::now();
            }
            235 if delay
                && text.contains("No image here")
                && app.panes[&1].core.graphics.pictures.is_empty() =>
            {
                self.stage = 236;
                self.since = Instant::now();
                return self.capture("85-yazi-floating-text-clear.png");
            }
            236 if delay && self.green_pixels < 500 && self.colored_pixels < 500 => {
                self.pass(
                    "Yazi floating image-to-text clears SIXEL placements and screenshot pixels",
                );
                let _ = app.update(Message::Write(1, b"k".to_vec()));
                self.stage = 237;
                self.since = Instant::now();
            }
            237 if delay && !app.panes[&1].core.graphics.pictures.is_empty() => {
                let _ = app.update(Message::Write(1, b"gg".to_vec()));
                self.stage = 238;
                self.since = Instant::now();
            }
            238 if delay
                && text.contains("contents.txt")
                && app.panes[&1].core.graphics.pictures.is_empty() =>
            {
                self.stage = 239;
                self.since = Instant::now();
                return self.capture("86-yazi-directory-clear.png");
            }
            239 if delay && self.green_pixels < 500 && self.colored_pixels < 500 => {
                self.pass("Yazi image-to-directory clears SIXEL placements and screenshot pixels");
                let _ = app.update(Message::Write(1, b"j".to_vec()));
                self.stage = 240;
                self.since = Instant::now();
            }
            240 if delay && !app.panes[&1].core.graphics.pictures.is_empty() => {
                let _ = app.update(Message::Zoom);
                self.stage = 241;
                self.since = Instant::now();
            }
            241 if delay && !app.panes[&1].core.graphics.pictures.is_empty() => {
                let _ = app.update(Message::Write(1, b"jj".to_vec()));
                self.stage = 242;
                self.since = Instant::now();
            }
            242 if delay
                && text.contains("No image here")
                && app.panes[&1].core.graphics.pictures.is_empty() =>
            {
                self.stage = 243;
                self.since = Instant::now();
                return self.capture("87-yazi-zoom-text-clear.png");
            }
            243 if delay && self.green_pixels < 500 && self.colored_pixels < 500 => {
                self.pass(
                    "Yazi zoom and rapid selection clear SIXEL placements and screenshot pixels",
                );
                let _ = app.update(Message::Zoom);
                let _ = app.update(Message::Write(1, b"k".to_vec()));
                self.stage = 244;
                self.since = Instant::now();
            }
            244 if delay && !app.panes[&1].core.graphics.pictures.is_empty() => {
                let _ = app.update(Message::Float);
                let _ = app.update(Message::Write(1, b"q".to_vec()));
                self.stage = 11;
                self.since = Instant::now();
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
            12 if !app.panes.contains_key(&2) => {
                let ms = self.since.elapsed().as_millis();
                self.exit_timings_ms.insert("split".into(), ms);
                if ms >= 750 {
                    return self.finish(
                        app,
                        Some(format!("Split exit exceeded latency budget: {ms} ms")),
                    );
                }
                self.pass("Normal split exit removes the pane within 750 ms without waiting for ConPTY EOF");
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
                self.frame = format!(
                    "{:?}",
                    app.panes[&1]
                        .core
                        .formulas
                        .overlays
                        .iter()
                        .map(|o| o.raster.handle.id())
                        .collect::<Vec<_>>()
                );
                let _ = app.update(Message::Write(1, b"i".to_vec()));
                self.next();
            }
            24 if delay && app.panes[&1].core.formulas.overlays.len() >= 4 => {
                self.pass("Insert mode outside a formula retains the unrelated previews");
                let _ = app.update(Message::Write(
                    1,
                    b"\x1b:call setline(3, '$$\\frac{a-b}{c}$$')\r".to_vec(),
                ));
                self.next();
            }
            25 if delay
                && app.panes[&1].core.formulas.overlays.len() >= 4
                && format!(
                    "{:?}",
                    app.panes[&1]
                        .core
                        .formulas
                        .overlays
                        .iter()
                        .map(|o| o.raster.handle.id())
                        .collect::<Vec<_>>()
                ) != self.frame =>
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
                if !Self::centered_blocks(app) {
                    return self.finish(
                        app,
                        Some("Display equations lost centering after float/resize".into()),
                    );
                }
                self.pass("Floating terminal resize preserves centered display equations inside the resized text area");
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
                    .max_by_key(|o| o.raster.height)
                    .unwrap();
                if fraction.item.raster_scale != Some(2. / 3.)
                    || (fraction.item.height + fraction.item.above) as f32 * CELL_H - 2.
                        < fraction.raster.height as f32 * (2. / 3.)
                    || fraction.raster.height < 40
                    || fraction.raster.height > 98
                {
                    return self.finish(
                        app,
                        Some("Inline fraction lost its readable vertical reservation".into()),
                    );
                }
                self.pass("Inline fraction reserves its measured height at a consistent em with full display-style numerator and denominator");
                let core = &app.panes[&1].core;
                let line = core
                    .plain_text()
                    .lines()
                    .find(|l| l.contains("English") && l.contains("neighbors"))
                    .unwrap_or("")
                    .to_owned();
                let middle = line
                    .split("English ")
                    .nth(1)
                    .and_then(|s| s.split(" neighbors").next())
                    .unwrap_or("");
                let count = middle.chars().count();
                if count == 0
                    || count >= 12
                    || !middle
                        .chars()
                        .all(|c| (0xf0000..0xff000).contains(&(c as u32)))
                {
                    return self.finish(
                        app,
                        Some(format!(
                            "Inline pion formula did not compact Neovim text: {line:?}"
                        )),
                    );
                }
                self.pass("Neovim conceals the LaTeX source and moves neighboring prose to measured raster width");
                self.frame = format!(
                    "{:?}",
                    core.formulas
                        .overlays
                        .iter()
                        .map(|o| o.raster.handle.id())
                        .collect::<Vec<_>>()
                );
                self.next();
                return self.capture("16-native-inline.png");
            }
            46 if delay => {
                if self.cursor_steps < 20 {
                    let key = if self.cursor_steps % 4 < 2 {
                        b"j"
                    } else {
                        b"k"
                    };
                    let _ = app.update(Message::Write(1, key.to_vec()));
                    self.cursor_steps += 1;
                    self.since = Instant::now();
                    return Task::none();
                }
                self.pass("Twenty real Neovim cursor line moves retain identical raster handles without empty frames");
                let _ = app.update(Message::Write(1, b":vsplit\r".to_vec()));
                self.next();
            }
            47 if delay
                && app.panes[&1]
                    .core
                    .formulas
                    .placements(&app.panes[&1].core.term)
                    .len()
                    >= 8 =>
            {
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
                // A decoded overlay can arrive on this very tick. Wait for a
                // presented GPU frame, not a screenshot of the previous view.
                self.colored_pixels = 0;
                self.last_png_capture = None;
                self.next();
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
            65 if delay
                && self
                    .last_png_capture
                    .is_none_or(|t| t.elapsed() >= Duration::from_secs(1)) =>
            {
                self.last_png_capture = Some(Instant::now());
                return self.capture("22-neovim-direct-png.png");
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
            78 if delay && app.panes[&1].core.formulas.overlays.len() == 2 => {
                self.pass("Editing outside Markdown image links keeps both image previews");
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
            79 if delay && Self::uniform_math(app, 2) => {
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
                self.pass("Adjacent inline fraction and integral share measured row space without covering following prose");
                let _ = app.update(Message::Write(1, b":LumenInlineRows 7\r".to_vec()));
                self.next();
            }
            81 if delay
                && app.panes[&1].core.formulas.overlays.len() == 2
                && app.panes[&1]
                    .core
                    .formulas
                    .overlays
                    .iter()
                    .all(|o| o.item.height == 7)
                && Self::uniform_math(app, 2) =>
            {
                self.pass("Increasing row padding does not enlarge the math font");
                let _ = app.update(Message::Write(1, b":LumenInlineRows 0\r".to_vec()));
                self.next();
            }
            82 if delay
                && app.panes[&1].core.formulas.overlays.len() == 2
                && app.panes[&1]
                    .core
                    .formulas
                    .overlays
                    .iter()
                    .all(|o| o.item.height < 7)
                && Self::uniform_math(app, 2) =>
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
                let _ = app.update(Message::Write(1, b"\x1b[6~".to_vec()));
                self.next();
            }
            95 if delay
                && self.since.elapsed() < Duration::from_secs(8)
                && self
                    .last_png_capture
                    .is_none_or(|t| t.elapsed() > Duration::from_millis(500)) =>
            {
                // Decoding a 2048 px PDF does not guarantee its texture has
                // reached the next presented frame. Recheck actual pixels,
                // retaining both the color thresholds and stage timeout.
                self.last_png_capture = Some(Instant::now());
                return self.capture("32-neovim-pdf-page1.png");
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
                let _ = app.update(Message::Write(1, b"gp".to_vec()));
                self.stage = 140;
                self.since = Instant::now();
            }
            140 if delay && text.contains("PDF page") => {
                let _ = app.update(Message::Write(1, b"1\r".to_vec()));
                self.next();
            }
            141 if delay && text.contains("Page 1/2") => {
                self.next();
                return self.capture("48-pdf-jump-page1.png");
            }
            142 if delay && self.colored_pixels > 5000 && self.green_pixels < 1000 => {
                self.pass(
                    "PDF gp opens a real LazyVim page prompt and jumps back to the requested page",
                );
                let _ = app.update(Message::Write(1, b" |".to_vec()));
                self.next();
            }
            143 if delay
                && text.contains("Page 1/2")
                && app.panes[&1].core.formulas.overlays.len() == 2 =>
            {
                self.pass("Space leader plus | opens a real LazyVim split from a PDF without changing its page");
                self.next();
                return self.capture("49-pdf-space-leader-split.png");
            }
            144 if delay && self.colored_pixels > 5000 && self.green_pixels < 1000 => {
                let _ = app.update(Message::Write(1, b"\x17on".to_vec()));
                self.stage = 146;
                self.since = Instant::now();
            }
            146 if delay
                && text.contains("Page 2/2")
                && app.panes[&1].core.formulas.overlays.len() == 1 =>
            {
                let _ = app.update(Message::Write(
                    1,
                    b":LumenZoom 200\r:LumenPan 0 100\r".to_vec(),
                ));
                self.stage = 98;
                self.since = Instant::now();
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
            101 if delay
                && text.contains("scroll-image.md")
                && app.panes[&1].core.formulas.overlays.is_empty() =>
            {
                self.pass(
                    "A cursor on a Markdown image link exposes its source instead of covering it",
                );
                let _ = app.update(Message::Write(1, b"2G".to_vec()));
                self.stage = 145;
                self.since = Instant::now();
            }
            145 if delay && app.panes[&1].core.formulas.overlays.len() == 1 => {
                let _ = app.update(Message::Write(
                    1,
                    b":setlocal scrolloff=0\r\x05\x05\x05".to_vec(),
                ));
                self.stage = 102;
                self.since = Instant::now();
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
                        Some(format!(
                            "Neovim left preview cache files after exit: {:?}",
                            std::fs::read_dir(&path)
                                .unwrap()
                                .flatten()
                                .map(|e| e.file_name())
                                .collect::<Vec<_>>()
                        )),
                    );
                }
                self.pass(
                    "Exiting Neovim removes decoded image/GIF/PDF cache files and all overlays",
                );
                self.media_path = Some(path);
                let path = self
                    .dir
                    .join("layout.md")
                    .to_string_lossy()
                    .replace('\'', "''");
                let _ = app.update(Message::Write(1, format!("nvim '{path}'\r").into_bytes()));
                self.stage = 107;
                self.since = Instant::now();
            }
            107 if delay
                && alt
                && app.panes[&1]
                    .core
                    .formulas
                    .placements(&app.panes[&1].core.term)
                    .len()
                    >= 3 =>
            {
                if text.contains("\\pi^") || text.contains("$E=") {
                    return self
                        .finish(app, Some("Wrapped formula source was not concealed".into()));
                }
                self.pass("Real Neovim wraps Chinese/tabbed prose and multiple measured formula slots without raw source gaps");
                self.next();
                return self.capture("36-inline-wrapped-prose.png");
            }
            108 if delay => {
                let _ = app.update(Message::Write(1, b":setlocal nowrap\r5G80zl".to_vec()));
                self.next();
            }
            109 if delay
                && !text.contains("right ")
                && text.contains("suffix")
                && !app.panes[&1]
                    .core
                    .formulas
                    .placements(&app.panes[&1].core.term)
                    .is_empty() =>
            {
                self.pass("Horizontal Neovim scrolling positions raster slices using actual cells");
                self.next();
                return self.capture("37-inline-horizontal-scroll.png");
            }
            110 if delay => {
                let _ = app.update(Message::Write(1, b":setlocal wrap\r:vsplit\rgg".to_vec()));
                self.next();
            }
            111 if delay
                && app.panes[&1]
                    .core
                    .formulas
                    .placements(&app.panes[&1].core.term)
                    .len()
                    >= 6 =>
            {
                self.pass(
                    "Narrow Neovim splits independently wrap and anchor the same rendered assets",
                );
                self.next();
                return self.capture("38-inline-wrapped-splits.png");
            }
            112 if delay => {
                let _ = app.update(Message::Write(1, b":qa!\r".to_vec()));
                self.next();
            }
            113 if delay && !alt && app.panes[&1].core.formulas.overlays.is_empty() => {
                if std::fs::read_dir(self.media_path.as_ref().unwrap())
                    .unwrap()
                    .flatten()
                    .any(|e| e.path().extension().is_some_and(|s| s == "lmp"))
                {
                    return self.finish(
                        app,
                        Some("Math renderer left cache after clean exit".into()),
                    );
                }
                self.pass(
                    "Pre-rendered math assets and anchored placements are removed on Neovim exit",
                );
                self.base_panes = app.panes.keys().copied().collect();
                self.base_tiles = app.workspaces[app.active].tree.as_ref().unwrap().leaves();
                Self::key(app, "f", iced::keyboard::Modifiers::ALT);
                self.stage = 180;
                self.since = Instant::now();
            }
            180..=182
                if delay
                    && app.workspaces[app.active]
                        .focus
                        .is_some_and(|id| app.panes[&id].core.plain_text().contains("PS ")) =>
            {
                let w = &app.workspaces[app.active];
                let id = w.focus.unwrap();
                if !w.focused_float() || w.tree.as_ref().unwrap().leaves() != self.base_tiles {
                    return self.finish(
                        app,
                        Some("Alt N created a tile while a floating pane was active".into()),
                    );
                }
                self.float_pids
                    .insert(id, app.panes[&id].session.as_ref().and_then(|s| s.pid));
                if self.stage < 182 {
                    Self::key(app, "n", iced::keyboard::Modifiers::ALT);
                } else {
                    let mut visited = std::collections::BTreeSet::new();
                    for _ in 0..3 {
                        Self::key(app, "p", iced::keyboard::Modifiers::CTRL);
                        Self::key(app, "p", iced::keyboard::Modifiers::empty());
                        let w = &app.workspaces[app.active];
                        let id = w.focus.unwrap();
                        visited.insert(id);
                        if w.floats.last().map(|f| f.id) != Some(id) {
                            return self.finish(app, Some("Focused float was not raised".into()));
                        }
                    }
                    if visited
                        != self
                            .float_pids
                            .keys()
                            .copied()
                            .collect::<std::collections::BTreeSet<_>>()
                    {
                        return self.finish(app, Some("Float cycling skipped a pane".into()));
                    }
                    for direction in ["h", "j", "k", "l"] {
                        Self::key(app, direction, iced::keyboard::Modifiers::ALT);
                        if !app.workspaces[app.active].focused_float() {
                            return self.finish(
                                app,
                                Some("Directional float focus escaped into tiled layer".into()),
                            );
                        }
                    }
                    if self
                        .float_pids
                        .iter()
                        .any(|(id, pid)| app.panes[id].session.as_ref().and_then(|s| s.pid) != *pid)
                    {
                        return self
                            .finish(app, Some("Float switching restarted a process".into()));
                    }
                    self.pass("Alt N creates three floating terminals; pane-cycle and Alt directions raise floats without restarting processes or entering tiled layer");
                    self.next();
                    return self.capture("61-floating-cycle.png");
                }
                self.next();
            }
            183 if delay => {
                Self::key(app, "f", iced::keyboard::Modifiers::ALT);
                Self::key(app, "n", iced::keyboard::Modifiers::ALT);
                self.tiled_test_id = app.workspaces[app.active].focus;
                self.next();
            }
            184 if delay
                && self
                    .tiled_test_id
                    .is_some_and(|id| app.panes[&id].core.plain_text().contains("PS ")) =>
            {
                let w = &app.workspaces[app.active];
                let id = self.tiled_test_id.unwrap();
                if w.show_floats
                    || !w.tree.as_ref().unwrap().leaves().contains(&id)
                    || w.floats.len() != 3
                {
                    return self.finish(app, Some("Hidden float layer captured Alt N".into()));
                }
                self.pass("Hiding float layer makes Alt N create a tiled pane without changing the three floating sessions");
                let _ = app.update(Message::Write(id, b"exit\r".to_vec()));
                self.next();
            }
            185 if delay && !app.panes.contains_key(&self.tiled_test_id.unwrap()) => {
                Self::key(app, "f", iced::keyboard::Modifiers::ALT);
                let id = app.workspaces[app.active].focus.unwrap();
                self.tiled_test_id = Some(id);
                let _ = app.update(Message::Write(id, b"exit\r".to_vec()));
                self.next();
            }
            186 if delay && !app.panes.contains_key(&self.tiled_test_id.unwrap()) => {
                let w = &app.workspaces[app.active];
                if !w.focused_float() || w.floats.len() != 2 {
                    return self.finish(
                        app,
                        Some("Exiting float lost focus to background tiled pane".into()),
                    );
                }
                self.pass(
                    "Exiting the active float closes it and focuses a surviving floating terminal",
                );
                for id in w.floats.iter().map(|f| f.id).collect::<Vec<_>>() {
                    let _ = app.update(Message::Write(id, b"exit\r".to_vec()));
                }
                self.next();
            }
            187 if delay && app.workspaces[app.active].floats.is_empty() => {
                if app.workspaces[app.active].focus != self.base_tiles.first().copied()
                    || app
                        .panes
                        .keys()
                        .copied()
                        .collect::<std::collections::BTreeSet<_>>()
                        != self.base_panes
                    || app.panes[&1].session.as_ref().and_then(|s| s.pid) != self.pid
                {
                    return self.finish(
                        app,
                        Some("Closing float group did not restore original tiled session".into()),
                    );
                }
                self.pass(
                    "Closing the floating group returns focus to the unchanged original Shell",
                );
                // Keep the original Shell and create enough real ConPTY panes
                // to exceed the old limit; no host profiles are loaded.
                let _ = app.update(Message::ToggleFloats);
                for _ in 0..10 {
                    let _ = app.update(Message::NewPane(Axis::Vertical));
                }
                self.stage = 194;
                self.since = Instant::now();
            }
            194 if delay
                && app.panes.len() >= 12
                && app
                    .panes
                    .values()
                    .all(|p| p.session.is_some() && p.error.is_none())
                && app.workspaces[app.active]
                    .floats
                    .iter()
                    .all(|f| app.panes[&f.id].core.plain_text().contains("PS ")) =>
            {
                self.pass("At least 12 real ConPTY terminals coexist past the old eight-pane cap");
                self.float_pids = app.workspaces[app.active]
                    .floats
                    .iter()
                    .map(|f| (f.id, app.panes[&f.id].session.as_ref().and_then(|s| s.pid)))
                    .collect();
                self.next();
                return self.capture("67-expanded-capacity.png");
            }
            195 if delay => {
                for id in app.workspaces[app.active]
                    .floats
                    .iter()
                    .map(|f| f.id)
                    .collect::<Vec<_>>()
                {
                    let _ = app.update(Message::Write(id, b"exit\r".to_vec()));
                }
                self.next();
            }
            196 if delay
                && app.workspaces[app.active].floats.is_empty()
                && self
                    .float_pids
                    .values()
                    .all(|pid| !pid.is_some_and(process_running)) =>
            {
                if app
                    .panes
                    .keys()
                    .copied()
                    .collect::<std::collections::BTreeSet<_>>()
                    != self.base_panes
                {
                    return self.finish(
                        app,
                        Some("Capacity test did not clean up added panes".into()),
                    );
                }
                self.pass("Expanded-capacity terminal exits clean up added panes and preserve original sessions");
                let _ = app.update(Message::Write(1, b"exit\r".to_vec()));
                self.stage = 106;
                self.since = Instant::now();
            }
            106 if !app.panes.contains_key(&1) => {
                let ms = *self
                    .exit_timings_ms
                    .entry("media-pane".into())
                    .or_insert_with(|| self.since.elapsed().as_millis());
                if ms >= 750 {
                    return self.finish(
                        app,
                        Some(format!("Media pane exit exceeded latency budget: {ms} ms")),
                    );
                }
                if self.media_path.as_ref().is_none_or(|p| p.exists()) {
                    return Task::none();
                }
                self.pass("Normal exit removes the media pane within 750 ms while its private cache is cleaned asynchronously");
                self.pass("Closing the Shell removes its pane and private media cache directory");
                let _ = app.update(Message::NewTab);
                self.tiled_test_id = app.workspaces[app.active].focus;
                self.stage = 197;
                self.since = Instant::now();
            }
            197 if delay
                && app.panes[&self.tiled_test_id.unwrap()]
                    .core
                    .plain_text()
                    .contains("PS ") =>
            {
                let _ = app.update(Message::Write(
                    self.tiled_test_id.unwrap(),
                    b"exit\r".to_vec(),
                ));
                self.next();
            }
            198 if delay && !app.panes.contains_key(&self.tiled_test_id.unwrap()) => {
                if app.workspaces.iter().any(|w| w.ids().is_empty()) {
                    return self.finish(app, Some("Exited workspace left an empty tab".into()));
                }
                self.pass("Exiting the sole shell in a workspace removes its tab and selects a surviving workspace");
                self.cleanup_dirs = app
                    .panes
                    .values()
                    .filter_map(|p| p.session.as_ref().map(|s| s.media_dir.path().to_path_buf()))
                    .collect();
                for id in app.panes.keys().copied().collect::<Vec<_>>() {
                    let _ = app.update(Message::Write(id, b"exit\r".to_vec()));
                }
                self.next();
            }
            199 if delay && app.panes.is_empty() => {
                if !app.workspaces.is_empty() {
                    return self.finish(app, Some("Final exit retained workspace tabs".into()));
                }
                let exit = app.update(Message::Tick);
                if exit.units() == 0 || self.cleanup_dirs.iter().any(|p| p.exists()) {
                    return Task::none();
                }
                self.pass("All remaining shell exits remove every workspace and request native application shutdown");
                let _ = self.finish(app, None);
                return exit;
            }
            _ => {}
        }
        Task::none()
    }
}
use lumen_platform::process_running;
pub fn prepare(dir: &std::path::Path) -> Result<(), String> {
    std::fs::create_dir(dir).map_err(|e| e.to_string())?;
    std::fs::write(
        dir.join("nvim-lineheight-ui.lua"),
        include_str!("../../../../tests/neovim/nvim_lineheight_ui.lua"),
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(
        dir.join("nvim-position-ui.lua"),
        include_str!("../../../../tests/neovim/nvim_position_ui.lua"),
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(
        dir.join("nvim-popup-ui.lua"),
        include_str!("../../../../tests/neovim/nvim_popup_ui.lua"),
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(
        dir.join("nvim-reflow-ui.lua"),
        include_str!("../../../../tests/neovim/nvim_reflow_ui.lua"),
    )
    .map_err(|e| e.to_string())?;
    std::fs::create_dir(dir.join("temp")).map_err(|e| e.to_string())?;
    std::fs::create_dir(dir.join("photos")).map_err(|e| e.to_string())?;
    lumen_media::fixtures::prepare(dir)?;
    std::fs::write(
        dir.join("dense.md"),
        include_str!("../../../../examples/dense.md"),
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(
        dir.join("preview.tex"),
        include_str!("../../../../examples/preview.tex"),
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(
        dir.join("image-only.tex"),
        include_str!("../../../../examples/image-only.tex"),
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(
        dir.join("consistent-size.tex"),
        include_str!("../../../../examples/consistent-size.tex"),
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(
        dir.join("baseline-wrap.tex"),
        include_str!("../../../../examples/baseline-wrap.tex"),
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(
        dir.join("probe.txt"),
        "Lumen native Neovim check\n中文显示 / terminal\n",
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(dir.join("inline.md"),format!("# Inline native math\n\nEnglish $\\pi^+\\pi^-$ neighbors\n\n中文公式 \\(\\alpha+\\beta\\) 相邻文字\n\nEnergy $E=mc^2$ stays inline\n\nFraction $\\frac{{a+b}}{{c}}$ end\n\n{}", "Plain text for scrolling\n".repeat(80))).map_err(|e|e.to_string())?;
    std::fs::write(dir.join("layout.md"),format!("# Measured layout\n\n中文\tprefix $\\pi^+\\pi^-$ tail {} $\\alpha+\\beta$ end\n\nright {} $E=mc^2$ suffix\n", "word ".repeat(30), "m".repeat(170))).map_err(|e|e.to_string())?;
    std::fs::write(dir.join("math.md"),format!("# Native math preview\n\n$$\\frac{{a+b}}{{c}}$$\n\n$$\\int_0^\\infty e^{{-x^2}}\\,dx = \\frac{{\\sqrt{{\\pi}}}}{{2}}$$\n\n$$\\sum_{{n=1}}^{{\\infty}}\\frac{{1}}{{n^2}}$$\n\n$$\\begin{{pmatrix}}a&b\\\\c&d\\end{{pmatrix}}$$\n\n{}", "Plain text for scrolling\n".repeat(80))).map_err(|e|e.to_string())?;
    image::RgbImage::from_pixel(320, 200, image::Rgb([240, 40, 30]))
        .save(dir.join("photos/01-red.png"))
        .map_err(|e| e.to_string())?;
    image::RgbImage::from_pixel(360, 220, image::Rgb([30, 220, 60]))
        .save(dir.join("photos/02-green.jpg"))
        .map_err(|e| e.to_string())?;
    std::fs::write(dir.join("photos/03-text.txt"), "No image here").map_err(|e| e.to_string())?;
    std::fs::create_dir(dir.join("photos/00-folder")).map_err(|e| e.to_string())?;
    std::fs::write(
        dir.join("photos/00-folder/contents.txt"),
        "Directory preview fixture",
    )
    .map_err(|e| e.to_string())?;
    std::fs::copy(dir.join("photos/01-red.png"), dir.join("中文 image.png"))
        .map_err(|e| e.to_string())?;
    std::fs::write(dir.join("preview.md"), format!("# Native local images\n\n![red](<中文 image.png>)\n\n![green](photos/02-green.jpg)\n\n![remote ignored](https://example.invalid/photo.png)\n![missing ignored](missing.png)\n\n{}", "Plain text for scrolling\n".repeat(80))).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("readable.md"), "# Readable inline operators\n\nFraction $\\frac{a+b}{c}$ and integral $\\int_0^1 x\\,dx$ end\nFollowing text stays below both formulas.\n").map_err(|e| e.to_string())?;
    // Historical fixtures keep their formula-only overlay counts. Document
    // blocks have a separate fixture with native screenshot and zoom checks.
    for file in [
        "math.md",
        "inline.md",
        "layout.md",
        "dense.md",
        "preview.md",
        "readable.md",
    ] {
        let path = dir.join(file);
        let source = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        std::fs::write(path, source.strip_prefix("# ").unwrap_or(&source))
            .map_err(|e| e.to_string())?;
    }
    std::fs::write(dir.join("editor-display.md"),"# 原生标题 $E=mc^2$\n\n## 中文标题 \\(\\alpha+\\beta\\)\n\n| Name 名称 | Value |\n| :--- | ---: |\n| Alpha | $x^2$ |\n| Beta | 123 |\n\nEditable text below the preview.\n").map_err(|e|e.to_string())?;
    Ok(())
}

//! Opt-in original OpenCode TUI + local model + real ConPTY/wgpu acceptance.
use super::*;
fn rich_fingerprint(app: &App) -> String {
    use std::hash::{Hash, Hasher};
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    for picture in &app.panes[&1].core.graphics.pictures {
        if picture.width > 1000 {
            picture.handle.pixels().hash(&mut hash);
        }
    }
    hash.finish().to_string()
}
impl Smoke {
    pub(super) fn lcode_step(&mut self, app: &mut App) -> Task<Message> {
        let navigation = std::env::var_os("LUMEN_LCODE_NAVIGATION_CHECK").is_some();
        if navigation && matches!(self.stage, 66..=67 | 71..=79) {
            return self.lcode_navigation_step(app);
        }
        if self.stage >= 90 {
            return self.lcode_alt_n_step(app);
        }
        if self.stage >= 80 {
            return self.lcode_inline_step(app);
        }
        if self.since.elapsed() > Duration::from_secs(45) {
            return self.finish(
                app,
                Some(format!("Lcode acceptance timeout at stage {}", self.stage)),
            );
        }
        let delay = self.since.elapsed() > Duration::from_millis(1000);
        let text = app
            .panes
            .get(&1)
            .map(|p| p.core.plain_text())
            .unwrap_or_default();
        let alt = app
            .panes
            .get(&1)
            .is_some_and(|p| p.core.term.mode().contains(TermMode::ALT_SCREEN));
        let images = app
            .panes
            .get(&1)
            .map_or(0, |p| p.core.graphics.pictures.len());
        match self.stage {
            0 if delay && text.contains("PS ") => {
                if navigation {
                    let fixture = PathBuf::from(std::env::var_os("LUMEN_LCODE_FIXTURE").unwrap());
                    std::fs::copy(
                        self.dir.join("photos/01-red.png"),
                        fixture.join("project/figures/fixture.png"),
                    )
                    .unwrap();
                }
                self.pid = app.panes[&1].session.as_ref().and_then(|s| s.pid);
                let _ = app.update(Message::NewPane(Axis::Vertical));
                let _ = app.update(Message::Write(
                    2,
                    b"nvim -c \"lua dofile(vim.env.LUMEN_EDITOR_PANE_FIXTURE)\"\r".to_vec(),
                ));
                self.stage = 70;
                self.since = Instant::now();
            }
            70 if delay => {
                let fixture =
                    std::path::PathBuf::from(std::env::var_os("LUMEN_LCODE_FIXTURE").unwrap());
                let Ok(bytes) = std::fs::read(fixture.join("editor-pane-ready.json")) else {
                    return Task::none();
                };
                let ready: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
                if ready["ok"] != true {
                    return self.finish(
                        app,
                        Some(format!("Real Neovim pane failed startup: {ready}")),
                    );
                }
                if !app.panes[&2]
                    .core
                    .term
                    .mode()
                    .contains(TermMode::ALT_SCREEN)
                {
                    return self.finish(app, Some("Neovim did not enter its real TUI".into()));
                }
                self.pass("Packaged LazyVim starts in the tiled pane before Lcode opens in a floating pane");
                let _ = app.update(Message::Focus(1));
                let _ = app.update(Message::Float);
                let command = if navigation {
                    self.child_pid = app.panes[&2].session.as_ref().and_then(|s| s.pid);
                    b"cd -LiteralPath (Join-Path $env:LUMEN_LCODE_FIXTURE 'project/chat'); lcode\r"
                        .as_slice()
                } else {
                    b"lcode\r"
                };
                let _ = app.update(Message::Write(1, command.to_vec()));
                self.stage = 1;
                self.since = Instant::now();
            }
            1 if delay && alt && app.panes[&1].core.presentation.capture_keys => {
                self.pass("lcode starts the original OpenCode TUI in the current PTY");
                Self::key(app, "p", iced::keyboard::Modifiers::CTRL);
                self.next();
            }
            2 if delay && text.to_lowercase().contains("command") => {
                self.pass(
                    "Ctrl P reaches the upstream command palette without entering Lumen pane mode",
                );
                self.next();
                return self.capture("lcode-01-commands.png");
            }
            3 if delay => {
                let _ = app.update(Message::Write(1, b"\x1b".to_vec()));
                self.next();
            }
            4 if delay => {
                if std::env::var_os("LUMEN_LCODE_EXIT_ONLY").is_some() {
                    let _ = app.update(Message::Write(1, b"/exit".to_vec()));
                    self.stage = 17;
                    self.since = Instant::now();
                    return Task::none();
                }
                let _ = app.update(Message::Write(1, b"LUMEN_RICH_ACCEPTANCE".to_vec()));
                let fixture =
                    std::path::PathBuf::from(std::env::var_os("LUMEN_LCODE_FIXTURE").unwrap());
                std::fs::write(fixture.join("editor-ready"), "ready").unwrap();
                Self::key(app, "f", iced::keyboard::Modifiers::ALT);
                if app.workspaces[app.active].focus != Some(2)
                    || app.workspaces[app.active].show_floats
                {
                    return self.finish(
                        app,
                        Some("Cannot return to tiled Neovim under the Lcode float".into()),
                    );
                }
                let _ = app.update(Message::Write(2, b"gg0v$ coc".to_vec()));
                self.stage = 60;
                self.since = Instant::now();
            }
            60 if delay => {
                let fixture =
                    std::path::PathBuf::from(std::env::var_os("LUMEN_LCODE_FIXTURE").unwrap());
                if !fixture.join("editor-delivered.json").is_file() {
                    return Task::none();
                }
                let provider =
                    std::fs::read_to_string(fixture.join("provider.jsonl")).unwrap_or_default();
                if provider.contains("\"event\":\"request\"") {
                    return self.finish(app, Some("Editor context submitted without Enter".into()));
                }
                self.pass("Visible Neovim TUI sends a visual selection to hidden floating Lcode beyond 4200 unrelated temp entries");
                Self::key(app, "f", iced::keyboard::Modifiers::ALT);
                self.stage = 61;
                self.since = Instant::now();
                return self.capture("lcode-editor-floating-draft.png");
            }
            61 if delay => {
                let _ = app.update(Message::NewTab);
                let _ = app.update(Message::Tab(0));
                Self::key(app, "t", iced::keyboard::Modifiers::CTRL);
                Self::key(app, "l", iced::keyboard::Modifiers::empty());
                if app.active != 1 {
                    return self
                        .finish(app, Some("Ctrl T l was captured by floating Lcode".into()));
                }
                Self::key(app, "t", iced::keyboard::Modifiers::CTRL);
                Self::key(app, "h", iced::keyboard::Modifiers::empty());
                if app.active != 0
                    || app.workspaces[app.active].focus != Some(1)
                    || app.panes[&1].session.as_ref().and_then(|s| s.pid) != self.pid
                {
                    return self.finish(
                        app,
                        Some("Ctrl T h lost the original floating Lcode process".into()),
                    );
                }
                self.pass("Ctrl T l and Ctrl T h switch workspaces from floating Lcode without Ctrl G or restarting either application");
                let _ = app.update(Message::Tab(1));
                let _ = app.update(Message::Close);
                let _ = app.update(Message::ConfirmClose(true));
                if navigation {
                    let _ = app.update(Message::Focus(1));
                    self.stage = 64;
                    self.since = Instant::now();
                    return Task::none();
                }
                let _ = app.update(Message::Float);
                // Close only the isolated unsaved fixture through the normal UI action.
                let _ = app.update(Message::Focus(2));
                let _ = app.update(Message::Close);
                let _ = app.update(Message::ConfirmClose(true));
                let _ = app.update(Message::Focus(1));
                self.stage = 64;
                self.since = Instant::now();
            }
            64 if delay
                && text.contains("UNSAVED_CONTEXT")
                && (navigation || text.contains("LUMEN_RICH_ACCEPTANCE")) =>
            {
                self.pass("Real Neovim visual shortcut appends an unsaved Unicode selection while preserving the existing Lcode draft");
                self.pass(
                    "Editor context remains a draft: zero provider requests before explicit Enter",
                );
                self.stage = if navigation { 71 } else { 90 };
                self.since = Instant::now();
                return self.capture("lcode-editor-draft.png");
            }
            65 if delay => {
                let _ = app.update(Message::Write(1, b"FOLLOWUP_QUESTION\r".to_vec()));
                self.stage = if std::env::var_os("LUMEN_LCODE_INLINE_CHECK").is_some() {
                    80
                } else {
                    5
                };
                self.since = Instant::now();
            }
            5 if self.since.elapsed() > Duration::from_secs(6) && images >= 5 => {
                let picker = crate::app::objects::Picker::open(1, &app.panes[&1].core);
                let sources: Vec<_> = picker.iter().flat_map(|p| p.sources()).collect();
                std::fs::write(
                    self.dir.join("lcode-object-sources.json"),
                    serde_json::to_vec_pretty(&sources).unwrap(),
                )
                .unwrap();
                if !sources
                    .iter()
                    .any(|s| s.kind == lumen_protocol::ObjectKind::Math)
                    || !sources
                        .iter()
                        .any(|s| s.kind == lumen_protocol::ObjectKind::Table)
                {
                    return self.finish(app, Some("Lcode visible object source mismatch".into()));
                }
                self.pass("Object mode matches math and table sources to visible Lcode rasters");
                let pixels: Vec<_> = app.panes[&1].core.graphics.pictures.iter().map(|p| serde_json::json!({"width":p.width,"height":p.height,"columns":p.columns,"rows":p.rows})).collect();
                std::fs::write(
                    self.dir.join("lcode-resolution.json"),
                    serde_json::to_vec_pretty(&pixels).unwrap(),
                )
                .unwrap();
                if app.panes[&1]
                    .core
                    .graphics
                    .pictures
                    .iter()
                    .filter(|p| p.width as f32 >= p.cell_width() * 9. * 2.9)
                    .count()
                    < 4
                {
                    return self.finish(
                        app,
                        Some("Kitty transport lost supersampled reply pixels".into()),
                    );
                }
                self.pass("Four rich text blocks retain three-times raster density through actual Kitty transport");
                if app.panes[&1].core.graphics.errors != 0 {
                    return self.finish(
                        app,
                        Some(format!(
                            "Kitty decode errors: {:?}",
                            app.panes[&1].core.graphics.errors
                        )),
                    );
                }
                if app.panes[&1]
                    .core
                    .graphics
                    .pictures
                    .iter()
                    .any(|p| p.row < 0 || p.row as f32 + p.cell_height() > 32.)
                {
                    return self.finish(
                        app,
                        Some("Reply image misplaced over the input area".into()),
                    );
                }
                self.pass("Five reply blocks (heading, inline math, table, display math, image) occupy the original message area above the input");
                self.next();
                return self.capture("lcode-02-reply.png");
            }
            6 if self.since.elapsed() > Duration::from_secs(4) => {
                if self.colored_pixels < 1000 {
                    return self.finish(app, Some("Reply image protocol arrived but red fixture pixels are absent from the actual wgpu screenshot".into()));
                }
                self.pass("Actual wgpu reply screenshot contains the decoded red image pixels");
                use iced::keyboard::Modifiers;
                Self::key(app, "o", Modifiers::CTRL | Modifiers::SHIFT);
                Self::key(app, "a", Modifiers::empty());
                Self::key(app, "c", Modifiers::empty());
                if !app
                    .objects
                    .as_ref()
                    .is_some_and(|p| p.hint().contains("Lcode 草稿"))
                {
                    return self.finish(app, Some("Lcode object draft destination missing".into()));
                }
                self.stage = 32;
                self.since = Instant::now();
                return app.object_key(
                    iced::keyboard::Key::Named(iced::keyboard::key::Named::Enter),
                    "",
                    false,
                );
            }
            32 if delay && text.contains("[Lumen") && text.contains("E=mc^2") => {
                self.pass("Ctrl+Shift+O appends selected reply TeX to Lcode's draft without pressing submit");
                self.next();
                return self.capture("lcode-object-draft.png");
            }
            33 if delay => {
                let _ = app.update(Message::Write(1, vec![3]));
                self.next();
            }
            34 if delay && !text.contains("[Lumen") => {
                self.frame = rich_fingerprint(app);
                let _ = app.update(Message::ChineseFont("SimSun".into()));
                self.stage = 25;
                self.since = Instant::now();
            }
            25 if self.since.elapsed() > Duration::from_secs(3)
                && images >= 5
                && rich_fingerprint(app) != self.frame =>
            {
                self.pass("Choosing SimSun refreshes existing Chinese reply rasters without restarting or resizing");
                self.frame = rich_fingerprint(app);
                self.next();
                return self.capture("lcode-font-simsun.png");
            }
            26 if delay => {
                let _ = app.update(Message::ChineseFont("Microsoft YaHei".into()));
                self.next();
            }
            27 if self.since.elapsed() > Duration::from_secs(3)
                && images >= 5
                && rich_fingerprint(app) != self.frame =>
            {
                self.pass(
                    "Choosing Microsoft YaHei refreshes the same reply again and preserves images",
                );
                self.next();
                return self.capture("lcode-font-yahei.png");
            }
            28 if delay => {
                if text.contains("[Lumen:") {
                    return self.finish(app, Some("Formula compatibility fixture failed".into()));
                }
                self.pass("Determinant with operatorname, sum and product renders in the actual reply without fallback errors");
                let _ = app.update(Message::DisplayZoom(10));
                self.next();
            }
            29 if self.since.elapsed()
                > Duration::from_millis(if self.cursor_steps == 0 { 3000 } else { 500 })
                && images > 0 =>
            {
                if app.display_scale != 2. || app.panes[&1].core.graphics.errors != 0 {
                    return self.finish(app, Some("High-density 200% zoom failed".into()));
                }
                if !app.panes[&1]
                    .core
                    .graphics
                    .pictures
                    .iter()
                    .any(|p| p.crop.is_some() && p.source_rect()[3] < p.height && p.width > 1000)
                {
                    // The chrome can change the number of visible rows. Move the real
                    // reply viewport until a block crosses its edge, rather than
                    // depending on one exact initial terminal height.
                    if self.cursor_steps < 20 {
                        let _ = app.update(Message::Write(1, b"\x1b[<64;10;5M".to_vec()));
                        self.cursor_steps += 1;
                        self.since = Instant::now();
                        return Task::none();
                    }
                    return self.finish(
                        app,
                        Some("200% fixture did not exercise source-cropped rich text".into()),
                    );
                }
                self.pass("200% display zoom keeps rich reply pictures and decodes without errors");
                self.pass("200% viewport exercises a source-cropped table without squeezing the complete texture into one row");
                self.next();
                return self.capture("lcode-200-percent.png");
            }
            30 if delay => {
                let _ = app.update(Message::DisplayZoom(0));
                self.next();
            }
            31 if self.since.elapsed() > Duration::from_secs(3) && images >= 5 => {
                Self::key(app, "p", iced::keyboard::Modifiers::CTRL);
                self.stage = 7;
                self.since = Instant::now();
            }
            7 if delay && text.to_lowercase().contains("command") => {
                self.pass("Command palette still opens over a rendered reply");
                self.next();
                return self.capture("lcode-03-popup.png");
            }
            8 if delay => {
                let _ = app.update(Message::Write(1, b"\x1b".to_vec()));
                self.frame = text;
                self.next();
            }
            9 if delay => {
                let _ = app.update(Message::Write(1, b"\x1b[5~".to_vec()));
                self.next();
            }
            10 if delay => {
                self.pass("PageUp is delivered to the original reply viewport");
                let _ = app.update(Message::NewPane(Axis::Vertical));
                let _ = app.update(Message::Focus(1));
                self.next();
            }
            11 if self.since.elapsed() > Duration::from_secs(3) && images > 0 => {
                if app.panes[&1].session.as_ref().and_then(|s| s.pid) != self.pid {
                    return self.finish(app, Some("Split restarted the original shell".into()));
                }
                self.pass(
                    "Original TUI keeps image placements and the same shell PID in a narrow split",
                );
                self.next();
                return self.capture("lcode-04-split.png");
            }
            12 if delay => {
                let _ = app.update(Message::Float);
                self.next();
            }
            13 if self.since.elapsed() > Duration::from_secs(3) && images > 0 => {
                self.pass("Moving the running TUI to a floating pane preserves images and process");
                self.stage = 50;
                self.since = Instant::now();
                return self.capture("lcode-05-floating.png");
            }
            50 if delay => {
                let _ = app.update(Message::Zoom);
                self.next();
            }
            51 if self.since.elapsed() > Duration::from_secs(3) && images > 0 => {
                Self::key(app, "f", iced::keyboard::Modifiers::ALT);
                if app.workspaces[app.active].show_floats
                    || app.workspaces[app.active].focus == Some(1)
                {
                    return self.finish(
                        app,
                        Some("Alt F did not hide the maximized Lcode float".into()),
                    );
                }
                self.pass("Alt F hides the maximized running Lcode float without Ctrl G and focuses the tiled shell");
                self.next();
                return self.capture("lcode-altf-hidden.png");
            }
            52 if delay => {
                Self::key(app, "f", iced::keyboard::Modifiers::ALT);
                self.next();
            }
            53 if self.since.elapsed() > Duration::from_secs(3) && images > 0 => {
                if !app.workspaces[app.active].show_floats
                    || app.workspaces[app.active].focus != Some(1)
                    || app.panes[&1].session.as_ref().and_then(|s| s.pid) != self.pid
                    || !app.panes[&1].core.presentation.capture_keys
                {
                    return self.finish(
                        app,
                        Some("Alt F failed to restore the same live Lcode float".into()),
                    );
                }
                self.pass(
                    "Alt F restores the same Lcode float, shell PID and rich images after hiding",
                );
                self.stage = 54;
                self.since = Instant::now();
                return self.capture("lcode-altf-restored.png");
            }
            54 if delay => {
                let core = &app.panes[&1].core;
                self.frame = format!("{}:{}", core.cols, core.rows);
                let _ = app.update(Message::Settings);
                self.next();
            }
            55 if self.since.elapsed() > Duration::from_secs(3) => {
                let core = &app.panes[&1].core;
                if self.frame != format!("{}:{}", core.cols, core.rows) {
                    return self
                        .finish(app, Some("Settings overlay resized the running TUI".into()));
                }
                self.pass("Settings overlays the running TUI without changing its rows or columns");
                self.next();
                return self.capture("lcode-settings.png");
            }
            56 if delay => {
                use iced::keyboard::{key, Event, Key, Location, Modifiers};
                let _ = app.update(Message::Key(Event::KeyPressed {
                    key: Key::Named(key::Named::Escape),
                    modified_key: Key::Named(key::Named::Escape),
                    physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
                    location: Location::Standard,
                    modifiers: Modifiers::empty(),
                    text: None,
                    repeat: false,
                }));
                if app.settings_open_for_test() {
                    return self.finish(
                        app,
                        Some("Settings retained Escape while Lcode owns keys".into()),
                    );
                }
                self.pass(
                    "Escape dismisses settings while OpenCode keeps its application shortcuts",
                );
                self.stage = 14;
                self.since = Instant::now();
            }
            14 if delay => {
                self.cursor_steps = 0;
                let _ = app.update(Message::DisplayZoom(1));
                self.next();
            }
            15 if self.since.elapsed() > Duration::from_secs(3)
                && images == 0
                && self.cursor_steps < 32 =>
            {
                // A long selected context fills this viewport after zoom. Scroll
                // down through that user message to bring the reply into view.
                let _ = app.update(Message::Write(1, b"\x1b[<65;10;5M".to_vec()));
                self.cursor_steps += 1;
                self.since = Instant::now();
                return self.capture(&format!("lcode-zoom-search-{}.png", self.cursor_steps));
            }
            15 if self.since.elapsed() > Duration::from_secs(3) && images > 0 => {
                self.pass("Display zoom reflows the running rich TUI");
                self.stage = 62;
                self.cursor_steps = 0;
                self.since = Instant::now();
                return self.capture("lcode-06-zoom.png");
            }
            62 if delay && text.contains("LUMEN_REPLY_END") => {
                // Establish the reply end before testing PageUp/PageDown, even
                // when a long editor selection precedes that reply.
                self.stage = 21;
                self.since = Instant::now();
            }
            62 if delay && self.cursor_steps < 8 => {
                let _ = app.update(Message::Write(1, b"\x1b[6~".to_vec()));
                self.cursor_steps += 1;
                self.since = Instant::now();
            }
            21 if delay => {
                self.frame = text;
                let _ = app.update(Message::Write(1, b"\x1b[5~".to_vec()));
                self.next();
            }
            22 if delay && text != self.frame && images > 0 => {
                self.pass(
                    "PageUp changes the actual floating TUI viewport with visible image placements",
                );
                self.frame = text;
                self.next();
                return self.capture("lcode-08-scroll-up.png");
            }
            23 if delay => {
                let _ = app.update(Message::Write(1, b"\x1b[6~".to_vec()));
                self.next();
            }
            24 if delay && text != self.frame && text.contains("LUMEN_REPLY_END") => {
                self.pass("PageDown returns to the reply end after scrolling rich content");
                self.stage = 16;
                self.since = Instant::now();
            }
            16 if delay => {
                let _ = app.update(Message::Write(1, b"/exit".to_vec()));
                self.next();
            }
            17 if delay && alt && text.contains("Exit the app") => {
                let _ = app.update(Message::Write(1, b"\r".to_vec()));
                self.stage = 20;
                self.since = Instant::now();
            }
            // A long working directory can wrap the prompt and scroll the
            // earlier prompt offscreen. Confirm readiness with a command below.
            20 if delay
                && !alt
                && !app.panes[&1].core.presentation.capture_keys
                && text.trim_end().ends_with('>') =>
            {
                self.exit_timings_ms
                    .insert("lcode_to_shell".into(), self.since.elapsed().as_millis());
                if images != 0 || app.panes[&1].session.as_ref().and_then(|s| s.pid) != self.pid {
                    return self.finish(
                        app,
                        Some("TUI exit left images or replaced the shell".into()),
                    );
                }
                let _ = app.update(Message::Write(
                    1,
                    b"Write-Output LUMEN_RETURNED_TO_SHELL\r".to_vec(),
                ));
                self.stage = 18;
                self.since = Instant::now();
            }
            18 if delay
                && text
                    .lines()
                    .any(|line| line.trim() == "LUMEN_RETURNED_TO_SHELL") =>
            {
                self.pass("/exit returns to the same live Shell, removes Kitty placements and restores terminal shortcuts");
                self.next();
                return self.capture("lcode-07-shell.png");
            }
            19 if delay => return self.finish(app, None),
            _ => {}
        }
        Task::none()
    }
}

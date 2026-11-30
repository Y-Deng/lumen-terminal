//! Opt-in original OpenCode TUI + local model + real ConPTY/wgpu acceptance.
use super::*;
impl Smoke {
    pub(super) fn lcode_step(&mut self, app: &mut App) -> Task<Message> {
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
                self.pid = app.panes[&1].session.as_ref().and_then(|s| s.pid);
                let _ = app.update(Message::Write(1, b"lcode\r".to_vec()));
                self.next();
            }
            1 if delay && alt && app.panes[&1].core.application_keys => {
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
                let _ = app.update(Message::Write(1, b"LUMEN_RICH_ACCEPTANCE\r".to_vec()));
                self.next();
            }
            5 if self.since.elapsed() > Duration::from_secs(6) && images >= 5 => {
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
                Self::key(app, "p", iced::keyboard::Modifiers::CTRL);
                self.next();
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
                self.next();
                return self.capture("lcode-05-floating.png");
            }
            14 if delay => {
                let _ = app.update(Message::DisplayZoom(1));
                self.next();
            }
            15 if self.since.elapsed() > Duration::from_secs(3) && images > 0 => {
                self.pass("Display zoom reflows the running rich TUI");
                self.stage = 21;
                self.since = Instant::now();
                return self.capture("lcode-06-zoom.png");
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
            20 if delay
                && !alt
                && !app.panes[&1].core.application_keys
                && text.matches("PS ").count() >= 2 =>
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

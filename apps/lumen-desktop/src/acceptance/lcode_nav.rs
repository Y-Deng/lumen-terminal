//! Real TUI-to-TUI navigation and the Neovim media shown after the jump.
use super::*;

fn reply_position(text: &str) -> String {
    text.lines()
        .enumerate()
        .filter(|(_, line)| line.contains("LUMEN_NAV_"))
        .map(|(row, line)| format!("{row}:{}", line.trim()))
        .collect::<Vec<_>>()
        .join("\n")
}

impl Smoke {
    pub(super) fn lcode_navigation_step(&mut self, app: &mut App) -> Task<Message> {
        if self.since.elapsed() > Duration::from_secs(45) {
            return self.finish(
                app,
                Some(format!(
                    "Editor navigation timed out at stage {}",
                    self.stage
                )),
            );
        }
        if self.since.elapsed() < Duration::from_millis(800) {
            return Task::none();
        }
        let text = app.panes[&1].core.plain_text();
        let editor = &app.panes[&2].core;
        let editor_placements = editor.formulas.placements(&editor.term);
        let editor_images = editor_placements
            .iter()
            .filter(|p| p.overlay.item.kind == "image")
            .count();
        let focus = app.workspaces[app.active].focus;
        let floats = app.workspaces[app.active].show_floats;
        match self.stage {
            71 => {
                let _ = app.update(Message::Write(1, b"FOLLOWUP_QUESTION\r".to_vec()));
                self.next();
            }
            72 if text.contains("LUMEN_NAV_END") && text.contains("LUMEN_NAV_TARGET") => {
                let _ = app.update(Message::Write(1, b"KEEP_DRAFT_ALT_RETURN".to_vec()));
                self.next();
            }
            73 if text.contains("KEEP_DRAFT_ALT_RETURN") => {
                self.frame = reply_position(&text);
                if self.frame.is_empty() {
                    return self.finish(app, Some("Reply viewport was not visible".into()));
                }
                Self::key(app, "o", iced::keyboard::Modifiers::ALT);
                self.next();
            }
            74 if text.contains("Jump to Neovim") => {
                self.pass("Alt O opens the original TUI selector with reply file references");
                let _ = app.update(Message::Write(1, b"\r".to_vec()));
                self.next();
            }
            75 if focus == Some(2) && !floats && editor_images == 1 => {
                let fixture = PathBuf::from(std::env::var_os("LUMEN_LCODE_FIXTURE").unwrap());
                let Ok(bytes) = std::fs::read(fixture.join("editor-jumped.json")) else {
                    return Task::none();
                };
                let jump: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
                if jump["line"] != 3
                    || jump["byteColumn"] != 5
                    || jump["modified"] != true
                    || jump["diskUnchanged"] != true
                    || app.panes[&2].session.as_ref().and_then(|s| s.pid) != self.child_pid
                {
                    return self.finish(app, Some(format!("Incorrect Neovim jump: {jump}")));
                }
                std::fs::write(self.dir.join("editor-jumped.json"), bytes).unwrap();
                self.pass("Lcode in project/chat focuses the existing Neovim in project/edit and jumps to line 3 column 5 in a modified Unicode buffer");
                self.pass(
                    "Project-relative PNG in a sibling folder previews before TikZ is enabled",
                );
                let _ = app.update(Message::Write(2, b":LumenTikzEnable\r".to_vec()));
                self.next();
            }
            76 if editor_images == 2 => {
                if editor.plain_text().contains("\\end{tikzpicture}")
                    || !editor_placements.iter().any(|p| {
                        p.overlay.item.kind == "image"
                            && p.height > 8
                            && p.overlay.item.content_rows == p.height
                            && p.row.saturating_add(p.height) >= editor.rows.saturating_sub(3)
                    })
                {
                    return self.finish(
                        app,
                        Some(
                            "Long TikZ did not fit the viewport with its closing line offscreen"
                                .into(),
                        ),
                    );
                }
                self.pass("Long decorated TikZ fits its entire image into the remaining window when the closing line is offscreen");
                self.colored_pixels = 0;
                self.green_pixels = 0;
                self.next();
            }
            77 if self.since.elapsed() > Duration::from_secs(2) && editor_images == 2 => {
                // The first frame containing a new asset can precede GPU upload.
                self.stage = 67;
                self.since = Instant::now();
                return self.capture("nvim-jump-tikz-and-png.png");
            }
            67 if self.green_pixels > 1000 && self.colored_pixels > 1000 => {
                self.pass(
                    "Actual wgpu screenshot shows green TikZ and red project PNG previews together",
                );
                let _ = app.update(Message::Write(2, b":LumenTikzDisable\r".to_vec()));
                self.stage = 78;
                self.since = Instant::now();
            }
            67 if self.since.elapsed() > Duration::from_secs(5) => {
                return self.finish(
                    app,
                    Some(format!(
                        "TikZ screenshot is missing diagram pixels (green={}, red={})",
                        self.green_pixels, self.colored_pixels
                    )),
                );
            }
            78 if editor_images == 1 => {
                self.pass("Disabling TikZ leaves the regular image preview visible");
                let _ = app.update(Message::Write(1, b"\x1b[5~".to_vec()));
                self.next();
            }
            79 if reply_position(&text) != self.frame => {
                let _ = app.update(Message::Write(2, b" cor".to_vec()));
                self.stage = 66;
                self.since = Instant::now();
            }
            66 if focus == Some(1)
                && floats
                && text.contains("KEEP_DRAFT_ALT_RETURN")
                && reply_position(&text) == self.frame =>
            {
                if app.panes[&1].session.as_ref().and_then(|s| s.pid) != self.pid {
                    return self.finish(app, Some("Returning replaced the Lcode process".into()));
                }
                self.pass("Neovim <leader>cor restores the same floating Lcode, exact reply viewport after a forced scroll, and its unsubmitted draft");
                let _ = app.update(Message::Write(1, b"\x15".to_vec()));
                self.stage = 16;
                self.since = Instant::now();
                return self.capture("lcode-returned-to-reply.png");
            }
            _ => {}
        }
        Task::none()
    }
}

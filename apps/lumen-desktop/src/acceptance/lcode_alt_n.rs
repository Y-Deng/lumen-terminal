//! Exercise the reserved key through the actual Lcode capture state and ConPTY.
use super::*;
impl Smoke {
    pub(super) fn lcode_alt_n_step(&mut self, app: &mut App) -> Task<Message> {
        if self.since.elapsed() > Duration::from_secs(25) {
            return self.finish(
                app,
                Some(format!("Alt N acceptance timeout at stage {}", self.stage)),
            );
        }
        if self.since.elapsed() < Duration::from_secs(1) {
            return Task::none();
        }
        let focus = app.workspaces[app.active].focus.unwrap_or(1);
        let text = app
            .panes
            .get(&focus)
            .map(|p| p.core.plain_text())
            .unwrap_or_default();
        match self.stage {
            90 => {
                if !app.panes[&1].core.presentation.capture_keys || app.panes.len() != 1 {
                    return self.finish(
                        app,
                        Some("Alt N fixture must start in a single captured Lcode pane".into()),
                    );
                }
                Self::key(app, "n", iced::keyboard::Modifiers::ALT);
                if app.panes.len() != 2
                    || app.workspaces[app.active].focus == Some(1)
                    || app.workspaces[app.active].focused_float()
                {
                    return self.finish(
                        app,
                        Some(
                            "Alt N was captured by tiled Lcode instead of creating a tiled pane"
                                .into(),
                        ),
                    );
                }
                self.pass(
                    "Alt N creates a tiled terminal directly from captured Lcode without Ctrl G",
                );
                self.next();
            }
            91 if focus != 1 && text.contains("PS ") => {
                let _ = app.update(Message::Write(focus, b"echo ALT_N_TILED_OK\r".to_vec()));
                self.next();
            }
            92 if text.lines().any(|s| s.trim() == "ALT_N_TILED_OK") => {
                self.pass("Alt N tiled terminal runs a real shell command independently of Lcode");
                let _ = app.update(Message::Write(focus, b"exit\r".to_vec()));
                self.next();
            }
            93 if app.panes.len() == 1 && focus == 1 => {
                let _ = app.update(Message::Float);
                Self::key(app, "n", iced::keyboard::Modifiers::ALT);
                if app.panes.len() != 2
                    || app.workspaces[app.active].floats.len() != 2
                    || !app.workspaces[app.active].focused_float()
                    || app.workspaces[app.active].focus == Some(1)
                {
                    return self.finish(
                        app,
                        Some(
                            "Alt N did not create another floating terminal from floating Lcode"
                                .into(),
                        ),
                    );
                }
                self.pass(
                    "Alt N creates another floating terminal directly from captured floating Lcode",
                );
                self.next();
            }
            94 if focus != 1 && text.contains("PS ") => {
                let _ = app.update(Message::Write(focus, b"echo ALT_N_FLOAT_OK\r".to_vec()));
                self.next();
                return self.capture("lcode-alt-n-floating.png");
            }
            95 if text.lines().any(|s| s.trim() == "ALT_N_FLOAT_OK") => {
                self.pass(
                    "Alt N floating terminal runs a real shell command independently of Lcode",
                );
                let _ = app.update(Message::Write(focus, b"exit\r".to_vec()));
                self.next();
            }
            96 if app.panes.len() == 1 && focus == 1 => {
                if app.panes[&1].session.as_ref().and_then(|s| s.pid) != self.pid
                    || !app.panes[&1].core.presentation.capture_keys
                {
                    return self.finish(
                        app,
                        Some("Alt N or child exit lost the original Lcode draft/process".into()),
                    );
                }
                // A floating prompt may scroll the start of a long draft out of
                // view. Restore its original viewport before checking both ends.
                let _ = app.update(Message::Float);
                self.next();
            }
            97 if text.contains("UNSAVED_CONTEXT") && text.contains("LUMEN_RICH_ACCEPTANCE") => {
                self.pass("Exiting both Alt N shells restores the original Lcode process and unsent draft");
                self.stage = 65;
                self.since = Instant::now();
            }
            _ => {}
        }
        Task::none()
    }
}

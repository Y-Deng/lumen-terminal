//! An opt-in, isolated, real-PTY acceptance case. Reuse on_key and GPU capture
//! without moving the desktop focus, touching the clipboard or sending OS keys.
use super::*;

impl Probe {
    pub(super) fn plugin(&mut self, s: &mut State, tx: &mut Tx, ms: u128) -> bool {
        let d = s.conf.cwd.clone();
        tx.wake_after(Duration::from_millis(40));
        // Wait for the real LazyVim status line. An uppercase V sent while a
        // modifier is held can be seen as Ctrl+V and select one block cell.
        if self.stage == 4 && !s.active().unwrap().core.plain_text().contains("VISUAL") {
            if ms > 900 && self.scroll.get("selectionRetried").is_none() {
                self.scroll["selectionRetried"] = json!(true);
                s.active().unwrap().send(b"\x1bggv9l".to_vec());
            }
            return false;
        }
        let pending = match self.stage {
            2 => Some("plugins.png"),
            4 => Some("selection.png"),
            6 => Some("math.png"),
            9 => Some("returned.png"),
            _ => None,
        };
        if let Some(name) = pending
            && !d.join(name).exists()
            && ms >= 400
            && ms / 1500 >= self.frame as u128
        {
            self.frame = (ms / 1500) as u64 + 1;
            s.active().unwrap().invalidate();
            capture(tx, name);
            return true;
        }
        match self.stage {
            0 if ms > 700 && s.active().unwrap().core.plain_text().contains("PS ") => {
                assert!(d.join("selection.tex").is_file());
                self.scroll = json!({"before":s.id()});
                s.open(super::super::Panel::Plugins);
            }
            1 if s.panel == super::super::Panel::Plugins && !s.plugins.busy() => {
                let Some((plugin, _)) = s.plugins.rows.iter().find(|(p, _)| p.id == "science")
                else {
                    return false;
                };
                self.scroll["catalog"] = json!({
                    "command":plugin.command,
                    "enabled":plugin.enabled && plugin.error.is_none(),
                    "binding":plugin.keybinding,
                    "pane":plugin.pane,
                });
            }
            2 if d.join("plugins.png").is_file() => {
                hotkey(s, tx, Key::Escape, false, false, false);
                assert!(s.panel == super::super::Panel::Closed);
                s.active()
                    .unwrap()
                    .send(b"nvim -i NONE selection.tex\r".to_vec());
            }
            3 if ms > 1400
                && s.active().unwrap().alt_screen()
                && s.active()
                    .unwrap()
                    .media_dir()
                    .is_some_and(|m| m.join("nvim-editor.json").is_file())
                && s.active().unwrap().core.plain_text().contains("2, 4, 6, 8") =>
            {
                s.active().unwrap().send(b"ggv9l".to_vec());
            }
            4 if ms >= 450 && d.join("selection.png").is_file() => {
                self.scroll["selectionMode"] = json!("VISUAL");
                self.sent = Some(Instant::now());
                hotkey(s, tx, Key::Text("M".into()), false, true, true);
            }
            5 if s.tabs[s.current].ws.focused_float()
                && s.active()
                    .unwrap()
                    .core
                    .plain_text()
                    .contains("Press Enter to close.") =>
            {
                let t = s.active().unwrap();
                let object = t
                    .core
                    .graphics
                    .pictures
                    .iter()
                    .find_map(|p| p.object.as_ref());
                if let Some(object) = object {
                    self.scroll["tex"] = json!(object.source);
                    self.scroll["media"] = json!(t.media_dir().unwrap());
                    self.scroll["plugin"] = json!(t.id);
                    self.scroll["untilResultMs"] = json!(self.sent.unwrap().elapsed().as_millis());
                    t.invalidate();
                    capture(tx, "math.png");
                } else {
                    return false;
                }
            }
            6 if d.join("math.png").is_file() => {
                hotkey(s, tx, Key::Enter, false, false, false);
            }
            7 if s.panes.get_mut().len() == 1 && s.active().unwrap().alt_screen() => {
                self.scroll["after"] = json!(s.id());
                self.scroll["floatsRemaining"] = json!(s.tabs[s.current].ws.floats.len());
                assert!(d.join("check.lua").is_file());
                s.active()
                    .unwrap()
                    .send(b"\x1b:luafile check.lua\r".to_vec());
            }
            8 if d.join("editor-result.json").is_file()
                && !std::path::Path::new(self.scroll["media"].as_str().unwrap()).exists() =>
            {
                self.scroll["mediaReleased"] = json!(true);
                s.active().unwrap().invalidate();
                capture(tx, "returned.png");
            }
            9 if d.join("returned.png").is_file() => {
                s.active().unwrap().send(b":qa!\r".to_vec());
            }
            10 if !s.active().unwrap().alt_screen()
                && s.active().unwrap().core.plain_text().contains("PS ") =>
            {
                fs::write(d.join("plugin-result.json"), self.scroll.to_string()).unwrap();
                // Exercise normal last-pane shutdown and its PTY/media cleanup.
                s.active().unwrap().send(b"exit\r".to_vec());
            }
            _ => return false,
        }
        self.frame = 0;
        self.next();
        true
    }
}

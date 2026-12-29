//! Exercise the same keyboard dispatcher, Win32 hit testing and real PTYs as
//! the interactive build. Never deliver input to the user's active window.
use super::*;
use crate::placement::cards;
use lumen_core::layout::Rect;

fn ctrl(s: &mut State, tx: &mut Tx, ch: char) {
    hotkey(s, tx, Key::Command(ch), true, false, false);
}
fn key(s: &mut State, tx: &mut Tx, ch: char) {
    hotkey(s, tx, Key::Text(ch.into()), false, false, false);
}
fn chord(s: &mut State, tx: &mut Tx, first: char, next: char) {
    ctrl(s, tx, first);
    key(s, tx, next);
}
fn esc(s: &mut State, tx: &mut Tx) {
    hotkey(s, tx, Key::Escape, false, false, false);
}
fn enter(s: &mut State, tx: &mut Tx) {
    hotkey(s, tx, Key::Enter, false, false, false);
}
fn front(s: &State) -> Rect {
    cards(&s.tabs[s.current], s.body_size.get())
        .last()
        .unwrap()
        .1
}
fn previous(probe: &Probe, key: &str) -> Rect {
    serde_json::from_value(probe.scroll[key].clone()).unwrap()
}

impl Probe {
    pub(super) fn controls(&mut self, s: &mut State, tx: &mut Tx, ms: u128) -> bool {
        let d = s.conf.cwd.clone();
        let size = self.size.get();
        // A resize can interrupt a queued GPU capture. Request another
        // frame without repeating the input (or bypassing the watchdog).
        let pending = match self.stage {
            3 => Some("locked.png"),
            5 => Some("mode.png"),
            10 => Some("move.png"),
            14 => Some("before-input.png"),
            16 => Some("resized.png"),
            17 => Some("tab.png"),
            _ => None,
        };
        if let Some(file) = pending
            && !d.join(file).exists()
            && ms / 1500 > self.frame as u128
        {
            self.frame = (ms / 1500) as u64;
            s.active().unwrap().invalidate();
            capture(tx, file);
            return true;
        }
        match self.stage {
            0 if ms > 600 && s.active().unwrap().core.plain_text().contains("PS ") => {
                fs::write(
                    d.join("keys.lua"),
                    r#"
local keys = {}
for _, name in ipairs({'C-p','C-n','C-h','C-t','M-n','M-f'}) do
  vim.keymap.set('n','<'..name..'>',function()
    table.insert(keys, name)
    if #keys >= 6 then
      vim.fn.writefile(keys, 'received')
      vim.fn.writefile({'ok'},'complete')
    end
  end)
end
vim.fn.writefile({'ok'},'ready')
"#,
                )
                .unwrap();
                s.active()
                    .unwrap()
                    .send(b"nvim -u NONE -i NONE -n -c \"luafile keys.lua\"\r".to_vec());
            }
            1 if ms > 500 && d.join("ready").is_file() && s.active().unwrap().alt_screen() => {
                for ch in ['p', 'n', 'h'] {
                    ctrl(s, tx, ch);
                    assert_eq!(s.mode, Mode::Normal);
                }
                for (ch, mode) in [('p', Mode::Pane), ('h', Mode::Move), ('n', Mode::Resize)] {
                    hotkey(s, tx, Key::Command(ch), true, true, false);
                    assert_eq!(s.mode, mode);
                    esc(s, tx);
                }
                ctrl(s, tx, 'g');
                ctrl(s, tx, 't');
                alt(s, tx, "n");
                alt(s, tx, "f");
                assert_eq!(s.mode, Mode::Locked);
                assert_eq!(s.serial, 1);
            }
            2 if d.join("complete").is_file() => {
                let received = fs::read_to_string(d.join("received")).unwrap();
                let keys = received.lines().collect::<Vec<_>>();
                assert_eq!(keys, ["C-p", "C-n", "C-h", "C-t", "M-n", "M-f"]);
                self.scroll = json!({"keys":keys, "size":size});
                capture(tx, "locked.png");
            }
            3 if d.join("locked.png").exists() => {
                ctrl(s, tx, 'g');
                assert_eq!(s.mode, Mode::Normal);
                s.active().unwrap().send(b":qa!\r".to_vec());
            }
            4 if ms > 300 && !s.active().unwrap().alt_screen() => {
                ctrl(s, tx, 'p');
                assert_eq!(s.mode, Mode::Pane);
                capture(tx, "mode.png");
            }
            5 if d.join("mode.png").exists() => {
                key(s, tx, 'r');
                assert_eq!(s.mode, Mode::Normal);
                assert_eq!(s.id(), Some(2));
                chord(s, tx, 'p', 'd');
                assert_eq!(s.id(), Some(3));
            }
            6 if ms > 400 && s.active().unwrap().core.plain_text().contains("PS ") => {
                s.active()
                    .unwrap()
                    .send(b"Set-Content before.pid $PID\r".to_vec());
            }
            7 if d.join("before.pid").exists()
                && s.active()
                    .unwrap()
                    .core
                    .plain_text()
                    .trim_end()
                    .ends_with('>') =>
            {
                ctrl(s, tx, 'h');
                hotkey(s, tx, Key::Left, false, false, false);
                assert_eq!(s.tabs[0].ws.ids(), [3, 2, 1]);
                assert_eq!(s.id(), Some(3));
                hotkey(s, tx, Key::Tab, false, false, false);
                assert_eq!(s.tabs[0].ws.ids(), [2, 3, 1]);
                hotkey(s, tx, Key::Tab, false, true, false);
                assert_eq!(s.tabs[0].ws.ids(), [3, 2, 1]);
                enter(s, tx);
                chord(s, tx, 'n', 'l');
                assert_eq!(s.mode, Mode::Resize);
                esc(s, tx);
                assert!(
                    matches!(s.tabs[0].ws.tree,Some(lumen_core::layout::Tree::Split{ratio,..}) if ratio>0.54)
                );
                chord(s, tx, 'p', 'f');
                assert!(s.tabs[0].zoom);
                chord(s, tx, 'p', 'e');
                assert!(s.tabs[0].ws.focused_float());
                assert_eq!(s.id(), Some(3));
                assert!(!s.tabs[0].zoom);
                self.scroll["before"] = json!(front(s));
            }
            8 if ms > 320 => {
                let r = front(s);
                let point = (r.x + 112., ui::BAR + r.y + 16.);
                interactions::drag(size, point, (point.0 - 36., point.1 + 24.));
            }
            9 if ms > 300 => {
                let old = previous(self, "before");
                let r = front(s);
                assert!(
                    (r.x - old.x + 36.).abs() < 2. && (r.y - old.y - 24.).abs() < 2.,
                    "title {old:?} -> {r:?}"
                );
                assert_eq!((old.w, old.h), (r.w, r.h));
                self.scroll["moved"] = json!(r);
                capture(tx, "move.png");
            }
            10 if d.join("move.png").exists() => {
                let r = front(s);
                let pt = (r.x + r.w - 3., ui::BAR + r.y + r.h - 3.);
                interactions::drag(size, pt, (pt.0 - 98., pt.1 - 56.));
            }
            11 if ms > 300 => {
                let old = previous(self, "moved");
                let r = front(s);
                assert!(
                    (old.w - r.w - 98.).abs() < 2. && (old.h - r.h - 56.).abs() < 2.,
                    "corner {old:?} -> {r:?}"
                );
                assert_eq!((old.x, old.y), (r.x, r.y));
                self.scroll["corner"] = json!(r);
                let pt = (r.x + 2., ui::BAR + r.y + 80.);
                interactions::drag(size, pt, (pt.0 + 36., pt.1));
            }
            12 if ms > 300 => {
                let r = front(s);
                let old = previous(self, "corner");
                assert!(
                    (r.x - old.x - 36.).abs() < 2. && (r.x + r.w - old.x - old.w).abs() < 2.,
                    "edge {old:?} -> {r:?}"
                );
                assert_eq!((r.y, r.h), (old.y, old.h));
                chord(s, tx, 'h', 'l');
                key(s, tx, 'k');
                assert_eq!(
                    front(s),
                    Rect {
                        x: r.x + 24.,
                        y: r.y - 24.,
                        ..r
                    }
                );
                ctrl(s, tx, 'n');
                key(s, tx, 'h');
                key(s, tx, 'k');
                enter(s, tx);
                assert_eq!(
                    front(s),
                    Rect {
                        x: r.x + 24.,
                        y: r.y - 24.,
                        w: r.w - 24.,
                        h: r.h - 24.
                    }
                );
                self.scroll["manual"] = json!(front(s));
                chord(s, tx, 'p', 'n');
                assert!(s.tabs[0].ws.focused_float());
                assert_eq!(s.id(), Some(4));
                let other = front(s);
                ctrl(s, tx, 'h');
                hotkey(s, tx, Key::Tab, false, false, false);
                assert_eq!(s.id(), Some(4));
                assert_eq!(front(s), previous(self, "manual"));
                hotkey(s, tx, Key::Tab, false, true, false);
                assert_eq!(front(s), other);
                self.scroll["floatSwap"] = json!(true);
                esc(s, tx);
                alt(s, tx, "h");
                assert_eq!(s.id(), Some(3));
                chord(s, tx, 'p', 'w');
                alt(s, tx, "f");
                assert_eq!(front(s), previous(self, "manual"));
                hotkey(s, tx, Key::Command('s'), true, true, false);
                assert!(s.prefs.root.join("layout.json").exists());
            }
            13 if ms > 350 => {
                capture(tx, "before-input.png");
            }
            14 if d.join("before-input.png").exists() => {
                s.active()
                    .unwrap()
                    .send(b"Set-Content after.pid $PID\r".to_vec());
            }
            15 if ms > 400
                && d.join("after.pid").is_file()
                && s.active()
                    .unwrap()
                    .core
                    .plain_text()
                    .trim_end()
                    .ends_with('>') =>
            {
                let before = fs::read(d.join("before.pid")).unwrap();
                assert!(!before.is_empty());
                assert_eq!(before, fs::read(d.join("after.pid")).unwrap());
                let screen = s.active().unwrap().core.plain_text();
                fs::write(d.join("reflow.txt"), &screen).unwrap();
                // Soft wraps can split the command on a small screen.
                let joined = screen.lines().collect::<String>();
                assert!(joined.contains("> Set-Content after.pid $PID"), "{screen}");
                self.scroll["promptIntact"] = json!(true);
                self.scroll["stablePid"] = json!(true);
                capture(tx, "resized.png");
            }
            16 if d.join("resized.png").exists() => {
                chord(s, tx, 'h', '0');
                esc(s, tx);
                assert!(!s.tabs[0].ws.floats.iter().any(|f| f.positioned));
                s.load_layout();
                assert_eq!(s.tabs.len(), 2);
                assert_eq!(front(s), previous(self, "manual"));
                self.scroll["restored"] = json!(true);
                chord(s, tx, 't', 'h');
                assert_eq!(s.id(), Some(3));
                chord(s, tx, 't', 'l');
                chord(s, tx, 't', 'x');
                assert!(matches!(s.panel, Panel::CloseTab(_)));
                assert!(s.panel.confirmation());
                alt(s, tx, "n");
                assert_eq!(s.panes.borrow().len(), 8);
                capture(tx, "tab.png");
            }
            17 if d.join("tab.png").exists() => {
                esc(s, tx);
                assert_eq!(s.tabs.len(), 2);
                chord(s, tx, 't', 'x');
                enter(s, tx);
                assert_eq!(s.tabs.len(), 1);
                assert_eq!(s.id(), Some(3));
                assert_eq!(s.panes.borrow().len(), 4);
                chord(s, tx, 'p', 'x');
                esc(s, tx);
                assert_eq!(s.id(), Some(3));
                chord(s, tx, 'p', 'e');
                assert!(!s.tabs[0].ws.focused_float());
                assert_eq!(s.id(), Some(3));
                chord(s, tx, 'p', 'x');
                enter(s, tx);
                assert_eq!(s.panes.borrow().len(), 3);
                chord(s, tx, 't', 'n');
                chord(s, tx, 't', '1');
                assert_eq!(s.current, 0);
                self.scroll["tabAndPaneClose"] = json!(true);
                // Background exit cannot cancel passthrough. A stale dialog
                // can never address a new tab occupying the original index.
                let background = s.tabs[1].ws.focus.unwrap();
                ctrl(s, tx, 'g');
                s.close(background);
                assert_eq!(s.mode, Mode::Locked);
                ctrl(s, tx, 'g');
                chord(s, tx, 't', 'n');
                chord(s, tx, 't', 'x');
                let id = s.id().unwrap();
                s.close(id);
                assert!(s.panel == Panel::Closed);
                assert_eq!(s.panes.borrow().len(), 3);
                fs::write(d.join("controlled.json"), self.scroll.to_string()).unwrap();
                tx.quit();
                return false;
            }
            _ => return false,
        }
        fs::write(d.join("controls-stage.txt"), self.stage.to_string()).unwrap();
        self.frame = 0;
        self.next();
        true
    }
}

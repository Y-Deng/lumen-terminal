//! Window-local acceptance cases. The harness sends WM_CLOSE only to its own
//! test process. No system clipboard, user configuration, or global input.
use super::*;

impl Probe {
    pub(super) fn guards(&mut self, s: &mut State, tx: &mut Tx, ms: u128, scenario: &str) -> bool {
        let d = s.conf.cwd.clone();
        tx.wake_after(Duration::from_millis(50));
        if scenario == "controls" {
            return self.controls(s, tx, ms);
        }
        if scenario == "startup" || scenario == "manual" {
            if self.stage == 0 {
                if scenario == "manual" {
                    assert_eq!(s.serial, 1);
                    s.load_layout();
                }
                assert_eq!(s.tabs.len(), MAX_PANES);
                assert_eq!(s.serial, MAX_PANES as Id);
                assert_eq!(s.panes.borrow().len(), MAX_PANES);
                assert_eq!(s.current, 19);
                s.save_layout();
                let before = s.id();
                s.load_layout();
                assert_eq!(s.id(), before);
                assert_eq!(s.serial, MAX_PANES as Id);
                assert!(s.note.as_deref().unwrap().contains("32"));
                self.next();
                return true;
            }
            if s.panes
                .borrow()
                .values()
                .all(|p| !p.starting() && p.core.plain_text().contains("PS "))
            {
                fs::write(
                    d.join("restored.txt"),
                    format!("{} {}", s.tabs.len(), s.current),
                )
                .unwrap();
                tx.quit();
            }
            return false;
        }
        if scenario == "exit" {
            if self.stage == 0 && s.active().unwrap().core.plain_text().contains("PS ") {
                s.active()
                    .unwrap()
                    .send(b"Set-Content -LiteralPath last.txt -Value LAST; exit\r".to_vec());
                self.next();
            }
            return false;
        }
        assert_eq!(scenario, "window");
        match self.stage {
            0 if ms > 800 && s.active().unwrap().core.plain_text().contains("PS ") => {
                let t = s.active().unwrap();
                t.core.feed(b"\x1b[?1049h\x1b[?25l\x1b[2J");
                // All four pictures are red; the blue cell fill must hide
                // just the deep one. White text covers both middle ones.
                for (i, z) in [-1073741825, -1073741824, -1, 0].into_iter().enumerate() {
                    let col = 3 + i * 7;
                    t.core.feed(format!("\x1b[3;{col}H\x1b[48;2;0;0;255;38;2;255;255;255m WW \x1b[0m\x1b[3;{col}H\x1b_Ga=T,f=24,i={},s=1,v=1,c=4,r=2,z={z};/wAA\x1b\\",i+1).as_bytes());
                }
                assert_eq!(t.core.graphics.pictures.len(), 4);
                t.invalidate();
            }
            1 if ms > 200 => {
                fs::write(d.join("width.txt"), self.size.get().0.to_string()).unwrap();
                capture(tx, "layers.png");
            }
            2 if d.join("layers.png").exists() => {
                let t = s.active().unwrap();
                t.core.feed("\x1b[?1049l\x1b[?1049h\x1b[2J\x1b[Hleft\x1b[38;2;18;52;86m\u{100000}\x1b[0mright".as_bytes());
                assert!(t.core.graphics.pictures.is_empty());
                t.core.presentation.capture_keys = true;
                t.invalidate();
                let mut fake = Tx::default();
                hotkey(s, &mut fake, Key::Command('c'), true, true, false);
                assert!(fake.take_cold(|c| &mut c.copy).is_none());
                assert!(s.panel == Panel::CopyFailed);
            }
            3 if ms > 200 => {
                capture(tx, "copy.png");
            }
            4 if d.join("copy.png").exists() => {
                hotkey(s, tx, Key::Escape, false, false, false);
                let t = s.active().unwrap();
                t.core.presentation.capture_keys = false;
                t.core.feed(b"\x1b[?1049l\x1b[?25h");
                t.invalidate();
                alt(s, tx, "n");
            }
            5 if s.active().unwrap().core.plain_text().contains("PS ") => {
                fs::write(d.join("request1"), "").unwrap();
            }
            6 if s.panel == Panel::Quit && ms > 250 => {
                capture(tx, "quit.png");
            }
            7 if d.join("quit.png").exists() => {
                alt(s, tx, "n");
                assert_eq!(s.serial, 2);
                hotkey(s, tx, Key::Escape, false, false, false);
                assert!(s.panel == Panel::Closed);
                assert_eq!(s.id(), Some(2));
                s.active().unwrap().send(b"exit\r".to_vec());
            }
            8 if s.id() == Some(1) => {
                assert!(s.panel == Panel::Closed);
                assert_eq!(s.panes.borrow().len(), 1);
                fs::write(d.join("request2"), "").unwrap();
            }
            9 if s.panel == Panel::Quit => {
                fs::write(d.join("protected.txt"), "cancel, shell exit, confirm").unwrap();
                hotkey(s, tx, Key::Enter, false, false, false);
            }
            _ => return false,
        }
        self.next();
        true
    }
}

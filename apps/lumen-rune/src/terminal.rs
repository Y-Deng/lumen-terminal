use crate::surface::{CH, CW, Surface};
use alacritty_terminal::{grid::Scroll, term::TermMode};
use lumen_core::{
    core::Core,
    graphics::{Batch, Decoder},
};
use lumen_platform::session::{Output, Session};
use rune::{El, Key, KeyEvent, Tx, Waker, WheelEvent};
use std::{
    path::Path,
    time::{Duration, Instant},
};

pub struct Terminal {
    pub id: u64,
    session: Option<Session<Batch>>,
    pub core: Core,
    surface: Surface,
    wheel: f32,
    closed: bool,
}

impl Terminal {
    pub fn new(id: u64, root: &Path, cwd: &Path, wake: Waker, testing: bool) -> Self {
        let mut decoder = Decoder::default();
        let mut core = Core::new(120, 35);
        let session = match Session::spawn_mapped(
            root,
            lumen_platform::DEFAULT_SHELL,
            cwd,
            (core.cols, core.rows),
            testing,
            wake.clone(),
            move |data| decoder.prepare(data),
        ) {
            Ok(s) => {
                core.formulas.media_dir = Some(s.media_dir.clone());
                core.formulas.on_ready = Some(wake);
                Some(s)
            }
            Err(e) => {
                core.feed(format!("\x1b[31mPowerShell failed: {e}\x1b[0m\r\n").as_bytes());
                None
            }
        };
        Self {
            id,
            core,
            session,
            surface: Surface::default(),
            wheel: 0.,
            closed: false,
        }
    }
    pub fn send(&mut self, data: Vec<u8>) {
        if data.is_empty() {
            return;
        }
        self.core.term.scroll_display(Scroll::Bottom);
        if let Some(s) = &self.session {
            let _ = s.write(data);
        }
    }
    pub fn paste(&mut self, text: &str) {
        let clean = text.replace('\x1b', "").replace("\r\n", "\n");
        let message = if self.core.term.mode().contains(TermMode::BRACKETED_PASTE) {
            format!("\x1b[200~{clean}\x1b[201~")
        } else {
            clean.replace('\n', "\r")
        };
        self.send(message.into_bytes());
    }
    pub fn alive(&self) -> bool {
        !self.closed
    }
    pub fn alt_screen(&self) -> bool {
        self.core.term.mode().contains(TermMode::ALT_SCREEN)
    }
    pub fn poll(&mut self, tx: &mut Tx) -> bool {
        let Some(s) = &self.session else {
            return false;
        };
        if s.closed.try_recv().is_ok() {
            self.closed = true;
            return true;
        }
        let start = Instant::now();
        let mut dirty = false;
        while let Ok(event) = s.output.try_recv() {
            dirty = true;
            match event {
                Output::Bytes(bytes) => {
                    for reply in self.core.apply_batch(bytes) {
                        let _ = s.write(reply);
                    }
                }
                Output::Exit(_) => {
                    self.closed = true;
                    break;
                }
                Output::Error(message) => {
                    self.core.feed(message.as_bytes());
                }
            }
            if start.elapsed() >= Duration::from_millis(5) {
                tx.wake_after(Duration::from_millis(1));
                break;
            }
        }
        if self.core.has_pending_frame() {
            for reply in self.core.feed(&[]) {
                let _ = s.write(reply);
            }
            tx.wake_after(Duration::from_millis(16));
            dirty = true;
        }
        let before: Vec<_> = self
            .core
            .formulas
            .overlays
            .iter()
            .map(|o| o.raster.handle.id())
            .collect();
        self.core.formulas.poll();
        dirty |= self
            .core
            .formulas
            .overlays
            .iter()
            .map(|o| o.raster.handle.id())
            .ne(before);
        if self.core.is_animating() {
            self.core.graphics.tick(Instant::now());
            tx.wake_after(Duration::from_millis(16));
            dirty = true;
        }
        dirty
    }
    pub fn render(&mut self, w: f32, h: f32, scale: f32, focused: bool) -> El {
        let cols = (w / (scale * CW)).floor().clamp(4., 512.) as u16;
        let rows = (h / (scale * CH)).floor().clamp(2., 240.) as u16;
        if (cols, rows) != (self.core.cols, self.core.rows) {
            self.core.resize(cols, rows);
            if let Some(s) = &self.session {
                let _ = s.resize(cols, rows);
            }
        }
        self.surface.paint(&self.core, scale, focused)
    }
    pub fn scroll(&mut self, e: WheelEvent, zoom: f32) {
        self.wheel += if e.notch {
            3. * e.dy.signum()
        } else {
            e.dy / (zoom * CH)
        };
        let n = self.wheel.trunc().clamp(-20., 20.) as i32;
        self.wheel -= n as f32;
        if n == 0 {
            return;
        }
        let m = *self.core.term.mode();
        if !e.mods.shift && m.intersects(TermMode::MOUSE_MODE) {
            let x = ((e.x - 6.) / (zoom * CW)).floor().max(0.) as u16 + 1;
            let y = ((e.y - 6.) / (zoom * CH)).floor().max(0.) as u16 + 1;
            let code = if n > 0 { 64 } else { 65 };
            let bytes = if m.contains(TermMode::SGR_MOUSE) {
                format!("\x1b[<{code};{x};{y}M").into_bytes()
            } else {
                vec![
                    27,
                    91,
                    77,
                    code + 32,
                    x.min(223) as u8 + 32,
                    y.min(223) as u8 + 32,
                ]
            };
            self.send(bytes.repeat(n.unsigned_abs() as usize));
        } else if m.contains(TermMode::ALT_SCREEN) {
            self.send(if n > 0 { b"\x1b[A" } else { b"\x1b[B" }.repeat(n.unsigned_abs() as usize));
        } else {
            self.core.term.scroll_display(Scroll::Delta(n));
        }
    }
    pub fn key(&mut self, e: &KeyEvent) -> bool {
        if e.mods.shift && matches!(e.key, Key::PageUp | Key::PageDown) {
            self.core.term.scroll_display(if e.key == Key::PageUp {
                Scroll::PageUp
            } else {
                Scroll::PageDown
            });
            return true;
        }
        let m = *self.core.term.mode();
        if let Some(bytes) = encode(e, m) {
            self.send(bytes);
            true
        } else {
            false
        }
    }
}
fn encode(e: &KeyEvent, mode: TermMode) -> Option<Vec<u8>> {
    use Key::*;
    let mods = e.mods;
    let modifier = 1 + u8::from(mods.shift) + 2 * u8::from(mods.alt) + 4 * u8::from(mods.ctrl);
    let letter = |c: char| {
        if modifier != 1 {
            format!("\x1b[1;{modifier}{c}")
        } else if mode.contains(TermMode::APP_CURSOR) {
            format!("\x1bO{c}")
        } else {
            format!("\x1b[{c}")
        }
    };
    let tilde = |n: u8| {
        if modifier == 1 {
            format!("\x1b[{n}~")
        } else {
            format!("\x1b[{n};{modifier}~")
        }
    };
    let mut raw = match &e.key {
        Enter => {
            if mods.shift && mode.contains(TermMode::ALT_SCREEN) {
                "\x1b[13;2u".into()
            } else {
                "\r".into()
            }
        }
        Tab => {
            if mods.shift {
                "\x1b[Z".into()
            } else {
                "\t".into()
            }
        }
        Escape => "\x1b".into(),
        Backspace => "\x7f".into(),
        Up => letter('A'),
        Down => letter('B'),
        Right => letter('C'),
        Left => letter('D'),
        Home => letter('H'),
        End => letter('F'),
        Insert => tilde(2),
        Delete => tilde(3),
        PageUp => tilde(5),
        PageDown => tilde(6),
        Function(n @ 1..=4) => format!("\x1bO{}", (b'P' + n - 1) as char),
        Function(n @ 5..=12) => tilde([15, 17, 18, 19, 20, 21, 23, 24][(*n - 5) as usize]),
        Text(t) => t.clone(),
        Command(c) => c.to_string(),
        _ => return None,
    };
    if matches!(e.key, Text(_) | Command(_)) {
        if mods.ctrl && raw.len() == 1 && !mods.alt {
            let c = raw.as_bytes()[0].to_ascii_uppercase();
            if c == b' ' || (b'@'..=b'_').contains(&c) {
                return Some(vec![c & 31]);
            }
        }
        if mods.alt && !mods.ctrl {
            raw.insert(0, '\x1b');
        }
    }
    Some(raw.into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_editor_keys() {
        for (key, ctrl, expected) in [
            (Key::Text("中文".into()), false, "中文"),
            (Key::Command('c'), true, "\x03"),
            (Key::Left, false, "\x1b[D"),
            (Key::Tab, false, "\t"),
            (Key::Escape, false, "\x1b"),
        ] {
            let mut mods = rune::Mods::NONE;
            mods.ctrl = ctrl;
            let ev = KeyEvent { key, mods };
            assert_eq!(encode(&ev, TermMode::empty()).unwrap(), expected.as_bytes());
        }
    }
}

use crate::graphics::{Graphics, Stream, Token};
use alacritty_terminal::{
    event::{Event, EventListener, WindowSize},
    term::{test::TermSize, Config, Term, TermMode},
    vte::ansi::{self, Color, Rgb},
};
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
pub struct Events(Arc<Mutex<Vec<Event>>>);
impl EventListener for Events {
    fn send_event(&self, e: Event) {
        if let Ok(mut q) = self.0.lock() {
            if q.len() < 256 {
                q.push(e);
            }
        }
    }
}
pub struct Core {
    pub term: Term<Events>,
    parser: ansi::Processor,
    stream: Stream,
    events: Events,
    pub graphics: Graphics,
    pub cols: u16,
    pub rows: u16,
    pub title: String,
}
impl Core {
    pub fn new(cols: u16, rows: u16) -> Self {
        let events = Events::default();
        let config = Config {
            scrolling_history: 5000,
            ..Config::default()
        };
        Self {
            term: Term::new(
                config,
                &TermSize::new(cols as usize, rows as usize),
                events.clone(),
            ),
            parser: ansi::Processor::new(),
            stream: Stream::default(),
            events,
            graphics: Graphics::default(),
            cols,
            rows,
            title: String::new(),
        }
    }
    pub fn feed(&mut self, data: &[u8]) -> Vec<Vec<u8>> {
        let mut responses = Vec::new();
        for token in self.stream.feed(data) {
            let point = self.term.grid().cursor.point;
            match token {
                Token::Kitty(v) => {
                    if let Some(r) = self.graphics.kitty(&v, point.column.0, point.line.0) {
                        responses.push(r);
                    }
                }
                Token::Sixel(v) => self.graphics.sixel(&v, point.column.0, point.line.0),
                Token::Ansi(v) => {
                    if matches!(v.as_slice(), b"\x1b[c" | b"\x1b[0c") {
                        // Only advertise SIXEL that is actually implemented; never Kitty identity.
                        responses.push(b"\x1b[?62;4;22c".to_vec());
                        continue;
                    }
                    if v.starts_with(b"\x1b[") && v.last() == Some(&b'J') {
                        self.graphics.erase_display();
                    }
                    if v.starts_with(b"\x1b[") && v.last() == Some(&b'K') {
                        let mode = v.get(2).copied().unwrap_or(b'0');
                        let (start, end) = match mode {
                            b'1' => (0, point.column.0),
                            b'2' => (0, self.cols as usize),
                            _ => (point.column.0, self.cols as usize),
                        };
                        self.graphics.erase_line(point.line.0, start, end);
                    }
                    let alt = self.term.mode().contains(TermMode::ALT_SCREEN);
                    self.parser.advance(&mut self.term, &v);
                    if v == b"\x1bc" || alt != self.term.mode().contains(TermMode::ALT_SCREEN) {
                        self.graphics.clear();
                    }
                }
            }
        }
        let events = std::mem::take(&mut *self.events.0.lock().unwrap());
        for e in events {
            match e {
                Event::PtyWrite(text) => responses.push(text.into_bytes()),
                Event::Title(title) => self.title = title,
                Event::TextAreaSizeRequest(f) => responses.push(
                    f(WindowSize {
                        num_lines: self.rows,
                        num_cols: self.cols,
                        cell_width: 9,
                        cell_height: 20,
                    })
                    .into_bytes(),
                ),
                Event::ColorRequest(i, f) => {
                    let rgb = palette(i);
                    responses.push(f(rgb).into_bytes());
                }
                // OSC52 does not read or overwrite the clipboard without user interaction.
                _ => {}
            }
        }
        responses
    }
    pub fn resize(&mut self, cols: u16, rows: u16) {
        self.cols = cols.clamp(2, 500);
        self.rows = rows.clamp(2, 300);
        self.term
            .resize(TermSize::new(self.cols as usize, self.rows as usize));
    }
    pub fn color(&self, c: Color) -> iced::Color {
        let rgb = match c {
            Color::Spec(rgb) => rgb,
            Color::Named(n) => self.term.colors()[n].unwrap_or_else(|| palette(n as usize)),
            Color::Indexed(i) => {
                self.term.colors()[i as usize].unwrap_or_else(|| palette(i as usize))
            }
        };
        iced::Color::from_rgb8(rgb.r, rgb.g, rgb.b)
    }
    pub fn plain_text(&self) -> String {
        let mut text = String::new();
        let mut previous = None;
        for c in self.term.grid().display_iter() {
            if previous != Some(c.point.line) {
                if previous.is_some() {
                    text.push('\n');
                }
                previous = Some(c.point.line);
            }
            text.push(c.c);
        }
        text
    }
}
pub fn palette(i: usize) -> Rgb {
    const BASIC: [[u8; 3]; 16] = [
        [35, 44, 46],
        [233, 149, 140],
        [168, 215, 181],
        [222, 194, 148],
        [140, 174, 207],
        [196, 160, 205],
        [143, 202, 196],
        [214, 222, 220],
        [115, 132, 129],
        [255, 155, 145],
        [180, 235, 190],
        [240, 210, 150],
        [160, 190, 235],
        [220, 175, 230],
        [155, 220, 215],
        [255, 255, 255],
    ];
    let [r, g, b] = match i {
        0..=15 => BASIC[i],
        16..=231 => {
            let n = i - 16;
            let f = |v| if v == 0 { 0 } else { 55 + v * 40 };
            [f(n / 36) as u8, f(n / 6 % 6) as u8, f(n % 6) as u8]
        }
        232..=255 => [(8 + (i - 232) * 10) as u8; 3],
        257 | 268 => [20, 24, 27],
        258 => [168, 215, 181],
        _ => [214, 222, 220],
    };
    Rgb { r, g, b }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unicode_chunking_and_alternate_screen() {
        let mut c = Core::new(80, 24);
        for b in "中abc".as_bytes() {
            c.feed(&[*b]);
        }
        assert!(c.plain_text().contains('中'));
        c.feed(b"\x1b[?1049hALT");
        assert!(c.plain_text().contains("ALT"));
        c.feed(b"\x1b[?1049l");
        assert!(c.plain_text().contains("abc"));
    }
    #[test]
    fn cursor_report_and_resize() {
        let mut c = Core::new(80, 24);
        c.feed(b"\x1b[5;10H");
        let r = c.feed(b"\x1b[6n");
        assert!(r.iter().any(|r| r == b"\x1b[5;10R"));
        c.resize(100, 30);
        assert_eq!((c.cols, c.rows), (100, 30));
    }
    #[test]
    fn graphics_and_exit_cleanup() {
        let mut c = Core::new(80, 24);
        c.feed(b"\x1bPq#1;2;100;0;0!3~\x1b\\");
        assert_eq!(c.graphics.pictures.len(), 1);
        c.feed(b"\x1b[?1049h");
        assert!(c.graphics.pictures.is_empty());
    }
    #[test]
    fn advertise_sixel_without_claiming_kitty_identity() {
        let mut c = Core::new(80, 24);
        assert_eq!(c.feed(b"\x1b[c"), vec![b"\x1b[?62;4;22c".to_vec()]);
    }
    #[test]
    fn fragmented_sixel_and_local_erase() {
        let mut c = Core::new(80, 24);
        for b in b"\x1b[3;10H\x1bPq#1;2;100;0;0!30~\x1b\\" {
            c.feed(&[*b]);
        }
        assert_eq!(c.graphics.pictures.len(), 1);
        c.feed(b"\x1b[1;1H\x1b[2K");
        assert_eq!(c.graphics.pictures.len(), 1);
        c.feed(b"\x1b[3;1H\x1b[2K");
        assert!(c.graphics.pictures.is_empty());
    }
}

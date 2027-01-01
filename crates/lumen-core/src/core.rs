use crate::graphics::{Graphics, Stream, Token};
use alacritty_terminal::{
    event::{Event, EventListener, WindowSize},
    grid::{Dimensions, Scroll},
    term::{test::TermSize, Config, Term, TermMode},
    vte::ansi::{self, Color, Rgb},
};
pub use lumen_protocol::EditorNavigation;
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
    inactive_graphics: Graphics,
    saved_primary: Option<alacritty_terminal::grid::Grid<alacritty_terminal::term::cell::Cell>>,
    region: std::ops::Range<i32>,
    pub formulas: crate::formula::Formulas,
    pub cols: u16,
    pub rows: u16,
    pub title: String,
    pub presentation: crate::presentation::Presentation,
    pub navigation_token: Option<String>,
    pub pending_view: Option<String>,
    editor_navigation: Option<EditorNavigation>,
    synchronized: Vec<Token>,
    synchronized_bytes: usize,
    synchronized_since: Option<std::time::Instant>,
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
            inactive_graphics: Graphics::default(),
            saved_primary: None,
            region: 0..rows as i32,
            formulas: crate::formula::Formulas::default(),
            cols,
            rows,
            title: String::new(),
            presentation: crate::presentation::Presentation::default(),
            navigation_token: None,
            pending_view: None,
            editor_navigation: None,
            synchronized: vec![],
            synchronized_bytes: 0,
            synchronized_since: None,
        }
    }
    pub fn take_editor_navigation(&mut self) -> Option<EditorNavigation> {
        self.editor_navigation.take()
    }
    pub fn has_pending_frame(&self) -> bool {
        self.synchronized_since.is_some()
    }
    pub fn is_animating(&self) -> bool {
        self.graphics.is_animating() || self.formulas.is_animating()
    }
    fn advance(&mut self, data: &[u8]) {
        self.parser.advance(
            &mut crate::tracking::Tracking {
                term: &mut self.term,
                graphics: &mut self.graphics,
                saved_primary: &mut self.saved_primary,
                region: &mut self.region,
                cols: self.cols,
                rows: self.rows,
            },
            data,
        );
        // Alacritty 0.25 can advance an already scrolled viewport when CSI M
        // moves only part of the screen, without adding any history rows.
        let grid = self.term.grid();
        if grid.display_offset() > grid.history_size() {
            self.term.scroll_display(Scroll::Top);
        }
    }

    pub fn feed(&mut self, data: &[u8]) -> Vec<Vec<u8>> {
        if data.is_empty() && self.synchronized_since.is_none() {
            return Vec::new();
        }
        let mut responses = Vec::new();
        // Stream only intercepts ESC sequences. A plain chunk can go straight
        // to the same stateful VT parser, including partial UTF-8 codepoints.
        if self.stream.is_idle() && self.synchronized_since.is_none() && !data.contains(&27) {
            self.advance(data);
            self.drain_events(&mut responses);
            return responses;
        }
        let tokens = self.stream.feed(data);
        self.apply_tokens(tokens)
    }
    pub fn apply_batch(&mut self, batch: crate::graphics::Batch) -> Vec<Vec<u8>> {
        match batch {
            crate::graphics::Batch::Plain(data) => self.feed(&data),
            crate::graphics::Batch::Tokens(tokens) => self.apply_tokens(tokens),
        }
    }
    fn apply_tokens(&mut self, tokens: Vec<Token>) -> Vec<Vec<u8>> {
        let mut responses = Vec::new();
        // The vte Processor buffers ANSI during mode 2026. Graphics are intercepted
        // outside that processor, so passing its markers through would place every
        // image at the previous frame's cursor. Stage the entire mixed frame here.
        let mut ready = vec![];
        if self
            .synchronized_since
            .is_some_and(|since| since.elapsed() > std::time::Duration::from_millis(150))
        {
            ready.append(&mut self.synchronized);
            self.synchronized_since = None;
            self.synchronized_bytes = 0;
        }
        for token in tokens {
            if matches!(&token,Token::Ansi(v) if v == b"\x1b[?2026h") {
                self.synchronized_since = Some(std::time::Instant::now());
                continue;
            }
            if matches!(&token,Token::Ansi(v) if v == b"\x1b[?2026l") {
                ready.append(&mut self.synchronized);
                self.synchronized_since = None;
                self.synchronized_bytes = 0;
                continue;
            }
            if self.synchronized_since.is_some() {
                self.synchronized_bytes += match &token {
                    Token::Ansi(v) | Token::Kitty(v) | Token::Sixel(v) | Token::Rich(v) => v.len(),
                    Token::Prepared(p) => p.size,
                };
                self.synchronized.push(token);
                if self.synchronized_bytes > 16 * 1024 * 1024 {
                    ready.append(&mut self.synchronized);
                    self.synchronized_since = None;
                    self.synchronized_bytes = 0;
                }
            } else {
                ready.push(token);
            }
        }
        for token in ready {
            // Keep parser-generated DSR replies ahead of later intercepted DA/Kitty
            // replies, even when ConPTY batches several queries in one read.
            self.drain_events(&mut responses);
            let point = self.term.grid().cursor.point;
            match token {
                Token::Rich(v) => {
                    if let Some(packet) = v.strip_prefix(lumen_protocol::SHOW_PREFIX) {
                        if let Some(dir) = &self.formulas.media_dir {
                            if self
                                .graphics
                                .show(packet, dir.path(), point.line.0)
                                .is_err()
                            {
                                self.graphics.errors += 1;
                            }
                        }
                        continue;
                    }
                    if self.presentation.receive(&v) {
                        continue;
                    }
                    if self.term.mode().contains(TermMode::ALT_SCREEN) {
                        if let Some(id) = self
                            .navigation_token
                            .as_deref()
                            .and_then(|t| lumen_protocol::view_session(&v, t))
                        {
                            self.pending_view = Some(id);
                        } else if let Some(event) = self
                            .navigation_token
                            .as_deref()
                            .and_then(|t| EditorNavigation::authorized(&v, t))
                        {
                            self.editor_navigation = Some(event);
                        } else {
                            self.formulas.receive(&v, self.cols, self.rows);
                        }
                    }
                }
                Token::Prepared(p) => {
                    if let Some(bytes) = p.kitty {
                        if let Some(r) = self.graphics.kitty_ready(
                            &bytes,
                            point.column.0,
                            point.line.0,
                            Some(p.pixels),
                        ) {
                            responses.push(r);
                        }
                    } else {
                        self.graphics
                            .sixel_ready(p.pixels, point.column.0, point.line.0);
                    }
                }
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
                    let alt = self.term.mode().contains(TermMode::ALT_SCREEN);
                    self.advance(&v);
                    if v == b"\x1bc" || alt != self.term.mode().contains(TermMode::ALT_SCREEN) {
                        if v == b"\x1bc" {
                            self.presentation = Default::default();
                            self.graphics.clear();
                            self.inactive_graphics.clear();
                            self.saved_primary = None;
                        } else {
                            std::mem::swap(&mut self.graphics, &mut self.inactive_graphics);
                            if self.term.mode().contains(TermMode::ALT_SCREEN) {
                                self.graphics.clear();
                            } else {
                                self.presentation = Default::default();
                                self.saved_primary = None;
                                self.inactive_graphics.clear();
                            }
                        }
                        self.editor_navigation = None;
                        self.pending_view = None;
                        self.formulas.close_session();
                    }
                }
            }
        }
        self.drain_events(&mut responses);
        responses
    }
    fn drain_events(&mut self, responses: &mut Vec<Vec<u8>>) {
        let events = std::mem::take(&mut *self.events.0.lock().unwrap());
        for e in events {
            match e {
                Event::PtyWrite(text) => responses.push(text.into_bytes()),
                Event::Title(title) => self.title = title,
                Event::TextAreaSizeRequest(f) => responses.push(
                    f(WindowSize {
                        num_lines: self.rows,
                        num_cols: self.cols,
                        cell_width: self.presentation.cell_pixels().0,
                        cell_height: self.presentation.cell_pixels().1,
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
    }
    pub fn resize(&mut self, cols: u16, rows: u16) {
        self.formulas.resize();
        self.cols = cols.clamp(2, 500);
        self.rows = rows.clamp(2, 300);
        let alt = self.term.mode().contains(TermMode::ALT_SCREEN);
        crate::anchors::resize(
            self.term.grid(),
            &mut self.graphics,
            !alt,
            self.cols,
            self.rows,
        );
        if let Some(primary) = &mut self.saved_primary {
            crate::anchors::resize(
                primary,
                &mut self.inactive_graphics,
                true,
                self.cols,
                self.rows,
            );
            primary.resize(true, self.rows as usize, self.cols as usize);
        }
        self.term
            .resize(TermSize::new(self.cols as usize, self.rows as usize));
        self.region = 0..self.rows as i32;
    }
    pub fn clear_media(&mut self) {
        self.graphics.clear();
        self.inactive_graphics.clear();
        self.formulas.close_session();
        self.saved_primary = None;
    }
    pub fn color(&self, c: Color) -> crate::raster::Color {
        let rgb = match c {
            Color::Spec(rgb) => rgb,
            Color::Named(n) => self.term.colors()[n].unwrap_or_else(|| palette(n as usize)),
            Color::Indexed(i) => {
                self.term.colors()[i as usize].unwrap_or_else(|| palette(i as usize))
            }
        };
        crate::raster::Color::from_rgb8(rgb.r, rgb.g, rgb.b)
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
    #[test]
    fn navigation_requires_pane_credential_even_when_fragmented() {
        let mut core = super::Core::new(80, 24);
        core.feed(b"\x1b[?1049h");
        core.feed(b"\x1b]777;lumen;{\"control\":\"editor-navigation\",\"event\":\"return\"}\x07");
        assert!(core.take_editor_navigation().is_none());
        core.navigation_token = Some("local-secret".into());
        for token in ["", "remote", "local-secret"] {
            let packet=format!("\x1b]777;lumen;{{\"control\":\"editor-navigation\",\"event\":\"return\",\"navToken\":\"{token}\"}}\x07");
            for n in 1..=packet.len() {
                for chunk in packet.as_bytes().chunks(n) {
                    core.feed(chunk);
                }
                assert_eq!(
                    core.take_editor_navigation().is_some(),
                    token == "local-secret"
                );
            }
        }
    }
    use super::*;
    #[test]
    fn chunked_private_modes_save_history_only_for_screen_swap() {
        let mut c = Core::new(80, 24);
        picture(&mut c, 2, 2);
        for &b in b"\x1b[?25h\x1b[?2004h" {
            c.feed(&[b]);
        }
        assert!(c.saved_primary.is_none());
        assert!(!c.is_animating());
        for &b in b"\x1b[?25;1049h" {
            c.feed(&[b]);
        }
        assert!(c.saved_primary.is_some());
        c.feed(b"\x1b[?1049l");
        assert_eq!(c.graphics.pictures.len(), 1);
        assert!(c.saved_primary.is_none());
    }

    #[test]
    fn synchronized_frames_place_graphics_at_their_own_cursor_and_commit_atomically() {
        let mut c = Core::new(80, 24);
        c.feed(b"\x1b[20;2H");
        let frame =
            b"\x1b[?2026h\x1b[5;6H\x1b_Ga=T,f=24,s=1,v=1,c=2,r=2,C=1,q=2;/wAA\x1b\\\x1b[20;2Hdone";
        for byte in frame {
            c.feed(&[*byte]);
        }
        assert!(c.graphics.pictures.is_empty());
        assert!(!c.plain_text().contains("done"));
        assert!(c.has_pending_frame());
        c.feed(b"\x1b[?2026l");
        assert!(!c.has_pending_frame());
        assert_eq!(
            (c.graphics.pictures[0].row, c.graphics.pictures[0].column),
            (4, 5)
        );
        assert!(c.plain_text().contains("done"));
        c.feed(b"\x1b[?2026h\x1b[3;1Htimeout");
        assert!(!c.plain_text().contains("timeout"));
        c.synchronized_since = Some(std::time::Instant::now() - std::time::Duration::from_secs(1));
        c.feed(&[]);
        assert!(c.plain_text().contains("timeout"));
        assert!(!c.has_pending_frame());
    }
    #[test]
    fn tool_shortcut_scope_survives_chunking_and_returns_to_shell() {
        let mut core = Core::new(80, 24);
        // OpenTUI asks for the full text area in pixels (CSI 14 t),
        // then divides by the terminal's logical columns and rows.
        assert_eq!(core.feed(b"\x1b[14t"), vec![b"\x1b[4;480;720t".to_vec()]);
        let start = b"\x1b]777;lumen;{\"app\":\"opencode\",\"event\":\"start\"}\x07";
        for byte in start {
            core.feed(&[*byte]);
        }
        assert!(core.presentation.capture_keys);
        assert_eq!(core.feed(b"\x1b[14t"), vec![b"\x1b[4;1440;2160t".to_vec()]);
        core.feed(b"\x1b[?1049h");
        assert!(core.presentation.capture_keys);
        core.feed(b"\x1b[?1049l");
        assert!(!core.presentation.capture_keys);
        assert_eq!(core.feed(b"\x1b[14t"), vec![b"\x1b[4;480;720t".to_vec()]);
        core.feed(start);
        core.feed(b"\x1b]777;lumen;{\"app\":\"opencode\",\"event\":\"stop\"}\x07");
        assert!(!core.presentation.capture_keys);
        assert!(!core.plain_text().contains("opencode"));
    }
    #[test]
    fn presentation_contract_preserves_order_and_resets_on_terminal_exit() {
        let mut core = Core::new(80, 24);
        let start = lumen_protocol::PresentationControl::start(false, 3.);
        let packet = format!(
            "\x1b]777;lumen;{}\x07\x1b[14t",
            serde_json::to_string(&start).unwrap()
        );
        let mut responses = vec![];
        for byte in packet.bytes() {
            responses.extend(core.feed(&[byte]));
        }
        assert_eq!(responses, vec![b"\x1b[4;1440;2160t".to_vec()]);
        assert!(!core.presentation.capture_keys);
        core.feed(b"\x1b[?1049h\x1b[?1049l");
        assert_eq!(core.feed(b"\x1b[14t"), vec![b"\x1b[4;480;720t".to_vec()]);
        core.feed(packet.as_bytes());
        core.feed(b"\x1bc");
        assert_eq!(core.presentation.cell_pixels(), (9, 20));
    }
    #[test]
    fn batched_handshake_preserves_response_order() {
        let mut c = Core::new(80, 24);
        let expected = vec![
            b"\x1b[1;1R".to_vec(),
            b"\x1b[?62;4;22c".to_vec(),
            b"\x1b[1;1R".to_vec(),
        ];
        assert_eq!(c.feed(b"\x1b[6n\x1b[c\x1b[6n"), expected);
    }
    fn picture(c: &mut Core, row: u16, rows: u16) {
        c.feed(
            format!("\x1b[{row};1H\x1b_Ga=T,i=10,f=24,s=1,v=1,c=10,r={rows},q=2;/wAA\x1b\\")
                .as_bytes(),
        );
    }
    #[test]
    fn lf_wrap_and_csi_scroll_follow_history() {
        let mut c = Core::new(20, 6);
        picture(&mut c, 2, 2);
        c.feed(b"\x1b[6;1H\n");
        assert_eq!(c.graphics.pictures[0].row, 0);
        c.feed(b"\x1b[6;20Hab");
        assert_eq!(c.graphics.pictures[0].row, -1);
        c.feed(b"\x1b[2S");
        assert_eq!(c.graphics.pictures[0].row, -3);
        c.term
            .scroll_display(alacritty_terminal::grid::Scroll::Delta(3));
        assert_eq!(c.term.grid().display_offset(), 3);
    }
    #[test]
    fn deleting_rows_below_the_top_keeps_scrollback_in_bounds() {
        let mut c = Core::new(20, 6);
        c.feed(b"first\r\nsecond\r\n3\r\n4\r\n5\r\n6\r\n7");
        c.term.scroll_display(Scroll::Top);
        assert_eq!(c.term.grid().display_offset(), 1);
        c.feed(b"\x1b[3;1H\x1b[2M");
        assert_eq!(c.term.grid().display_offset(), 1);
        assert!(c.plain_text().starts_with("first"));
    }
    #[test]
    fn scroll_margins_split_and_clip_without_rescaling() {
        let mut c = Core::new(20, 10);
        picture(&mut c, 2, 7);
        c.feed(b"\x1b[3;7r\x1b[7;1H\n");
        assert_eq!(c.graphics.pictures.len(), 3);
        let parts: Vec<_> = c
            .graphics
            .pictures
            .iter()
            .map(|p| (p.row, p.top, p.bottom))
            .collect();
        assert!(parts.contains(&(1, 0., 1.)));
        assert!(parts.contains(&(1, 6., 7.)));
        assert!(parts.contains(&(0, 2., 6.)));
        c.feed(b"\x1b[3;1H\x1bM");
        assert!(c.graphics.pictures.iter().all(|p| p.top < p.bottom));
    }
    #[test]
    fn alternate_exit_preserves_primary_and_discards_animation() {
        let mut c = Core::new(20, 10);
        picture(&mut c, 2, 2);
        c.feed(b"\x1b[?1049h");
        assert!(c.graphics.pictures.is_empty());
        c.feed(b"\x1bPq#1;2;0;100;0!10~\x1b\\");
        assert_eq!(c.graphics.pictures[0].id, 0);
        c.feed(b"\x1b[?1049l");
        assert_eq!(c.graphics.pictures[0].id, 10);
        assert!(c.inactive_graphics.pictures.is_empty());
        c.feed(b"\x1bc");
        assert!(c.graphics.pictures.is_empty());
    }
    #[test]
    fn sixel_scroll_and_repeated_frame_replacement() {
        let mut c = Core::new(20, 6);
        c.feed(b"\x1b[2;1H\x1bPq#1;2;100;0;0!10~\x1b\\");
        c.feed(b"\x1b[2;1H\x1bPq#1;2;0;100;0!10~\x1b\\");
        assert_eq!(c.graphics.pictures.len(), 1);
        c.feed(b"\x1b[6;1H\n");
        assert_eq!(c.graphics.pictures[0].row, 0);
        c.feed(b"\x1b[2J");
        assert!(c.graphics.pictures.is_empty());
    }
    #[test]
    fn line_insert_delete_and_column_resize() {
        let mut c = Core::new(20, 10);
        picture(&mut c, 4, 2);
        c.feed(b"\x1b[3;1H\x1b[2L");
        assert_eq!(c.graphics.pictures[0].row, 5);
        c.feed(b"\x1b[2M");
        assert_eq!(c.graphics.pictures[0].row, 3);
        c.resize(30, 10);
        assert_eq!(c.graphics.pictures[0].row, 3);
        c.feed(b"\x1b_Ga=p,i=10,q=2\x1b\\");
        assert_eq!(c.graphics.pictures.len(), 1);
    }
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
    fn application_cursor_styles_and_visibility_reach_renderer() {
        use ansi::CursorShape;
        let mut c = Core::new(80, 24);
        for (code, shape) in [
            (1, CursorShape::Block),
            (2, CursorShape::Block),
            (3, CursorShape::Underline),
            (4, CursorShape::Underline),
            (5, CursorShape::Beam),
            (6, CursorShape::Beam),
        ] {
            c.feed(format!("\x1b[{code} q").as_bytes());
            assert_eq!(c.term.renderable_content().cursor.shape, shape);
            c.feed(b"\x1b[?25l");
            assert_eq!(
                c.term.renderable_content().cursor.shape,
                CursorShape::Hidden
            );
            c.feed(b"\x1b[?25h");
            assert_eq!(c.term.renderable_content().cursor.shape, shape);
        }
    }
    #[test]
    fn wide_character_cursor_uses_leading_cell_and_tracks_resize() {
        let mut c = Core::new(80, 24);
        c.feed("中\x1b[1;2H".as_bytes());
        let cursor = c.term.renderable_content().cursor;
        assert_eq!(cursor.point.column.0, 0);
        assert!(c.term.grid()[cursor.point]
            .flags
            .contains(alacritty_terminal::term::cell::Flags::WIDE_CHAR));
        c.resize(40, 12);
        assert_eq!(c.term.renderable_content().cursor.point.column.0, 0);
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
    #[test]
    fn yazi_blank_rectangle_clears_sixel_without_a_delete_sequence() {
        let mut c = Core::new(80, 24);
        c.feed(b"\x1b[2;5H\x1bPq\"1;1;36;60#1;2;100;0;0!36~\x1b\\");
        assert_eq!(c.graphics.pictures.len(), 1);
        // Yazi emits cursor addressing followed by ordinary spaces, not EL/ED.
        for b in b"\x1b[s\x1b[2;5H    \x1b[3;5H    \x1b[4;5H    \x1b[u" {
            c.feed(&[*b]);
        }
        assert!(c.graphics.pictures.is_empty());
    }
    fn sixel_covers(c: &Core, column: f32, row: f32) -> bool {
        c.graphics.pictures.iter().any(|p| {
            p.id == 0
                && column >= p.column as f32 + p.left
                && column < p.column as f32 + p.right.min(p.cell_width())
                && row >= p.row as f32 + p.top
                && row < p.row as f32 + p.bottom.min(p.cell_height())
        })
    }
    #[test]
    fn text_only_erases_covered_sixel_cells_and_keeps_kitty_placements() {
        let mut c = Core::new(80, 24);
        c.feed(b"\x1b[1;1H\x1bPq\"1;1;36;40#1;2;100;0;0!36~\x1b\\");
        c.feed(b"\x1b[1;10H\x1bPq#1;2;0;100;0!18~\x1b\\");
        c.feed(b"\x1b[1;1H\x1b_Ga=T,i=88,f=24,s=1,v=1,c=4,r=2,q=2;AAAA\x1b\\");
        c.feed("\x1b[1;2H中".as_bytes());
        assert!(!sixel_covers(&c, 1.5, 0.5) && !sixel_covers(&c, 2.5, 0.5));
        assert!(sixel_covers(&c, 0.5, 0.5) && sixel_covers(&c, 3.5, 0.5));
        assert!(sixel_covers(&c, 1.5, 1.5) && sixel_covers(&c, 9.5, 0.1));
        let kitty: Vec<_> = c.graphics.pictures.iter().filter(|p| p.id == 88).collect();
        assert_eq!(kitty.len(), 1);
        assert_eq!((kitty[0].left, kitty[0].top), (0., 0.));
        assert!(kitty[0].right.is_infinite() && kitty[0].bottom.is_infinite());
    }
    #[test]
    fn text_overwrite_tracks_delayed_wrap_wide_margin_and_ignored_wide_char() {
        let mut c = Core::new(4, 4);
        c.feed(b"\x1bPq\"1;1;36;80#1;2;100;0;0!36~\x1b\\");
        c.feed(b"\x1b[1;4HxY");
        assert!(!sixel_covers(&c, 3.5, 0.5) && !sixel_covers(&c, 0.5, 1.5));
        assert!(sixel_covers(&c, 1.5, 1.5));
        c.feed("\x1b[2;4H中".as_bytes());
        assert!(!sixel_covers(&c, 3.5, 1.5));
        assert!(!sixel_covers(&c, 0.5, 2.5) && !sixel_covers(&c, 1.5, 2.5));
        assert!(sixel_covers(&c, 2.5, 2.5));
        c.feed("\x1b[?7l\x1b[4;4H中".as_bytes());
        assert!(
            sixel_covers(&c, 3.5, 3.5),
            "A rejected wide glyph must not erase pixels"
        );
    }
    #[test]
    fn picture_reflows_with_text_then_restores_at_original_width() {
        use alacritty_terminal::index::{Column, Line};
        let mut c = Core::new(20, 10);
        c.feed(b"0123456789abcdefghijKLMNOP");
        picture(&mut c, 2, 2);
        c.resize(10, 10);
        let p = &c.graphics.pictures[0];
        assert_eq!(c.term.grid()[Line(p.row)][Column(p.column)].c, 'K');
        c.resize(20, 10);
        let p = &c.graphics.pictures[0];
        assert_eq!((p.row, p.column), (1, 0));
    }
    #[test]
    fn resize_in_editor_reflows_saved_shell_images_and_cleans_editor() {
        let mut c = Core::new(20, 10);
        picture(&mut c, 4, 3);
        c.feed(b"\x1b[?1049h");
        c.feed(b"\x1b[2;3H\x1bPq#1;2;0;100;0!10~\x1b\\");
        c.resize(10, 6);
        assert_eq!(
            (c.graphics.pictures[0].row, c.graphics.pictures[0].column),
            (1, 2)
        );
        c.resize(40, 14);
        assert_eq!(c.graphics.pictures.len(), 1);
        c.feed(b"\x1b[?1049l");
        assert_eq!(
            (c.graphics.pictures[0].id, c.graphics.pictures[0].row),
            (10, 3)
        );
        assert!(c.inactive_graphics.pictures.is_empty());
    }
    #[test]
    fn blank_column_anchor_is_clipped_not_deleted_on_narrowing() {
        let mut c = Core::new(40, 10);
        c.feed(b"\x1b[2;30H\x1bPq#1;2;100;0;0!20~\x1b\\\x1b[1;1H");
        c.resize(20, 10);
        assert_eq!(c.graphics.pictures[0].column, 29);
        c.resize(40, 10);
        assert_eq!(
            (c.graphics.pictures[0].row, c.graphics.pictures[0].column),
            (1, 29)
        );
    }
    #[test]
    fn partial_erase_preserves_uncovered_image_slices() {
        let mut c = Core::new(20, 10);
        picture(&mut c, 2, 4);
        c.feed(b"\x1b[3;4H\x1b[2X");
        assert_eq!(c.graphics.pictures.len(), 4);
        for p in &c.graphics.pictures {
            let (top, bottom) = (
                p.row as f32 + p.top,
                p.row as f32 + p.bottom.min(p.cell_height()),
            );
            let (left, right) = (
                p.column as f32 + p.left,
                p.column as f32 + p.right.min(p.cell_width()),
            );
            assert!(bottom <= 2. || top >= 3. || right <= 3. || left >= 5.);
        }
        c.feed(b"\x1b[2J\x1b[3J");
        assert!(c.graphics.pictures.is_empty());
    }
    #[test]
    fn erase_history_clips_straddling_image_instead_of_deleting_visible_slice() {
        let mut c = Core::new(20, 6);
        picture(&mut c, 1, 4);
        c.feed(b"\x1b[6;1H\n\n\x1b[3J");
        let p = &c.graphics.pictures[0];
        assert_eq!((p.row, p.top, p.bottom), (-2, 2., 4.));
        c.feed(b"\x1b[2J");
        assert!(c.graphics.pictures.is_empty());
    }
    #[test]
    fn anonymous_kitty_ids_do_not_replace_explicit_images_or_sixel() {
        let mut c = Core::new(20, 10);
        c.feed(b"\x1b_Ga=T,i=1,f=24,s=1,v=1,q=2;/wAA\x1b\\\x1b_Ga=T,f=24,s=1,v=1,q=2;AP8A\x1b\\\x1bPq#1;2;100;0;0!10~\x1b\\");
        assert_eq!(c.graphics.pictures.len(), 3);
        c.feed(b"\x1b_Ga=d,d=I,i=1,q=2\x1b\\");
        assert_eq!(c.graphics.pictures.len(), 2);
    }
    #[test]
    fn alternate_images_below_shrunken_view_return_on_zoom_and_exit_cleans() {
        let mut c = Core::new(40, 20);
        c.feed(b"\x1b[?1049h");
        picture(&mut c, 16, 3);
        c.feed(b"\x1b[1;1H");
        c.resize(20, 6);
        assert_eq!(c.graphics.pictures[0].row, 15);
        c.resize(40, 20);
        assert_eq!(c.graphics.pictures[0].row, 15);
        c.feed(b"\x1b[?1049l");
        assert!(c.graphics.pictures.is_empty() && c.inactive_graphics.pictures.is_empty());
    }
    #[test]
    fn alternate_sixel_resize_discards_outside_pixels_without_losing_kitty() {
        let mut c = Core::new(40, 20);
        c.feed(b"\x1b[?1049h");
        picture(&mut c, 16, 3);
        c.feed(b"\x1b[1;19H\x1bPq\"1;1;36;40#1;2;100;0;0!36~\x1b\\");
        c.feed(b"\x1b[16;1H\x1bPq#1;2;100;0;0!36~\x1b\\\x1b[1;1H");
        c.resize(20, 6);
        assert_eq!(c.graphics.pictures.len(), 2);
        assert!(sixel_covers(&c, 19.5, 0.5));
        assert!(!sixel_covers(&c, 20.5, 0.5));
        c.resize(40, 20);
        assert!(!sixel_covers(&c, 20.5, 0.5));
        c.feed(b"\x1b[1;19H  \x1b[2;19H  ");
        assert_eq!(c.graphics.pictures.len(), 1);
        assert_eq!(c.graphics.pictures[0].id, 10);
        // A bottom-row cursor shifts the old top image above row zero when
        // shrinking, as in Yazi's saved-cursor sequence from the real capture.
        c.feed(b"\x1b[1;1H\x1bPq#1;2;100;0;0!36~\x1b\\\x1b[20;1H");
        c.resize(20, 6);
        assert_eq!(c.graphics.pictures.len(), 1);
        c.resize(40, 20);
        assert_eq!(c.graphics.pictures.len(), 1);
    }
}

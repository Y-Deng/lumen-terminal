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
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

pub struct PluginLaunch {
    pub id: String,
    pub command: String,
    pub origin: Option<std::path::PathBuf>,
}
pub struct Terminal {
    pub id: u64,
    pub guest: Option<crate::ui::guest::Guest>,
    guest_wake: Waker,
    session: Option<Session<Batch>>,
    startup: Option<mpsc::Receiver<Result<Session<Batch>, String>>>,
    pending: Vec<u8>,
    ready: Arc<AtomicBool>,
    preview: Arc<AtomicBool>,
    pub core: Core,
    surface: Surface,
    published_font: Option<&'static str>,
    wheel: Wheel,
    closed: bool,
    pub received_input: bool,
}

impl Terminal {
    pub fn new(
        id: u64,
        root: &Path,
        cwd: &Path,
        wake: Waker,
        testing: bool,
        launch: Option<PluginLaunch>,
    ) -> Self {
        let (tx, rx) = mpsc::channel();
        let ready = Arc::new(AtomicBool::new(false));
        let preview = Arc::new(AtomicBool::new(false));
        let mut core = Core::new(120, 35);
        core.formulas.accept_vectors = true;
        if let Some(plugin) = launch.as_ref() {
            core.title = plugin.command.clone();
        }
        let (root, cwd) = (root.to_owned(), cwd.to_owned());
        let notify = |flag: Arc<AtomicBool>| -> Waker {
            let wake = wake.clone();
            Arc::new(move || {
                if !flag.swap(true, Ordering::AcqRel) {
                    wake();
                }
            })
        };
        core.formulas.on_ready = Some(notify(preview.clone()));
        let output = notify(ready.clone());
        let guest_wake = wake.clone();
        // Only ConPTY initialization moves off the GUI thread. All grid changes
        // and queued keystrokes are consumed by the owner of this particular ID.
        std::thread::spawn(move || {
            let mut decoder = Decoder::default();
            let result = Session::spawn_mapped(
                &root,
                match launch.as_ref() {
                    Some(p) => lumen_plugin_host::activation::pane(
                        &root,
                        &p.id,
                        &p.command,
                        p.origin.as_deref(),
                    ),
                    None => lumen_platform::session::Program::Shell(lumen_platform::DEFAULT_SHELL),
                },
                &cwd,
                (120, 35),
                testing,
                output,
                move |data| decoder.prepare(data),
            );
            if tx.send(result).is_ok() {
                wake();
            }
        });
        Self {
            id,
            core,
            guest: None,
            guest_wake,
            session: None,
            startup: Some(rx),
            pending: vec![],
            ready,
            preview,
            surface: Surface::default(),
            // Keep the baseline runtime's original font selection during A/B tests.
            published_font: (testing && std::env::var_os("LUMEN_RUNE_LEGACY_PROBE").is_some())
                .then_some(crate::surface::DEFAULT_FONT),
            wheel: Wheel::default(),
            closed: false,
            received_input: false,
        }
    }
    #[cfg(target_os = "macos")]
    pub fn shell_pid(&self) -> Option<u32> {
        self.session.as_ref()?.pid
    }
    #[cfg(windows)]
    pub fn clear_probe_vectors(&mut self) {
        self.surface.vectors = Default::default();
        self.invalidate();
    }
    pub fn vector_counts(&self) -> (usize, usize) {
        (
            self.surface.vectors.preview_count,
            self.surface.vectors.reply_count,
        )
    }
    pub fn starting(&self) -> bool {
        self.startup.is_some()
    }
    pub fn media_dir(&self) -> Option<&Path> {
        Some(self.session.as_ref()?.media_dir.path())
    }
    pub fn copy_text(&mut self) -> Option<String> {
        let root = self.core.formulas.media_dir.as_ref().map(|dir| dir.path());
        crate::pointer::copy_text(&self.core, |ticket| {
            self.surface.vectors.source(ticket, root)
        })
    }
    pub fn invalidate(&mut self) {
        self.surface.invalidate();
    }
    pub fn frame_current(&self) -> bool {
        self.surface.frame_current()
    }
    fn connect(&mut self) -> bool {
        let Some(rx) = self.startup.as_ref() else {
            return false;
        };
        let result = match rx.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(_) => Err("Shell worker stopped".into()),
        };
        self.startup = None;
        match result {
            Ok(session) => {
                self.core.navigation_token = Some(session.navigation_token.clone());
                self.core.formulas.media_dir = Some(session.media_dir.clone());
                let _ = session.resize(self.core.cols, self.core.rows);
                self.session = Some(session);
                let pending = std::mem::take(&mut self.pending);
                self.send(pending);
            }
            Err(message) => {
                self.core
                    .feed(format!("\x1b[31mShell failed: {message}\x1b[0m\r\n").as_bytes());
            }
        }
        self.invalidate();
        true
    }
    pub fn send(&mut self, data: Vec<u8>) {
        if data.is_empty() {
            return;
        }
        self.received_input = true;
        if self.core.term.selection.take().is_some() {
            self.invalidate();
        }
        if self.core.term.grid().display_offset() > 0 {
            self.scroll_history(Scroll::Bottom);
        }
        if let Some(s) = &self.session {
            if let Err(err) = s.write(data) {
                self.core.feed(format!("\r\n[Lumen] {err}\r\n").as_bytes());
                self.invalidate();
            }
        } else if self.starting() {
            if self.pending.len() + data.len() <= 65536 {
                self.pending.extend(data);
            } else {
                self.core
                    .feed(b"\r\n[Lumen] Pending input exceeds 64 KiB\r\n");
                self.invalidate();
            }
        }
    }
    pub fn paste(&mut self, text: &str) {
        if let Some(g) = &mut self.guest {
            g.append(text);
            return;
        }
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
    pub fn poll(&mut self, tx: &mut Tx, budget: Duration) -> bool {
        let connected = self.connect();
        let Some(s) = &self.session else {
            return connected;
        };
        if s.closed.try_recv().is_ok() {
            self.closed = true;
            return true;
        }
        let mut dirty = connected;
        // Clear the flag before draining. A producer racing this drain will
        // schedule another poll, even if we leave bytes queued on budget expiry.
        if self.ready.swap(false, Ordering::AcqRel) || connected {
            let start = Instant::now();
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
                    Output::Error(msg) => {
                        self.core.feed(msg.as_bytes());
                    }
                }
                if start.elapsed() >= budget {
                    self.ready.store(true, Ordering::Release);
                    tx.wake_after(Duration::from_millis(1));
                    break;
                }
            }
        }
        if self.core.has_pending_frame() {
            for reply in self.core.feed(&[]) {
                let _ = s.write(reply);
            }
            tx.wake_after(Duration::from_millis(16));
            dirty = true;
        }
        // A new preview can move without changing the image's pixel identity.
        if self.preview.swap(false, Ordering::AcqRel) || dirty || self.core.is_animating() {
            self.core.formulas.poll();
            dirty = true;
        }
        if self.core.is_animating() {
            self.core.graphics.tick(Instant::now());
            tx.wake_after(Duration::from_millis(16));
        }
        if !self.alt_screen() {
            self.guest = None;
        }
        if let Some(id) = self.core.pending_view.take()
            && self.alt_screen()
            && self.guest.is_none()
            && let Some(dir) = self.media_dir()
        {
            self.guest = Some(crate::ui::guest::Guest::open(
                dir.join(format!("gui-{id}.json")),
                self.guest_wake.clone(),
            ));
            dirty = true;
        }
        if let Some(g) = &mut self.guest {
            dirty |= g.poll(self.guest_wake.clone());
        }
        if dirty {
            if !self.core.presentation.capture_keys {
                self.surface.vectors.end_replies();
            }
            self.invalidate();
        }
        dirty
    }
    pub fn render(
        &mut self,
        w: f32,
        h: f32,
        scale: f32,
        focused: bool,
        family: &'static str,
    ) -> El {
        let cols = (w / (scale * CW)).floor().clamp(4., 500.) as u16;
        let rows = (h / (scale * CH)).floor().clamp(2., 240.) as u16;
        if (cols, rows) != (self.core.cols, self.core.rows) {
            self.core.term.selection = None;
            #[cfg(windows)]
            if cols > self.core.cols {
                preserve_prompt_anchor(&mut self.core);
            }
            self.core.resize(cols, rows);
            self.invalidate();
            if let Some(s) = &self.session {
                let _ = s.resize(cols, rows);
            }
        }
        if self.published_font != Some(family)
            && let Some(session) = &self.session
        {
            let path = session.media_dir.path().join("display-font.json");
            let font = serde_json::json!({"font":family}).to_string();
            if std::fs::write(path, font).is_ok() {
                self.published_font = Some(family);
            }
        }
        self.surface.font(family);
        let panel = self.surface.paint(&mut self.core, scale, focused);
        crate::pointer::highlight(panel, &self.core, scale)
    }
    pub fn scroll_history(&mut self, delta: Scroll) {
        self.surface.scroll(&mut self.core, delta);
    }
    pub fn scroll(&mut self, e: WheelEvent, zoom: f32, lines: u8) {
        let m = *self.core.term.mode();
        let mouse = !e.mods.shift && m.intersects(TermMode::MOUSE_MODE);
        let n = self.wheel.steps(e, zoom, lines, mouse);
        if n == 0 {
            return;
        }
        if mouse {
            let code = if n > 0 { 64 } else { 65 };
            let cell = crate::pointer::cell(&self.core, e.x, e.y, zoom);
            let bytes = crate::pointer::report(m, code, cell, false);
            self.send(bytes.repeat(n.unsigned_abs() as usize));
        } else if m.contains(TermMode::ALT_SCREEN) {
            self.send(if n > 0 { b"\x1b[A" } else { b"\x1b[B" }.repeat(n.unsigned_abs() as usize));
        } else {
            self.scroll_history(Scroll::Delta(n));
        }
    }
    pub fn key(&mut self, e: &KeyEvent) -> bool {
        if e.key == Key::Escape && self.core.term.selection.take().is_some() {
            self.invalidate();
            return true;
        }
        if e.mods.shift && matches!(e.key, Key::PageUp | Key::PageDown) {
            self.scroll_history(if e.key == Key::PageUp {
                Scroll::PageUp
            } else {
                Scroll::PageDown
            });
            return true;
        }
        self.forward_key(e)
    }
    pub fn forward_key(&mut self, e: &KeyEvent) -> bool {
        if let Some(g) = &mut self.guest {
            g.key(e);
            return true;
        }
        if let Some(bytes) = encode(e, *self.core.term.mode()) {
            self.send(bytes);
            true
        } else {
            false
        }
    }
}
// Windows PowerShell's inbox PSReadLine 2.0 can continue painting at the
// original prompt column after a narrow split becomes a wide float. Preserve
// only the last physical break of a wrapped, idle default drive prompt.
// Do not inject keystrokes, touch shell settings, or change TUI reflow.
#[cfg(windows)]
fn preserve_prompt_anchor(core: &mut Core) {
    use alacritty_terminal::{
        index::{Column, Line},
        term::cell::Flags,
    };
    if core.term.mode().contains(TermMode::ALT_SCREEN)
        || core.presentation.capture_keys
        || core.cols < 6
    {
        return;
    }
    let grid = core.term.grid_mut();
    let pt = grid.cursor.point;
    let y = pt.line.0;
    let x = pt.column.0;
    let last = Column(core.cols as usize - 1);
    if y < 1
        || x == 0
        || grid.cursor.input_needs_wrap
        || !grid[Line(y - 1)][last].flags.contains(Flags::WRAPLINE)
    {
        return;
    }
    let mut start = y - 1;
    while start > 0 && grid[Line(start - 1)][last].flags.contains(Flags::WRAPLINE) {
        start -= 1;
    }
    let at = |i| grid[Line(start)][Column(i)].c;
    if (at(0), at(1), at(2), at(4), at(5)) != ('P', 'S', ' ', ':', '\\')
        || !at(3).is_ascii_alphabetic()
    {
        return;
    }
    let line = &grid[pt.line];
    let end = if x == 1 {
        grid[Line(y - 1)][last].c
    } else {
        line[Column(x - 2)].c
    };
    if end == '>' && (x - 1..core.cols as usize).all(|i| line[Column(i)].c == ' ') {
        grid[Line(y - 1)][last].flags.remove(Flags::WRAPLINE);
    }
}

#[derive(Default)]
struct Wheel {
    remainder: f32,
    mouse: bool,
}
impl Wheel {
    fn steps(&mut self, e: WheelEvent, zoom: f32, lines: u8, mouse: bool) -> i32 {
        // Reporting programs (Neovim, Yazi) apply their own lines per notch.
        // A fractional host line cannot be carried over as a fractional notch.
        if mouse != self.mouse {
            self.remainder = 0.;
            self.mouse = mouse;
        }
        scroll_delta(&mut self.remainder, e, zoom, if mouse { 1 } else { lines })
    }
}
fn scroll_delta(rem: &mut f32, e: WheelEvent, zoom: f32, lines: u8) -> i32 {
    if e.cancelled {
        *rem = 0.;
        return 0;
    }
    let delta = if let Some(ticks) = e.ticks {
        ticks * lines as f32
    } else if e.notch && e.dy != 0. {
        e.dy.signum() * lines as f32
    } else {
        e.dy / (zoom * CH)
    };
    if !delta.is_finite() || delta == 0. {
        return 0;
    }
    // Unconsumed high-resolution wheel fractions belong to the old gesture.
    // Do not let them swallow the first full notch after a reversal.
    if delta.signum() != rem.signum() {
        *rem = 0.;
    }
    *rem += delta;
    let n = rem.trunc().clamp(-48., 48.) as i32;
    *rem = rem.fract();
    n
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
    fn mouse_reports_count_detents_once_independent_of_shell_scroll_settings() {
        for lines in 1..=12 {
            let mut wheel = Wheel::default();
            let mut e = WheelEvent::default();
            for notch in -4..=4 {
                e.ticks = Some(notch as f32);
                assert_eq!(wheel.steps(e, 1., lines, true), notch);
                assert_eq!(wheel.steps(e, 1., lines, false), notch * lines as i32);
            }
            e.ticks = Some(0.5);
            assert_eq!(wheel.steps(e, 1., lines, true), 0);
            assert_eq!(wheel.steps(e, 1., lines, false), lines as i32 / 2);
            assert_eq!(wheel.steps(e, 1., lines, true), 0);
            assert_eq!(wheel.steps(e, 1., lines, true), 1);
        }
    }
    #[test]
    fn fractional_reversal_does_not_swallow_the_first_notch() {
        let mut wheel = Wheel::default();
        let mut e = WheelEvent::default();
        for dir in [1., -1.] {
            e.ticks = Some(dir * 0.875);
            assert_eq!(wheel.steps(e, 1., 3, true), 0);
            e.ticks = Some(-dir);
            assert_eq!(wheel.steps(e, 1., 3, true), -dir as i32);
        }
    }
    #[test]
    fn wheel_preserves_notches_and_fractional_motion() {
        let mut e = WheelEvent::default();
        for lines in 1..=12 {
            for ticks in -4..=4 {
                let mut rem = 0.;
                e.ticks = Some(ticks as f32);
                assert_eq!(
                    scroll_delta(&mut rem, e, 1., lines),
                    ticks * i32::from(lines)
                );
                assert_eq!(rem, 0.);
            }
        }
        e.ticks = None;
        for direction in [-1., 1.] {
            let mut rem = 0.;
            e.dy = CH * direction / 4.;
            for i in 1..=300 {
                let n = scroll_delta(&mut rem, e, 1., 3);
                assert_eq!(n, if i % 4 == 0 { direction as i32 } else { 0 });
                assert!(rem.abs() < 1.);
            }
        }
        e.dy = 1e12;
        let mut rem = 0.;
        assert_eq!(scroll_delta(&mut rem, e, 1., 3), 48);
        e.dy = -CH;
        assert_eq!(scroll_delta(&mut rem, e, 1., 3), -1);
    }
    #[test]
    fn control_bytes_and_alt_screen_shortcuts() {
        for letter in 'a'..='z' {
            let mut mods = rune::Mods::NONE;
            mods.ctrl = true;
            let ev = KeyEvent {
                key: Key::Command(letter),
                mods,
            };
            assert_eq!(encode(&ev, TermMode::empty()).unwrap(), [letter as u8 & 31]);
        }
        let mut mods = rune::Mods::NONE;
        mods.shift = true;
        let ev = KeyEvent {
            key: Key::Enter,
            mods,
        };
        assert_eq!(encode(&ev, TermMode::ALT_SCREEN).unwrap(), b"\x1b[13;2u");
        assert_eq!(encode(&ev, TermMode::empty()).unwrap(), b"\r");
    }
    #[test]
    #[cfg(windows)]
    fn expanding_a_wrapped_windows_prompt_keeps_input_out_of_the_path() {
        for (text, alt, preserve) in [
            ("PS C:\\long\\subdir> ", false, true),
            ("PS C:\\long\\subdir> ", true, false),
            ("PS C:\\long\\subdir> cmd", false, false),
            ("arbitrary text > ", false, false),
            ("PS no-drive-here> ", false, false),
        ] {
            let mut c = Core::new(14, 8);
            if alt {
                c.feed(b"\x1b[?1049h");
            }
            c.feed(text.as_bytes());
            let original = c.term.grid().cursor.point;
            let snapshot = c.plain_text();
            preserve_prompt_anchor(&mut c);
            if !preserve {
                assert_eq!(snapshot, c.plain_text());
            }
            c.resize(60, 8);
            if preserve {
                assert_eq!(c.term.grid().cursor.point.column, original.column);
                c.feed(format!("\x1b[2;{}Hdir", original.column.0 + 1).as_bytes());
                assert!(c.plain_text().contains("> dir"));
            } else if !alt {
                assert!(c.plain_text().contains(text.trim()));
            }
        }
    }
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

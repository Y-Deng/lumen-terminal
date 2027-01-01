#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod extensions;
mod ime;
mod layout;
mod navigation;
mod paths;
mod placement;
mod pointer;
mod preferences;
#[cfg_attr(target_os = "macos", path = "macos_probe.rs")]
mod probe;
#[cfg(test)]
mod properties;
mod reader;
mod shortcuts;
mod surface;
mod terminal;
mod ui;
#[cfg(test)]
mod win32_ime;
use lumen_core::layout::{Axis, Id, MAX_PANES, Workspace};
use preferences::Preferences;
use rune::{AppSpec, Key, KeyEvent, Tx, Waker};
use rune_kit::math;
use shortcuts::Mode;
use std::{cell::RefCell, collections::BTreeMap, path::PathBuf};
use terminal::Terminal;

const SHELL_LABEL: &str = if cfg!(windows) { "PowerShell" } else { "Shell" };

struct Config {
    root: PathBuf,
    cwd: PathBuf,
    testing: bool,
    document: String,
    show_doc: bool,
}
impl Config {
    fn read() -> Self {
        let root = lumen_platform::paths::runtime_root(&std::env::current_exe().unwrap())
            .expect("Runtime path");
        let cwd = lumen_platform::paths::home().unwrap_or_else(|| std::env::current_dir().unwrap());
        let mut c = Self {
            root,
            cwd,
            testing: false,
            document: String::new(),
            show_doc: false,
        };
        let mut args = std::env::args_os().skip(1);
        while let Some(arg) = args.next() {
            match arg.to_str() {
                Some("--runtime-dir") => c.root = args.next().expect("runtime path").into(),
                Some("--cwd") => c.cwd = args.next().expect("working directory").into(),
                Some("--test-session") => c.testing = true,
                Some("--document") => {
                    let path = PathBuf::from(args.next().expect("Markdown path"));
                    c.show_doc = true;
                    c.document = if path.is_file()
                        && path.metadata().is_ok_and(|m| m.len() <= 1024 * 1024)
                    {
                        std::fs::read_to_string(path)
                            .unwrap_or_else(|_| "无法读取 UTF-8 文档".into())
                    } else {
                        "请选择 1 MiB 以内的本地 Markdown 文件。".into()
                    };
                }
                _ => {}
            }
        }
        c
    }
}

// Geometry and layout serialization are shared with Iced.
struct Tab {
    ws: Workspace,
    tile: Id,
    float: Option<Id>,
    zoom: bool,
}
impl Tab {
    fn from(mut ws: Workspace) -> Self {
        let tile = ws.tree.as_ref().map(|t| t.leaves()[0]).unwrap_or(0);
        let float = ws.floats.last().map(|f| f.id);
        if !ws.focused_float() {
            ws.show_floats = false;
        }
        let mut tab = Self {
            ws,
            tile,
            float,
            zoom: false,
        };
        tab.repair();
        tab
    }
    fn repair(&mut self) {
        if self.ws.tree.is_none() && !self.ws.floats.is_empty() {
            let id = self.ws.floats.last().unwrap().id;
            self.ws.toggle_float(id);
        }
        let Some(tree) = &self.ws.tree else { return };
        if !tree.contains(self.tile) {
            self.tile = tree.leaves()[0];
        }
        if !self.ws.floats.iter().any(|f| Some(f.id) == self.float) {
            self.float = self.ws.floats.last().map(|f| f.id);
        }
        let id = self
            .ws
            .focus
            .filter(|i| tree.contains(*i) || self.ws.focused_float())
            .unwrap_or(self.tile);
        self.focus(id);
    }
    fn focus(&mut self, id: Id) {
        let index = self.ws.floats.iter().position(|p| p.id == id);
        if let Some(index) = index {
            // Clicks raise one window. Keyboard navigation rotates the entire
            // stack first so the next step matches the order of visible rails.
            self.ws.floats[index..].rotate_left(1);
            self.float = Some(id);
        } else if self.ws.tree.as_ref().is_some_and(|t| t.contains(id)) {
            self.tile = id;
        } else {
            return;
        }
        self.ws.show_floats = index.is_some();
        self.ws.focus = Some(id);
    }
    fn cycle(&mut self, back: bool) {
        if self.ws.focused_float() {
            if back {
                self.ws.floats.rotate_right(1);
            } else {
                self.ws.floats.rotate_left(1);
            }
            self.focus(self.ws.floats.last().unwrap().id);
        } else if let Some(id) = self.ws.focus.and_then(|id| self.ws.cycle(id, back)) {
            self.focus(id);
        }
    }
    fn navigate(&mut self, dir: &str) {
        if self.ws.focused_float() {
            self.cycle(matches!(dir, "h" | "k"));
        } else if let Some(id) = self.ws.focus.and_then(|id| self.ws.neighbor(id, dir)) {
            self.focus(id);
        }
    }
    fn switch_layer(&mut self) {
        if self.ws.focused_float() {
            self.focus(self.tile)
        } else if let Some(id) = self.float {
            self.focus(id)
        }
        self.zoom = false;
    }
    fn remove(&mut self, id: Id) {
        let focus = self.ws.focus == Some(id);
        let was_float = self.ws.focused_float();
        self.ws.remove(id);
        if focus {
            self.zoom = false;
            if was_float && self.ws.floats.is_empty() {
                self.ws.focus = Some(self.tile);
            }
        }
        self.repair();
    }
}

#[derive(Clone, Copy, PartialEq, Default)]
enum Panel {
    #[default]
    Closed,
    Display,
    Layout,
    Fonts,
    Plugins,
    Close(Id),
    CloseTab(Id),
    Quit,
    CopyFailed,
}
impl Panel {
    fn confirmation(self) -> bool {
        matches!(self, Self::Quit | Self::Close(_) | Self::CloseTab(_))
    }
    fn modal(self) -> bool {
        self.confirmation() || self == Self::CopyFailed
    }
}
struct State {
    conf: Config,
    wake: Option<Waker>,
    tabs: Vec<Tab>,
    current: usize,
    serial: Id,
    panes: RefCell<BTreeMap<Id, Terminal>>,
    editor_returns: BTreeMap<Id, navigation::EditorReturn>,
    prefs: Preferences,
    plugins: extensions::Manager,
    panel: Panel,
    note: Option<String>,
    probe: Option<probe::Probe>,
    draws: std::cell::Cell<u64>,
    mode: Mode,
    body_size: std::cell::Cell<placement::Size>,
    ime: ime::Composition,
    reading: bool,
    reader: reader::Reader,
    math: math::Client,
    math_version: u64,
}
impl State {
    // These probes write their own PTY commands. Never mix in live
    // keystrokes (or committed IME text) if its window gains focus.
    fn scripted_input(&self) -> bool {
        self.probe.is_some()
            && (std::env::var_os("LUMEN_RUNE_TYPESET_PROBE").is_some()
                || std::env::var_os("LUMEN_RUNE_GUARDS").is_some()
                || std::env::var_os("LUMEN_RUNE_PLUGIN_PROBE").is_some()
                || std::env::var_os("LUMEN_RUNE_GUI_PROBE").is_some())
    }

    fn new() -> Self {
        let conf = Config::read();
        let probe = (conf.testing && std::env::args_os().any(|a| a == "--probe"))
            .then(probe::Probe::default);
        if probe.is_some() {
            assert!(
                std::env::args_os().any(|a| a == "--cwd") && !conf.cwd.join("sample.md").exists(),
                "Probe requires a fresh test directory"
            );
        }
        Self {
            prefs: Preferences::new(&conf),
            plugins: Default::default(),
            panel: Panel::Closed,
            note: None,
            probe,
            draws: Default::default(),
            reading: conf.show_doc,
            reader: reader::Reader::default(),
            conf,
            wake: None,
            tabs: vec![],
            panes: RefCell::default(),
            editor_returns: BTreeMap::new(),
            current: 0,
            serial: 0,
            mode: Mode::Normal,
            body_size: std::cell::Cell::new((0., 0.)),
            ime: ime::Composition::default(),
            math: math::Client::default(),
            math_version: 0,
        }
    }
    fn id(&self) -> Option<Id> {
        self.tabs.get(self.current)?.ws.focus
    }
    fn active(&mut self) -> Option<&mut Terminal> {
        let id = self.id()?;
        self.panes.get_mut().get_mut(&id)
    }
    fn new_session(&mut self) -> Id {
        self.launch_session(None)
    }
    fn launch_session(&mut self, launch: Option<terminal::PluginLaunch>) -> Id {
        self.serial += 1;
        let id = self.serial;
        let t = Terminal::new(
            id,
            &self.conf.root,
            &self.conf.cwd,
            self.wake.clone().unwrap(),
            self.conf.testing,
            launch,
        );
        self.panes.get_mut().insert(id, t);
        id
    }
    fn spawn(&mut self, tab: bool, axis: Axis) {
        if self.panes.get_mut().len() >= MAX_PANES {
            self.note = Some("已达到 32 个会话上限".into());
            return;
        }
        let id = self.new_session();
        if tab || self.tabs.is_empty() {
            self.current = self.tabs.len();
            self.tabs
                .push(Tab::from(Workspace::new(SHELL_LABEL.into(), id)));
        } else {
            let t = &mut self.tabs[self.current];
            t.zoom = false;
            t.ws.insert(id, axis);
            t.focus(id);
        }
        self.select(self.current);
    }
    fn split(&mut self, axis: Axis) {
        if self.panes.get_mut().len() < MAX_PANES
            && let Some(t) = self.tabs.get_mut(self.current)
        {
            t.focus(t.tile);
        }
        self.spawn(false, axis);
    }
    fn select(&mut self, i: usize) {
        self.ime.cancel();
        if i < self.tabs.len() {
            self.current = i;
        }
        self.stop_reading();
        self.mode = Mode::Normal;
        self.panel = Panel::Closed;
        self.note = None;
    }
    fn change(&mut self, d: isize) {
        let n = self.tabs.len();
        if n > 0 {
            self.select((self.current as isize + d).rem_euclid(n as isize) as usize);
        }
    }
    fn toggle(&mut self) {
        let Some(t) = self.tabs.get_mut(self.current) else {
            return;
        };
        if t.ws.floats.is_empty() {
            if self.panes.get_mut().len() >= MAX_PANES {
                self.note = Some("已达到 32 个会话上限".into());
                return;
            }
            let id = self.new_session();
            let t = &mut self.tabs[self.current];
            t.ws.add_float(id);
            t.focus(id);
            t.zoom = false;
        } else {
            t.switch_layer();
        }
        self.select(self.current);
    }
    fn move_layer(&mut self) {
        let Some(id) = self.id() else { return };
        let t = &mut self.tabs[self.current];
        if !t.ws.focused_float() && t.ws.tree.as_ref().is_none_or(|w| w.leaves().len() == 1) {
            self.note = Some("请先分屏，至少保留一个平铺窗格".into());
            return;
        }
        t.ws.toggle_float(id);
        t.zoom = false;
        t.repair();
        self.select(self.current);
    }
    fn focus(&mut self, id: Id) {
        if self.panel == Panel::Closed
            && let Some(t) = self.tabs.get_mut(self.current)
        {
            if t.ws.focus != Some(id) {
                self.mode = Mode::Normal;
                self.ime.cancel();
            }
            t.focus(id);
        }
    }
    fn close(&mut self, id: Id) {
        if self.id() == Some(id) {
            self.mode = Mode::Normal;
            self.ime.cancel();
            self.stop_reading();
        }
        self.panes.get_mut().remove(&id);
        self.editor_returns
            .retain(|&editor, jump| editor != id && jump.origin != id);
        if self.panel == Panel::Close(id) || self.panel == Panel::CloseTab(id) {
            self.panel = Panel::Closed;
        }
        if let Some(i) = self.tabs.iter().position(|t| t.ws.ids().contains(&id)) {
            self.tabs[i].remove(id);
            if self.tabs[i].ws.tree.is_none() {
                self.tabs.remove(i);
                if i < self.current {
                    self.current -= 1
                }
                self.current = self.current.min(self.tabs.len().saturating_sub(1));
            }
        }
    }
    fn confirm_exit(&mut self) -> bool {
        if self.panes.get_mut().is_empty() {
            return false;
        }
        self.open(Panel::Quit);
        true
    }
    fn dismiss(&mut self, tx: &mut Tx) {
        if self.panel == Panel::Quit {
            tx.cancel_quit();
        }
        self.open(Panel::Closed);
    }
    fn accept(&mut self, tx: &mut Tx) {
        match self.panel {
            Panel::Quit => {
                // winit can terminate without dropping State. Release live
                // jobs and per-pane grants before the final window closes.
                self.stop_reading();
                self.panes.get_mut().clear();
                self.tabs.clear();
                self.editor_returns.clear();
            }
            Panel::Close(id) => self.close(id),
            Panel::CloseTab(anchor) => {
                // Tab indices can change while the dialog is open (another
                // shell might exit). Never close the replacement at that index.
                if let Some(t) = self.tabs.iter().find(|t| t.ws.ids().contains(&anchor)) {
                    for id in t.ws.ids() {
                        self.close(id);
                    }
                }
            }
            _ => {}
        }
        self.open(Panel::Closed);
        if self.panes.get_mut().is_empty() {
            tx.quit();
        }
    }
    fn open(&mut self, panel: Panel) {
        self.ime.cancel();
        self.panel = panel;
        self.mode = Mode::Normal;
        self.note = None;
        self.plugins.confirm = None;
        if panel == Panel::Plugins {
            self.plugin_manage(vec![], false);
        }
        if matches!(panel, Panel::Display | Panel::Fonts)
            && let Some(w) = &self.wake
        {
            self.prefs.load_fonts(w.clone());
        }
    }
    fn zoom(&mut self, step: i8) {
        self.prefs.display.zoom(step);
        self.prefs.save();
    }
    fn stop_reading(&mut self) {
        self.reading = false;
        self.reader.reset();
    }
    fn toggle_reading(&mut self) {
        if self.reading {
            self.stop_reading();
            return;
        }
        if let Some(id) = self.id()
            && let Some(t) = self.panes.get_mut().get(&id)
        {
            self.mode = Mode::Normal;
            self.ime.cancel();
            self.reader.open(t, self.wake.clone().unwrap());
            self.reading = true;
        }
    }
}
fn setup(s: &mut State, wake: Waker) {
    s.math.set_waker(wake.clone());
    if !s.prefs.display.chinese_font.is_empty() {
        s.prefs.load_fonts(wake.clone());
    }
    s.wake.get_or_insert(wake);
    s.watch_shortcuts();
    if s.prefs.display.restore_layout && !s.conf.show_doc {
        s.load_layout();
    }
    if s.tabs.is_empty() {
        let notice = s.note.take();
        s.spawn(true, Axis::Vertical);
        s.note = notice;
    }
    s.reading = s.conf.show_doc;
    if s.reading {
        s.reader.supplied(std::mem::take(&mut s.conf.document));
    }
}
fn poll(s: &mut State, _: f64, tx: &mut Tx) -> bool {
    let math = s.math.changed();
    if math {
        s.math_version += 1;
    }
    let mut changed = s.prefs.poll() | s.poll_plugins() | (math && s.reading);
    if s.reading && s.reader.pending {
        changed |= s.reader.poll(s.wake.clone().unwrap());
    }
    let mut exited = Vec::new();
    let mut navigation = Vec::new();
    let active = s.id();
    let tab = s.tabs.get(s.current);
    let panes = s.panes.get_mut();
    let budget = std::time::Duration::from_micros(3000 / panes.len().max(1) as u64);
    for (&id, p) in panes.iter_mut() {
        let visible = active == Some(id)
            || tab.is_some_and(|t| {
                !t.zoom
                    && (t.ws.tree.as_ref().is_some_and(|w| w.contains(id))
                        || (t.ws.show_floats
                            && t.ws.floats.iter().any(|f| f.positioned)
                            && t.ws.floats.iter().any(|f| f.id == id)))
            });
        let dirty = p.poll(tx, budget);
        changed |= visible && (dirty || (math && p.guest.is_some())) && !s.reading;
        if !p.alive() {
            exited.push(id);
        } else if let Some(event) = p.core.take_editor_navigation() {
            navigation.push((id, event));
        }
    }
    s.editor_returns.retain(|id, jump| {
        panes.get(id).is_some_and(Terminal::alt_screen)
            && panes
                .get(&jump.origin)
                .is_some_and(|p| p.core.presentation.capture_keys)
    });
    for id in exited {
        s.close(id);
        changed = true;
    }
    for (id, event) in navigation {
        s.editor_navigation(id, event);
        tx.instant();
        changed = true;
    }
    if s.tabs.is_empty() && s.wake.is_some() {
        tx.quit();
    }
    if !s.tabs.is_empty()
        && let Some(mut p) = s.probe.take()
    {
        changed |= p.step(s, tx);
        s.probe = Some(p);
    }
    changed
}
fn on_key(s: &mut State, e: &KeyEvent, tx: &mut Tx) -> bool {
    if s.scripted_input() {
        if matches!(e.key, Key::Escape) {
            tx.quit();
        }
        return true;
    }
    if matches!(e.key, Key::Modifier { .. }) {
        return false;
    }
    let ch = match &e.key {
        Key::Text(x) if x.len() == 1 => x.as_bytes()[0].to_ascii_lowercase() as char,
        Key::Command(c) => c.to_ascii_lowercase(),
        _ => '\0',
    };
    let ctrl = e.mods.ctrl || e.mods.cmd;
    #[cfg(windows)]
    if s.conf.testing
        && let Key::Function(n @ 1..=3) = e.key
        && std::env::args_os().any(|arg| arg == "--simulate-dpi")
    {
        probe::dpi_change(96 + (n as u32 - 1) * 24);
        return true;
    }
    // No PTY input, panel changes or tab shortcuts through a confirmation.
    if s.panel.modal() {
        match e.key {
            Key::Escape => s.dismiss(tx),
            Key::Enter if !ctrl && !e.mods.alt && !e.mods.shift => s.accept(tx),
            _ => {}
        }
        return true;
    }
    if s.panel == Panel::Closed && !s.reading {
        if ctrl && !e.mods.alt && !e.mods.shift && ch == 'g' {
            s.set_mode(Mode::Locked);
            return true;
        }
        if s.mode == Mode::Locked {
            if let Some(p) = s.active() {
                let handled = p.forward_key(e);
                if handled && p.frame_current() {
                    tx.live_only();
                }
                return handled;
            }
            return false;
        }
    }
    if ctrl && !e.mods.alt && ch == ',' {
        s.open(if s.panel == Panel::Closed {
            Panel::Display
        } else {
            Panel::Closed
        });
        return true;
    }
    if s.panel != Panel::Closed {
        match (&e.key, ch) {
            (Key::Escape, _) => s.open(if s.panel == Panel::Fonts {
                Panel::Display
            } else {
                Panel::Closed
            }),
            (Key::Tab, _) => s.open(if s.panel == Panel::Layout {
                Panel::Display
            } else {
                Panel::Layout
            }),
            (Key::Enter, _) => s.dismiss(tx),
            (_, '+' | '=') => s.zoom(1),
            (_, '-') => s.zoom(-1),
            (_, '0') if ctrl => s.zoom(0),
            _ => {}
        }
        return true;
    }
    let direction = match (&e.key, ch) {
        (Key::Left, _) | (_, 'h') => Some("h"),
        (Key::Right, _) | (_, 'l') => Some("l"),
        (Key::Up, _) | (_, 'k') => Some("k"),
        (Key::Down, _) | (_, 'j') => Some("j"),
        _ => None,
    };
    if s.handle_mode(e, ch, direction, tx) {
        return true;
    }
    if ctrl && !e.mods.alt {
        match ch {
            't' if e.mods.shift => s.spawn(true, Axis::Vertical),
            's' if e.mods.shift && !s.reading => s.save_layout(),
            'm' if e.mods.shift => s.toggle_reading(),
            '+' | '=' => s.zoom(1),
            '-' => s.zoom(-1),
            '0' => s.zoom(0),
            'v' if !s.reading && (e.mods.shift || s.active().is_some_and(|p| !p.alt_screen())) => {
                let id = s.active().map(|p| p.id);
                tx.read_clipboard(move |s: &mut State, c, _| {
                    if !s.reading
                        && s.mode == Mode::Normal
                        && s.panel == Panel::Closed
                        && let Some(t) = s.active()
                        && Some(t.id) == id
                    {
                        t.paste(c.text());
                    }
                });
            }
            'c' if e.mods.shift && !s.reading => {
                if let Some(t) = s.active() {
                    if let Some(text) = t.copy_text() {
                        tx.copy(text);
                    } else {
                        s.open(Panel::CopyFailed);
                    }
                }
            }
            _ => return !s.reading && s.active().is_some_and(|p| p.key(e)),
        }
        return true;
    }
    if e.mods.alt && !ctrl {
        if s.plugin_shortcut(e, ch) {
            return true;
        }
        // Layer changes must not keep an outgoing terminal over the live grid.
        tx.instant();
        match ch {
            'n' => s.spawn(false, Axis::Vertical),
            'f' => s.toggle(),
            'd' => s.split(Axis::Horizontal),
            'z' => {
                if let Some(t) = s.tabs.get_mut(s.current) {
                    t.zoom = !t.zoom;
                }
            }
            _ => {
                let Some(dir) = direction else {
                    return !s.reading && s.active().is_some_and(|p| p.key(e));
                };
                s.navigate(dir);
            }
        }
        return true;
    }
    if s.reading {
        match e.key {
            Key::Escape => s.stop_reading(),
            Key::Left => s.reader.shift(false),
            Key::Right => s.reader.shift(true),
            _ => return false,
        }
        return true;
    }
    if let Some(p) = s.active() {
        if let Some(g) = &mut p.guest {
            g.key(e);
            tx.instant();
            return true;
        }
        let handled = p.key(e);
        // Normal typing changes the display when the PTY echoes, not when we
        // enqueue the byte. Do not rebuild a pre-echo copy of the same view.
        if handled && p.frame_current() {
            tx.live_only();
        }
        return handled;
    }
    false
}

fn main() {
    // Use the executable's icon group for both title bar and task switcher.
    #[cfg(all(windows, target_env = "msvc"))]
    rune::set_app_icon_resource(1);
    let mut state = State::new();
    let low_latency = state.prefs.initial_latency;
    let app = rune::App::new(AppSpec::<State> {
        setup: Some(setup),
        poll: Some(poll),
        on_key: Some(on_key),
        min_size: Some((480., 320.)),
        fonts: &[include_bytes!("../fonts/SymbolsNerdFontMono-Regular.ttf")],
        #[cfg(windows)]
        families: ("Segoe UI, Microsoft YaHei UI", "Consolas"),
        #[cfg(target_os = "macos")]
        families: ("Helvetica Neue, PingFang SC", "Menlo"),
        ..AppSpec::new("Lumen  /  Rune", (1440., 920.), State::new, ui::view)
    });
    // Drain PTY notifications on the event loop even when the next DXGI
    // drawable isn't available. The renderer can present the latest state once.
    let handle = app.handle();
    let queued = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    state.wake = Some(std::sync::Arc::new(move || {
        use std::sync::atomic::Ordering;
        if !queued.swap(true, Ordering::AcqRel) {
            let queued = queued.clone();
            handle.update_if(move |s, tx| {
                queued.store(false, Ordering::Release);
                poll(s, 0., tx)
            });
        }
    }));
    let app = app
        .with_state(state)
        .on_close_request(|s, _| {
            if s.confirm_exit() {
                rune::CloseResponse::Defer
            } else {
                rune::CloseResponse::Close
            }
        })
        .on_quit_request(|s, _| {
            if s.confirm_exit() {
                rune::QuitResponse::Defer
            } else {
                rune::QuitResponse::Quit
            }
        })
        .on_ime(ime::handle)
        .on_focus(|s, focused, _| {
            #[cfg(not(windows))]
            if focused {
                s.watch_shortcuts();
            }
            if !focused {
                s.ime.cancel();
                s.cancel_prefix();
            }
        })
        .keyboard_dispatch(rune::KeyboardDispatch::Immediate)
        .pointer_dispatch(rune::PointerDispatch::Immediate);
    if low_latency {
        app.present_mode(rune::gpu::PresentMode::Immediate)
    } else {
        app
    }
    .run();
}

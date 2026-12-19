#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod probe;
mod surface;
mod terminal;

use rune::{
    AppSpec, Color, Cx, El, Key, KeyEvent, ScrollSpec, TextStyle, Tx, Waker, WheelEvent, col, el,
    row, text,
};
use rune_kit::{Kit, Markdown, math};
use std::{cell::RefCell, path::PathBuf};
use surface::{ACCENT, BG};
use terminal::Terminal;

const BAR: f32 = 34.;
const DIM: u32 = 0x92a4b4;

struct Config {
    root: PathBuf,
    cwd: PathBuf,
    testing: bool,
    document: String,
    show_doc: bool,
}
impl Config {
    fn read() -> Self {
        let root = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .to_owned();
        let cwd = lumen_platform::paths::home().unwrap_or_else(|| std::env::current_dir().unwrap());
        let mut c = Self {
            root,
            cwd,
            testing: false,
            document: include_str!("../sample.md").to_owned(),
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

#[derive(Default)]
struct Tab {
    tiles: Vec<Terminal>,
    floats: Vec<Terminal>,
    tile: usize,
    float: usize,
    floating: bool,
}
impl Tab {
    fn active(&mut self) -> Option<&mut Terminal> {
        if self.floating {
            self.floats.get_mut(self.float)
        } else {
            self.tiles.get_mut(self.tile)
        }
    }
    fn focus(&mut self, dir: isize) {
        let (list, i) = if self.floating {
            (&self.floats, &mut self.float)
        } else {
            (&self.tiles, &mut self.tile)
        };
        if !list.is_empty() {
            *i = (*i as isize + dir).rem_euclid(list.len() as isize) as usize;
        }
    }
    fn clean(&mut self) {
        for (v, i) in [
            (&mut self.tiles, &mut self.tile),
            (&mut self.floats, &mut self.float),
        ] {
            let last = v.get(*i).map(|p| p.id);
            v.retain(Terminal::alive);
            *i = v
                .iter()
                .position(|p| Some(p.id) == last)
                .unwrap_or_else(|| (*i).min(v.len().saturating_sub(1)));
        }
        if self.tiles.is_empty() && !self.floats.is_empty() {
            self.tiles.push(self.floats.remove(self.float));
            self.float = self.float.min(self.floats.len().saturating_sub(1));
            self.floating = false;
        }
        self.floating &= !self.floats.is_empty();
    }
}
struct State {
    conf: Config,
    wake: Option<Waker>,
    tabs: RefCell<Vec<Tab>>,
    current: usize,
    serial: u64,
    probe: Option<probe::Probe>,
    draws: std::cell::Cell<u64>,
    scale: f32,
    prefix: bool,
    reading: bool,
    math: math::Client,
}
impl State {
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
            probe,
            draws: Default::default(),
            reading: conf.show_doc,
            conf,
            wake: None,
            tabs: RefCell::default(),
            current: 0,
            serial: 0,
            scale: 1.,
            prefix: false,
            math: math::Client::default(),
        }
    }
    fn spawn(&mut self, tab: bool) {
        let Some(wake) = self.wake.clone() else {
            return;
        };
        let tabs = self.tabs.get_mut();
        if tabs
            .iter()
            .map(|t| t.tiles.len() + t.floats.len())
            .sum::<usize>()
            >= 32
        {
            return;
        }
        if tab || tabs.is_empty() {
            self.current = tabs.len();
            tabs.push(Tab::default());
        }
        let t = &mut tabs[self.current];
        self.serial += 1;
        let term = Terminal::new(
            self.serial,
            &self.conf.root,
            &self.conf.cwd,
            wake,
            self.conf.testing,
        );
        if t.floating {
            t.float = t.floats.len();
            t.floats.push(term);
        } else {
            t.tile = t.tiles.len();
            t.tiles.push(term);
        }
        self.reading = false;
    }
    fn select(&mut self, i: usize) {
        self.current = i;
        self.reading = false;
        self.prefix = false;
    }
    fn change(&mut self, d: isize) {
        let n = self.tabs.get_mut().len();
        if n > 0 {
            self.select((self.current as isize + d).rem_euclid(n as isize) as usize);
        }
    }
    fn toggle(&mut self) {
        self.reading = false;
        let Some(t) = self.tabs.get_mut().get_mut(self.current) else {
            return;
        };
        t.floating = !t.floating;
        if t.floating && t.floats.is_empty() {
            self.spawn(false);
            let t = &mut self.tabs.get_mut()[self.current];
            t.floating = !t.floats.is_empty();
        }
    }
    fn active(&mut self) -> Option<&mut Terminal> {
        self.tabs.get_mut().get_mut(self.current)?.active()
    }
    fn focus(&mut self, id: u64) {
        if let Some(t) = self.tabs.get_mut().get_mut(self.current) {
            if let Some(i) = t.tiles.iter().position(|p| p.id == id) {
                t.tile = i;
                t.floating = false;
            }
            if let Some(i) = t.floats.iter().position(|p| p.id == id) {
                t.float = i;
                t.floating = true;
            }
        }
    }
}
fn setup(s: &mut State, wake: Waker) {
    s.math.set_waker(wake.clone());
    s.wake = Some(wake);
    s.spawn(true);
    s.reading = s.conf.show_doc;
}
fn poll(s: &mut State, _: f64, tx: &mut Tx) -> bool {
    let mut changed = s.math.changed() && s.reading;
    let tabs = s.tabs.get_mut();
    for (i, t) in tabs.iter_mut().enumerate() {
        let count = t.tiles.len();
        for (index, p) in t.tiles.iter_mut().chain(t.floats.iter_mut()).enumerate() {
            let dirty = p.poll(tx);
            let visible = index < count || (t.floating && index == count + t.float);
            changed |= !p.alive() || (dirty && visible && i == s.current && !s.reading);
        }
        t.clean();
    }
    for i in (0..tabs.len()).rev() {
        if tabs[i].tiles.is_empty() {
            tabs.remove(i);
            if i < s.current {
                s.current -= 1;
            }
            changed = true;
        }
    }
    s.current = s.current.min(tabs.len().saturating_sub(1));
    if tabs.is_empty() && s.wake.is_some() {
        tx.quit();
    }
    if !tabs.is_empty()
        && let Some(mut p) = s.probe.take()
    {
        changed |= p.step(s, tx);
        s.probe = Some(p);
    }
    changed
}
fn on_key(s: &mut State, e: &KeyEvent, tx: &mut Tx) -> bool {
    if matches!(e.key, Key::Modifier { .. }) {
        return false;
    }
    let ch = match &e.key {
        Key::Text(x) if x.len() == 1 => x.as_bytes()[0].to_ascii_lowercase() as char,
        Key::Command(c) => c.to_ascii_lowercase(),
        _ => '\0',
    };
    if s.prefix {
        s.prefix = false;
        match (&e.key, ch) {
            (_, 'n') => s.spawn(true),
            (Key::Left, _) | (_, 'h') => s.change(-1),
            (Key::Right, _) | (_, 'l') => s.change(1),
            (Key::Escape, _) => {}
            _ => {
                if let Some(t) = s.active() {
                    t.send(vec![20]);
                    return t.key(e);
                }
            }
        }
        return true;
    }
    let ctrl = e.mods.ctrl || e.mods.cmd;
    if ctrl && !e.mods.alt {
        match ch {
            't' if !e.mods.shift => s.prefix = true,
            't' => s.spawn(true),
            'm' if e.mods.shift => s.reading = !s.reading,
            '+' | '=' => s.scale = (s.scale + 0.1).min(2.),
            '-' => s.scale = (s.scale - 0.1).max(0.7),
            '0' => s.scale = 1.,
            'v' if !s.reading && (e.mods.shift || s.active().is_some_and(|p| !p.alt_screen())) => {
                let id = s.active().map(|p| p.id);
                tx.read_clipboard(move |s: &mut State, c, _| {
                    if !s.reading
                        && let Some(t) = s.active()
                        && Some(t.id) == id
                    {
                        t.paste(c.text());
                    }
                });
            }
            'c' if e.mods.shift && !s.reading => {
                if let Some(t) = s.active() {
                    tx.copy(t.core.plain_text());
                }
            }
            _ => return !s.reading && s.active().is_some_and(|p| p.key(e)),
        }
        return true;
    }
    if e.mods.alt && !ctrl {
        match ch {
            'n' => s.spawn(false),
            'f' => s.toggle(),
            'h' | 'l' | 'j' | 'k' => {
                if let Some(t) = s.tabs.get_mut().get_mut(s.current) {
                    t.focus(if ch == 'h' || ch == 'k' { -1 } else { 1 });
                }
            }
            _ => return !s.reading && s.active().is_some_and(|p| p.key(e)),
        }
        return true;
    }
    if s.reading {
        if matches!(e.key, Key::Escape) {
            s.reading = false;
            return true;
        }
        return false;
    }
    s.active().is_some_and(|p| p.key(e))
}

fn label(s: impl Into<String>, color: u32, size: f32) -> El {
    text(s.into())
        .font(TextStyle::new(size, 520.))
        .color(Color::srgb(color))
}
fn button(title: impl Into<String>, lit: bool) -> El {
    row()
        .items_center()
        .px(11.)
        .h(26.)
        .radius(5.)
        .fill(Color::srgb(if lit { 0x233c39 } else { 0x1a2228 }))
        .child(label(title, if lit { ACCENT } else { DIM }, 12.))
}
fn pane(
    p: &mut Terminal,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    scale: f32,
    focus: bool,
    frame: bool,
) -> El {
    let id = p.id;
    let mut shell = el()
        .key(format!("term-{id}"))
        .absolute(x, y)
        .size(w, h)
        .fill(Color::srgb(BG))
        .clip_rounded(if frame { 5. } else { 0. })
        .on_press(move |s: &mut State| s.focus(id))
        .on_wheel(move |s: &mut State, e: WheelEvent, _: &mut Tx| {
            s.focus(id);
            if e.mods.ctrl {
                s.scale = (s.scale + e.dy.signum() * 0.1).clamp(0.7, 2.);
            } else {
                let scale = s.scale;
                if let Some(p) = s.active() {
                    p.scroll(e, scale);
                }
            }
            true
        });
    if frame {
        shell = shell.border(1., Color::srgb(if focus { 0x63bca5 } else { 0x314048 }));
    }
    shell.child(
        p.render((w - 12.).max(1.), (h - 12.).max(1.), scale, focus)
            .absolute(6., 6.),
    )
}
fn view(s: &State, cx: &mut Cx<State>) -> El {
    s.draws.set(s.draws.get() + 1);
    let (w, h) = cx.window_size();
    let mut tabs = s.tabs.borrow_mut();
    let mut bar = row()
        .size(w, BAR)
        .items_center()
        .px(6.)
        .gap(4.)
        .fill(Color::srgb(0x10161b));
    for i in 0..tabs.len() {
        bar = bar.child(
            button(
                format!("  {:02}   PowerShell", i + 1),
                i == s.current && !s.reading,
            )
            .key(format!("tab-{i}"))
            .on_press(move |s: &mut State| s.select(i)),
        );
    }
    bar = bar.child(button("＋", false).on_press(|s: &mut State| s.spawn(true)));
    if w > tabs.len() as f32 * 129. + 412. {
        let hint = if s.prefix {
            "TAB    H / L / N"
        } else {
            "LUMEN   /   RUNE"
        };
        bar = bar
            .child(el().grow(1.))
            .child(label(hint, if s.prefix { ACCENT } else { DIM }, 11.))
            .child(button("浮窗   Alt F", false).on_press(|s: &mut State| s.toggle()))
            .child(
                button(
                    if s.reading {
                        "终端   Esc"
                    } else {
                        "阅读   Ctrl ⇧ M"
                    },
                    s.reading,
                )
                .on_press(|s: &mut State| s.reading = !s.reading),
            );
    }
    let main = col()
        .key("screen")
        .size(w, h)
        .fill(Color::srgb(BG))
        .child(bar);
    if s.reading {
        let doc = Markdown::new(s.conf.document.clone())
            .selectable(true)
            .build(&Kit::neutral(true));
        let pad = ((w - 900.) / 2.).clamp(22., 320.);
        return main.child(
            col()
                .size(w, h - BAR)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .px(pad)
                .py(24.)
                .child(doc),
        );
    }
    let Some(t) = tabs.get_mut(s.current) else {
        return main;
    };
    let foot = 20.;
    let h = h - foot;
    let n = t.tiles.len();
    let mut body = el().size(w, h - BAR).clip_rounded(0.);
    let width = (w / n.max(1) as f32).floor();
    for (i, p) in t.tiles.iter_mut().enumerate() {
        body = body.child(pane(
            p,
            width * i as f32,
            0.,
            width,
            h - BAR,
            s.scale,
            !t.floating && i == t.tile,
            n > 1,
        ));
    }
    if t.floating
        && let Some(p) = t.floats.get_mut(t.float)
    {
        let (pw, ph) = ((w * 0.77).round(), ((h - BAR) * 0.75).round());
        let (x, y) = (((w - pw) * 0.5).round(), ((h - BAR - ph) * 0.5).round());
        body = body
            .child(
                el().absolute(0., 0.)
                    .size(w, h - BAR)
                    .fill(Color::srgba_u8(3, 8, 12, 125))
                    .on_press(|s: &mut State| s.toggle()),
            )
            .child(pane(p, x, y, pw, ph, s.scale, true, true));
    }
    let layer = if t.floating {
        format!("浮窗  {}/{}", t.float + 1, t.floats.len())
    } else {
        format!("分屏  {}/{}", t.tile + 1, n)
    };
    let size = t
        .active()
        .map(|p| {
            format!(
                "{} × {}     {:.0}%",
                p.core.cols,
                p.core.rows,
                s.scale * 100.
            )
        })
        .unwrap_or_default();
    let mut status = row()
        .size(w, foot)
        .px(10.)
        .items_center()
        .gap(18.)
        .fill(Color::srgb(0x10161b))
        .child(label(layer, ACCENT, 11.));
    if w >= 720. {
        status = status.child(label(
            "Alt N   新建     ·     Alt H / L   切换     ·     Ctrl T   标签页",
            DIM,
            11.,
        ));
    }
    main.child(body)
        .child(status.child(el().grow(1.)).child(label(size, DIM, 11.)))
}
fn main() {
    rune::run(AppSpec::<State> {
        setup: Some(setup),
        poll: Some(poll),
        on_key: Some(on_key),
        min_size: Some((460., 260.)),
        families: ("Segoe UI, Microsoft YaHei UI", "Consolas"),
        ..AppSpec::new("Lumen  /  Rune", (1440., 920.), State::new, view)
    });
}

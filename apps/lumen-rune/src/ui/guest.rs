//! An isolated, data-only panel. Nothing from a guest becomes a URI,
//! executable, arbitrary Markdown, host path, or terminal input.
use super::*;
use lumen_plugin_host::gui::{self, Action, Widget};
use std::{collections::BTreeMap, fs, path::PathBuf, sync::mpsc};

type Raw = Vec<((usize, usize), u32, u32, Vec<u8>)>;
type Decoded = Result<(gui::View, Raw), String>;
fn decode(path: &std::path::Path) -> Decoded {
    let doc = gui::load(path)?;
    let mut raw = Vec::new();
    for (i, page) in doc.pages.iter().enumerate() {
        for (j, item) in page.body.iter().enumerate() {
            if let Widget::Image { png } = item {
                let pic = lumen_media::media::widget_png(png)?;
                raw.push(((i, j), pic.width(), pic.height(), pic.into_raw()));
            }
        }
    }
    Ok((doc, raw))
}
pub(crate) struct Guest {
    path: PathBuf,
    pending: Option<mpsc::Receiver<Decoded>>,
    pub doc: Option<gui::View>,
    pub images: BTreeMap<(usize, usize), rune::Image>,
    pub page: usize,
    pub query: String,
    status: String,
    closing: bool,
}
impl Guest {
    pub fn open(path: PathBuf, wake: Waker) -> Self {
        let (tx, rx) = mpsc::sync_channel(1);
        let source = path.clone();
        std::thread::spawn(move || {
            let _ = tx.send(decode(&source));
            wake();
        });
        Self {
            path,
            pending: Some(rx),
            doc: None,
            images: BTreeMap::new(),
            page: 0,
            query: String::new(),
            status: "载入界面…".into(),
            closing: false,
        }
    }
    pub fn poll(&mut self, wake: Waker) -> bool {
        let Some(rx) = &self.pending else {
            return false;
        };
        let reply = match rx.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(_) => Err("读取失败".into()),
        };
        self.pending = None;
        if self.closing {
            return true;
        }
        match reply {
            Ok((doc, pics)) => {
                let cache = rune::ImageCache::new(wake);
                for (key, w, h, rgba) in pics {
                    self.images.insert(key, cache.rgba(w, h, rgba));
                }
                self.doc = Some(doc);
            }
            Err(e) => self.status = format!("无法显示插件 · {e}"),
        }
        let _ = fs::File::create_new(self.path.with_extension("ack"));
        true
    }
    fn page(&self) -> Option<&gui::Page> {
        self.doc.as_ref()?.pages.get(self.page)
    }
    fn select(&mut self, index: usize) {
        if let Some(d) = &self.doc {
            self.page = index % d.pages.len();
            self.query.clear();
        }
    }
    fn act(&mut self, a: Action) {
        match a {
            Action::Next => self.select(self.page + 1),
            Action::Previous => {
                if let Some(d) = &self.doc {
                    self.select(self.page + d.pages.len() - 1)
                }
            }
            Action::Reset => self.query.clear(),
            Action::Close => {
                let file = self.path.with_extension("done");
                if fs::File::create_new(&file).is_ok() || file.exists() {
                    self.closing = true;
                } else {
                    self.status = "无法关闭插件，请关闭窗格".into();
                    self.doc = None;
                }
            }
        }
    }
    pub fn append(&mut self, input: &str) {
        if self
            .page()
            .is_some_and(|p| p.body.iter().any(|x| matches!(x, Widget::Input { .. })))
        {
            let room = 128 - self.query.chars().count();
            self.query
                .extend(input.chars().filter(|c| !c.is_control()).take(room));
        }
    }
    pub fn key(&mut self, e: &KeyEvent) {
        match &e.key {
            Key::Escape => self.act(Action::Close),
            Key::Tab if e.mods.shift => self.act(Action::Previous),
            Key::Left => self.act(Action::Previous),
            Key::Tab | Key::Right => self.act(Action::Next),
            Key::Backspace => {
                self.query.pop();
            }
            Key::Text(t) if !e.mods.ctrl && !e.mods.alt && !e.mods.cmd => self.append(t),
            _ => {}
        }
    }
    pub fn count(&self) -> usize {
        let q = self.query.to_lowercase();
        self.page().map_or(0, |p| {
            p.body
                .iter()
                .map(|w| match w {
                    Widget::List { items } => items
                        .iter()
                        .filter(|v| v.to_lowercase().contains(&q))
                        .count(),
                    Widget::Table { rows, .. } => {
                        rows.iter().filter(|r| matches_row(r, &q)).count()
                    }
                    _ => 0,
                })
                .sum()
        })
    }
}
fn matches_row(row: &[String], q: &str) -> bool {
    q.is_empty() || row.iter().any(|v| v.to_lowercase().contains(q))
}
fn target(s: &mut State, id: Id) -> Option<&mut Guest> {
    s.focus(id);
    s.panes.get_mut().get_mut(&id)?.guest.as_mut()
}
fn action(id: Id, name: &str, a: Action) -> El {
    interactive(
        row()
            .h(31.)
            .radius(6.)
            .px(12.)
            .items_center()
            .fill(c(EDGE))
            .child(label(name, TXT, 13.)),
    )
    .on_press(move |s: &mut State| {
        if let Some(g) = target(s, id) {
            g.act(a)
        }
    })
}
fn cells(values: &[String], width: f32, head: bool) -> El {
    let mut r = row()
        .w_full()
        .items_center()
        .py(7.)
        .fill(c(if head { EDGE } else { WELL }));
    for v in values {
        r = r.child(col().w(width / values.len() as f32).px(9.).child(label(
            v,
            if head { TXT } else { MID },
            13.,
        )));
    }
    r
}
pub fn pane(s: &State, id: Id, g: &Guest, r: Rect, focus: bool) -> El {
    let a = accent(s);
    let width = (r.w - 40.).max(1.);
    let dim = if focus { a } else { EDGE };
    let mut root = col()
        .key(format!("guest-{id}"))
        .absolute(r.x, r.y)
        .size(r.w, r.h)
        .fill(c(BASE))
        .clip_rounded(6.)
        .border(1., c(dim))
        .on_press(move |s: &mut State| s.focus(id));
    let title = g.doc.as_ref().map_or("插件视图", |v| v.title.as_str());
    root = root.child(
        row()
            .w_full()
            .h(48.)
            .px(15.)
            .gap(10.)
            .fill(c(PANEL))
            .items_center()
            .child(glyph(&STACK, dim))
            .child(label(title, TXT, 16.))
            .child(spacer())
            .child(label("受限 GUI", MID, 12.))
            .child(action(id, "Esc  关闭", Action::Close)),
    );
    let Some(doc) = &g.doc else {
        return root.child(label(&g.status, MID, 14.));
    };
    let mut content = col().w_full().gap(13.);
    if doc.pages.len() > 1 {
        let mut tabs = row().w_full().items_center().gap(6.);
        for (i, p) in doc.pages.iter().enumerate() {
            tabs = tabs.child(
                interactive(
                    row()
                        .items_center()
                        .h(32.)
                        .px(12.)
                        .radius(6.)
                        .fill(c(if i == g.page { 0x293c44 } else { PANEL }))
                        .child(label(&p.name, if i == g.page { a } else { MID }, 14.)),
                )
                .on_press(move |s: &mut State| {
                    if let Some(g) = target(s, id) {
                        g.select(i)
                    }
                }),
            );
        }
        content = content.child(tabs.child(spacer()).child(label("Tab   切换", MUTED, 12.)));
    }
    let q = g.query.to_lowercase();
    for (j, item) in doc.pages[g.page].body.iter().enumerate() {
        let element = match item {
            Widget::Text { value } => label(value, TXT, 15.),
            Widget::Math { tex } => rune::memo(
                format!("math-{id}-{j}"),
                (tex.clone(), s.math_version),
                || {
                    col()
                        .w_full()
                        .radius(8.)
                        .py(8.)
                        .px(14.)
                        .fill(c(PANEL))
                        .child(Markdown::new(format!("$$\n{tex}\n$$")).build(&Kit::neutral(true)))
                },
            ),
            Widget::Image { .. } => {
                let img = &g.images[&(g.page, j)];
                let [w, h] = img.size().unwrap_or([1, 1]);
                let paint_width = width.min(w as f32);
                row().w_full().child(
                    el().size(paint_width, paint_width * h as f32 / w.max(1) as f32)
                        .pixels(img.pixels())
                        .radius(6.),
                )
            }
            Widget::Table { columns, rows } => {
                let mut t = col()
                    .w_full()
                    .radius(6.)
                    .gap(1.)
                    .child(cells(columns, width, true));
                for r in rows.iter().filter(|r| matches_row(r, &q)) {
                    t = t.child(cells(r, width, false));
                }
                t
            }
            Widget::List { items } => {
                let mut l = col().w_full().gap(5.);
                for v in items.iter().filter(|v| v.to_lowercase().contains(&q)) {
                    l = l.child(
                        row()
                            .gap(8.)
                            .child(label("•", a, 14.))
                            .child(label(v, TXT, 14.)),
                    );
                }
                l
            }
            Widget::Input { placeholder } => row()
                .w_full()
                .items_center()
                .gap(9.)
                .h(39.)
                .px(12.)
                .radius(7.)
                .border(1., c(dim))
                .fill(c(WELL))
                .child(label(
                    if g.query.is_empty() {
                        placeholder
                    } else {
                        &g.query
                    },
                    if g.query.is_empty() { MUTED } else { TXT },
                    14.,
                ))
                .child(spacer())
                .child(label(format!("{} 项", g.count()), MID, 12.)),
            Widget::Button { label, action: a } => row().child(action(id, label, *a)),
        };
        content = content.child(element);
    }
    root.child(
        col()
            .key(format!("plugin-{id}-{}", g.page))
            .w_full()
            .h((r.h - 48.).max(1.))
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .px(20.)
            .py(15.)
            .child(content),
    )
}

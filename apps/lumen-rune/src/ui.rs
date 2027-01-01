//! Compact native shell. UI elements have stable keys so a tab exit cannot
//! retarget an outstanding press to the next shell.
pub(crate) mod guest;
mod plugins;
use super::*;
use crate::{preferences::COLORS, surface::BG};
use lumen_core::layout::Rect;
use placement::Handle;
use rune::{
    Color, Cursor, Cx, El, Icon, ScrollSpec, TextStyle, WheelEvent, col, el, icon, row, text,
};
use rune_kit::{Kit, Markdown};
pub(crate) const BAR: f32 = 40.;
pub(crate) const FOOT: f32 = 24.;
const BASE: u32 = 0x101419;
const PANEL: u32 = 0x191f26;
const WELL: u32 = 0x11171d;
const EDGE: u32 = 0x303942;
const TXT: u32 = 0xe3e9ee;
const MID: u32 = 0xa9b5c1;
const MUTED: u32 = 0x8898a9;

macro_rules! glyph{
    ($name:ident,$d:literal)=>{static $name:Icon=Icon{name:stringify!($name),view:24.,
        body:concat!(r#"<path fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" d=""#,$d,r#""/>"#)};};
}
// The prompt and star of the launcher, tinted with the user's accent.
static LOGO: Icon = Icon {
    name: "LOGO",
    view: 24.,
    body: r#"<path fill="none" stroke="currentColor" stroke-width="3.1" stroke-linecap="round" stroke-linejoin="round" d="M3 5.5 10 12 3 18.5M13 18.5h8"/><path fill="currentColor" d="M17.5 1.5C18.4 6 19 6.6 23.5 7.5 19 8.4 18.4 9 17.5 13.5 16.6 9 16 8.4 11.5 7.5 16 6.6 16.6 6 17.5 1.5Z"/>"#,
};
glyph!(TERM, "M4 6l6 6-6 6m8 0h8");
glyph!(PLUS, "M5 12h14M12 5v14");
glyph!(SPLIT, "M3 4h18v16H3zM12 4v16");
glyph!(STACK, "M3 4h18v16H3zM3 12h18");
glyph!(FLOAT, "M17 7V4H3v12h4m1-7h13v11H8z");
glyph!(
    BOOK,
    "M12 6v15c-2-2-6-3-10-2V4c4-1 8 0 10 2 2-2 6-3 10-2v15c-4-1-8 0-10 2"
);
glyph!(
    SET,
    "M3 6h4m4 0h10M3 12h11m4 0h3M3 18h5m4 0h9M11 6a2 2 0 1 1-4 0 2 2 0 1 1 4 0M18 12a2 2 0 1 1-4 0 2 2 0 1 1 4 0M12 18a2 2 0 1 1-4 0 2 2 0 1 1 4 0"
);
glyph!(X, "M6 6l12 12M18 6 6 18");
glyph!(DOWN, "M6 9l6 6 6-6");
glyph!(BACK, "M20 12H4m7-7-7 7 7 7");
glyph!(FORWARD, "M4 12h16m-7-7 7 7-7 7");
glyph!(CHECK, "M5 12l4 4 10-10");
glyph!(EXPAND, "M9 4H4v5m11-5h5v5M4 15v5h5m11-5v5h-5");
glyph!(SAVE, "M4 4h13l3 3v13H4zM8 4v6h8V4M8 20v-6h8v6");
glyph!(OPEN, "M4 18h16l2-10H11L9 5H3z");
fn c(rgb: u32) -> Color {
    Color::srgb(rgb)
}
fn label(value: impl Into<String>, color: u32, size: f32) -> El {
    text(value.into())
        .font(TextStyle::new(size, 500.))
        .color(c(color))
}
fn glyph(i: &'static Icon, color: u32) -> El {
    icon(i, 16.).color(c(color))
}
fn spacer() -> El {
    el().grow(1.)
}
fn line() -> El {
    el().w_full().h(1.).fill(c(EDGE))
}
fn divider() -> El {
    el().size(1., 15.).fill(c(EDGE))
}
fn interactive(btn: El) -> El {
    btn.cursor(Cursor::Pointer).hover_fill(c(0x303b46))
}
fn tool(i: &'static Icon, name: &str, ink: u32) -> El {
    let mut b = row()
        .items_center()
        .h(28.)
        .px(8.)
        .gap(6.)
        .radius(6.)
        .child(glyph(i, ink));
    if !name.is_empty() {
        b = b.child(label(name, ink, 12.));
    }
    interactive(b)
}
fn accent(s: &State) -> u32 {
    COLORS[s.prefs.display.accent].0
}
pub(super) fn tab_range(w: f32, len: usize, active: usize) -> std::ops::Range<usize> {
    let room = w - if w >= 850. { 496. } else { 276. };
    let count = ((room / 148.).floor() as usize).max(1).min(len);
    let start = active.saturating_sub(count / 2).min(len - count);
    start..start + count
}
fn mode_bar(s: &State, w: f32, h: f32) -> El {
    let locked = s.mode == Mode::Locked;
    let (name, hint) = s.mode.hint(
        s.tabs.get(s.current).is_some_and(|t| t.ws.focused_float()),
        w > 850.,
    );
    let a = if locked { 0xf5c07b } else { accent(s) };
    let exit = if locked {
        "Ctrl G  退出"
    } else {
        "Esc  返回"
    };
    row()
        .size(w, h)
        .px(10.)
        .gap(10.)
        .items_center()
        .fill(c(BASE))
        .child(
            row()
                .h(19.)
                .px(7.)
                .radius(4.)
                .items_center()
                .fill(c(a))
                .child(label(name, WELL, 11.)),
        )
        .child(label(hint, TXT, 11.))
        .child(spacer())
        .child(
            interactive(
                row()
                    .px(6.)
                    .h(20.)
                    .radius(4.)
                    .items_center()
                    .child(label(exit, a, 11.)),
            )
            .on_press(|s: &mut State| s.mode = Mode::Normal),
        )
}
fn header(s: &State, w: f32) -> El {
    if s.mode != Mode::Normal && (s.reading || !s.prefs.display.status) {
        return mode_bar(s, w, BAR);
    }
    let a = accent(s);
    let wide = w >= 850.;
    let mut bar = row()
        .size(w, BAR)
        .items_center()
        .px(10.)
        .gap(4.)
        .fill(c(BASE))
        .child(icon(&LOGO, 21.).color(c(a)));
    if wide {
        bar = bar.child(label("Lumen", TXT, 14.)).child(el().w(9.));
    }
    bar = bar.child(divider()).child(el().w(5.));
    for i in tab_range(w, s.tabs.len(), s.current) {
        let selected = i == s.current;
        let id = s.tabs[i].tile;
        let ink = if selected { a } else { MUTED };
        let tab = row()
            .key(format!("tab-{id}"))
            .size(142., 30.)
            .radius(6.)
            .px(10.)
            .gap(8.)
            .items_center()
            .fill(c(if selected { 0x242d36 } else { BASE }))
            .child(glyph(&TERM, ink))
            .child(label(
                s.tabs[i].ws.name.chars().take(10).collect::<String>(),
                if selected { TXT } else { MID },
                12.5,
            ))
            .child(spacer())
            .child(label(format!("{:02}", i + 1), ink, 11.));
        bar = bar.child(interactive(tab).on_press(move |s: &mut State| {
            if let Some(index) = s.tabs.iter().position(|t| t.tile == id) {
                s.select(index);
            }
        }));
    }
    let t = s.tabs.get(s.current);
    let floating = t.is_some_and(|t| t.ws.focused_float());
    let names = |name: &'static str| if wide { name } else { "" };
    bar = bar
        .child(tool(&PLUS, "", MID).on_press(|s: &mut State| s.spawn(true, Axis::Vertical)))
        .child(spacer());
    bar.child(tool(&SPLIT, names("分屏"), MID).on_press(|s: &mut State| s.split(Axis::Vertical)))
        .child(
            tool(&FLOAT, names("浮窗"), if floating { a } else { MID }).on_press(
                |s: &mut State, tx: &mut Tx| {
                    tx.instant();
                    s.toggle()
                },
            ),
        )
        .child(
            tool(
                &BOOK,
                names(if s.reading { "终端" } else { "阅读" }),
                if s.reading { a } else { MID },
            )
            .on_press(|s: &mut State| s.toggle_reading()),
        )
        .child(divider())
        .child(
            tool(&SET, "设置", TXT)
                .key("settings")
                .on_press(|s: &mut State| s.open(Panel::Display)),
        )
        .on_wheel(|s: &mut State, e: WheelEvent, _: &mut Tx| {
            if s.panel == Panel::Closed && e.dy != 0. && !e.cancelled && s.tabs.len() > 1 {
                s.change(if e.dy > 0. { -1 } else { 1 });
            }
            true
        })
}
fn pane(s: &State, p: &mut Terminal, r: Rect, focus: bool, border: bool) -> El {
    let id = p.id;
    if let Some(g) = &p.guest {
        return guest::pane(s, id, g, r, focus);
    }
    let mut shell = el()
        .key(format!("term-{id}"))
        .transition(rune::Transition::none())
        .absolute(r.x, r.y)
        .size(r.w, r.h)
        .fill(c(BG))
        .clip_rounded(if border { 6. } else { 0. })
        .cursor(Cursor::Text)
        .on_drag(move |s: &mut State, d: &mut rune::Drag, tx: &mut Tx| {
            if s.panel != Panel::Closed || s.reading {
                return;
            }
            tx.instant();
            if d.phase == rune::Phase::Down {
                s.focus(id);
            }
            if let Some(pane) = s.panes.get_mut().get_mut(&id) {
                pane.pointer(d, s.prefs.display.scale);
            }
        })
        .on_wheel(move |s: &mut State, e: WheelEvent, tx: &mut Tx| {
            if s.panel != Panel::Closed {
                return true;
            }
            tx.instant();
            if e.cancelled {
                if let Some(p) = s.panes.get_mut().get_mut(&id) {
                    p.scroll(e, s.prefs.display.scale, s.prefs.display.lines);
                }
                return true;
            }
            let focused = s.id() == Some(id);
            if !focused {
                s.focus(id);
            }
            if e.mods.ctrl {
                if e.dy != 0. {
                    s.zoom(e.dy.signum() as i8);
                }
            } else {
                let d = &s.prefs.display;
                let (scale, lines) = (d.scale, d.lines);
                if let Some(p) = s.active() {
                    p.scroll(e, scale, lines);
                    // A TUI will send its new content back through the PTY.
                    // Do not present an extra frame containing the old text.
                    if focused && p.frame_current() {
                        tx.live_only();
                    }
                }
            }
            true
        });
    if border {
        shell = shell.border(1., c(if focus { accent(s) } else { EDGE }));
    }
    let scale = s.prefs.display.scale;
    let family = s.prefs.family();
    let input = focus && s.panel == Panel::Closed && !s.reading;
    let mut screen = p.render(
        (r.w - 12.).max(1.),
        (r.h - 12.).max(1.),
        scale,
        input,
        family,
    );
    if input && let Some(mark) = s.ime.overlay(id, &p.core, scale, family) {
        screen = screen.child(mark);
    }
    shell.child(screen.absolute(6., 6.))
}
fn status(s: &State, t: &Tab, p: &Terminal, w: f32) -> El {
    if s.mode != Mode::Normal {
        return mode_bar(s, w, FOOT);
    }
    let a = accent(s);
    let mut f = row()
        .size(w, FOOT)
        .items_center()
        .px(13.)
        .gap(10.)
        .fill(c(BASE))
        .child(el().size(6., 6.).radius(3.).fill(c(a)))
        .child(label(
            if p.starting() {
                "启动中"
            } else if t.zoom {
                "聚焦"
            } else if t.ws.focused_float() {
                "浮窗"
            } else {
                "本地"
            },
            a,
            11.,
        ));
    if p.core.term.selection.is_some() {
        f = f
            .child(divider())
            .child(label("Ctrl Shift C  复制    Esc  取消", MID, 11.));
    } else if let Some(note) = s.note.as_ref().or(s.prefs.error.as_ref()) {
        f = f.child(label(note, 0xf5c07b, 11.));
    } else if s.editor_returns.contains_key(&p.id) {
        f = f
            .child(divider())
            .child(label("Space c o r  返回来源", MID, 11.));
    } else if p.core.presentation.capture_keys && w > 650. {
        f = f
            .child(divider())
            .child(label("Alt O  定位文件    Shift 拖选原文", MID, 11.));
    } else if w > 810. {
        f = f.child(divider());
        for (key, desc) in [
            (
                if p.alt_screen() {
                    "Ctrl Shift P"
                } else {
                    "Ctrl P"
                },
                "窗格",
            ),
            ("Ctrl T", "标签"),
            (
                if p.alt_screen() {
                    "Ctrl Shift H"
                } else {
                    "Ctrl H"
                },
                "移动",
            ),
            (
                if p.alt_screen() {
                    "Ctrl Shift N"
                } else {
                    "Ctrl N"
                },
                "缩放",
            ),
            ("Ctrl G", "透传"),
        ] {
            f = f
                .child(label(key, MID, 11.))
                .child(label(desc, MUTED, 11.))
                .child(el().w(3.));
        }
    }
    f.child(spacer())
        .child(label(
            format!("{} × {}", p.core.cols, p.core.rows),
            MID,
            11.,
        ))
        .child(divider())
        .child(label("UTF-8", MUTED, 11.))
        .child(
            interactive(row().px(6.).h(20.).radius(4.).items_center().child(label(
                format!("{:.0}%", s.prefs.display.scale * 100.),
                a,
                11.,
            )))
            .on_press(|s: &mut State| s.open(Panel::Display)),
        )
}
fn float_name(p: &Terminal) -> String {
    let title = p.core.title.trim();
    if title.is_empty() {
        return SHELL_LABEL.into();
    }
    let mut chars = title.chars().filter(|ch| !ch.is_control());
    let mut name: String = chars.by_ref().take(26).collect();
    if chars.next().is_some() {
        name.push('…');
    }
    name
}
fn float_handles(mut card: El, id: Id, r: Rect, size: placement::Size, front: bool) -> El {
    let handle = |name: &str, kind: Handle, cursor: Cursor, x: f32, y: f32, w: f32, h: f32| {
        el().key(format!("float-{id}-{name}"))
            .transition(rune::Transition::none())
            .absolute(x, y)
            .size(w.max(1.), h.max(1.))
            .cursor(cursor)
            .on_drag(move |s: &mut State, d: &mut rune::Drag, tx: &mut Tx| {
                if s.reading || s.panel != Panel::Closed {
                    return;
                }
                if d.phase == rune::Phase::Down {
                    s.cancel_prefix();
                    if s.id() != Some(id) {
                        s.ime.cancel();
                        s.mode = Mode::Normal;
                    }
                }
                if let Some(tab) = s.tabs.get_mut(s.current) {
                    tab.drag_float(id, kind, r, size, d);
                    tx.instant();
                }
            })
    };
    let (w, h) = (r.w, r.h);
    // Separate the move region from the collapse button and the text grid.
    card = card.child(handle(
        "title",
        Handle::Title,
        Cursor::Grab,
        5.,
        5.,
        w - if front { 88. } else { 10. },
        27.,
    ));
    for (name, x, y) in [
        ("w", -1, 0),
        ("e", 1, 0),
        ("n", 0, -1),
        ("s", 0, 1),
        ("nw", -1, -1),
        ("se", 1, 1),
        ("ne", 1, -1),
        ("sw", -1, 1),
    ] {
        let cursor = match (x, y) {
            (0, _) => Cursor::ResizeNs,
            (_, 0) => Cursor::ResizeEw,
            _ if x == y => Cursor::ResizeNwse,
            _ => Cursor::ResizeNesw,
        };
        let pad = if x * y == 0 { 5. } else { 10. };
        let (left, width) = match x {
            -1 => (0., pad),
            1 => (w - pad, pad),
            _ => (10., w - 20.),
        };
        let (top, height) = match y {
            -1 => (0., pad),
            1 => (h - pad, pad),
            _ => (10., h - 20.),
        };
        card = card.child(handle(
            name,
            Handle::Edge(x, y),
            cursor,
            left,
            top,
            width,
            height,
        ));
    }
    card
}
fn float_stack(
    s: &State,
    t: &Tab,
    panes: &mut std::collections::BTreeMap<Id, Terminal>,
    mut body: El,
    w: f32,
    h: f32,
) -> El {
    let count = t.ws.floats.len();
    let cards = placement::cards(t, (w, h));
    let free = t.ws.floats.iter().any(|f| f.positioned);
    let hidden = count - cards.len();
    body = body.child(
        el().key("float-scrim")
            .transition(rune::Transition::none())
            .absolute(0., 0.)
            .size(w, h)
            .fill(Color::srgba_u8(4, 8, 14, 117))
            .on_press(|s: &mut State, tx: &mut Tx| {
                tx.instant();
                s.toggle()
            }),
    );
    for (index, &(id, r)) in cards.iter().enumerate() {
        // Completely hidden cards don't need a terminal surface or hit targets.
        if cards[index + 1..].iter().any(|(_, above)| {
            above.x <= r.x
                && above.y <= r.y
                && above.x + above.w >= r.x + r.w
                && above.y + above.h >= r.y + r.h
        }) {
            continue;
        }
        let Some(p) = panes.get_mut(&id) else {
            continue;
        };
        let front = t.ws.focus == Some(id);
        let accent = if front { accent(s) } else { MID };
        let title = if r.w < 680. {
            "终端".into()
        } else {
            float_name(p)
        };
        let mut header = row()
            .h(32.)
            .w_full()
            .px(12.)
            .items_center()
            .gap(9.)
            .child(glyph(&TERM, accent))
            .child(label(format!("{id:02}"), accent, 11.))
            .child(divider())
            .child(label(title, if front { TXT } else { MID }, 12.))
            .child(spacer());
        if front {
            if count > 1 && r.w >= 680. {
                header = header
                    .child(label(format!("{count} 个浮窗"), MID, 11.))
                    .child(label("Alt H K   /   J L", MUTED, 11.))
                    .child(divider());
            }
            if r.w > 380. {
                header = header.child(label("Alt F", MUTED, 11.));
            }
            header = header.child(tool(&DOWN, "收起", TXT).on_press(
                |s: &mut State, tx: &mut Tx| {
                    tx.instant();
                    s.toggle()
                },
            ));
        } else if index == 0 && hidden > 0 && r.w >= 420. {
            header = header.child(label(format!("另有 {hidden} 个浮窗"), MID, 11.));
        }
        let mut card = col()
            .key(format!("float-{id}"))
            .transition(rune::Transition::none())
            .absolute(r.x, r.y)
            .size(r.w, r.h)
            .radius(8.)
            .border(1., c(if front { accent } else { 0x43525e }))
            .fill(c(if front {
                0x1e2c31
            } else if index % 2 == 0 {
                0x202932
            } else {
                0x1a222c
            }))
            .child(header);
        if front || free {
            card = card.child(pane(
                s,
                p,
                Rect {
                    x: 1.,
                    y: 32.,
                    w: r.w - 2.,
                    h: r.h - 33.,
                },
                front,
                false,
            ));
        } else {
            card = card
                .cursor(Cursor::Pointer)
                .hover_fill(c(0x2b3a45))
                .on_press(move |s: &mut State, tx: &mut Tx| {
                    tx.instant();
                    s.focus(id)
                });
        }
        if s.panel == Panel::Closed {
            card = float_handles(card, id, r, (w, h), front);
        }
        body = body.child(card);
    }
    body
}
fn terminal(s: &State, w: f32, h: f32) -> El {
    let mut panes = s.panes.borrow_mut();
    let Some(t) = s.tabs.get(s.current) else {
        return el();
    };
    let foot = if s.prefs.display.status { FOOT } else { 0. };
    let h = (h - foot).max(1.);
    if w > 0. && h > 1. {
        s.body_size.set((w, h));
    }
    let full = Rect { x: 0., y: 0., w, h };
    let mut rects = Vec::new();
    let mut dividers = Vec::new();
    if t.zoom {
        if let Some(id) = t.ws.focus {
            rects.push((id, full));
        }
    } else if let Some(tree) = &t.ws.tree {
        tree.layout(full, &mut rects, &mut |divider| dividers.push(divider));
    }
    let split = rects.len() > 1;
    let mut body = el().size(w, h).clip_rounded(0.);
    for (id, r) in rects {
        if let Some(p) = panes.get_mut(&id) {
            body = body.child(pane(s, p, r, t.ws.focus == Some(id), split));
        }
    }
    if !t.zoom && t.ws.focused_float() {
        body = float_stack(s, t, &mut panes, body, w, h);
    } else if s.panel == Panel::Closed {
        for divider in dividers {
            let r = divider.hit_rect(9.);
            let vertical = divider.axis == Axis::Vertical;
            body = body.child(
                el().key(format!("split-{}-{}", divider.before, divider.after))
                    .transition(rune::Transition::none())
                    .absolute(r.x, r.y)
                    .size(r.w, r.h)
                    .cursor(if vertical {
                        Cursor::ResizeColumn
                    } else {
                        Cursor::ResizeRow
                    })
                    .hover_fill(Color::srgba_u8(113, 183, 223, 100))
                    .on_drag(move |s: &mut State, d: &mut rune::Drag, tx: &mut Tx| {
                        if d.phase == rune::Phase::Down {
                            d.data = divider.ratio;
                            return;
                        }
                        let Some(t) = s.tabs.get_mut(s.current) else {
                            return;
                        };
                        if t.zoom || t.ws.focused_float() || s.panel != Panel::Closed {
                            return;
                        }
                        let mut start = divider;
                        start.ratio = d.data;
                        let delta = if d.cancelled() {
                            0.
                        } else if vertical {
                            d.dx
                        } else {
                            d.dy
                        };
                        if let Some(tree) = &mut t.ws.tree {
                            tree.drag_divider(start, delta);
                            tx.instant();
                        }
                    }),
            );
        }
    }
    let mut content = col().child(body);
    if foot > 0.
        && let Some(p) = s.id().and_then(|id| panes.get(&id))
    {
        let key = (
            (
                p.core.cols,
                p.core.rows,
                p.starting(),
                t.zoom,
                t.ws.focused_float(),
            ),
            (w.to_bits(), s.prefs.display.scale.to_bits(), accent(s)),
            (
                p.core.term.selection.is_some(),
                p.core.presentation.capture_keys,
                s.editor_returns.contains_key(&p.id),
            ),
            (
                s.mode,
                p.alt_screen(),
                s.note.clone(),
                s.prefs.error.clone(),
            ),
        );
        content = content.child(rune::memo("status", key, || status(s, t, p, w)));
    }
    content
}
pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    s.draws.set(s.draws.get() + 1);
    let (w, h) = cx.window_size();
    #[cfg(windows)]
    if let Some(probe) = &s.probe {
        probe.size.set((w, h));
    }
    let header_version = (
        w.to_bits(),
        s.tabs.iter().map(|t| t.tile).collect::<Vec<_>>(),
        s.current,
        (s.mode, s.prefs.display.status),
        s.reading,
        s.tabs.get(s.current).is_some_and(|t| t.ws.focused_float()),
        accent(s),
    );
    let mut main = col().key("screen").size(w, h).fill(c(BG)).child(rune::memo(
        "chrome",
        header_version,
        || header(s, w),
    ));
    if s.reading {
        let pad = ((w - 900.) / 2.).clamp(22., 320.);
        let reader = &s.reader;
        let doc = rune::memo("document", (reader.version, s.math_version), || {
            if reader.pending {
                return label("正在读取当前缓冲区…", MID, 14.);
            }
            let images = reader.pictures.clone();
            Markdown::new(reader.pages[reader.page].clone())
                .images(move |src| images.get(src).cloned())
                .selectable(true)
                .build(&Kit::neutral(true))
        });
        let mut strip = row()
            .size(w, 34.)
            .px(pad)
            .items_center()
            .gap(12.)
            .fill(c(PANEL))
            .child(label(reader.title.clone(), TXT, 12.))
            .child(spacer());
        if reader.pages.len() > 1 && !reader.pending {
            strip = strip
                .child(tool(&BACK, "上一段", MID).on_press(|s: &mut State| s.reader.shift(false)))
                .child(label(
                    format!("{} / {}", reader.page + 1, reader.pages.len()),
                    TXT,
                    12.,
                ))
                .child(
                    tool(&FORWARD, "下一段", MID).on_press(|s: &mut State| s.reader.shift(true)),
                );
        }
        main = main.child(strip.child(label("Esc  返回", MID, 12.)));
        main = main.child(
            col()
                .key(format!("reader-{}", reader.version))
                .size(w, h - BAR - 34.)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .px(pad)
                .py(24.)
                .child(doc),
        );
    } else {
        main = main.child(terminal(s, w, h - BAR));
    }
    if s.panel != Panel::Closed {
        main = main
            .child(
                el().absolute(0., 0.)
                    .size(w, h)
                    .fill(Color::srgba_u8(4, 8, 13, 168))
                    .on_wheel(|_: &mut State, _: WheelEvent, _: &mut Tx| true)
                    .on_press(State::dismiss),
            )
            .child(settings(s, w, h));
    }
    main
}

fn button(name: &str) -> El {
    interactive(
        row()
            .items_center()
            .justify_center()
            .h(30.)
            .px(11.)
            .radius(6.)
            .fill(c(0x242c35))
            .child(label(name, TXT, 13.)),
    )
}
fn action(icon: &'static Icon, name: &str, key: &str, handle: fn(&mut State)) -> El {
    interactive(
        row()
            .h(40.)
            .w_full()
            .px(12.)
            .gap(12.)
            .radius(6.)
            .fill(c(0x212932))
            .items_center()
            .child(glyph(icon, MID))
            .child(label(name, TXT, 13.))
            .child(spacer())
            .child(label(key, MUTED, 12.)),
    )
    .on_press(handle)
}
fn control(name: &str, item: El) -> El {
    row()
        .items_center()
        .w_full()
        .h(44.)
        .child(label(name, TXT, 13.5))
        .child(spacer())
        .child(item)
}
fn stepper(value: String, reset: fn(&mut State, i8)) -> El {
    row()
        .gap(2.)
        .items_center()
        .child(button("−").on_press(move |s: &mut State| reset(s, -1)))
        .child(
            button(&value)
                .w(69.)
                .on_press(move |s: &mut State| reset(s, 0)),
        )
        .child(button("+").on_press(move |s: &mut State| reset(s, 1)))
}
fn switch(on: bool, a: u32) -> El {
    el().size(36., 20.)
        .radius(10.)
        .fill(c(if on { a } else { 0x3b4550 }))
        .cursor(Cursor::Pointer)
        .child(
            el().absolute(if on { 18. } else { 3. }, 3.)
                .size(14., 14.)
                .radius(7.)
                .fill(c(if on { WELL } else { TXT })),
        )
}
fn display(s: &State) -> El {
    let a = accent(s);
    let d = &s.prefs.display;
    let family = s.prefs.family();
    let mut swatches = row().items_center().gap(12.);
    swatches = swatches.child(label(COLORS[d.accent].1, MID, 12.));
    for (i, (color, _)) in COLORS.iter().enumerate() {
        let mut pick = el()
            .size(22., 22.)
            .radius(11.)
            .center()
            .cursor(Cursor::Pointer)
            .fill(c(*color));
        if d.accent == i {
            pick = pick.child(glyph(&CHECK, WELL));
        }
        swatches = swatches.child(pick.on_press(move |s: &mut State| {
            s.prefs.display.accent = i;
            s.prefs.save();
        }));
    }
    let sample = row()
        .w_full()
        .h(62.)
        .items_center()
        .px(16.)
        .gap(12.)
        .radius(8.)
        .fill(c(WELL))
        .border(1., c(EDGE))
        .child(glyph(&TERM, a))
        .child(
            text("中文排版")
                .font(
                    TextStyle::new((16. * d.scale).clamp(12., 22.), 500.)
                        .family(rune::Family::Named(family)),
                )
                .color(c(TXT)),
        )
        .child(
            text("Lumen  /  Aa 0123")
                .font(TextStyle::new((15. * d.scale).clamp(11., 20.), 400.).mono())
                .color(c(MID)),
        )
        .child(el().size(2., 18.).fill(c(a)));
    let name = if d.chinese_font.is_empty() {
        "自动选择"
    } else {
        d.chinese_font.as_str()
    };
    let picker = interactive(
        row()
            .items_center()
            .px(11.)
            .gap(15.)
            .h(30.)
            .radius(6.)
            .fill(c(0x242c35))
            .child(label(name.chars().take(26).collect::<String>(), TXT, 12.5))
            .child(glyph(&DOWN, MID)),
    )
    .on_press(|s: &mut State| s.open(Panel::Fonts));
    col()
        .w_full()
        .gap(2.)
        .child(sample)
        .child(el().h(6.))
        .child(control(
            "显示缩放",
            stepper(format!("{:.0}%", d.scale * 100.), State::zoom),
        ))
        .child(control("中文字体", picker))
        .child(control("强调色", swatches))
        .child(line())
        .child(control(
            "终端每格行数  ·  TUI 自行控制",
            stepper(d.lines.to_string(), |s, step| {
                let d = &mut s.prefs.display;
                d.lines = if step == 0 {
                    3
                } else {
                    d.lines.saturating_add_signed(step)
                };
                s.prefs.save();
            }),
        ))
        .child(control(
            "显示状态栏",
            switch(d.status, a).on_press(|s: &mut State| {
                s.prefs.display.status = !s.prefs.display.status;
                s.prefs.save();
            }),
        ))
        .child(control(
            "低延迟  ·  关闭垂直同步，重启生效",
            switch(d.low_latency, a).on_press(|s: &mut State| {
                s.prefs.display.low_latency = !s.prefs.display.low_latency;
                s.prefs.save();
            }),
        ))
}
fn settings(s: &State, w: f32, h: f32) -> El {
    let a = accent(s);
    let width = (w - 32.).min(548.);
    let height = (h - 32.).min(if s.panel.modal() {
        198.
    } else if s.panel == Panel::Plugins {
        792.
    } else {
        544.
    });
    let mut card = col()
        .key("panel")
        .absolute(((w - width) * 0.5).floor(), ((h - height) * 0.45).floor())
        .size(width, height)
        .radius(14.)
        .fill(c(PANEL))
        .border(1., c(0x384451))
        .shadow(16., 32., Color::srgba_u8(0, 0, 0, 130));
    let close = tool(&X, "", MID).on_press(|s: &mut State| s.open(Panel::Closed));
    if s.panel == Panel::CopyFailed {
        return card
            .px(24.)
            .py(22.)
            .gap(14.)
            .child(label("复制未完成", TXT, 18.))
            .child(label("部分原文已不可用，剪贴板保持不变。", MID, 14.))
            .child(label("请滚动到对应回复后重试，或缩小选区。", MID, 13.))
            .child(spacer())
            .child(button("知道了").on_press(State::dismiss));
    }
    if s.panel.confirmation() {
        let (title, action) = if s.panel == Panel::Quit {
            (
                format!("退出 Lumen 并关闭全部 {} 个会话？", s.panes.borrow().len()),
                "退出 Lumen",
            )
        } else if let Panel::CloseTab(id) = s.panel {
            let count = s
                .tabs
                .iter()
                .find(|t| t.ws.ids().contains(&id))
                .map_or(0, |t| t.ws.ids().len());
            (format!("关闭整个标签及其中的 {count} 个会话？"), "关闭标签")
        } else {
            ("关闭当前窗格？".to_owned(), "关闭窗格")
        };
        return card
            .px(24.)
            .py(22.)
            .gap(14.)
            .child(label(title, TXT, 18.))
            .child(label(
                "正在运行的进程会退出，未保存的内容可能丢失。",
                MID,
                13.,
            ))
            .child(label("Esc 取消    Enter 确认", MID, 12.))
            .child(spacer())
            .child(
                row()
                    .w_full()
                    .gap(12.)
                    .child(spacer())
                    .child(button("取消").on_press(State::dismiss))
                    .child(button(action).on_press(State::accept)),
            );
    }
    let header = row()
        .w_full()
        .items_center()
        .h(58.)
        .px(21.)
        .gap(12.)
        .child(glyph(&SET, a))
        .child(label("设置", TXT, 17.))
        .child(spacer())
        .child(label("LUMEN    /    RUNE", MUTED, 10.5))
        .child(close);
    card = card.child(header);
    if s.panel == Panel::Fonts {
        let mut choices = col().w_full().gap(3.).px(16.).py(10.);
        let mut names = vec![""];
        if let Some(installed) = s.prefs.fonts {
            names.extend_from_slice(installed);
        }
        for name in names {
            let active = s.prefs.display.chinese_font == name;
            let font = if name.is_empty() {
                crate::surface::DEFAULT_FONT
            } else {
                name
            };
            let mut item = row()
                .w_full()
                .h(38.)
                .radius(6.)
                .items_center()
                .px(14.)
                .gap(14.)
                .child(label(
                    if name.is_empty() {
                        "自动选择"
                    } else {
                        name
                    },
                    if active { a } else { TXT },
                    13.,
                ))
                .child(spacer())
                .child(
                    text("中文预览")
                        .font(TextStyle::new(15., 400.).family(rune::Family::Named(font)))
                        .color(c(MID)),
                );
            if active {
                item = item.fill(c(0x27333b)).child(glyph(&CHECK, a));
            }
            choices = choices.child(interactive(item).on_press(move |s: &mut State| {
                s.prefs.display.chinese_font = name.to_owned();
                s.prefs.save();
                s.open(Panel::Display);
            }));
        }
        return card
            .child(
                row().px(16.).h(38.).child(
                    tool(&BACK, "中文字体", a).on_press(|s: &mut State| s.open(Panel::Display)),
                ),
            )
            .child(line())
            .child(
                col()
                    .w_full()
                    .h(height - 99.)
                    .scroll(ScrollSpec {
                        stick_bottom: false,
                    })
                    .child(choices),
            );
    }
    let mut nav = row().w_full().px(20.).gap(8.).h(40.);
    for (name, mode) in [
        ("外观与交互", Panel::Display),
        ("窗口与布局", Panel::Layout),
        ("插件", Panel::Plugins),
    ] {
        let active = s.panel == mode;
        nav = nav.child(
            interactive(
                row()
                    .items_center()
                    .h(29.)
                    .px(12.)
                    .radius(6.)
                    .fill(c(if active { 0x2a343f } else { PANEL }))
                    .child(label(name, if active { a } else { MID }, 13.)),
            )
            .on_press(move |s: &mut State| s.open(mode)),
        );
    }
    let content = if s.panel == Panel::Plugins {
        plugins::content(s)
    } else if s.panel == Panel::Display {
        display(s)
    } else {
        col()
            .w_full()
            .gap(6.)
            .child(action(&SPLIT, "左右分屏", "Alt N", |s| {
                s.split(Axis::Vertical)
            }))
            .child(action(&STACK, "上下分屏", "Alt D", |s| {
                s.split(Axis::Horizontal)
            }))
            .child(action(&FLOAT, "显示或收起浮窗", "Alt F", State::toggle))
            .child(action(
                &TERM,
                "浮动与平铺互转",
                "Ctrl P → E",
                State::move_layer,
            ))
            .child(action(
                &EXPAND,
                "放大或还原当前窗格",
                "Alt Z",
                |s| {
                    if let Some(t) = s.tabs.get_mut(s.current) {
                        t.zoom = !t.zoom;
                    }
                    s.select(s.current);
                },
            ))
            .child(action(
                &SAVE,
                "保存当前布局",
                "Ctrl Shift S",
                State::save_layout,
            ))
            .child(action(
                &OPEN,
                "恢复已保存布局",
                "保留已有会话",
                State::load_layout,
            ))
            .child(control(
                "启动时恢复已保存布局",
                switch(s.prefs.display.restore_layout, a).on_press(|s: &mut State| {
                    s.prefs.display.restore_layout = !s.prefs.display.restore_layout;
                    s.prefs.save();
                }),
            ))
            .child(action(&STACK, "恢复浮窗叠放", "Ctrl H → 0", |s| {
                if let Some(t) = s.tabs.get_mut(s.current) {
                    t.restack();
                }
                s.select(s.current);
            }))
            .child(action(&X, "关闭当前窗格", "Ctrl P → X", |s| {
                if let Some(id) = s.id() {
                    s.open(Panel::Close(id));
                }
            }))
    };
    let note =
        s.prefs
            .error
            .as_deref()
            .or(s.note.as_deref())
            .unwrap_or(if s.panel == Panel::Plugins {
                "插件管理   ·   Esc 返回"
            } else if s.prefs.initial_latency != s.prefs.display.low_latency {
                "重启后应用显示模式"
            } else {
                "自动保存   ·   Esc 返回"
            });
    let mut bottom = row()
        .h(60.)
        .w_full()
        .px(22.)
        .gap(12.)
        .items_center()
        .child(label(note, MUTED, 12.))
        .child(spacer());
    if s.panel == Panel::Display {
        bottom = bottom.child(button("恢复默认").on_press(|s: &mut State| {
            s.prefs.display = Default::default();
            s.prefs.save();
        }));
    }
    bottom = bottom.child(
        row()
            .h(30.)
            .px(18.)
            .radius(6.)
            .fill(c(a))
            .cursor(Cursor::Pointer)
            .items_center()
            .child(label("完成", WELL, 13.))
            .on_press(|s: &mut State| s.open(Panel::Closed)),
    );
    card.child(nav)
        .child(line())
        .child(
            col()
                .key(if s.panel == Panel::Plugins {
                    "plugins"
                } else if s.panel == Panel::Layout {
                    "layout"
                } else {
                    "display"
                })
                .w_full()
                .h(height - 160.)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .px(24.)
                .py(14.)
                .child(content),
        )
        .child(line())
        .child(bottom)
}

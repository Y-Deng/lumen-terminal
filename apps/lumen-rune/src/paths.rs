//! Typst contours are painted in Rune's own scene and retained across scrolling.
//! Bitmaps remain reserved for actual images and unsupported preview features.
use crate::surface::{CH, CW};
use alacritty_terminal::{
    index::{Column, Line},
    term::cell::Cell,
    vte::ansi::Color as Ansi,
};
use linked_hash_map::LinkedHashMap;
use lumen_core::core::Core;
use lumen_rune::vector::{Cmd, Page, ticket_name};
use rune::{
    Color, DiagramPathSpec, El, FillRule, LineCap, Path, PathBudget, PathCommand, Shape, el,
};

const BUDGET: usize = 48 * 1024 * 1024;
#[derive(Clone, Copy, Eq, PartialEq, Hash)]
enum Key {
    Preview(u64, u32),
    Reply(u32, u32),
}
struct Tile {
    canvas: El,
    width: f32,
    height: f32,
    bytes: usize,
}
type Wake = std::sync::Arc<dyn Fn() + Send + Sync>;
type Reply = (u32, Option<(Page, Option<String>)>);

fn read_reply(root: &std::path::Path, ticket: u32) -> Option<(Page, Option<String>)> {
    let name = ticket_name(&format!("{ticket:06x}")).ok()?;
    let (w, h, bytes) = lumen_media::media::read_vector(root, &name).ok()?;
    let (page, copy) = Page::decode_reply(&bytes).ok()?;
    ((page.width, page.height) == (w, h)).then(|| (page, copy.map(str::to_owned)))
}

// No thread for ordinary terminals or editors. Never wait for disk, JSON or
// binary vector decoding while painting a reply. Dropping either channel
// cancels queued work; the new pane cannot receive results from its predecessor.
struct Loader {
    tx: std::sync::mpsc::SyncSender<u32>,
    rx: std::sync::mpsc::Receiver<Reply>,
    pending: std::collections::BTreeSet<u32>,
    failed: LinkedHashMap<u32, std::time::Instant>,
    wake: Wake,
}
impl Loader {
    fn new(root: std::path::PathBuf, wake: Wake) -> Self {
        let (tx, input) = std::sync::mpsc::sync_channel(8);
        let (out, rx) = std::sync::mpsc::sync_channel(2);
        let notify = wake.clone();
        std::thread::spawn(move || {
            for id in input {
                if out.send((id, read_reply(&root, id))).is_err() {
                    break;
                }
                notify();
            }
        });
        Self {
            tx,
            rx,
            pending: Default::default(),
            failed: Default::default(),
            wake,
        }
    }
    fn request(&mut self, id: u32) {
        if self.pending.contains(&id)
            || self
                .failed
                .get(&id)
                .is_some_and(|at| at.elapsed().as_millis() < 500)
        {
            return;
        }
        if self.tx.try_send(id).is_ok() {
            self.pending.insert(id);
        }
    }
}
#[derive(Default)]
pub struct Cache {
    loader: Option<Loader>,
    tiles: LinkedHashMap<Key, Tile>,
    // Source lifetime is independent of zoom and of the much larger GPU tiles.
    sources: LinkedHashMap<u32, String>,
    total: usize,
    pub preview_count: usize,
    pub reply_count: usize,
}
fn canvas(scene: Page, scale: f32) -> Tile {
    let mut shape = Shape::with_capacity(scene.layers.len());
    let mut bytes = 256;
    // Keep Bézier controls all the way through Rune's analytic glyph shader.
    // Local coordinates let identical glyphs reuse one GPU outline at any zoom.
    // A rounded view box can produce different x/y scales, which forces
    // Rune's compound-path fallback even at 100%. Apply one exact scale here.
    let xy = |p: [f32; 2]| {
        [
            (p[0] - scene.origin[0]) * scale,
            (p[1] - scene.origin[1]) * scale,
        ]
    };
    for ink in scene.layers {
        bytes += 160 + ink.path.len() * 40;
        let [r, g, b, a] = ink.rgba;
        let color = Color::srgba_u8(r, g, b, a);
        if ink.stroke > 0. {
            let mut path = Path::new();
            for cmd in ink.path {
                path = match cmd {
                    Cmd::Move(p) => path.move_to(xy(p)),
                    Cmd::Line(p) => path.line_to(xy(p)),
                    Cmd::Quad(c, p) => path.quad_to(xy(c), xy(p)),
                    Cmd::Cubic(b, c, p) => path.cubic_to(xy(b), xy(c), xy(p)),
                    Cmd::Close => path.close(),
                };
            }
            shape = shape.stroke_path(&path, ink.stroke * scale, LineCap::Butt, color);
            continue;
        }
        let Some(&Cmd::Move(start)) = ink.path.first() else {
            continue;
        };
        let local = |p: [f32; 2]| {
            [(p[0] - start[0]), (p[1] - start[1])].map(|v| (v * scale * 1024.).round() / 1024.)
        };
        let cmds = ink
            .path
            .into_iter()
            .map(|cmd| match cmd {
                Cmd::Move(p) => PathCommand::MoveTo(local(p)),
                Cmd::Line(p) => PathCommand::LineTo(local(p)),
                Cmd::Quad(c, p) => PathCommand::QuadTo(local(c), local(p)),
                Cmd::Cubic(b, c, p) => PathCommand::CubicTo(local(b), local(c), local(p)),
                Cmd::Close => PathCommand::Close,
            })
            .collect();
        let spec = DiagramPathSpec::new(cmds).with_fill_rule(if ink.even {
            FillRule::EvenOdd
        } else {
            FillRule::NonZero
        });
        shape = shape.fill_diagram_path_at(spec, xy(start), color, PathBudget::DEFAULT);
    }
    let width = scene.width as f32;
    let height = scene.height as f32;
    Tile {
        width,
        height,
        canvas: el().shape(shape),
        bytes,
    }
}
pub fn marker(cell: &Cell) -> Option<(u32, i32, i32)> {
    // PUA-B is reserved only within the opted-in OpenTUI presentation.
    // Each cell identifies its source row and column even under a popup.
    let v = (cell.c as u32).checked_sub(0x100000)?;
    if v >= 512 * 120 {
        return None;
    }
    let Ansi::Spec(rgb) = cell.fg else {
        return None;
    };
    Some((
        u32::from_be_bytes([0, rgb.r, rgb.g, rgb.b]),
        (v % 512) as i32,
        (v / 512) as i32,
    ))
}
#[derive(Debug, PartialEq)]
struct Region {
    ticket: u32,
    row: i32,
    col: i32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}
fn regions(core: &Core) -> Vec<Region> {
    let mut out = Vec::<Region>::new();
    let grid = core.term.grid();
    for y in 0..core.rows as i32 {
        let row = &grid[Line(y)];
        let mut x = 0;
        while x < core.cols as i32 {
            let Some((ticket, u, v)) = marker(&row[Column(x as usize)]) else {
                x += 1;
                continue;
            };
            let start = x;
            x += 1;
            while x < core.cols as i32
                && marker(&row[Column(x as usize)]) == Some((ticket, u + x - start, v))
            {
                x += 1;
            }
            let col = start - u;
            if let Some(last) = out.iter_mut().rev().take(12).find(|r| {
                r.ticket == ticket
                    && r.row == y - v
                    && r.col == col
                    && r.x == start
                    && r.w == x - start
                    && r.y + r.h == y
            }) {
                last.h += 1;
            } else if out.len() < 256 {
                out.push(Region {
                    ticket,
                    row: y - v,
                    col,
                    x: start,
                    y,
                    w: x - start,
                    h: 1,
                });
            }
        }
    }
    out
}

/// Mark a whole reply block for a partial selection, including visible
/// fragments if a popup clips the block. Clamp everything to visible regions.
pub(super) fn touched_blocks(
    core: &Core,
    start: alacritty_terminal::index::Point,
    end: alacritty_terminal::index::Point,
) -> Vec<[i32; 4]> {
    let regions = regions(core);
    let tickets = regions
        .iter()
        .filter(|r| {
            (r.y + r.h - 1, r.x + r.w - 1) >= (start.line.0, start.column.0 as i32)
                && (r.y, r.x) <= (end.line.0, end.column.0 as i32)
        })
        .map(|r| r.ticket)
        .collect::<std::collections::BTreeSet<_>>();
    regions
        .iter()
        .filter(|r| tickets.contains(&r.ticket))
        .map(|r| [r.x, r.y, r.w, r.h])
        .collect()
}
impl Cache {
    fn remember(&mut self, id: u32, text: &str) {
        // At most 128 * 32 KiB per pane. The helper may unlink old blocks.
        self.sources.insert(id, text.to_owned());
        while self.sources.len() > 128 {
            self.sources.pop_front();
        }
    }
    pub fn source(&mut self, ticket: u32, root: Option<&std::path::Path>) -> Option<String> {
        if let Some(text) = self.sources.get_refresh(&ticket) {
            return Some(text.clone());
        }
        // A copy can race the first frame or span already evicted canvases.
        // Only resolve the current pane's validated ticket. Never use screen text as a path.
        let (_, copy) = read_reply(root?, ticket)?;
        let text = copy.filter(|t| !t.is_empty())?;
        self.remember(ticket, &text);
        Some(text)
    }
    fn insert(&mut self, key: Key, tile: Tile) {
        self.total += tile.bytes;
        if let Some(old) = self.tiles.insert(key, tile) {
            self.total -= old.bytes;
        }
        while self.tiles.len() > 1 && (self.total > BUDGET || self.tiles.len() > 384) {
            if let Some((_, t)) = self.tiles.pop_front() {
                self.total -= t.bytes
            }
        }
    }
    pub fn preview(&mut self, id: u64, scale: f32, data: &[u8]) -> Option<El> {
        let key = Key::Preview(id, scale.to_bits());
        if !self.tiles.contains_key(&key) {
            self.insert(key, canvas(Page::decode(data).ok()?, scale))
        }
        self.preview_count += 1;
        Some(self.tiles.get_refresh(&key)?.canvas.clone())
    }
    pub fn end_replies(&mut self) {
        if self.loader.take().is_some() {
            let expired: Vec<_> = self
                .tiles
                .keys()
                .filter(|k| matches!(k, Key::Reply(..)))
                .copied()
                .collect();
            for key in expired {
                if let Some(old) = self.tiles.remove(&key) {
                    self.total -= old.bytes;
                }
            }
        }
        self.sources.clear();
        self.reply_count = 0;
    }
    fn receive(&mut self, scale: f32) {
        // Limit GUI-only shape construction. Coalesce wakes, but never lose
        // the remainder of a batch when a frame consumes its draw allowance.
        for _ in 0..3 {
            let Some(loader) = self.loader.as_mut() else {
                return;
            };
            let Ok((ticket, reply)) = loader.rx.try_recv() else {
                return;
            };
            loader.pending.remove(&ticket);
            if let Some((page, source)) = reply {
                if let Some(text) = source {
                    self.remember(ticket, &text)
                } else {
                    self.sources.remove(&ticket);
                }
                self.insert(Key::Reply(ticket, scale.to_bits()), canvas(page, scale));
            } else {
                loader.failed.insert(ticket, std::time::Instant::now());
                if loader.failed.len() > 256 {
                    loader.failed.pop_front();
                }
            }
        }
        if let Some(loader) = &self.loader {
            (loader.wake)()
        }
    }
    pub fn replies(&mut self, core: &Core, scale: f32, mut panel: El) -> El {
        self.reply_count = 0;
        if !core.presentation.capture_keys {
            self.end_replies();
            return panel;
        }
        let Some(root) = &core.formulas.media_dir else {
            return panel;
        };
        self.receive(scale);
        for reg in regions(core) {
            let key = Key::Reply(reg.ticket, scale.to_bits());
            if !self.tiles.contains_key(&key) {
                if let Some(wake) = core.formulas.on_ready.as_ref() {
                    self.loader
                        .get_or_insert_with(|| Loader::new(root.path().into(), wake.clone()))
                        .request(reg.ticket);
                }
                continue;
            }
            let Some(t) = self.tiles.get_refresh(&key) else {
                continue;
            };
            let left = (reg.col - reg.x) as f32 * CW;
            let top = (reg.row - reg.y) as f32 * CH;
            let dy = ((t.height / CH).ceil() * CH - t.height) / 2.;
            let item = t
                .canvas
                .clone()
                .absolute(left * scale, (top + dy) * scale)
                .size(t.width * scale, t.height * scale);
            panel = panel.child(
                el().absolute(reg.x as f32 * CW * scale, reg.y as f32 * CH * scale)
                    .size(reg.w as f32 * CW * scale, reg.h as f32 * CH * scale)
                    .clip_rounded(0.)
                    .child(item),
            );
            self.reply_count += 1;
        }
        panel
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_bad_reply_does_not_spin_or_retain_a_worker_after_exit() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut loader = Loader::new(
            std::env::temp_dir(),
            std::sync::Arc::new(move || {
                let _ = tx.send(());
            }),
        );
        for _ in 0..100 {
            loader.request(0);
        }
        assert_eq!(loader.pending.len(), 1);
        rx.recv_timeout(std::time::Duration::from_secs(3)).unwrap();
        let mut cache = Cache {
            loader: Some(loader),
            ..Cache::default()
        };
        cache.receive(1.);
        let loader = cache.loader.as_mut().unwrap();
        loader.request(0);
        assert!(loader.pending.is_empty());
        cache.end_replies();
        assert!(cache.loader.is_none());
        assert!(rx.recv_timeout(std::time::Duration::from_secs(2)).is_err());
    }
    #[test]
    fn reply_index_survives_tile_eviction_but_not_session_exit() {
        let mut cache = Cache::default();
        for id in 1..=128 {
            cache.remember(id, &format!("source-{id}"));
        }
        assert_eq!(cache.source(1, None).as_deref(), Some("source-1"));
        cache.remember(129, "last");
        assert_eq!(cache.sources.len(), 128);
        assert!(cache.source(2, None).is_none());
        assert_eq!(cache.source(1, None).as_deref(), Some("source-1"));
        let _ = cache.replies(&Core::new(10, 2), 1., rune::el());
        assert!(cache.source(1, None).is_none());
    }

    #[test]
    fn marker_tracks_every_visible_cell_after_scroll_or_popup() {
        let mut core = Core::new(30, 8);
        let mut vt = String::from("\x1b[38;2;18;52;86m");
        for y in 2..5 {
            vt.push_str(&format!("\x1b[{};4H", y - 1));
            for x in 0..6 {
                vt.push(char::from_u32(0x100000 + y * 512 + x).unwrap());
            }
        }
        core.feed(vt.as_bytes());
        let r = regions(&core);
        assert_eq!(r.len(), 1);
        assert_eq!(
            r[0],
            Region {
                ticket: 0x123456,
                row: -2,
                col: 3,
                x: 3,
                y: 0,
                w: 6,
                h: 3
            }
        );
        core.feed(b"\x1b[2;6H!!");
        let clipped = regions(&core);
        assert_eq!(clipped.iter().map(|r| r.w * r.h).sum::<i32>(), 16);
        assert!(clipped.iter().all(|r| r.col == 3 && r.row == -2));
        core.feed(b"\x1b[2J");
        assert!(regions(&core).is_empty());
    }
}

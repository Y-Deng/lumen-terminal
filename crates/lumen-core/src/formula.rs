//! Native rich previews. Decode legacy bytes or private cache IDs, never arbitrary paths/URLs.
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::Deserialize;
use std::{
    collections::HashMap,
    sync::{mpsc, Arc},
    time::Instant,
};
#[derive(Clone)]
pub struct Raster {
    pub width: u32,
    pub height: u32,
    pub handle: crate::raster::Image,
}
fn color(s: &str) -> Option<[u8; 3]> {
    if s.len() != 7 || !s.starts_with('#') || !s[1..].bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some([
        u8::from_str_radix(&s[1..3], 16).ok()?,
        u8::from_str_radix(&s[3..5], 16).ok()?,
        u8::from_str_radix(&s[5..7], 16).ok()?,
    ])
}
// Legacy source/image payloads remain supported behind an explicit compatibility boundary.
mod legacy;
pub use legacy::render;
use legacy::render_image;

#[derive(Clone, Deserialize)]
pub struct ClipRect {
    pub row: u16,
    pub col: u16,
    pub width: u16,
    pub height: u16,
}
#[derive(Clone, Deserialize)]
pub struct Item {
    #[serde(default)]
    pub id: String,
    pub kind: String,
    pub row: u16,
    pub col: u16,
    pub width: u16,
    pub height: u16,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub object: Option<lumen_protocol::ObjectInfo>,
    #[serde(default)]
    pub inline: bool,
    #[serde(default)]
    pub align_left: bool,
    /// v3 producer-chosen logical pixels per raster pixel. Not a fit-to-row font size.
    #[serde(default)]
    pub raster_scale: Option<f32>,
    /// Raster pixels above the math baseline; v3 measured inline math only.
    #[serde(default)]
    pub baseline: Option<f32>,
    /// Producer-chosen optical adjustment, bounded to three logical pixels.
    #[serde(default)]
    pub baseline_offset: f32,
    #[serde(default)]
    pub above: u16,
    #[serde(default)]
    pub image: Option<usize>,
    #[serde(default)]
    pub clip_top: u16,
    #[serde(default)]
    pub content_rows: u16,
    #[serde(default = "one")]
    pub zoom: f32,
    #[serde(default)]
    pub pan_x: f32,
    #[serde(default)]
    pub pan_y: f32,
    #[serde(default)]
    pub paused: bool,
    #[serde(default)]
    pub viewer: bool,
    /// v3 inline cells are laid out by Neovim, not inferred from source columns.
    #[serde(default)]
    pub anchor: Option<u32>,
    /// Visible portions of the owning Neovim windows, excluding higher popups.
    #[serde(default)]
    pub clips: Option<Vec<ClipRect>>,
}
fn one() -> f32 {
    1.
}
fn valid_anchor(a: u32) -> bool {
    ((0xe000..0xf800).contains(&a) && (a - 0xe000).is_multiple_of(128))
        || ((0xf0000..0xff000).contains(&a) && (a - 0xf0000).is_multiple_of(128))
}
#[derive(Deserialize)]
struct Frame {
    v: u8,
    owner: lumen_protocol::PreviewOwner,
    cols: u16,
    rows: u16,
    foreground: String,
    background: String,
    items: Vec<Item>,
    #[serde(default)]
    images: Vec<String>,
}

#[derive(Clone)]
pub struct Overlay {
    pub item: Item,
    pub raster: Raster,
    pub background: crate::raster::Color,
    visual: Arc<Visual>,
    key: String,
}
pub struct Placement<'a> {
    pub overlay: &'a Overlay,
    pub row: u16,
    pub col: i32,
    pub height: u16,
    pub above: u16,
    pub clip_col: u16,
    pub clip_width: u16,
}
impl Overlay {
    pub fn vector(&self) -> Option<&Arc<[u8]>> {
        self.visual.vector.as_ref()
    }
}
struct Visual {
    vector: Option<Arc<[u8]>>,
    frames: Vec<Raster>,
    info: lumen_media::media::Info,
}
impl Visual {
    fn single(raster: Raster) -> Self {
        let info = lumen_media::media::Info {
            source_width: raster.width,
            source_height: raster.height,
            page: 1,
            pages: 1,
            plays: 1,
            frames: vec![lumen_media::media::FrameInfo {
                width: raster.width,
                height: raster.height,
                delay_ms: 100,
            }],
        };
        Self {
            vector: None,
            frames: vec![raster],
            info,
        }
    }
    fn bytes(&self) -> usize {
        if let Some(scene) = &self.vector {
            return scene.len();
        }
        self.frames
            .iter()
            .map(|r| r.width as usize * r.height as usize * 4)
            .sum()
    }
}
type Job = (u64, Frame);
type ResultFrame = (u64, Vec<Overlay>, usize);
struct Worker {
    tx: mpsc::SyncSender<Job>,
    rx: mpsc::Receiver<ResultFrame>,
}
#[derive(Default)]
pub struct Formulas {
    pub accept_vectors: bool,
    pub on_ready: Option<Arc<dyn Fn() + Send + Sync>>,
    pub media_dir: Option<Arc<tempfile::TempDir>>,
    pub overlays: Vec<Overlay>,
    pub errors: usize,
    generation: u64,
    worker: Option<Worker>,
    pending: Option<Job>,
    // A reverse scroll can return to a previous viewport before the worker
    // evicts its contours. Weak references must never extend their lifetime.
    recent_vectors: HashMap<String, std::sync::Weak<Visual>>,
    clocks: HashMap<String, u64>,
    tick: Option<Instant>,
}
impl Formulas {
    fn slot_foreground(
        fg: alacritty_terminal::vte::ansi::Color,
        background: crate::raster::Color,
    ) -> bool {
        matches!(fg, alacritty_terminal::vte::ansi::Color::Spec(rgb)
            if crate::raster::Color::from_rgb8(rgb.r,rgb.g,rgb.b) == background)
    }
    pub fn hides_cell(&self, c: char, fg: alacritty_terminal::vte::ansi::Color) -> bool {
        if !(0xe000..=0xf8ff).contains(&(c as u32)) && !(0xf0000..0xff000).contains(&(c as u32)) {
            return false;
        }
        self.overlays.iter().any(|o| {
            Self::slot_foreground(fg, o.background)
                && o.item.anchor.is_some_and(|a| {
                    c == '\u{f8ff}' || (c as u32 >= a && (c as u32) < a + o.item.width as u32)
                })
        })
    }
    pub fn placements(
        &self,
        term: &alacritty_terminal::term::Term<crate::core::Events>,
    ) -> Vec<Placement<'_>> {
        use alacritty_terminal::{
            grid::Dimensions,
            index::{Column, Line},
        };
        let grid = term.grid();
        let mut out = Vec::new();
        let mut slots = HashMap::new();
        for overlay in &self.overlays {
            let i = &overlay.item;
            let Some(anchor) = i.anchor else {
                out.push(Placement {
                    overlay,
                    row: i.row,
                    col: i.col as i32,
                    height: i.height,
                    above: 0,
                    clip_col: i.col,
                    clip_width: i.width,
                });
                continue;
            };
            slots.insert(anchor, overlay);
        }
        // Absolute previews and ordinary shells never need to inspect the grid.
        let Some(first_anchor) = slots.keys().copied().min() else {
            return out;
        };
        // One grid traversal for cell anchors, skipping ordinary prose before lookup.
        for row in 0..grid.screen_lines() {
            let mut col = 0;
            while col < grid.columns() {
                let cell = &grid[Line(row as i32)][Column(col)];
                let code = cell.c as u32;
                if code < first_anchor {
                    col += 1;
                    continue;
                }
                let anchor = code & !127;
                let Some(&overlay) = slots.get(&anchor) else {
                    col += 1;
                    continue;
                };
                let i = &overlay.item;
                let exposed = |y: usize, x: usize| {
                    i.clips.as_ref().is_none_or(|clips| {
                        clips.iter().any(|c| {
                            y >= c.row as usize
                                && y < c.row as usize + c.height as usize
                                && x >= c.col as usize
                                && x < c.col as usize + c.width as usize
                        })
                    })
                };
                if !exposed(row, col)
                    || !Self::slot_foreground(cell.fg, overlay.background)
                    || code < anchor
                    || code >= anchor + i.width as u32
                {
                    col += 1;
                    continue;
                }
                let offset = (code - anchor) as usize;
                let mut count = 1;
                while col + count < grid.columns()
                    && offset + count < i.width as usize
                    && grid[Line(row as i32)][Column(col + count)].c as u32 == code + count as u32
                    && grid[Line(row as i32)][Column(col + count)].fg == cell.fg
                {
                    count += 1;
                }
                let mut height = 1;
                let mut above = 0;
                let start = col.checked_sub(offset);
                // Neovim's composed grid contains menu text over hidden slot
                // cells. Validate exposed cells only, preserving the full
                // image geometry on either side of a clipping hole.
                let complete = offset == 0 && count == i.width as usize
                    || i.clips.is_some()
                        && start.is_some_and(|start| {
                            start + i.width as usize <= grid.columns()
                                && (start..start + i.width as usize).all(|x| {
                                    let c = &grid[Line(row as i32)][Column(x)];
                                    !exposed(row, x)
                                        || (c.c as u32 == anchor + (x - start) as u32
                                            && Self::slot_foreground(c.fg, overlay.background))
                                })
                        });
                // A measured image may bridge blank columns in a wrapped prose tail
                // ONLY if plugin-owned reserved rows are found immediately below.
                // Never cross text, borders, other images or a missing reservation.
                if complete {
                    let start = start.unwrap_or(col);
                    let end = start + i.width as usize;
                    // Above-row ink may use only explicit Neovim reservations.
                    // Never paint through a preceding wrapped prose row.
                    for up in 1..=usize::from(i.above).min(row) {
                        if !(start..end).all(|x| {
                            let c = &grid[Line((row - up) as i32)][Column(x)];
                            !exposed(row - up, x)
                                || (c.c == '\u{f8ff}'
                                    && Self::slot_foreground(c.fg, overlay.background))
                        }) {
                            break;
                        }
                        above = up as u16;
                    }
                    let search = i.height as usize + if i.raster_scale.is_some() { 8 } else { 0 };
                    for down in 1..search {
                        if row + down >= grid.screen_lines() {
                            break;
                        }
                        let cells = || {
                            (start..end)
                                .filter(|x| exposed(row + down, *x))
                                .map(|x| &grid[Line((row + down) as i32)][Column(x)])
                        };
                        let reserved = cells().all(|c| {
                            c.c == '\u{f8ff}' && Self::slot_foreground(c.fg, overlay.background)
                        });
                        if reserved {
                            height = (down + 1).min(i.height as usize) as u16;
                            if height == i.height {
                                break;
                            }
                        } else if i.raster_scale.is_none() || !cells().all(|c| c.c == ' ') {
                            break;
                        }
                    }
                }
                out.push(Placement {
                    overlay,
                    row: row as u16,
                    col: col as i32 - offset as i32,
                    height,
                    above,
                    clip_col: col as u16,
                    clip_width: count as u16,
                });
                col += count;
            }
        }
        out
    }
    pub fn close_session(&mut self) {
        self.clear();
        // Closing both channels releases the worker and its bounded decoded cache.
        self.worker = None;
        self.clocks.clear();
        self.tick = None;
    }
    pub fn clear(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.overlays.clear();
        self.recent_vectors.clear();
        self.pending = None;
    }
    pub fn resize(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.pending = None;
        // Cell-anchored v3 assets derive their coordinates from the resized grid.
        // Only old absolute coordinates need invalidating.
        self.overlays.retain(|o| o.item.anchor.is_some());
    }
    pub fn receive(&mut self, bytes: &[u8], cols: u16, rows: u16) {
        self.generation = self.generation.wrapping_add(1);
        self.pending = None;
        let parsed = (|| -> Option<Frame> {
            if bytes.len() > 6 * 1024 * 1024 {
                return None;
            }
            let data = STANDARD.decode(bytes).ok()?;
            let f: Frame = serde_json::from_slice(&data).ok()?;
            if !matches!(f.v, 1..=3)
                || (f.owner != lumen_protocol::PreviewOwner::Editor
                    && !(f.owner == lumen_protocol::PreviewOwner::Plugin
                        && f.v == 3
                        && f.items.iter().all(|i| {
                            i.kind == "image"
                                && i.source.is_empty()
                                && i.image
                                    .and_then(|idx| f.images.get(idx))
                                    .is_some_and(|id| lumen_media::media::valid_id(id))
                        })))
                || (f.cols, f.rows) != (cols, rows)
                || f.items.len() > if f.v == 3 { 256 } else { 24 }
                || f.images.len() > if f.v == 3 { 256 } else { 8 }
                || f.images.iter().map(String::len).sum::<usize>() > 3 * 1024 * 1024
                || color(&f.foreground).is_none()
                || color(&f.background).is_none()
            {
                return None;
            }
            if f.items.iter().any(|i| {
                !matches!(i.kind.as_str(), "math" | "image")
                    || i.source.len() > 4096
                    || i.object.as_ref().is_some_and(|o| !o.valid())
                    || i.id.len() > 128
                    || i.width == 0
                    || i.height == 0
                    || (i.inline && (i.kind != "math" || i.height > 8))
                    || i.above as u32 + i.height as u32 > if i.inline { 8 } else { u16::MAX as u32 }
                    || (i.above > 0 && i.baseline.is_none())
                    || !(-3.0..=3.0).contains(&i.baseline_offset)
                    || (i.baseline_offset != 0. && i.baseline.is_none())
                    || i.baseline.is_some_and(|b| {
                        f.v != 3
                            || !i.inline
                            || i.anchor.is_none()
                            || i.raster_scale.is_none()
                            || !(-4096.0..=4096.).contains(&b)
                    })
                    || i.raster_scale
                        .is_some_and(|s| f.v != 3 || i.kind != "math" || !(0.125..=1.).contains(&s))
                    || ((i.kind == "image" || f.v == 3)
                        && i.image.is_none_or(|n| n >= f.images.len()))
                    || (i.anchor.is_some()
                        && (f.v != 3 || !i.inline || i.kind != "math" || i.width > 128))
                    || i.anchor.is_some_and(|a| !valid_anchor(a))
                    || i.clips.as_ref().is_some_and(|clips| {
                        clips.len() > 128
                            || clips.iter().any(|c| {
                                c.width == 0
                                    || c.height == 0
                                    || c.col as u32 + c.width as u32 > cols as u32
                                    || c.row as u32 + c.height as u32 > rows as u32
                            })
                    })
                    || i.content_rows > 300
                    || i.clip_top > i.content_rows
                    || !(0.25..=8.).contains(&i.zoom)
                    || !(0.0..=1.).contains(&i.pan_x)
                    || !(0.0..=1.).contains(&i.pan_y)
                    || (i.anchor.is_none()
                        && (i.col as u32 + i.width as u32 > cols as u32
                            || i.row as u32 + i.height as u32 > rows as u32))
            }) {
                return None;
            }
            Some(f)
        })();
        let Some(frame) = parsed else {
            self.overlays.clear();
            self.errors += 1;
            return;
        };
        if frame.items.is_empty() {
            self.overlays.clear();
            return;
        }
        // Reposition already decoded visuals immediately. New/removed assets are
        // handled atomically; ordinary cursor movement never clears a valid raster.
        let [r, g, b] = color(&frame.background).unwrap();
        let mut ready = Vec::with_capacity(frame.items.len());
        let mut vector_bytes = 0;
        let indexed = frame.v == 3 && self.accept_vectors;
        let existing: HashMap<_, _> = self.overlays.iter().map(|o| (o.key.as_str(), o)).collect();
        for item in &frame.items {
            let source = if item.kind == "image" || frame.v == 3 {
                &frame.images[item.image.unwrap()]
            } else {
                &item.source
            };
            let key = format!(
                "{source}:{}:{}:{}",
                item.id,
                frame.foreground,
                item.inline && item.height == 1
            );
            if let Some(old) = existing.get(key.as_str()).copied().filter(|o| {
                frame.v == 3 || (o.item.inline == item.inline && o.item.height == item.height)
            }) {
                if indexed {
                    vector_bytes += old.visual.bytes();
                }
                let mut o = old.clone();
                o.item = item.clone();
                o.background = crate::raster::Color::from_rgb8(r, g, b);
                ready.push(o);
            } else if indexed {
                if let Some(visual) = self
                    .recent_vectors
                    .get(&key)
                    .and_then(std::sync::Weak::upgrade)
                {
                    vector_bytes += visual.bytes();
                    // Only reuse outlines. Position, clipping and object metadata
                    // always come from the current, validated editor frame.
                    ready.push(Overlay {
                        item: item.clone(),
                        raster: visual.frames[0].clone(),
                        background: crate::raster::Color::from_rgb8(r, g, b),
                        key,
                        visual,
                    });
                }
            }
        }
        if vector_bytes > 128 * 1024 * 1024 {
            ready.clear();
        }
        let complete = ready.len() == frame.items.len();
        self.overlays = ready;
        if complete {
            return;
        }
        if self.worker.is_none() {
            let on_ready = self.on_ready.clone();
            let media_dir = self.media_dir.clone();
            let accept_vectors = self.accept_vectors;
            let (tx, jobs) = mpsc::sync_channel::<Job>(1);
            let (results, rx) = mpsc::sync_channel(1);
            std::thread::Builder::new()
                .name("native-rich-preview".into())
                .spawn(move || {
                    let mut cache: Vec<(String, String, bool, Arc<Visual>)> = Vec::new();
                    while let Ok((generation, frame)) = jobs.recv() {
                        let mut overlays = Vec::new();
                        let mut errors = 0;
                        let mut image_handles = std::collections::HashSet::new();
                        let mut image_bytes = 0usize;
                        let [r, g, b] = color(&frame.background).unwrap();
                        for item in frame.items {
                            let is_image = item.kind == "image" || frame.v == 3;
                            let source = if is_image {
                                &frame.images[item.image.unwrap()]
                            } else {
                                &item.source
                            };
                            let cache_color = if is_image {
                                if frame.v >= 2 {
                                    "media"
                                } else {
                                    "image"
                                }
                            } else {
                                &frame.foreground
                            };
                            // Expanded inline slots use display-style fractions and integrals.
                            let compact = item.inline && item.height == 1;
                            let raster = cache
                                .iter()
                                .find(|(s, c, inline, _)| {
                                    s == source && c == cache_color && *inline == compact
                                })
                                .map(|(_, _, _, r)| r.clone());
                            let result: Result<Arc<Visual>, String> =
                                raster.map(Ok).unwrap_or_else(|| {
                                    if is_image {
                                        if frame.v >= 2 {
                                            (|| {
                                                let dir = media_dir
                                                    .as_ref()
                                                    .ok_or("No private media cache")?;
                                                if accept_vectors
                                                    && frame.v == 3
                                                    && lumen_media::media::is_vector(source)
                                                {
                                                    let (width, height, data) =
                                                        lumen_media::media::read_vector(
                                                            dir.path(),
                                                            source,
                                                        )?;
                                                    // Geometry and replay identity stay shared with raster previews.
                                                    let mut visual = Visual::single(Raster {
                                                        width,
                                                        height,
                                                        handle: crate::raster::Image::from_rgba(
                                                            1,
                                                            1,
                                                            [0u8; 4].to_vec(),
                                                        ),
                                                    });
                                                    visual.vector = Some(data.into());
                                                    return Ok(Arc::new(visual));
                                                }
                                                let media = lumen_media::media::read_cache(
                                                    dir.path(),
                                                    source,
                                                )?;
                                                let frames = media
                                                    .info
                                                    .frames
                                                    .iter()
                                                    .zip(media.pixels)
                                                    .map(|(f, p)| Raster {
                                                        width: f.width,
                                                        height: f.height,
                                                        handle: crate::raster::Image::from_rgba(
                                                            f.width, f.height, p,
                                                        ),
                                                    })
                                                    .collect();
                                                Ok(Arc::new(Visual {
                                                    vector: None,
                                                    frames,
                                                    info: media.info,
                                                }))
                                            })()
                                        } else {
                                            render_image(source)
                                                .map(|r| Arc::new(Visual::single(r)))
                                        }
                                    } else {
                                        render(source, &frame.foreground, compact)
                                            .map(|r| Arc::new(Visual::single(r)))
                                    }
                                });
                            match result {
                                Ok(visual) => {
                                    let raster = visual.frames[0].clone();
                                    if is_image && !image_handles.contains(&raster.handle.id()) {
                                        let bytes = visual.bytes();
                                        if image_bytes + bytes > 128 * 1024 * 1024 {
                                            errors += 1;
                                            continue;
                                        }
                                        image_bytes += bytes;
                                        image_handles.insert(raster.handle.id());
                                    }
                                    cache.retain(|(s, c, inline, _)| {
                                        s != source || c != cache_color || *inline != compact
                                    });
                                    while !cache.is_empty()
                                        && (cache.len() >= 384
                                            || cache
                                                .iter()
                                                .map(|(s, _, _, r)| s.len() + r.bytes())
                                                .sum::<usize>()
                                                + source.len()
                                                + visual.bytes()
                                                > 128 * 1024 * 1024)
                                    {
                                        cache.remove(0);
                                    }
                                    cache.push((
                                        source.clone(),
                                        cache_color.to_owned(),
                                        compact,
                                        visual.clone(),
                                    ));
                                    let key = format!(
                                        "{source}:{}:{}:{}",
                                        item.id, frame.foreground, compact
                                    );
                                    overlays.push(Overlay {
                                        item,
                                        raster,
                                        key,
                                        visual,
                                        background: crate::raster::Color::from_rgb8(r, g, b),
                                    });
                                }
                                Err(_) => errors += 1,
                            }
                        }
                        if frame.v != 3 {
                            comemo::evict(2);
                        }
                        if results.send((generation, overlays, errors)).is_err() {
                            break;
                        }
                        if let Some(wake) = &on_ready {
                            wake();
                        }
                    }
                })
                .expect("Native math worker");
            self.worker = Some(Worker { tx, rx });
        }
        self.pending = Some((self.generation, frame));
        self.poll();
    }
    pub(crate) fn is_animating(&self) -> bool {
        self.overlays
            .iter()
            .any(|o| o.visual.frames.len() > 1 && !o.item.paused)
    }
    pub fn poll(&mut self) {
        let now = Instant::now();
        let delta = self
            .tick
            .replace(now)
            .map(|last| now.duration_since(last).as_millis() as u64)
            .unwrap_or(0);
        if let Some(worker) = &self.worker {
            while let Ok((generation, overlays, errors)) = worker.rx.try_recv() {
                if generation == self.generation {
                    if self.accept_vectors {
                        if self.recent_vectors.len() + overlays.len() > 768 {
                            self.recent_vectors.retain(|_, v| v.strong_count() != 0);
                            if self.recent_vectors.len() + overlays.len() > 768 {
                                self.recent_vectors.clear();
                            }
                        }
                        for o in &overlays {
                            if o.visual.vector.is_some() {
                                self.recent_vectors
                                    .insert(o.key.clone(), Arc::downgrade(&o.visual));
                            }
                        }
                    }
                    self.overlays = overlays;
                    self.errors += errors;
                }
            }
            if let Some(job) = self.pending.take() {
                if let Err(mpsc::TrySendError::Full(job)) = worker.tx.try_send(job) {
                    self.pending = Some(job);
                }
            }
        }
        if !self.is_animating() {
            return;
        }
        let mut active = std::collections::HashSet::new();
        for o in &self.overlays {
            if o.visual.frames.len() > 1 && !o.item.paused {
                active.insert(o.key.clone());
            }
        }
        for key in active {
            if self.clocks.len() >= 16 && !self.clocks.contains_key(&key) {
                self.clocks.clear();
            }
            let elapsed = self.clocks.entry(key).or_default();
            *elapsed = elapsed.saturating_add(delta);
        }
        for overlay in &mut self.overlays {
            if overlay.visual.frames.len() <= 1 {
                continue;
            }
            let frame = lumen_media::media::frame_at(
                &overlay.visual.info,
                *self.clocks.get(&overlay.key).unwrap_or(&0),
            );
            overlay.raster = overlay.visual.frames[frame].clone();
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    fn test_overlay(anchor: Option<u32>) -> Overlay {
        let raster = Raster {
            width: 1,
            height: 1,
            handle: crate::raster::Image::from_rgba(1, 1, vec![0; 4]),
        };
        Overlay {
            item: serde_json::from_value(serde_json::json!({
                "kind": "math", "row": 1, "col": 2, "height": 1, "width": 1,
                "anchor": anchor,
            }))
            .unwrap(),
            visual: Arc::new(Visual::single(raster.clone())),
            raster,
            background: crate::raster::Color::from_rgb8(20, 24, 27),
            key: String::new(),
        }
    }

    #[test]
    #[ignore = "Timing benchmark. Run alone with --release --ignored --nocapture."]
    fn placement_scan_benchmark() {
        use std::{hint::black_box, time::Duration};

        for (cols, rows) in [(80, 24), (160, 48), (240, 80)] {
            let mut core = crate::core::Core::new(cols, rows);
            core.feed(b"\x1b[38;2;20;24;27m");
            core.feed("\u{e000} regular terminal output".as_bytes());
            for (name, overlays, expected) in [
                ("no-overlay", vec![], 0),
                ("absolute-only", vec![test_overlay(None)], 1),
                ("one-anchor", vec![test_overlay(Some(0xe000))], 1),
            ] {
                core.formulas.overlays = overlays;
                assert_eq!(core.formulas.placements(&core.term).len(), expected);
                let mut samples = Vec::new();
                for _ in 0..7 {
                    let start = Instant::now();
                    let mut trials = 0;
                    loop {
                        for _ in 0..256 {
                            black_box(black_box(&core.formulas).placements(black_box(&core.term)));
                        }
                        trials += 256;
                        let elapsed = start.elapsed();
                        if elapsed >= Duration::from_millis(80) {
                            samples.push(elapsed.as_secs_f64() * 1e9 / f64::from(trials));
                            break;
                        }
                    }
                }
                samples.sort_by(f64::total_cmp);
                println!(
                    "{name} {cols}x{rows}: {:.2} ns/call (range {:.2}–{:.2})",
                    samples[3], samples[0], samples[6]
                );
            }
        }
    }

    #[test]
    fn absolute_placements_do_not_depend_on_terminal_cell_contents() {
        for (cols, rows) in [(8, 4), (80, 24), (500, 300)] {
            let mut core = crate::core::Core::new(cols, rows);
            for count in 0..=4 {
                core.formulas.overlays = (0..count)
                    .map(|i| {
                        let mut overlay = test_overlay(None);
                        overlay.item.col += i;
                        overlay
                    })
                    .collect();
                for text in ["Shell output", "中文", "\u{e000}\u{f0000}\u{f8ff}"] {
                    core.feed(b"\x1b[2J\x1b[H\x1b[38;2;20;24;27m");
                    core.feed(text.as_bytes());
                    let placements = core.formulas.placements(&core.term);
                    assert_eq!(placements.len(), usize::from(count));
                    for (i, p) in placements.iter().enumerate() {
                        assert!(std::ptr::eq(p.overlay, &core.formulas.overlays[i]));
                        assert_eq!((p.row, p.col, p.height, p.above), (1, 2 + i as i32, 1, 0));
                        assert_eq!((p.clip_col, p.clip_width), (2 + i as u16, 1));
                    }
                }
            }
        }
    }

    #[test]
    fn wrapped_slot_fragments_keep_their_alignment_when_clipped() {
        use crate::preview_layout::{Point, Rect};
        use lumen_protocol::{CELL_H, CELL_W, TEXT_BASELINE};

        for cols in [12, 35, 80] {
            for anchor in [0xe000, 0xf0000] {
                for width in 2..=8 {
                    let cells: String = (anchor..anchor + u32::from(width))
                        .map(|code| char::from_u32(code).unwrap())
                        .collect();
                    for head in 1..width {
                        let mut core = crate::core::Core::new(cols, 5);
                        let mut overlay = test_overlay(Some(anchor));
                        overlay.item.width = width;
                        overlay.item.height = 2;
                        overlay.item.inline = true;
                        overlay.item.raster_scale = Some(1.);
                        overlay.item.baseline = Some(0.75);
                        core.formulas.overlays = vec![overlay];
                        let start = cols - head;
                        core.feed(
                            format!("\x1b[2;{}H\x1b[38;2;20;24;27m{cells}", start + 1).as_bytes(),
                        );
                        let placements = core.formulas.placements(&core.term);
                        assert_eq!(placements.len(), 2);
                        for (p, row, col, clip_col, clip_width) in [
                            (&placements[0], 1, i32::from(start), start, head),
                            (&placements[1], 2, -i32::from(head), 0, width - head),
                        ] {
                            assert_eq!(
                                (p.row, p.col, p.clip_col, p.clip_width),
                                (row, col, clip_col, clip_width)
                            );
                            let viewport = Rect {
                                width: f32::from(cols) * CELL_W,
                                height: 5. * CELL_H,
                                ..Rect::default()
                            };
                            let full = p.geometry(Point::default(), viewport).unwrap();
                            let narrow = p
                                .geometry(
                                    Point::default(),
                                    Rect {
                                        x: (f32::from(clip_col) + 0.5) * CELL_W,
                                        width: 0.5 * CELL_W,
                                        ..viewport
                                    },
                                )
                                .unwrap();
                            assert_eq!(narrow.image, full.image);
                            assert_eq!(narrow.clips[0].width, 0.5 * CELL_W);
                            assert_eq!(
                                full.image.y + 0.75,
                                f32::from(row) * CELL_H + TEXT_BASELINE
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn plugin_frames_accept_only_pane_assets_and_can_clear() {
        let mut f = Formulas::default();
        let mut frame = serde_json::json!({"v":3,"owner":"plugin","cols":40,"rows":12,
            "foreground":"#ffffff","background":"#14181b","images":["asset-test.lmp"],
            "items":[{"kind":"image","image":0,"row":1,"col":2,"width":8,"height":3}]});
        f.receive(STANDARD.encode(frame.to_string()).as_bytes(), 40, 12);
        assert_eq!(f.errors, 0);
        frame["images"][0] = serde_json::json!("../secret");
        f.receive(STANDARD.encode(frame.to_string()).as_bytes(), 40, 12);
        assert_eq!(f.errors, 1);
        frame["items"] = serde_json::json!([]);
        frame["images"] = serde_json::json!([]);
        f.receive(STANDARD.encode(frame.to_string()).as_bytes(), 40, 12);
        assert_eq!(f.errors, 1);
        assert!(f.overlays.is_empty());
    }
    #[test]
    fn measured_baselines_and_reservations_validate_as_v3() {
        let data = serde_json::json!({"v":3,"owner":"nvim","cols":159,"rows":43,"foreground":"#c8d3f5","background":"#222436",
            "images":["asset-test.lmp"],"items":[{"kind":"math","inline":true,"height":2,"above":0,
            "row":0,"col":0,"width":3,"anchor":983168,"baseline":12.441,"baseline_offset":-2.04,"raster_scale":2./3.,"image":0,
            "clips":[{"row":1,"col":7,"width":152,"height":41}]}]});
        let mut f = Formulas::default();
        f.receive(STANDARD.encode(data.to_string()).as_bytes(), 159, 43);
        assert_eq!(f.errors, 0);
        assert!(f.worker.is_some());
        for (key, value) in [
            ("baseline", serde_json::json!(5000.)),
            ("above", serde_json::json!(65535)),
            ("anchor", serde_json::Value::Null),
            ("baseline_offset", serde_json::json!(-3.01)),
        ] {
            let mut invalid = data.clone();
            invalid["items"][0][key] = value;
            f.receive(STANDARD.encode(invalid.to_string()).as_bytes(), 159, 43);
        }
        assert_eq!(f.errors, 4);
    }
    #[test]
    fn producer_scale_is_bounded_and_only_available_for_v3_math() {
        let mut core = crate::core::Core::new(40, 12);
        for (version, kind, scale) in [
            (3, "math", 0.0),
            (3, "math", -1.0),
            (3, "math", 1.01),
            (3, "math", 0.124),
            (2, "math", 0.5),
            (3, "image", 0.5),
        ] {
            let errors = core.formulas.errors;
            let frame = serde_json::json!({"v":version,"owner":"nvim","cols":40,"rows":12,
                "foreground":"#ffffff","background":"#14181b","images":["asset-test.lmp"],
                "items":[{"kind":kind,"image":0,"row":0,"col":0,"width":10,"height":3,"raster_scale":scale}]});
            core.formulas.receive(
                STANDARD
                    .encode(serde_json::to_vec(&frame).unwrap())
                    .as_bytes(),
                40,
                12,
            );
            assert_eq!(core.formulas.errors, errors + 1);
            assert!(core.formulas.overlays.is_empty());
        }
    }

    // Synchronize on the requested result, not a fixed number of sleeps.
    // Publishing even a tiny private media file can take > 500ms on a busy CI host.
    fn await_frame(f: &mut Formulas, count: usize, errors: usize) {
        let deadline = Instant::now() + std::time::Duration::from_secs(8);
        loop {
            f.poll();
            if f.errors >= errors && f.overlays.len() == count {
                return;
            }
            assert!(
                Instant::now() < deadline,
                "preview timed out: overlays={} errors={}",
                f.overlays.len(),
                f.errors
            );
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }
    #[test]
    fn dense_slots_share_rasters_and_follow_supplementary_private_cells() {
        let mut core = crate::core::Core::new(64, 24);
        let dir = Arc::new(tempfile::tempdir().unwrap());
        let media = lumen_media::media::single(image::RgbaImage::new(9, 18), (9, 18), 1, 1);
        let id = lumen_media::media::save_cache(dir.path(), &media).unwrap();
        core.formulas.media_dir = Some(dir);
        core.feed(b"\x1b[?1049h\x1b[38;2;20;24;27m");
        let items: Vec<_> = (0..256u32).map(|n| {
            let anchor=0xf0000+n*128;
            core.feed(format!("\x1b[{};{}H{}",n/16+1,n%16*3+1,char::from_u32(anchor).unwrap()).as_bytes());
            serde_json::json!({"id":format!("slot:{n}"),"kind":"math","image":0,"anchor":anchor,"inline":true,"width":1,"height":1,"row":0,"col":0})
        }).collect();
        let frame = serde_json::json!({"v":3,"owner":"nvim","cols":64,"rows":24,"foreground":"#ffffff","background":"#14181b","images":[id],"items":items});
        core.formulas.receive(
            STANDARD
                .encode(serde_json::to_vec(&frame).unwrap())
                .as_bytes(),
            64,
            24,
        );
        await_frame(&mut core.formulas, 256, 0);
        assert_eq!(core.formulas.overlays.len(), 256);
        assert_eq!(core.formulas.placements(&core.term).len(), 256);
        assert_eq!(core.formulas.errors, 0);
        let handles: std::collections::HashSet<_> = core
            .formulas
            .overlays
            .iter()
            .map(|o| o.raster.handle.id())
            .collect();
        assert_eq!(handles.len(), 1);
        core.resize(80, 24);
        assert_eq!(core.formulas.placements(&core.term).len(), 256);
        core.feed(b"\x1b[?1049l");
        assert!(core.formulas.overlays.is_empty());
    }
    #[test]
    fn private_slot_ranges_are_bounded_and_not_nerd_font_aliases() {
        for a in [0xe000, 0xf780, 0xf0000, 0xfef80] {
            assert!(valid_anchor(a));
        }
        for a in [0xe001, 0xf800, 0xf0001, 0xff000, 0x10ffff] {
            assert!(!valid_anchor(a));
        }
    }
    #[test]
    fn prerendered_slots_follow_real_cells_without_recompiling_or_covering_prose() {
        let mut core = crate::core::Core::new(40, 12);
        let dir = Arc::new(tempfile::tempdir().unwrap());
        let media = lumen_media::media::single(image::RgbaImage::new(35, 35), (35, 35), 1, 1);
        let id = lumen_media::media::save_cache(dir.path(), &media).unwrap();
        core.formulas.media_dir = Some(dir);
        core.feed(b"\x1b[?1049h");
        let frame = serde_json::json!({"v":3,"owner":"nvim","cols":40,"rows":12,"foreground":"#ffffff","background":"#14181b","images":[id],"items":[{"id":"slot","kind":"math","image":0,"source":"not LaTeX; must never compile","anchor":57344,"row":0,"col":0,"width":4,"height":3,"inline":true}]});
        let encoded = STANDARD.encode(serde_json::to_vec(&frame).unwrap());
        core.formulas.receive(encoded.as_bytes(), 40, 12);
        await_frame(&mut core.formulas, 1, 0);
        let handle = core.formulas.overlays[0].raster.handle.id();
        let fg = alacritty_terminal::vte::ansi::Color::Spec(alacritty_terminal::vte::ansi::Rgb {
            r: 20,
            g: 24,
            b: 27,
        });
        assert!(!core.formulas.hides_cell('\u{e080}', fg));
        // CursorLine may replace the background but never the slot foreground.
        core.feed(b"\x1b[38;2;20;24;27m\x1b[48;2;50;60;70m");
        let cells: String = (0xe000..0xe004)
            .map(|n| char::from_u32(n).unwrap())
            .collect();
        core.feed(
            format!(
                "\x1b[3;6H{cells} pair\x1b[4;6H{}\x1b[5;6H{}",
                "\u{f8ff}".repeat(4),
                "\u{f8ff}".repeat(4)
            )
            .as_bytes(),
        );
        let p = core.formulas.placements(&core.term);
        assert_eq!(p.len(), 1);
        assert_eq!((p[0].row, p[0].col, p[0].height), (2, 5, 3));
        core.formulas.overlays[0].item.above = 1;
        core.feed(format!("\x1b[2;6H{}", "\u{f8ff}".repeat(4)).as_bytes());
        assert_eq!(core.formulas.placements(&core.term)[0].above, 1);
        for obstacle in ["text", "    ", "\u{2502}"] {
            core.feed(format!("\x1b[2;6H{obstacle}").as_bytes());
            assert_eq!(core.formulas.placements(&core.term)[0].above, 0);
        }
        core.formulas.overlays[0].item.above = 0;
        for _ in 0..100 {
            core.formulas.receive(encoded.as_bytes(), 40, 12);
            assert_eq!(core.formulas.overlays.len(), 1);
            assert_eq!(core.formulas.overlays[0].raster.handle.id(), handle);
        }
        // Prose/popup overwriting a reserved row immediately limits painting.
        core.feed(b"\x1b[4;6Htext");
        assert_eq!(core.formulas.placements(&core.term)[0].height, 1);
        core.feed(b"\x1b[4;1HEND\x1b[4;6H    ");
        assert_eq!(core.formulas.placements(&core.term)[0].height, 1); // legacy
        core.formulas.overlays[0].item.raster_scale = Some(2. / 3.);
        assert_eq!(core.formulas.placements(&core.term)[0].height, 3); // blank gap, reserved row below
        core.feed(b"\x1b[5;6H    ");
        assert_eq!(core.formulas.placements(&core.term)[0].height, 1); // ordinary blank rows are not a reservation
        core.feed(format!("\x1b[6;6H{}", "\u{f8ff}".repeat(4)).as_bytes());
        assert_eq!(core.formulas.placements(&core.term)[0].height, 3); // two safe blank rows
        for obstacle in ["text", "\u{2502}", "\u{e080}"] {
            core.feed(format!("\x1b[4;6H{obstacle}").as_bytes());
            assert_eq!(core.formulas.placements(&core.term)[0].height, 1);
            core.feed(b"\x1b[4;6H    ");
        }
        // A horizontally clipped run retains its original image slice.
        core.feed(format!("\x1b[2J\x1b[1;1H{}", &cells[6..]).as_bytes());
        let p = core.formulas.placements(&core.term);
        assert_eq!((p[0].col, p[0].clip_width), (-2, 2));
        core.feed(b"\x1b[2J");
        assert!(core.formulas.placements(&core.term).is_empty());
        core.feed(format!("\x1b[1;39H{cells}").as_bytes());
        let p = core.formulas.placements(&core.term);
        assert_eq!(p.len(), 2);
        assert_eq!(
            (p[0].col, p[0].clip_width, p[1].col, p[1].clip_width),
            (38, 2, -2, 2)
        );
        core.resize(35, 12);
        assert_eq!(core.formulas.overlays[0].raster.handle.id(), handle);
        core.feed(b"\x1b[?1049l");
        assert!(core.formulas.overlays.is_empty());
    }
    #[test]
    fn popup_clips_preserve_tall_slot_fragments_without_covering_visible_prose() {
        let mut core = crate::core::Core::new(40, 12);
        let dir = Arc::new(tempfile::tempdir().unwrap());
        let image = lumen_media::media::single(image::RgbaImage::new(54, 60), (54, 60), 1, 1);
        let id = lumen_media::media::save_cache(dir.path(), &image).unwrap();
        core.formulas.media_dir = Some(dir);
        let mut frame = serde_json::json!({"v":3,"owner":"nvim","cols":40,"rows":12,"foreground":"#ffffff","background":"#14181b","images":[id],"items":[{
            "id":"slot","kind":"math","image":0,"anchor":983040,"row":0,"col":0,"width":6,"height":3,"above":1,
            "baseline":25.0,"raster_scale":0.6666667,"inline":true,
            "clips":[{"row":0,"col":0,"width":40,"height":12}]}]});
        let send = |core: &mut crate::core::Core, frame: &serde_json::Value| {
            core.formulas
                .receive(STANDARD.encode(frame.to_string()).as_bytes(), 40, 12);
        };
        send(&mut core, &frame);
        await_frame(&mut core.formulas, 1, 0);
        let handle = core.formulas.overlays[0].raster.handle.id();
        let slot: String = (0xf0000..0xf0006)
            .map(|n| char::from_u32(n).unwrap())
            .collect();
        let reserved = "\u{f8ff}".repeat(6);
        core.feed(format!("\x1b[38;2;20;24;27m\x1b[2;6H{reserved}\x1b[3;6H{slot}\x1b[4;6H{reserved}\x1b[5;6H{reserved}").as_bytes());
        frame["items"][0]["clips"] = serde_json::json!([
            {"row":0,"col":0,"width":40,"height":1},{"row":5,"col":0,"width":40,"height":7},
            {"row":1,"col":0,"width":7,"height":4},{"row":1,"col":9,"width":31,"height":4}]);
        send(&mut core, &frame);
        for row in 2..=5 {
            core.feed(format!("\x1b[{row};8HMM").as_bytes());
        }
        let placements = core.formulas.placements(&core.term);
        assert_eq!(placements.len(), 2);
        assert!(placements
            .iter()
            .all(|p| p.col == 5 && p.height == 3 && p.above == 1 && p.clip_width == 2));
        assert_eq!(placements[0].clip_col, 5);
        assert_eq!(placements[1].clip_col, 9);
        assert_eq!(core.formulas.overlays[0].raster.handle.id(), handle);
        // Visible non-reserved text is still a hard boundary, never an occlusion.
        core.feed(b"\x1b[4;6HXX");
        assert!(core
            .formulas
            .placements(&core.term)
            .iter()
            .all(|p| p.height == 1));
        core.feed(
            format!("\x1b[2;6H{reserved}\x1b[3;6H{slot}\x1b[4;6H{reserved}\x1b[5;6H{reserved}")
                .as_bytes(),
        );
        frame["items"][0]["clips"] = serde_json::json!([{"row":0,"col":0,"width":40,"height":12}]);
        send(&mut core, &frame);
        let placements = core.formulas.placements(&core.term);
        assert_eq!(placements.len(), 1);
        assert_eq!(
            (
                placements[0].height,
                placements[0].above,
                placements[0].clip_width
            ),
            (3, 1, 6)
        );
        assert_eq!(core.formulas.overlays[0].raster.handle.id(), handle);
    }
    #[test]
    fn reverse_scroll_only_reuses_live_vector_geometry_from_this_session() {
        let dir = Arc::new(tempfile::tempdir().unwrap());
        let lumen_media::media::CacheWrite::Stored { id, .. } = lumen_media::media::store_vector(
            dir.path(),
            "0123456789abcdef",
            24,
            18,
            &[1, 2, 3],
            None,
        )
        .unwrap() else {
            panic!()
        };
        let (tx, rx) = mpsc::channel();
        let mut f = Formulas {
            accept_vectors: true,
            media_dir: Some(dir),
            on_ready: Some(Arc::new(move || {
                let _ = tx.send(());
            })),
            ..Default::default()
        };
        let mut frame = serde_json::json!({"v":3,"owner":"nvim","cols":80,"rows":24,
            "foreground":"#ffffff","background":"#14181b","images":[id],
            "items":[{"id":"1:1:32","kind":"math","row":2,"col":1,"width":20,"height":1,"image":0}]});
        let send = |f: &mut Formulas, frame: &serde_json::Value| {
            f.receive(STANDARD.encode(frame.to_string()).as_bytes(), 80, 24)
        };
        send(&mut f, &frame);
        rx.recv_timeout(std::time::Duration::from_secs(3)).unwrap();
        f.poll();
        let handle = f.overlays[0].raster.handle.id();
        let mut empty = frame.clone();
        empty["items"] = serde_json::json!([]);
        send(&mut f, &empty);
        assert!(f.overlays.is_empty());
        for row in (0..22).rev() {
            frame["items"][0]["row"] = row.into();
            send(&mut f, &frame);
            assert_eq!(f.overlays[0].item.row, row);
            assert_eq!(f.overlays[0].raster.handle.id(), handle);
            send(&mut f, &empty);
        }
        f.close_session();
        assert!(f.recent_vectors.is_empty());
    }
    #[test]
    fn private_cache_v2_only_reads_valid_ids_and_checks_geometry() {
        let dir = Arc::new(tempfile::tempdir().unwrap());
        let image = lumen_media::media::single(image::RgbaImage::new(20, 10), (20, 10), 1, 1);
        let id = lumen_media::media::save_cache(dir.path(), &image).unwrap();
        let mut f = Formulas {
            media_dir: Some(dir),
            ..Formulas::default()
        };
        let mut frame = serde_json::json!({"v":2,"owner":"nvim","cols":80,"rows":24,"foreground":"#ffffff","background":"#14181b","images":[id],"items":[{"id":"win:buf:1","kind":"image","image":0,"row":0,"col":0,"width":80,"height":20,"content_rows":20,"zoom":2.0}]});
        let send = |f: &mut Formulas, frame: &serde_json::Value| {
            f.receive(
                STANDARD
                    .encode(serde_json::to_vec(frame).unwrap())
                    .as_bytes(),
                80,
                24,
            );
        };
        send(&mut f, &frame);
        await_frame(&mut f, 1, 0);
        assert_eq!(f.overlays.len(), 1);
        frame["items"][0]["pan_x"] = serde_json::json!(1.1);
        send(&mut f, &frame);
        await_frame(&mut f, 0, 1);
        assert!(f.overlays.is_empty());
        frame["items"][0]["pan_x"] = serde_json::json!(0.5);
        frame["images"][0] = serde_json::json!("../asset-escape.lmp");
        send(&mut f, &frame);
        await_frame(&mut f, 0, 2);
        assert!(f.overlays.is_empty());
        assert!(f.errors >= 2);
        f.close_session();
        assert!(f.worker.is_none());
    }
    fn png() -> String {
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(24, 16, image::Rgba([240, 40, 30, 255]))
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        STANDARD.encode(bytes.into_inner())
    }
    #[test]
    fn local_image_decoder_and_limits() {
        let raster = render_image(&png()).unwrap();
        assert_eq!((raster.width, raster.height), (24, 16));
        assert!(render_image(&STANDARD.encode(b"not an image")).is_err());
        assert!(render_image(&"A".repeat(2_796_205)).is_err());
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::RgbImage::new(4097, 1)
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        assert!(render_image(&STANDARD.encode(bytes.into_inner())).is_err());
    }
    #[test]
    fn jpeg_and_webp_decode_without_external_tools() {
        for format in [image::ImageFormat::Jpeg, image::ImageFormat::WebP] {
            let mut bytes = std::io::Cursor::new(Vec::new());
            image::RgbImage::from_pixel(30, 20, image::Rgb([30, 220, 60]))
                .write_to(&mut bytes, format)
                .unwrap();
            assert_eq!(
                render_image(&STANDARD.encode(bytes.into_inner()))
                    .unwrap()
                    .height,
                20
            );
        }
    }
    fn image_frame() -> serde_json::Value {
        serde_json::json!({"v":1,"owner":"nvim","cols":80,"rows":24,
            "foreground":"#ffffff","background":"#14181b","images":[png()],
            "items":[{"kind":"image","row":1,"col":1,"width":30,"height":8,"image":0},
            {"kind":"image","row":1,"col":41,"width":30,"height":8,"image":0}]})
    }
    #[test]
    fn image_frame_deduplicates_and_closes_worker() {
        let (tx, rx) = mpsc::channel();
        let mut f = Formulas {
            on_ready: Some(Arc::new(move || {
                let _ = tx.send(());
            })),
            ..Default::default()
        };
        f.receive(
            STANDARD.encode(image_frame().to_string()).as_bytes(),
            80,
            24,
        );
        rx.recv_timeout(std::time::Duration::from_secs(3)).unwrap();
        f.poll();
        assert!(!f.is_animating());
        assert_eq!(f.overlays.len(), 2);
        assert_eq!(f.errors, 0);
        assert_eq!(
            f.overlays[0].raster.handle.id(),
            f.overlays[1].raster.handle.id()
        );
        f.close_session();
        assert!(f.worker.is_none() && f.overlays.is_empty());
    }
    #[test]
    fn rejects_missing_image_asset_and_stale_geometry() {
        let mut f = Formulas::default();
        let mut frame = image_frame();
        frame["items"][0]["image"] = 9.into();
        f.receive(STANDARD.encode(frame.to_string()).as_bytes(), 80, 24);
        f.receive(
            STANDARD.encode(image_frame().to_string()).as_bytes(),
            40,
            24,
        );
        assert_eq!(f.errors, 2);
        assert!(f.worker.is_none());
    }
    #[test]
    fn expanded_fraction_and_integral_fit_readable_slot() {
        for source in [r"\frac{a+b}{c}", r"\int_0^1 x\,dx"] {
            let r = render(source, "#ffffff", false).unwrap();
            let scale = (78. / r.height as f32).min(160. / r.width as f32).min(1.);
            assert!(scale >= 0.8, "Readable scale for {source}: {scale}");
        }
    }
    #[test]
    fn native_fraction_integral_sum_matrix() {
        for s in [
            r"\frac{a+b}{c}",
            r"\int_0^\infty e^{-x^2}\,dx",
            r"\int_0^\infty e^{-x^2}\,dx = \frac{\sqrt{\pi}}{2}",
            r"\sum_{n=1}^{\infty}\frac{1}{n^2}",
            r"\begin{pmatrix}a&b\\c&d\end{pmatrix}",
        ] {
            let r = render(s, "#d6dedc", false).unwrap_or_else(|e| panic!("{s}: {e}"));
            assert!(r.width > 10 && r.height > 10);
        }
    }
    #[test]
    fn rejects_code_macro_and_excessive_depth() {
        for s in [
            "#read(\"secret\")",
            r"\input{secret}",
            r"\def\x{\x}\x",
            &"{".repeat(80),
        ] {
            assert!(render(s, "#d6dedc", false).is_err());
        }
        assert!(render("x", "red", false).is_err());
    }
    #[test]
    fn inline_math_uses_compact_text_style() {
        let inline = render(r"\sum_{n=1}^{N}x_n", "#ffffff", true).unwrap();
        let display = render(r"\sum_{n=1}^{N}x_n", "#ffffff", false).unwrap();
        assert!(inline.height < display.height);
        assert!(inline.width > 10);
    }
    #[test]
    fn inline_fraction_keeps_pixels_below_fraction_bar() {
        let r = render(r"\frac{a+b}{c}", "#ffffff", true).unwrap();
        let pixels = r.handle.pixels();
        let ink: Vec<_> = pixels
            .chunks_exact(r.width as usize * 4)
            .map(|row| row.chunks_exact(4).filter(|p| p[3] > 32).count())
            .collect();
        let bar = ink.iter().enumerate().max_by_key(|(_, n)| *n).unwrap().0;
        let bottom = ink.iter().rposition(|&n| n > 0).unwrap();
        if let Some(dir) = std::env::var_os("LUMEN_MATH_DEBUG_DIR") {
            image::save_buffer(
                std::path::Path::new(&dir).join("inline-fraction.png"),
                pixels,
                r.width,
                r.height,
                image::ColorType::Rgba8,
            )
            .unwrap();
        }
        assert!(
            bottom > bar + 3,
            "Denominator clipped: bar={bar} bottom={bottom} size={}x{} converted={}",
            r.width,
            r.height,
            mitex::convert_math_no_macro(r"\frac{a+b}{c}", None).unwrap()
        );
    }
    #[test]
    fn stale_results_never_restore_cleared_overlay() {
        let mut f = Formulas::default();
        let data = STANDARD.encode(r##"{"v":1,"owner":"nvim","cols":80,"rows":24,"foreground":"#d6dedc","background":"#14181b","items":[{"kind":"math","row":1,"col":1,"width":60,"height":5,"source":"x^2"}]}"##);
        f.receive(data.as_bytes(), 80, 24);
        f.clear();
        for _ in 0..50 {
            f.poll();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(f.overlays.is_empty());
    }
}

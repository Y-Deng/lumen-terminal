//! Keep one exact snapshot and GPU slot per visible row. The ring buffer's
//! address is only a lookup hint; correctness always depends on cell equality.
use super::{
    cell_width, draw_glyph, glyph_font, grid_text, terminal_gpu as gpu, TerminalView, CELL_H,
    CELL_W,
};
use alacritty_terminal::{
    index::{Column, Line},
    term::{
        cell::{Cell, Flags},
        color::COUNT,
    },
    vte::ansi::Rgb,
};
use iced::{
    advanced::{
        graphics::text::{
            self,
            cosmic_text::{SwashCache, SwashContent},
        },
        renderer, Renderer as _,
    },
    Color, Font, Point, Rectangle, Renderer,
};
use iced_wgpu::primitive::Renderer as _;
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, LazyLock,
    },
};

static ENABLED: LazyLock<bool> =
    LazyLock::new(|| std::env::var("LUMEN_RENDERER").as_deref() != Ok("classic"));
static GENERATION: AtomicU64 = AtomicU64::new(1);
pub(crate) fn enabled() -> bool {
    *ENABLED
}

#[derive(Clone, Copy)]
struct Glyph {
    left: i32,
    top: i32,
    rect: [u16; 4],
}

#[derive(Default)]
struct Atlas {
    glyphs: HashMap<(Font, char), Option<Glyph>>,
    masks: Arc<Vec<Arc<gpu::Mask>>>,
    swash: Option<SwashCache>,
    x: u32,
    y: u32,
    bottom: u32,
}

impl Atlas {
    fn get(&mut self, font: Font, c: char, scale: f32) -> Option<Glyph> {
        if let Some(g) = self.glyphs.get(&(font, c)) {
            return *g;
        }
        // Unsupported and over-budget glyphs retain Iced's normal fallback.
        if self.glyphs.len() >= 16384 {
            return None;
        }
        let value = self.raster(font, c, scale);
        self.glyphs.insert((font, c), value);
        value
    }
    fn raster(&mut self, font: Font, c: char, scale: f32) -> Option<Glyph> {
        let mut fonts = text::font_system().write().ok()?;
        let system = fonts.raw();
        let (glyph, baseline) = grid_text::reference(system, font, c)?;
        let p = glyph.physical((0., 0.), scale);
        let image = self
            .swash
            .get_or_insert_with(SwashCache::new)
            .get_image_uncached(system, p.cache_key)?;
        let place = image.placement;
        let (w, h) = (place.width, place.height);
        if image.content != SwashContent::Mask || w == 0 || h == 0 || w > gpu::SIDE || h > gpu::SIDE
        {
            return None;
        }
        if self.x + w > gpu::SIDE {
            self.x = 0;
            self.y = self.bottom;
        }
        if self.y + h > gpu::SIDE {
            return None;
        }
        let rect = [self.x as u16, self.y as u16, w as u16, h as u16];
        self.x += w;
        self.bottom = self.bottom.max(self.y + h);
        Arc::make_mut(&mut self.masks).push(Arc::new(gpu::Mask {
            rect,
            bytes: image.data,
        }));
        Some(Glyph {
            left: p.x + place.left,
            top: (baseline * scale).round() as i32 + p.y - place.top,
            rect,
        })
    }
}

struct Background {
    start: usize,
    end: usize,
    color: Color,
}
struct Row {
    slot: u32,
    cells: Vec<Cell>,
    backgrounds: Vec<Background>,
    vertices: Arc<Vec<gpu::Instance>>,
    fallback: Vec<(usize, Color)>,
    underline: Vec<(usize, Color)>,
}

impl Row {
    fn build(
        view: &TerminalView<'_>,
        origin: f32,
        cells: &[Cell],
        slot: u32,
        atlas: &mut Atlas,
    ) -> Self {
        let mut row = Self {
            slot,
            cells: cells.to_vec(),
            backgrounds: vec![],
            vertices: Arc::default(),
            fallback: vec![],
            underline: vec![],
        };
        let mut vertices = Vec::with_capacity(cells.len());
        for (i, cell) in cells.iter().enumerate() {
            let (fg, bg) = if cell.flags.contains(Flags::INVERSE) {
                (cell.bg, cell.fg)
            } else {
                (cell.fg, cell.bg)
            };
            let bg = crate::render_cache::color(view.core.color(bg));
            if bg != Color::from_rgb8(20, 24, 27) {
                match row.backgrounds.last_mut() {
                    Some(span) if span.end == i && span.color == bg => span.end += 1,
                    _ => row.backgrounds.push(Background {
                        start: i,
                        end: i + 1,
                        color: bg,
                    }),
                }
            }
            if cell.c == ' '
                || cell
                    .flags
                    .intersects(Flags::HIDDEN | Flags::WIDE_CHAR_SPACER)
            {
                continue;
            }
            let rgb = view.core.color(fg);
            let color = crate::render_cache::color(rgb);
            // Private use anchors depend on the *current* formula set. Check
            // these at paint time, even when the terminal row is unchanged.
            if cell.zerowidth().is_none()
                && (cell.c.is_ascii_graphic()
                    || matches!(cell.c,'\u{2e80}'..='\u{9fff}'|'\u{ff01}'..='\u{ffef}'))
            {
                if let Some(g) = atlas.get(
                    glyph_font(cell, view.chinese_font),
                    cell.c,
                    view.pixel_scale,
                ) {
                    let x = ((origin + i as f32 * CELL_W) * view.pixel_scale).round() as i32;
                    vertices.push(gpu::Instance {
                        pos: [x + g.left, g.top],
                        rect: g.rect,
                        ink: [rgb.r, rgb.g, rgb.b, 255],
                    });
                    if cell.flags.contains(Flags::UNDERLINE) {
                        row.underline.push((i, color));
                    }
                    continue;
                }
            }
            row.fallback.push((i, color));
        }
        row.vertices = Arc::new(vertices);
        row
    }
}

#[derive(PartialEq)]
struct Layout {
    cols: u16,
    rows: u16,
    scale: f32,
    x: f32,
    font: Option<&'static str>,
}
#[derive(Default)]
pub(super) struct Cache {
    layout: Option<Layout>,
    palette: Vec<Option<Rgb>>,
    ordered: Vec<(usize, Row)>,
    generation: u64,
    atlas: Atlas,
}
impl Cache {
    pub(super) fn prepare(
        &mut self,
        view: &TerminalView<'_>,
        origin: Point,
        offset: usize,
    ) -> bool {
        let core = view.core;
        if !enabled()
            || core.cols == 0
            || core.rows == 0
            || usize::from(core.cols) * usize::from(core.rows) > 512_000
        {
            return false;
        }
        let layout = Layout {
            cols: core.cols,
            rows: core.rows,
            x: origin.x,
            scale: view.pixel_scale,
            font: view.chinese_font,
        };
        let colors = core.term.colors();
        if self.layout.as_ref() != Some(&layout)
            || self.palette.len() != COUNT
            || (0..COUNT).any(|i| colors[i] != self.palette[i])
        {
            if self
                .layout
                .as_ref()
                .is_some_and(|l| l.font != layout.font || l.scale != layout.scale)
            {
                self.atlas = Atlas::default();
            }
            self.layout = Some(layout);
            self.generation = GENERATION.fetch_add(1, Ordering::Relaxed);
            self.ordered.clear();
            self.palette = (0..COUNT).map(|i| colors[i]).collect();
        }
        let grid = core.term.grid();
        let source = |r: u16| {
            &grid[Line(i32::from(r) - offset as i32)][Column(0)..Column(core.cols as usize)]
        };
        let matches = |row: &Row, cells: &[Cell]| row.cells == cells;
        if self.ordered.len() == core.rows as usize
            && self
                .ordered
                .iter()
                .enumerate()
                .all(|(i, (ptr, _))| *ptr == source(i as u16).as_ptr() as usize)
        {
            for (i, (_, row)) in self.ordered.iter_mut().enumerate() {
                let cells = source(i as u16);
                if !matches(row, cells) {
                    *row = Row::build(view, origin.x, cells, row.slot, &mut self.atlas);
                }
            }
        } else {
            let mut old: HashMap<_, _> = self.ordered.drain(..).collect();
            let mut free = vec![true; core.rows as usize];
            let reuse: Vec<_> = (0..core.rows)
                .map(|i| {
                    let cells = source(i);
                    let key = cells.as_ptr() as usize;
                    let row = old.remove(&key).filter(|r| matches(r, cells));
                    if let Some(r) = &row {
                        free[r.slot as usize] = false;
                    }
                    (key, cells, row)
                })
                .collect();
            let mut free = free
                .iter()
                .enumerate()
                .filter_map(|(i, f)| f.then_some(i as u32));
            for (key, cells, row) in reuse {
                let row = row.unwrap_or_else(|| {
                    Row::build(
                        view,
                        origin.x,
                        cells,
                        free.next().expect("one slot per row"),
                        &mut self.atlas,
                    )
                });
                self.ordered.push((key, row));
            }
        }
        true
    }

    pub(super) fn backgrounds(&self, renderer: &mut Renderer, origin: Point) {
        for (r, (_, row)) in self.ordered.iter().enumerate() {
            for b in &row.backgrounds {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: Rectangle {
                            x: origin.x + b.start as f32 * CELL_W,
                            y: origin.y + r as f32 * CELL_H,
                            width: (b.end - b.start) as f32 * CELL_W,
                            height: CELL_H,
                        },
                        snap: true,
                        ..Default::default()
                    },
                    b.color,
                );
            }
        }
    }

    pub(super) fn paint(
        &self,
        view: &TerminalView<'_>,
        renderer: &mut Renderer,
        origin: Point,
        clip: Rectangle,
    ) {
        let scale = view.pixel_scale;
        let mut strips = Vec::with_capacity(self.ordered.len());
        for (r, (_, row)) in self.ordered.iter().enumerate() {
            let y = origin.y + r as f32 * CELL_H;
            let top = crate::display::snap_text_origin(Point::new(0., y), scale).y;
            strips.push(gpu::Strip {
                slot: row.slot,
                y: (top * scale) as i32,
                glyphs: row.vertices.clone(),
            });
            let underline = |renderer: &mut Renderer, i: usize, color| {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: Rectangle {
                            x: origin.x + i as f32 * CELL_W,
                            y: y + CELL_H - 2.,
                            width: cell_width(&row.cells[i]),
                            height: 1.,
                        },
                        ..Default::default()
                    },
                    color,
                );
            };
            for &(i, color) in &row.underline {
                underline(renderer, i, color);
            }
            for &(i, color) in &row.fallback {
                let cell = &row.cells[i];
                if view.core.formulas.hides_cell(cell.c, cell.fg) {
                    continue;
                }
                draw_glyph(
                    renderer,
                    cell,
                    Point::new(origin.x + i as f32 * CELL_W, y),
                    color,
                    clip,
                    view.chinese_font,
                    scale,
                );
                if cell.flags.contains(Flags::UNDERLINE) {
                    underline(renderer, i, color);
                }
            }
        }
        if !self.atlas.masks.is_empty() {
            renderer.draw_primitive(
                clip,
                gpu::Frame {
                    generation: self.generation,
                    masks: self.atlas.masks.clone(),
                    height: self.atlas.bottom,
                    cols: u32::from(view.core.cols),
                    strips,
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::Core;
    use alacritty_terminal::grid::Scroll;

    fn update(cache: &mut Cache, core: &Core, scale: f32) {
        let view = TerminalView {
            sampling: false,
            fixture: false,
            picker: None,
            id: 1,
            core,
            focused: true,
            workspace_size: iced::Size::new(800., 600.),
            zoom_shortcuts: true,
            chinese_font: None,
            pixel_scale: scale,
        };
        assert!(cache.prepare(&view, Point::new(8., 4.), core.term.grid().display_offset()));
    }

    #[test]
    fn row_slots_follow_scroll_and_refresh_for_edit_and_zoom() {
        if !enabled() {
            return;
        }
        let mut core = Core::new(32, 6);
        let mut cache = Cache::default();
        core.feed(b"one\r\ntwo\r\nthree\r\nfour\r\nfive\r\nsix\r\nseven");
        update(&mut cache, &core, 1.);
        let id = cache.generation;
        let original = cache
            .ordered
            .iter()
            .map(|(_, r)| r.vertices.clone())
            .collect::<Vec<_>>();
        core.feed(b"\x1b[2;2H!");
        update(&mut cache, &core, 1.);
        for (i, (_, row)) in cache.ordered.iter().enumerate() {
            assert_eq!(Arc::ptr_eq(&row.vertices, &original[i]), i != 1);
        }
        core.term.scroll_display(Scroll::Delta(1));
        update(&mut cache, &core, 1.);
        assert!(Arc::ptr_eq(&cache.ordered[1].1.vertices, &original[0]));
        let mut slots = cache
            .ordered
            .iter()
            .map(|(_, r)| r.slot)
            .collect::<Vec<_>>();
        slots.sort_unstable();
        assert_eq!(slots, [0, 1, 2, 3, 4, 5]);
        assert_eq!(id, cache.generation);
        update(&mut cache, &core, 1.25);
        assert_ne!(id, cache.generation);
        assert!(!Arc::ptr_eq(&cache.ordered[1].1.vertices, &original[0]));
    }

    #[test]
    fn palette_changes_refresh_ink_and_combining_marks_use_fallback() {
        if !enabled() {
            return;
        }
        let mut core = Core::new(32, 6);
        let mut cache = Cache::default();
        core.feed("\x1b[31mAe\u{301}".as_bytes());
        update(&mut cache, &core, 1.);
        assert_eq!(cache.ordered[0].1.fallback[0].0, 1);
        let before = cache.generation;
        core.feed(b"\x1b]4;1;rgb:31/76/29\x07");
        update(&mut cache, &core, 1.);
        assert_ne!(cache.generation, before);
        assert_eq!(cache.ordered[0].1.vertices[0].ink, [0x31, 0x76, 0x29, 255]);
    }
}

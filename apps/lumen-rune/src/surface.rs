//! Adapter from Lumen's terminal grid and private rasters to Rune display elements.
use alacritty_terminal::{
    index::{Column, Line},
    term::cell::{Cell, Flags},
    vte::ansi::CursorShape,
};
use linked_hash_map::LinkedHashMap;
use lumen_core::{
    core::Core,
    preview_layout::{Point, Rect},
    raster::{Color as Ink, Image},
};
use rune::{Color, El, GridRow, Pixels, Span, TextDecoration, el, grid, tok::TextStyle};
use std::rc::Rc;

pub const CW: f32 = 9.;
pub const CH: f32 = 20.;
pub const BG: u32 = 0x14181b;
#[cfg(windows)]
pub const DEFAULT_FONT: &str = "Microsoft YaHei UI";
#[cfg(target_os = "macos")]
pub const DEFAULT_FONT: &str = "PingFang SC";
#[cfg(target_os = "linux")]
pub const DEFAULT_FONT: &str = "Noto Sans CJK SC";
const SYMBOLS: &str = "Symbols Nerd Font Mono";
pub(crate) fn is_private(ch: char) -> bool {
    matches!(ch, '\u{e000}'..='\u{f8ff}' | '\u{f0000}'..='\u{ffffd}')
}
fn ink(c: Ink) -> Color {
    Color::srgb_u8(c.r, c.g, c.b)
}

// Kitty's first regular negative plane. Deeper images sit below cell fills.
// Keep the single-grid fast path unless an image sits *between* fills and text.
const ABOVE_BACKGROUND: i32 = -(1 << 30);

struct Row {
    raw: Vec<Cell>,
    revision: u64,
    layout: Rc<GridRow>,
    background: Option<Rc<GridRow>>,
    // Only a matching preview can hide a private-use cell. Neovim uses the
    // same Unicode ranges for file icons, so the code point alone is ambiguous.
    slots: Vec<(usize, bool)>,
    block: Option<usize>,
}
#[derive(Default)]
pub struct Surface {
    rows: LinkedHashMap<usize, Row>,
    // Alternate-screen apps often rewrite the same backing line in-place.
    // Keep displaced layouts for a short reverse scroll, independent of y.
    recent: LinkedHashMap<u64, Row>,
    revision: u64,
    visible: Vec<usize>,
    pixels: RasterCache,
    pub vectors: crate::paths::Cache,
    scale: f32,
    font: Option<&'static str>,
    // A pane whose content is unchanged can reuse the entire immutable element.
    // Keep focused and covered versions until the underlying grid changes.
    cached: [Option<El>; 2],
    palette: Vec<Option<alacritty_terminal::vte::ansi::Rgb>>,
}

fn fingerprint(cells: &[Cell], block: Option<usize>) -> u64 {
    // A candidate index only. Compare the full cells and preview visibility
    // before reuse, including combining marks, colors and cursor position.
    cells
        .iter()
        .fold(block.unwrap_or(usize::MAX) as u64, |h, c| {
            h.rotate_left(7)
                .wrapping_add(c.c as u64)
                .wrapping_mul(0x9e3779b1)
        })
}
impl Row {
    fn slots_match(&self, core: &Core, cells: &[Cell]) -> bool {
        self.slots
            .iter()
            .all(|&(x, hidden)| core.formulas.hides_cell(cells[x].c, cells[x].fg) == hidden)
    }
}

fn shape(
    core: &Core,
    cells: &[Cell],
    scale: f32,
    block: Option<usize>,
    family: &'static str,
    separate: bool,
) -> Row {
    // Match the native monospace font's advance to the PTY grid.
    let advance = if cfg!(windows) { 1126. } else { 1233. };
    let style = TextStyle::new(CW * scale * 2048. / advance, 400.)
        .mono()
        .lh(CH * scale)
        .features("'liga' 0, 'calt' 0, 'kern' 0");
    let mut line = String::with_capacity(cells.len());
    let mut spans = Vec::new();
    let mut pinned = Vec::new();
    let mut strikes = Vec::<TextDecoration>::new();
    let mut fills = Vec::<(u16, u16, Ink)>::new();
    let mut current = None;
    let mut slots = Vec::new();
    for (i, c) in cells.iter().enumerate() {
        let (fg, bg) = if c.flags.contains(Flags::INVERSE) {
            (c.bg, c.fg)
        } else {
            (c.fg, c.bg)
        };
        // Rune's opaque grid caret covers the glyph. Recolor the cell instead,
        // including both columns of a double-width character.
        let cursor = block == Some(i)
            || (c.flags.contains(Flags::WIDE_CHAR_SPACER) && i > 0 && block == Some(i - 1));
        let (fg, bg) = if cursor {
            (Ink::from_rgb8(20, 24, 27), Ink::from_rgb8(255, 213, 114))
        } else {
            (core.color(fg), core.color(bg))
        };
        let x = i as u16;
        if (bg.r, bg.g, bg.b) != (20, 24, 27) {
            match fills.last_mut() {
                Some((_, end, last)) if *last == bg && *end == x => *end += 1,
                _ => fills.push((x, x + 1, bg)),
            }
        }
        let flags = c.flags & (Flags::BOLD | Flags::ITALIC | Flags::ALL_UNDERLINES | Flags::DIM);
        if current != Some((fg, flags)) {
            current = Some((fg, flags));
            let mut span = Span::new(i, cells.len()).color(ink(fg));
            if flags.contains(Flags::BOLD) {
                span = span.bold();
            }
            if flags.contains(Flags::ITALIC) {
                span = span.italic();
            }
            if flags.intersects(Flags::ALL_UNDERLINES) {
                span = span.underline(ink(fg));
            }
            if let Some(prev) = spans.last_mut() {
                let prev: &mut Span = prev;
                prev.end = i as u32;
            }
            spans.push(span);
        }
        let symbol = is_private(c.c);
        let hidden = symbol && core.formulas.hides_cell(c.c, c.fg);
        // Each grid column is one byte in the line, including the placeholders
        // for pinned Unicode glyphs. Decorate both cells of a wide character.
        if c.flags.contains(Flags::STRIKEOUT)
            && !c.flags.intersects(Flags::HIDDEN | Flags::WIDE_CHAR_SPACER)
            && !hidden
        {
            let end = cells
                .len()
                .min(i + 1 + usize::from(c.flags.contains(Flags::WIDE_CHAR)));
            if let Some(last) = strikes.last_mut().filter(|s| s.end == i as u32) {
                last.end = end as u32;
            } else {
                strikes.push(TextDecoration::strikethrough(i..end));
            }
        }
        if symbol {
            slots.push((i, hidden));
        }
        if c.flags
            .intersects(Flags::HIDDEN | Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
            || hidden
            || (core.presentation.capture_keys && crate::paths::marker(c).is_some())
        {
            line.push(' ');
        } else if c.c.is_ascii() && c.zerowidth().is_none() {
            line.push(c.c);
        } else {
            line.push(' ');
            let mut text = c.c.to_string();
            if let Some(rest) = c.zerowidth() {
                text.extend(rest.iter());
            }
            let wide = c.flags.contains(Flags::WIDE_CHAR);
            let mut font = style;
            if symbol {
                font = TextStyle::new(16. * scale, 400.)
                    .family(rune::Family::Named(SYMBOLS))
                    .lh(CH * scale);
            } else if wide {
                font = TextStyle::new(
                    15. * scale,
                    if flags.contains(Flags::BOLD) {
                        650.
                    } else {
                        400.
                    },
                )
                .family(rune::Family::Named(family))
                .lh(CH * scale);
            }
            if flags.contains(Flags::ITALIC) && !symbol {
                font = font.italic();
            }
            pinned.push((x, if wide { 2 } else { 1 }, text, font, ink(fg)));
        }
    }
    let mut layout = GridRow::new(line, spans, style).byte_order(true).wraps(
        cells
            .last()
            .is_some_and(|c| c.flags.contains(Flags::WRAPLINE)),
    );
    for (x, w, text, font, fg) in pinned {
        layout = layout.cell(x, w, text, font, fg);
    }
    if !strikes.is_empty() {
        layout = layout.text_decorations(strikes);
    }
    let mut background = separate.then(|| GridRow::new("", vec![], style));
    for (a, b, color) in fills {
        if let Some(bg) = background.take() {
            background = Some(bg.fill(a, b, ink(color)));
        } else {
            layout = layout.fill(a, b, ink(color));
        }
    }
    Row {
        raw: cells.to_vec(),
        revision: 0,
        layout: Rc::new(layout),
        background: background.map(Rc::new),
        slots,
        block,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn kitty_z_boundary_separates_fills_only_while_needed() {
        let mut core = Core::new(20, 4);
        let mut s = Surface::default();
        core.feed(b"\x1b[?1049h\x1b[?25l\x1b[44mABC\x1b[0m\r");
        for (id, z, separate) in [
            (1, -1073741825, false),
            (2, -1073741824, true),
            (3, -1, true),
            (4, 0, false),
        ] {
            core.feed(
                format!(
                    "\x1b_Ga=d,d=A;\x1b\\\r\x1b_Ga=T,f=24,i={id},s=1,v=1,c=2,r=1,z={z};/wAA\x1b\\"
                )
                .as_bytes(),
            );
            assert_eq!(core.graphics.pictures.last().unwrap().z, z);
            s.invalidate();
            s.paint(&mut core, 1., true);
            let row = &s.rows[&s.visible[0]];
            assert_eq!(row.background.is_some(), separate);
            assert_eq!(row.layout.fills.is_empty(), separate);
            if let Some(bg) = &row.background {
                assert_eq!(bg.fills.len(), 1);
            }
        }
        core.feed(b"\x1b[?1049l");
        s.invalidate();
        s.paint(&mut core, 1., true);
        assert!(core.graphics.pictures.is_empty());
        assert!(s.rows[&s.visible[0]].background.is_none());
    }
    #[test]
    fn strike_spans_follow_terminal_columns_and_clear_on_source_reveal() {
        let mut core = Core::new(40, 8);
        core.feed("a\x1b[9m中b\x1b[29mc\x1b[9md\x1b[0me".as_bytes());
        let mut cells = core.term.grid()[Line(0)][Column(0)..Column(7)].to_vec();
        let row = shape(&core, &cells, 1., None, DEFAULT_FONT, false);
        assert_eq!(
            row.layout.decorations(),
            &[
                TextDecoration::strikethrough(1..4),
                TextDecoration::strikethrough(5..6)
            ]
        );
        for c in &mut cells {
            c.flags.remove(Flags::STRIKEOUT);
        }
        assert!(
            shape(&core, &cells, 1., None, DEFAULT_FONT, false)
                .layout
                .decorations()
                .is_empty()
        );
    }

    #[test]
    fn scroll_reuse_never_masks_intervening_output_or_eviction() {
        use alacritty_terminal::grid::Scroll;
        let mut core = Core::new(68, 21);
        let mut surface = Surface::default();
        for i in 0..350 {
            core.feed(format!("{i} 中文 e\u{301}\r\n").as_bytes());
        }
        for i in 0..2400 {
            if i % 31 == 0 {
                core.feed(format!("insert {i}\r\n").as_bytes());
                surface.invalidate();
            }
            let dir = if i % 160 < 80 { 1 } else { -1 };
            for _ in 0..(1 + i % 2) {
                surface.scroll(&mut core, Scroll::Delta(2 * dir));
            }
            let _ = surface.paint(&mut core, 1., true);
            let grid = core.term.grid();
            assert_eq!(surface.visible.len(), core.rows as usize);
            for (y, key) in surface.visible.iter().enumerate() {
                let line = Line(y as i32 - grid.display_offset() as i32);
                let actual = &grid[line][Column(0)..Column(core.cols as usize)];
                assert!(surface.rows[key].raw == actual, "step {i}, row {y}");
            }
            assert!(surface.rows.len() <= core.rows as usize * 5);
        }
    }

    #[test]
    fn dirty_rows_match_the_actual_viewport_under_scroll_reflow_and_alternate_screen() {
        use alacritty_terminal::grid::Scroll;
        let mut core = Core::new(86, 28);
        let mut surface = Surface::default();
        let mut state = 437u32;
        for step in 0..2800 {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            match state % 19 {
                0 => core.resize(38 + (state % 60) as u16, 6 + (state % 25) as u16),
                1 => surface.scroll(&mut core, Scroll::Delta((state % 13) as i32 - 6)),
                2 => {
                    core.feed(b"\x1b[?1049h");
                }
                3 => {
                    core.feed(b"\x1b[?1049l");
                }
                4 => {
                    core.feed(b"\x1b[1;1H\x1b[2K");
                }
                5 => {
                    core.feed(b"\x1b[3;6H\x1b[4P");
                }
                6 => {
                    core.feed(b"\x1b[38;2;241;241;241m\x1b[2L");
                }
                7 => {
                    core.feed(b"\x1b[0m\x1b[2M");
                }
                8 => {
                    core.feed(b"\x1b[1;1H\x1b[3S");
                }
                _ => {
                    core.feed(format!("行内公式 {step} e\u{301} 光标\r\n").as_bytes());
                }
            }
            use alacritty_terminal::grid::Dimensions;
            let grid = core.term.grid();
            assert!(
                grid.display_offset() <= grid.history_size(),
                "step {step} op {} offset {} history {} rows {}",
                state % 19,
                grid.display_offset(),
                grid.history_size(),
                core.rows
            );
            if state % 19 != 1 {
                surface.invalidate();
            }
            let _ = surface.paint(&mut core, 1., true);
            let grid = core.term.grid();
            for (y, key) in surface.visible.iter().enumerate() {
                let row = &grid[Line(y as i32 - grid.display_offset() as i32)]
                    [Column(0)..Column(core.cols as usize)];
                assert!(
                    surface.rows[key].raw == row,
                    "stale row {y} step {step}, operation {}",
                    state % 19
                );
            }
            assert!(surface.rows.len() <= core.rows as usize * 5);
        }
    }
    #[test]
    fn preview_anchors_are_rechecked_even_if_characters_do_not_change() {
        let core = Core::new(80, 24);
        for c in ['\u{e000}', '\u{f8ff}', '\u{f0000}', '\u{fef80}', 'A', '中'] {
            let cell = Cell {
                c,
                ..Cell::default()
            };
            assert_eq!(
                !shape(&core, &[cell], 1., None, DEFAULT_FONT, false)
                    .slots
                    .is_empty(),
                !matches!(c, 'A' | '中')
            );
        }
    }
    #[test]
    fn moving_rasters_share_pixels_and_respect_both_cache_limits() {
        let mut cache = RasterCache::default();
        let image = Image::from_rgba(1, 1, vec![20, 50, 80, 255]);
        for n in 0..300 {
            let pixels = cache.get(&image);
            assert!(
                pixels
                    .with_rgba(|_, _, bytes| bytes.as_ptr() == image.pixels().as_ptr())
                    .unwrap()
            );
            cache.get(&Image::from_rgba(1, 1, vec![n as u8, 0, 0, 255]));
            assert!(cache.entries.len() <= 192);
            assert!(cache.entries.contains_key(&image.id()));
        }
        for _ in 0..8 {
            cache.get(&Image::from_rgba(1024, 1024, vec![1; 4 * 1024 * 1024]));
            assert!(cache.bytes <= RasterCache::LIMIT);
        }
        assert_eq!(cache.entries.len(), 6);
    }

    #[test]
    fn reversing_at_the_history_limit_reuses_recent_rows() {
        use alacritty_terminal::grid::Scroll;
        let mut core = Core::new(80, 16);
        let mut surface = Surface::default();
        for i in 0..300 {
            core.feed(format!("row {i} 中文\r\n").as_bytes());
        }
        for _ in 0..80 {
            surface.scroll(&mut core, Scroll::Delta(1));
            let _ = surface.paint(&mut core, 1., false);
            assert!(surface.rows.len() <= 64);
        }
        let recent: Vec<_> = surface.rows.values().map(|r| r.layout.clone()).collect();
        for _ in 0..48 {
            surface.scroll(&mut core, Scroll::Delta(-1));
            let _ = surface.paint(&mut core, 1., false);
            for key in &surface.visible {
                assert!(
                    recent
                        .iter()
                        .any(|r| Rc::ptr_eq(r, &surface.rows[key].layout))
                );
            }
        }
    }

    #[test]
    fn reverse_repaint_reuses_layout_but_rechecks_color() {
        let mut core = Core::new(80, 20);
        let mut s = Surface::default();
        core.feed(b"\x1b[?1049h\x1b[?25lfirst");
        let _ = s.paint(&mut core, 1., true);
        let first = s.rows[&s.visible[0]].layout.clone();
        for (bytes, same) in [
            ("\x1b[Hother", false),
            ("\x1b[Hfirst", true),
            ("\x1b[H\x1b[31mfirst", false),
        ] {
            core.feed(bytes.as_bytes());
            s.invalidate();
            let _ = s.paint(&mut core, 1., true);
            assert_eq!(Rc::ptr_eq(&first, &s.rows[&s.visible[0]].layout), same);
        }
    }
    #[test]
    fn moving_block_invalidates_only_cursor_row() {
        let mut core = Core::new(80, 24);
        core.feed(b"abc\x1b[H");
        let mut surface = Surface::default();
        let _ = surface.paint(&mut core, 1., true);
        let old: Vec<_> = surface.rows.values().map(|r| r.layout.clone()).collect();
        core.feed(b"\x1b[C");
        surface.invalidate();
        let _ = surface.paint(&mut core, 1., true);
        assert_eq!(
            surface
                .rows
                .values()
                .filter(|r| old.iter().any(|p| Rc::ptr_eq(p, &r.layout)))
                .count(),
            23
        );
        assert!(surface.rows.values().any(|r| r.block == Some(1)));
        let _ = surface.paint(&mut core, 1., false);
        assert!(surface.rows.values().all(|r| r.block.is_none()));
    }
}

// Preserve a bounded working set across brief gaps between Neovim frames.
// Clipping and position belong exclusively to the current placement list.
#[derive(Default)]
struct RasterCache {
    entries: LinkedHashMap<u64, (Pixels, usize)>,
    bytes: usize,
}
impl RasterCache {
    const LIMIT: usize = 24 * 1024 * 1024;
    fn get(&mut self, image: &Image) -> Pixels {
        if let Some((pixels, _)) = self.entries.get_refresh(&image.id()) {
            return pixels.clone();
        }
        let pixels = Pixels::from_shared(image.width(), image.height(), image.shared_pixels());
        let size = image.pixels().len();
        if size <= Self::LIMIT {
            self.bytes += size;
            self.entries.insert(image.id(), (pixels.clone(), size));
            while self.entries.len() > 192 || self.bytes > Self::LIMIT {
                let (_, (_, old)) = self.entries.pop_front().unwrap();
                self.bytes -= old;
            }
        }
        pixels
    }
}

struct Layer {
    vector: Option<(std::sync::Arc<[u8]>, u32)>,
    clip: Rect,
    bounds: Rect,
    bg: Option<Ink>,
    image: Image,
}
impl Surface {
    pub fn invalidate(&mut self) {
        self.revision += 1;
        self.cached = [None, None];
    }
    // Moving the viewport changes no backing cells. A write, resize or change
    // of font invalidates this shortcut even if it precedes a scroll in one frame.
    pub fn scroll(&mut self, core: &mut Core, delta: alacritty_terminal::grid::Scroll) {
        core.term.scroll_display(delta);
        self.cached = [None, None];
    }
    pub fn frame_current(&self) -> bool {
        self.cached.iter().any(Option::is_some)
    }
    pub fn font(&mut self, family: &'static str) {
        if self.font != Some(family) {
            self.font = Some(family);
            self.rows.clear();
            self.recent.clear();
            self.invalidate();
        }
    }
    pub fn paint(&mut self, core: &mut Core, scale: f32, active: bool) -> El {
        if let Some(frame) = &self.cached[active as usize]
            && self.scale == scale
        {
            return frame.clone();
        }
        let family = self.font.unwrap_or(DEFAULT_FONT);
        let colors = core.term.colors();
        let n = alacritty_terminal::term::color::COUNT;
        if self.scale != scale
            || self.palette.len() != n
            || (0..n).any(|i| colors[i] != self.palette[i])
        {
            self.rows.clear();
            self.recent.clear();
            self.palette = (0..n).map(|i| colors[i]).collect();
            self.scale = scale;
            self.cached = [None, None];
        }
        // Damage is relative to the viewport. Pointer identity alone is insufficient
        // after scrollback or a resize, as Alacritty recycles backing rows.
        let mut changed = [false; 240];
        match core.term.damage() {
            alacritty_terminal::term::TermDamage::Full => changed.fill(true),
            alacritty_terminal::term::TermDamage::Partial(lines) => {
                for line in lines {
                    if let Some(flag) = changed.get_mut(line.line) {
                        *flag = true;
                    }
                }
            }
        }
        core.term.reset_damage();
        let alternate = core
            .term
            .mode()
            .contains(alacritty_terminal::term::TermMode::ALT_SCREEN);
        if !alternate {
            self.recent.clear();
        }
        let content = core.term.renderable_content();
        let offset = content.display_offset;
        let data = core.term.grid();
        let cursor = &content.cursor;
        let pos = cursor.point;
        let show = active && offset == 0 && cursor.shape != CursorShape::Hidden && pos.line.0 >= 0;
        let clip = Rect {
            x: 0.,
            y: 0.,
            width: core.cols as f32 * CW,
            height: core.rows as f32 * CH,
        };
        let mut layers = Vec::new();
        for im in &core.graphics.pictures {
            let [sx, sy, sw, sh] = im.source_rect();
            if sw == 0 || sh == 0 {
                continue;
            }
            let x = im.column as f32 * CW;
            let y = (im.row + offset as i32) as f32 * CH;
            let fit = (im.cell_width() * CW / sw as f32).min(im.cell_height() * CH / sh as f32);
            let slice = Rect {
                x: x + im.left * CW,
                y: y + im.top * CH,
                width: (im.right - im.left) * CW,
                height: (im.bottom - im.top) * CH,
            };
            let visible = Rect {
                x,
                y,
                width: sw as f32 * fit,
                height: sh as f32 * fit,
            };
            if let Some(c) = slice
                .intersection(&clip)
                .and_then(|r| r.intersection(&visible))
            {
                layers.push((
                    im.z,
                    Layer {
                        clip: c,
                        bg: None,
                        image: im.handle.clone(),
                        vector: None,
                        bounds: Rect {
                            x: x - sx as f32 * fit,
                            y: y - sy as f32 * fit,
                            width: im.width as f32 * fit,
                            height: im.height as f32 * fit,
                        },
                    },
                ));
            }
        }
        layers.sort_by_key(|p| p.0);
        let separate = layers
            .iter()
            .any(|(z, _)| (ABOVE_BACKGROUND..0).contains(z));
        let mut backgrounds = Vec::new();
        let previous = std::mem::take(&mut self.visible);
        let mut visible = Vec::with_capacity(core.rows as usize);
        let mut rows = Vec::with_capacity(core.rows as usize);
        for y in 0..core.rows {
            let cells =
                &data[Line(y as i32 - offset as i32)][Column(0)..Column(core.cols as usize)];
            let key = cells.as_ptr() as usize;
            let block = (show && cursor.shape == CursorShape::Block && pos.line.0 == i32::from(y))
                .then_some(pos.column.0);
            let y = y as usize;
            let clean = previous.get(y) == Some(&key) && !changed.get(y).copied().unwrap_or(true);
            let cached = self.rows.get_refresh(&key).filter(|row| {
                row.block == block
                    && row.background.is_some() == separate
                    && row.raw.len() == cells.len()
                    && (row.revision == self.revision || clean || row.raw == cells)
                    && row.slots_match(core, cells)
            });
            if let Some(row) = cached {
                row.revision = self.revision;
                if let Some(bg) = &row.background {
                    backgrounds.push(bg.clone());
                }
                rows.push(row.layout.clone());
            } else {
                let reused = if alternate {
                    self.recent.remove(&fingerprint(cells, block)).filter(|r| {
                        r.block == block
                            && r.background.is_some() == separate
                            && r.raw == cells
                            && r.slots_match(core, cells)
                    })
                } else {
                    None
                };
                let mut row =
                    reused.unwrap_or_else(|| shape(core, cells, scale, block, family, separate));
                row.revision = self.revision;
                if let Some(bg) = &row.background {
                    backgrounds.push(bg.clone());
                }
                rows.push(row.layout.clone());
                if let Some(old) = self.rows.insert(key, row)
                    && alternate
                {
                    self.recent.insert(fingerprint(&old.raw, old.block), old);
                }
            }
            visible.push(key);
        }
        // All visible rows have just been touched. Discard only the oldest
        // surplus instead of releasing several screens on a single wheel tick.
        while self.rows.len() > core.rows as usize * 4 {
            self.rows.pop_front();
        }
        while self.recent.len() > (core.rows as usize * 3).min(384) {
            self.recent.pop_front();
        }
        self.visible = visible;
        let mut panel = el()
            .size(clip.width * scale, clip.height * scale)
            .clip_rounded(0.);
        let mut text = grid(core.cols, CW * scale, CH * scale, rows).absolute(0., 0.);
        // A TUI can temporarily hide its cursor while repainting. Keep the
        // input context attached independently of the painted caret, even
        // while looking at history (committing text returns to the bottom).
        if active {
            text = text
                .grid_caret(
                    (pos.column.0 as u16).min(core.cols - 1),
                    (pos.line.0.max(0) as usize + offset).min(core.rows as usize - 1) as u16,
                )
                .ime_cursor();
        }
        // A block cursor is part of the underlying cell grid. At the first
        // column of a typeset line the preview covers it. Use the six-pixel
        // margin for a visible caret without covering a proportional glyph.
        let mut preview_caret = None;
        if offset == 0 {
            for p in core.formulas.placements(&core.term) {
                if let Some(g) = p.geometry(Point::default(), clip) {
                    for c in g.clips {
                        if show
                            && cursor.shape == CursorShape::Block
                            && p.overlay.item.align_left
                            && !p.overlay.item.inline
                            && pos.line.0 == i32::from(p.row)
                            && (p.col..p.col + i32::from(p.clip_width))
                                .contains(&(pos.column.0 as i32))
                            && let Some(visible) = c.intersection(&Rect {
                                x: p.col as f32 * CW,
                                y: p.row as f32 * CH,
                                width: 3.,
                                height: CH,
                            })
                        {
                            preview_caret = Some(visible);
                        }
                        layers.push((
                            i32::MAX,
                            Layer {
                                clip: c,
                                bounds: g.image,
                                bg: Some(p.overlay.background),
                                image: p.overlay.raster.handle.clone(),
                                vector: p
                                    .overlay
                                    .vector()
                                    .map(|v| (v.clone(), p.overlay.raster.width)),
                            },
                        ));
                    }
                }
            }
        }
        // Never keep previews around after exiting a full-screen application.
        if layers.is_empty()
            && !core
                .term
                .mode()
                .contains(alacritty_terminal::term::TermMode::ALT_SCREEN)
        {
            self.pixels = RasterCache::default();
            if !core.presentation.capture_keys {
                self.vectors = Default::default();
            }
        }
        self.vectors.preview_count = 0;
        let mut fills =
            separate.then(|| grid(core.cols, CW * scale, CH * scale, backgrounds).absolute(0., 0.));
        let mut glyphs = Some(text);
        for (z, layer) in layers {
            if z >= ABOVE_BACKGROUND
                && let Some(bg) = fills.take()
            {
                panel = panel.child(bg);
            }
            if z >= 0
                && let Some(text) = glyphs.take()
            {
                panel = panel.child(text);
            }
            let (a, b) = (layer.clip, layer.bounds);
            let content = if let Some((data, width)) = layer.vector {
                let Some(item) =
                    self.vectors
                        .preview(layer.image.id(), b.width * scale / width as f32, &data)
                else {
                    continue;
                };
                item
            } else {
                el().pixels(&self.pixels.get(&layer.image))
            };
            let mut crop = el()
                .absolute(a.x * scale, a.y * scale)
                .size(a.width * scale, a.height * scale)
                .clip_rounded(0.);
            if let Some(bg) = layer.bg {
                crop = crop.fill(ink(bg));
            }
            panel = panel.child(
                crop.child(
                    content
                        .absolute((b.x - a.x) * scale, (b.y - a.y) * scale)
                        .size(b.width * scale, b.height * scale),
                ),
            );
        }
        if let Some(text) = glyphs {
            panel = panel.child(text);
        }
        if offset == 0 {
            panel = self.vectors.replies(core, scale, panel);
        }
        if show {
            let color = Color::srgb(0xffd572);
            if let Some(caret) = preview_caret {
                panel = panel.child(
                    el().absolute(caret.x * scale, caret.y * scale)
                        .size(caret.width * scale, caret.height * scale)
                        .fill(color),
                );
            }
            let (x, y) = (
                pos.column.0 as f32 * CW * scale,
                pos.line.0 as f32 * CH * scale,
            );
            let stroke = (3. * scale).round();
            panel = match cursor.shape {
                CursorShape::Beam => {
                    panel.child(el().absolute(x, y).size(stroke, CH * scale).fill(color))
                }
                CursorShape::Underline => panel.child(
                    el().absolute(x, y + CH * scale - stroke)
                        .size(CW * scale, stroke)
                        .fill(color),
                ),
                CursorShape::HollowBlock => panel.child(
                    el().absolute(x, y)
                        .size(CW * scale, CH * scale)
                        .border(1., color),
                ),
                _ => panel,
            };
        }
        self.cached[active as usize] = Some(panel.clone());
        panel
    }
}

#[cfg(test)]
mod costs {
    use super::*;
    use std::{hint::black_box, time::Instant};
    #[test]
    #[ignore = "release CPU benchmark; run with --ignored --nocapture"]
    fn grid_cpu() {
        for (cols, rows, cjk) in [(158, 42, false), (158, 42, true), (300, 80, true)] {
            let mut core = Core::new(cols, rows);
            let mut surface = Surface::default();
            let body = if cjk {
                "A中文实验 ".repeat((cols as usize - 10) / 10)
            } else {
                "Lumen abc ".repeat((cols as usize - 10) / 10)
            };
            for i in 0..300 {
                core.feed(format!("{i:04} {body}\r\n").as_bytes());
            }
            for mode in ["stable", "one-cell", "scroll"] {
                let mut times = Vec::new();
                for pass in 0..7 {
                    let start = Instant::now();
                    for i in 0..240 {
                        match mode {
                            "one-cell" => {
                                core.feed(if i % 2 == 0 {
                                    b"\x1b[1;1Hx"
                                } else {
                                    b"\x1b[1;1Hy"
                                });
                                surface.invalidate();
                            }
                            "scroll" => {
                                surface.scroll(
                                    &mut core,
                                    alacritty_terminal::grid::Scroll::Delta(if i % 120 < 60 {
                                        3
                                    } else {
                                        -3
                                    }),
                                );
                            }
                            _ => {}
                        }
                        let _ = black_box(surface.paint(&mut core, 1., true));
                    }
                    if pass > 0 {
                        times.push(start.elapsed().as_nanos() / 240);
                    }
                }
                times.sort();
                println!(
                    "CPU {cols} {rows} {cjk} {mode} {} ns",
                    (times[2] + times[3]) / 2
                );
            }
        }
    }
}

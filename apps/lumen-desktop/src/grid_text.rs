//! Batch text only when shaping gives the very same glyphs, baselines and
//! physical pixels as isolated terminal cells. No bitmap rescaling or reflow.
use super::{draw_glyph, glyph_font, TerminalView, CELL_H, CELL_W};
use crate::display::snap_text_origin;
use alacritty_terminal::{
    index::{Column, Line},
    term::cell::{Cell, Flags},
};
use iced::{
    advanced::{
        graphics::text::{
            self,
            cosmic_text::{Buffer, FontSystem, LayoutGlyph, Metrics, Shaping},
            Renderer as _,
        },
        renderer, Renderer as _,
    },
    Font, Point, Rectangle, Renderer,
};
use lumen_protocol::FONT_SIZE;
use std::{collections::HashMap, sync::Arc};

const MAX_RUN: usize = 96;
const MIN_RUN: usize = 5;
const MAX_CELLS: usize = 24000;

#[derive(PartialEq, Eq, Hash)]
struct Key {
    font: Font,
    column: usize,
    wide: bool,
    text: String,
}
struct Entry {
    used: bool,
    buffer: Option<Arc<Buffer>>,
}
type Reference = (LayoutGlyph, f32);

#[derive(Default)]
pub(super) struct Cache {
    layout: Option<(f32, f32, Option<&'static str>)>,
    references: HashMap<(Font, char), Option<Reference>>,
    runs: HashMap<Key, Entry>,
    cells: usize,
    budget: usize,
}

pub(super) fn reference(system: &mut FontSystem, font: Font, c: char) -> Option<Reference> {
    let mut buffer = Buffer::new_empty(Metrics::new(FONT_SIZE, CELL_H));
    buffer.set_text(
        system,
        c.encode_utf8(&mut [0; 4]),
        &text::to_attributes(font),
        Shaping::Advanced,
        None,
    );
    let run = buffer.layout_runs().next()?;
    let [glyph] = run.glyphs else { return None };
    Some((glyph.clone(), run.line_y))
}

impl Cache {
    fn begin(&mut self, origin: f32, scale: f32, chinese_font: Option<&'static str>) {
        let layout = (origin, scale, chinese_font);
        if self.layout != Some(layout) {
            self.runs.clear();
            self.cells = 0;
            self.layout = Some(layout);
        }
        if self.references.len() > 2048 {
            self.references.clear();
        }
        // Drop runs absent from the last draw. Raw buffers have weak handles
        // in Iced and must remain alive through renderer preparation.
        self.runs.retain(|k, v| {
            if std::mem::take(&mut v.used) {
                true
            } else {
                self.cells -= k.text.len();
                false
            }
        });
        // Bound new shaping work when the entire viewport is changing.
        self.budget = 768;
    }

    fn get(&mut self, key: Key, origin: f32, scale: f32) -> Option<&Arc<Buffer>> {
        let count = key.text.len();
        let entry = match self.runs.entry(key) {
            std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::hash_map::Entry::Vacant(e) => {
                if self.budget < count || self.cells + count > MAX_CELLS {
                    return None;
                }
                self.budget -= count;
                self.cells += count;
                let buffer = shape(e.key(), origin, scale, &mut self.references);
                e.insert(Entry { used: true, buffer })
            }
        };
        entry.used = true;
        entry.buffer.as_ref()
    }

    pub(super) fn draw(
        &mut self,
        view: &TerminalView<'_>,
        renderer: &mut Renderer,
        origin: Point,
        clip: Rectangle,
        offset: usize,
    ) {
        let scale = view.pixel_scale;
        self.begin(origin.x, scale, view.chinese_font);
        for row in 0..view.core.rows {
            let cells = &view.core.term.grid()[Line(i32::from(row) - offset as i32)]
                [Column(0)..Column(view.core.cols as usize)];
            let y = origin.y + f32::from(row) * CELL_H;
            let mut col = 0;
            while col < cells.len() {
                let cell = &cells[col];
                if cell.c == ' '
                    || cell
                        .flags
                        .intersects(Flags::WIDE_CHAR_SPACER | Flags::HIDDEN)
                    || view.core.formulas.hides_cell(cell.c, cell.fg)
                {
                    col += 1;
                    continue;
                }
                let fg = crate::render_cache::color(view.core.color(
                    if cell.flags.contains(Flags::INVERSE) {
                        cell.bg
                    } else {
                        cell.fg
                    },
                ));
                let position = Point::new(origin.x + col as f32 * CELL_W, y);
                let wide = cell.flags.contains(Flags::WIDE_CHAR);
                let stride = if wide { 2 } else { 1 };
                let mut end = col + 1;
                if simple(cell, wide) && col + MIN_RUN * stride <= cells.len() {
                    let mut next = col + stride;
                    while next < cells.len() && next < col + MAX_RUN * stride {
                        let c = &cells[next];
                        if (wide && !cells[next - 1].flags.contains(Flags::WIDE_CHAR_SPACER))
                            || c.fg != cell.fg
                            || c.flags.intersection(Flags::BOLD | Flags::WIDE_CHAR)
                                != cell.flags.intersection(Flags::BOLD | Flags::WIDE_CHAR)
                            || !simple(c, wide)
                        {
                            break;
                        }
                        if c.c != ' ' {
                            end = next + 1;
                        }
                        next += stride;
                    }
                }
                if end - col >= (MIN_RUN - 1) * stride + 1 {
                    let key = Key {
                        font: glyph_font(cell, view.chinese_font),
                        column: col,
                        wide,
                        text: cells[col..end]
                            .iter()
                            .step_by(stride)
                            .map(|c| c.c)
                            .collect(),
                    };
                    if let Some(buffer) = self.get(key, origin.x, scale) {
                        renderer.fill_raw(text::Raw {
                            buffer: Arc::downgrade(buffer),
                            position: snap_text_origin(position, scale),
                            color: fg,
                            clip_bounds: clip,
                        });
                        col = end;
                        continue;
                    }
                }
                for (i, c) in cells[col..end].iter().enumerate().step_by(stride) {
                    if c.c != ' ' {
                        draw_glyph(
                            renderer,
                            c,
                            Point::new(position.x + i as f32 * CELL_W, y),
                            fg,
                            clip,
                            view.chinese_font,
                            scale,
                        );
                    }
                }
                if cell.flags.contains(Flags::UNDERLINE) {
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: Rectangle {
                                x: position.x,
                                y: y + CELL_H - 2.,
                                width: super::cell_width(cell),
                                height: 1.,
                            },
                            ..Default::default()
                        },
                        fg,
                    );
                }
                col = end;
            }
        }
    }
}

// Keep combining marks, private anchors, RTL, emoji, inverse, underline,
// and any uncertain width on the original single-cell renderer.
fn simple(cell: &Cell, wide: bool) -> bool {
    !cell
        .flags
        .intersects(Flags::HIDDEN | Flags::INVERSE | Flags::UNDERLINE | Flags::WIDE_CHAR_SPACER)
        && cell.zerowidth().is_none()
        && if wide {
            matches!(cell.c, '\u{4e00}'..='\u{9fff}')
        } else {
            cell.c.is_ascii_graphic() || cell.c == ' '
        }
}

fn shape(
    key: &Key,
    origin: f32,
    scale: f32,
    refs: &mut HashMap<(Font, char), Option<Reference>>,
) -> Option<Arc<Buffer>> {
    let mut fonts = text::font_system().write().ok()?;
    let system = fonts.raw();
    let advance = if key.wide { 2. * CELL_W } else { CELL_W };
    let x = |i: usize| ((origin + key.column as f32 * CELL_W + i as f32 * advance) * scale).round();
    for c in key.text.chars() {
        refs.entry((key.font, c))
            .or_insert_with(|| reference(system, key.font, c))
            .as_ref()?;
    }
    let attrs = text::to_attributes(key.font);
    let mut buffer = Buffer::new_empty(Metrics::new(FONT_SIZE, CELL_H));
    let spans = key.text.char_indices().enumerate().map(|(i, (start, c))| {
        let (glyph, _) = refs[&(key.font, c)].as_ref().unwrap();
        let spacing = ((x(i + 1) - x(i)) / scale - glyph.w) / FONT_SIZE;
        (
            &key.text[start..start + c.len_utf8()],
            attrs.clone().letter_spacing(spacing),
        )
    });
    buffer.set_rich_text(system, spans, &attrs, Shaping::Advanced, None);
    let run = buffer.layout_runs().next()?;
    if run.glyphs.len() != key.text.chars().count() {
        return None;
    }
    for (i, (g, c)) in run.glyphs.iter().zip(key.text.chars()).enumerate() {
        let (single, baseline) = refs[&(key.font, c)].as_ref()?;
        let actual = g.physical((x(0), 0.), scale);
        let expected = single.physical((x(i), 0.), scale);
        if run.line_y != *baseline
            || actual.cache_key != expected.cache_key
            || actual.x != expected.x
            || actual.y != expected.y
        {
            return None;
        }
    }
    Some(Arc::new(buffer))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ascii_runs_retain_each_glyph_at_fractional_zoom() {
        let key = Key {
            font: glyph_font(&Cell::default(), None),
            column: 7,
            wide: false,
            text: "Lumen 012  xyz".into(),
        };
        let mut refs = HashMap::new();
        for scale in [1., 1.15, 1.25, 1.5, 2.] {
            assert!(
                shape(&key, 7.5, scale, &mut refs).is_some(),
                "scale {scale}"
            );
        }
    }
}

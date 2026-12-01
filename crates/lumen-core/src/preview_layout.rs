//! Final preview geometry, shared by all frontends. Clipping never changes the
//! source viewport, font scale or baseline. This module contains no GUI types.
use lumen_protocol::{CELL_H, CELL_W, TEXT_BASELINE};
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}
impl Rect {
    pub fn intersection(&self, other: &Self) -> Option<Self> {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        let width = (self.x + self.width).min(other.x + other.width) - x;
        let height = (self.y + self.height).min(other.y + other.height) - y;
        (width > 0. && height > 0.).then_some(Self {
            x,
            y,
            width,
            height,
        })
    }
}

/// Position against Neovim's full text area, not the visible clip: clipping or
/// scrolling must not recenter a raster. Inline slots and legacy images retain
/// their original left alignment; a display equation includes its rendered tag.
pub fn rich_preview_bounds(
    area: Rect,
    raster: Size,
    kind: &str,
    inline: bool,
    raster_scale: Option<f32>,
) -> Option<Rect> {
    if raster.width <= 0. || raster.height <= 0. {
        return None;
    }
    let pad = if inline { 1. } else { 6. };
    let scale =
        ((area.width - pad * 2.) / raster.width).min(raster_scale.unwrap_or_else(|| {
            ((area.height - if inline { 2. } else { 6. }) / raster.height).min(1.)
        }));
    if scale <= 0. {
        return None;
    }
    let width = raster.width * scale;
    let height = raster.height * scale;
    Some(Rect {
        x: area.x
            + if kind == "math" && !inline {
                (area.width - width) / 2.
            } else {
                pad
            },
        y: area.y + (area.height - height) / 2.,
        width,
        height,
    })
}

/// Match the prose baseline, not the center of the allocated padding. Extending
/// or clipping a reservation must never move or resize the glyphs.
pub fn measured_preview_bounds(
    area: Rect,
    raster: Size,
    kind: &str,
    inline: bool,
    raster_scale: Option<f32>,
    baseline: Option<f32>,
    baseline_offset: f32,
) -> Option<Rect> {
    let mut bounds = rich_preview_bounds(area, raster, kind, inline, raster_scale)?;
    if inline && kind == "math" {
        if let Some(baseline) = baseline {
            bounds.y =
                area.y + TEXT_BASELINE + baseline_offset - baseline * bounds.height / raster.height;
        }
    }
    Some(bounds)
}

pub fn preview_clips(
    clip: Rect,
    origin: Point,
    regions: Option<&[crate::formula::ClipRect]>,
) -> Vec<Rect> {
    let Some(regions) = regions else {
        return vec![clip];
    };
    regions
        .iter()
        .filter_map(|r| {
            clip.intersection(&Rect {
                x: origin.x + r.col as f32 * CELL_W,
                y: origin.y + r.row as f32 * CELL_H,
                width: r.width as f32 * CELL_W,
                height: r.height as f32 * CELL_H,
            })
        })
        .collect()
}

/// Ready-to-draw rectangles: the frontend only uploads assets and composites.
pub struct PreviewGeometry {
    pub image: Rect,
    pub background: Rect,
    pub clips: Vec<Rect>,
}
impl crate::formula::Placement<'_> {
    pub fn geometry(&self, origin: Point, grid_clip: Rect) -> Option<PreviewGeometry> {
        let item = &self.overlay.item;
        let raster = &self.overlay.raster;
        let area = Rect {
            x: origin.x + self.col as f32 * CELL_W,
            y: origin.y + self.row as f32 * CELL_H,
            width: item.width as f32 * CELL_W,
            height: self.height as f32 * CELL_H,
        };
        let slice = Rect {
            x: origin.x + self.clip_col as f32 * CELL_W,
            y: area.y - self.above as f32 * CELL_H,
            width: self.clip_width as f32 * CELL_W,
            height: area.height + self.above as f32 * CELL_H,
        };
        let clips = preview_clips(
            slice.intersection(&grid_clip)?,
            origin,
            item.clips.as_deref(),
        );
        if clips.is_empty() {
            return None;
        }
        let (image, background) = if item.kind == "image" && item.content_rows > 0 {
            let full_height = item.content_rows as f32 * CELL_H;
            let fit = ((area.width - 12.) / raster.width as f32)
                .min((full_height - 6.) / raster.height as f32);
            let scale = if item.viewer {
                fit * item.zoom
            } else {
                fit.min(1.)
            };
            if scale <= 0. {
                return None;
            }
            let width = raster.width as f32 * scale;
            let height = raster.height as f32 * scale;
            (
                Rect {
                    x: area.x + 6. + (area.width - 12. - width).min(0.) * item.pan_x,
                    y: area.y - item.clip_top as f32 * CELL_H
                        + 3.
                        + (full_height - 6. - height).min(0.) * item.pan_y,
                    width,
                    height,
                },
                area,
            )
        } else {
            let mut image = measured_preview_bounds(
                Rect {
                    height: if item.raster_scale.is_some() {
                        item.height as f32 * CELL_H
                    } else {
                        area.height
                    },
                    ..area
                },
                Size {
                    width: raster.width as f32,
                    height: raster.height as f32,
                },
                &item.kind,
                item.inline,
                item.raster_scale,
                item.baseline,
                item.baseline_offset,
            )?;
            if item.align_left {
                image.x = area.x + 6.;
            }
            (image, slice)
        };
        Some(PreviewGeometry {
            image,
            background,
            clips,
        })
    }
}

//! Reflow image anchors with the exact pinned Alacritty grid implementation.
//! Private hyperlinks mark cells in a COPY only; text, links, and emptiness in
//! the real terminal are never modified. Hyperlinks do not affect Cell::is_empty.
use crate::graphics::Graphics;
use alacritty_terminal::{
    grid::{Dimensions, Grid},
    index::{Column, Line},
    term::cell::{Cell, Hyperlink},
};
use std::collections::{HashMap, HashSet};

pub fn resize(grid: &Grid<Cell>, graphics: &mut Graphics, reflow: bool, cols: u16, rows: u16) {
    if graphics.pictures.is_empty() {
        return;
    }
    let old_cols = grid.columns();
    let mut shadow = grid.clone();
    if !reflow {
        shadow.resize(false, rows as usize, cols as usize);
        let delta = shadow.cursor.point.line.0 - grid.cursor.point.line.0;
        for image in &mut graphics.pictures {
            image.row += delta;
        }
        // SIXEL shares the resized text surface. Kitty placements are separate
        // objects and may return when their offscreen coordinates become visible.
        graphics.clip_sixel_viewport(cols, rows);
        return;
    }
    let lines: HashSet<_> = graphics.pictures.iter().map(|im| im.row).collect();
    for &row in &lines {
        if row < grid.topmost_line().0 || row > grid.bottommost_line().0 {
            continue;
        }
        for col in 0..old_cols {
            shadow[Line(row)][Column(col)].set_hyperlink(Some(Hyperlink::new(
                Some(format!("lumen-anchor:{row}:{col}")),
                String::new(),
            )));
        }
    }
    shadow.resize(reflow, rows as usize, cols as usize);
    let mut mapped = HashMap::new();
    for row in shadow.topmost_line().0..=shadow.bottommost_line().0 {
        for col in 0..cols as usize {
            if let Some(link) = shadow[Line(row)][Column(col)].hyperlink() {
                if let Some(key) = link.id().strip_prefix("lumen-anchor:") {
                    mapped.insert(key.to_owned(), (row, col));
                }
            }
        }
    }
    graphics.pictures.retain_mut(|im| {
        // An anchor can be above retained history while a lower slice is still
        // visible. Preserve that geometry using the vertical resize delta.
        if im.row < grid.topmost_line().0 {
            im.row += shadow.cursor.point.line.0 - grid.cursor.point.line.0;
            return im.row as f32 + im.bottom.min(im.cell_height())
                > shadow.topmost_line().0 as f32;
        }
        // Trailing blank cells may be trimmed by reflow. Anchor to the nearest
        // surviving cell on that row, preserving the remaining horizontal gap.
        for col in (0..=im.column.min(old_cols - 1)).rev() {
            if let Some(&(row, new_col)) = mapped.get(&format!("{}:{col}", im.row)) {
                im.row = row;
                im.column = new_col + im.column - col;
                return true;
            }
        }
        // Content discarded below the viewport/history must not return as ghosts.
        false
    });
}

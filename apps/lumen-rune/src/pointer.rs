//! PTY mouse reports address the viewport. Selection addresses the scrollback grid.
use crate::{
    Terminal,
    surface::{CH, CW},
};
use alacritty_terminal::{
    index::{Column, Line, Point, Side},
    selection::{Selection, SelectionType},
    term::{TermMode, cell::Flags},
};
use lumen_core::core::Core;
use rune::{Color, Drag, El, Phase, el};

pub fn cell(core: &Core, x: f32, y: f32, scale: f32) -> (u16, u16) {
    let col = ((x - 6.) / (scale * CW)).floor() as u16;
    let row = ((y - 6.) / (scale * CH)).floor() as u16;
    (col.min(core.cols - 1), row.min(core.rows - 1))
}

pub fn report(mode: TermMode, code: u8, (col, row): (u16, u16), release: bool) -> Vec<u8> {
    let (x, y) = (col + 1, row + 1);
    if mode.contains(TermMode::SGR_MOUSE) {
        let suffix = if release { 'm' } else { 'M' };
        return format!("\x1b[<{code};{x};{y}{suffix}").into_bytes();
    }
    let mut bytes = vec![27, 91, 77, 32 + if release { code | 3 } else { code }];
    for n in [x, y] {
        if mode.contains(TermMode::UTF8_MOUSE) {
            let mut buf = [0; 4];
            let c = char::from_u32(u32::from(n) + 32).expect("terminal viewport coordinate");
            bytes.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
        } else if n <= 223 {
            bytes.push(n as u8 + 32);
        } else {
            return vec![];
        }
    }
    bytes
}

fn point(core: &Core, (col, row): (u16, u16)) -> Point {
    let line = row as i32 - core.term.grid().display_offset() as i32;
    let mut p = Point::new(Line(line), Column(col as usize));
    if col > 0 && core.term.grid()[p].flags.contains(Flags::WIDE_CHAR_SPACER) {
        p.column.0 -= 1;
    }
    p
}

fn select(core: &mut Core, anchor: Point, end: Point, clicks: u32, dragged: bool) {
    let ty = match clicks {
        0 | 1 if !dragged => {
            core.term.selection = None;
            return;
        }
        0 | 1 => SelectionType::Simple,
        2 => SelectionType::Semantic,
        _ => SelectionType::Lines,
    };
    let mut selection = Selection::new(ty, anchor.min(end), Side::Left);
    selection.update(anchor.max(end), Side::Right);
    core.term.selection = Some(selection);
}

/// Marked OpenTUI cells identify a block, not individual glyphs. Decode each
/// touched block once. Keep using the terminal's text extraction for plain
/// spans so combining characters and double-width glyphs survive copying.
pub fn copy_text(core: &Core, mut source: impl FnMut(u32) -> Option<String>) -> Option<String> {
    let text = core
        .term
        .selection_to_string()
        .unwrap_or_else(|| core.plain_text());
    if !core.presentation.capture_keys
        || !text
            .chars()
            .any(|c| (0x100000..0x10f000).contains(&(c as u32)))
    {
        return Some(text);
    }
    let mut first = Point::new(Line(0), Column(0));
    let mut last = Point::new(Line(core.rows as i32 - 1), Column(core.cols as usize - 1));
    if let Some(range) = core
        .term
        .selection
        .as_ref()
        .and_then(|s| s.to_range(&core.term))
    {
        first = range.start;
        last = range.end;
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut lines = Vec::new();
    for row in first.line.0..=last.line.0 {
        let from = if row == first.line.0 {
            first.column.0
        } else {
            0
        };
        let to = if row == last.line.0 {
            last.column.0 + 1
        } else {
            core.cols as usize
        };
        let pos = |col| Point::new(Line(row), Column(col));
        let mut run = from;
        let mut line = String::new();
        for col in from..to {
            let Some((id, _, _)) = crate::paths::marker(&core.term.grid()[pos(col)]) else {
                continue;
            };
            if run < col {
                line.push_str(&core.term.bounds_to_string(pos(run), pos(col - 1)));
            }
            if seen.insert(id) {
                // Atomic copy: one unresolved marker must not silently delete a
                // formula or replace the previous clipboard with partial text.
                let block = source(id)?;
                let start = line.len();
                line.extend(
                    block
                        .chars()
                        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t')),
                );
                if line[start..].trim().is_empty() {
                    return None;
                }
            }
            run = col + 1;
        }
        if run < to {
            line.push_str(&core.term.bounds_to_string(pos(run), pos(to - 1)));
        }
        if run == from || !line.trim().is_empty() {
            lines.push(line);
        }
    }
    Some(lines.join("\n"))
}

impl Terminal {
    pub fn pointer(&mut self, d: &mut Drag, scale: f32) {
        let mode = *self.core.term.mode();
        let mods = d.press_mods();
        let pos = cell(&self.core, d.x, d.y, scale);
        let target = point(&self.core, pos);
        // Pin routing at press time. Never send an orphan release to an app
        // that started capturing the pointer in the middle of a selection.
        if d.phase == Phase::Down {
            d.data = if !mods.shift && mode.intersects(TermMode::MOUSE_MODE) {
                1.
            } else {
                0.
            };
            d.data_xy = [target.column.0 as f32, target.line.0 as f32];
        }
        if d.data == 1. {
            let current = [pos.0 as f32, pos.1 as f32];
            if !mode.intersects(TermMode::MOUSE_MODE)
                || (d.phase == Phase::Move
                    && (d.data_xy == current
                        || !mode.intersects(TermMode::MOUSE_DRAG | TermMode::MOUSE_MOTION)))
            {
                return;
            }
            d.data_xy = current;
            let code = 8 * u8::from(mods.alt)
                + 16 * u8::from(mods.ctrl)
                + 32 * u8::from(d.phase == Phase::Move);
            self.send(report(mode, code, pos, d.phase == Phase::Up));
        } else if d.cancelled() {
            self.core.term.selection = None;
        } else {
            let start = Point::new(Line(d.data_xy[1] as i32), Column(d.data_xy[0] as usize));
            let dragged = start != target || d.dx.abs().max(d.dy.abs()) > 3.;
            select(&mut self.core, start, target, d.clicks, dragged);
        }
    }
}

// Apply the highlight outside the cached surface so moving the pointer does
// not reshape text, decode images or invalidate every line of the frame.
pub fn highlight(mut panel: El, core: &Core, scale: f32) -> El {
    let Some(range) = core
        .term
        .selection
        .as_ref()
        .and_then(|s| s.to_range(&core.term))
    else {
        return panel;
    };
    let grid = core.term.grid();
    let offset = grid.display_offset() as i32;
    let first = range.start.line.0 + offset;
    let last = range.end.line.0 + offset;
    if core.presentation.capture_keys && offset == 0 {
        for [x, y, w, h] in crate::paths::touched_blocks(core, range.start, range.end) {
            panel = panel.child(
                el().absolute(x as f32 * CW * scale, y as f32 * CH * scale)
                    .size(w as f32 * CW * scale, h as f32 * CH * scale)
                    .fill(Color::srgba_u8(104, 176, 235, 48)),
            );
        }
    }
    for y in first.max(0)..=last.min(core.rows as i32 - 1) {
        let start = if y == first { range.start.column.0 } else { 0 };
        let mut end = core.cols as usize;
        if y == last {
            end = range.end.column.0 + 1;
            if end < core.cols as usize && grid[range.end].flags.contains(Flags::WIDE_CHAR) {
                end += 1;
            }
        }
        panel = panel.child(
            el().absolute(start as f32 * CW * scale, y as f32 * CH * scale)
                .size((end - start) as f32 * CW * scale, CH * scale)
                .fill(Color::srgba_u8(104, 176, 235, 86)),
        );
    }
    panel
}

#[cfg(test)]
mod tests {
    use super::*;
    use alacritty_terminal::grid::Scroll;

    #[test]
    fn both_directions_include_endpoints_combining_marks_and_wide_cells() {
        let mut core = Core::new(20, 5);
        core.feed("a中e\u{301}文z".as_bytes());
        for (left, right) in [(1, 4), (2, 5), (4, 1), (5, 2)] {
            let a = point(&core, (left, 0));
            let b = point(&core, (right, 0));
            select(&mut core, a, b, 1, true);
            assert_eq!(
                core.term.selection_to_string().as_deref(),
                Some("中e\u{301}文")
            );
        }
    }

    #[test]
    fn selects_scrollback_and_wrapped_rows_and_handles_click_count() {
        let mut core = Core::new(10, 3);
        core.feed(b"hello abcdef\r\nnew\r\nmore\r\nend");
        core.term.scroll_display(Scroll::Top);
        let a = point(&core, (2, 0));
        let b = point(&core, (1, 1));
        assert!(a.line.0 < 0);
        select(&mut core, a, b, 1, true);
        assert_eq!(core.term.selection_to_string().unwrap(), "llo abcdef");
        select(&mut core, a, a, 2, false);
        assert_eq!(core.term.selection_to_string().unwrap(), "hello");
        select(&mut core, b, b, 3, false);
        assert_eq!(
            core.term.selection_to_string().unwrap().trim(),
            "hello abcdef"
        );
        select(&mut core, a, a, 1, false);
        assert!(core.term.selection.is_none());
    }

    #[test]
    fn vector_cells_copy_once_per_ticket_without_leaking_placeholder_characters() {
        let mut core = Core::new(10, 3);
        core.presentation.capture_keys = true;
        core.feed(
            "a\x1b[38;2;18;52;86m\u{100000}\u{100001}\r\n\u{100200}\u{100201}\x1b[0mb".as_bytes(),
        );
        let a = point(&core, (0, 0));
        let b = point(&core, (2, 1));
        select(&mut core, b, a, 1, true);
        assert_eq!(
            copy_text(&core, |id| (id == 0x123456).then(|| "正文 $x$".to_owned())).as_deref(),
            Some("a正文 $x$\nb")
        );
        assert!(copy_text(&core, |_| None).is_none());
        assert!(copy_text(&core, |_| Some(String::new())).is_none());
        core.feed("\x1b[1;3H\x1b[38;2;0;0;2m\u{100002}".as_bytes());
        select(&mut core, a, b, 1, true);
        assert!(copy_text(&core, |id| (id != 2).then(|| "first".into())).is_none());
    }

    #[test]
    fn coordinates_and_reports_use_the_same_scaled_cells_as_wheel() {
        let core = Core::new(120, 35);
        for n in 7..=25 {
            let scale = n as f32 / 10.;
            for x in 0..core.cols {
                let (px, py) = ((x as f32 + 0.5) * CW * scale, 4.5 * CH * scale);
                assert_eq!(cell(&core, px + 6., py + 6., scale), (x, 4));
            }
            assert_eq!(cell(&core, -10., 5000., scale), (0, 34));
        }
        assert_eq!(
            report(TermMode::SGR_MOUSE, 32, (3, 4), false),
            b"\x1b[<32;4;5M"
        );
        assert_eq!(
            report(TermMode::SGR_MOUSE, 0, (3, 4), true),
            b"\x1b[<0;4;5m"
        );
        assert_eq!(
            report(TermMode::empty(), 0, (3, 4), true),
            [27, 91, 77, 35, 36, 37]
        );
        assert!(report(TermMode::empty(), 32, (223, 4), false).is_empty());
        assert_eq!(
            report(TermMode::UTF8_MOUSE, 0, (225, 4), false),
            "\x1b[M \u{102}%".as_bytes()
        );
    }
}

//! Observe VT operations, not raw newline bytes: wrapping and scroll regions matter.
use crate::{core::Events, graphics::Graphics};
use alacritty_terminal::{
    term::{Term, TermMode},
    vte::ansi::{cursor_icon::CursorIcon, *},
};
use std::ops::Range;
pub struct Tracking<'a> {
    pub term: &'a mut Term<Events>,
    pub graphics: &'a mut Graphics,
    pub region: &'a mut Range<i32>,
    pub cols: u16,
    pub rows: u16,
}
impl Tracking<'_> {
    fn scroll(&mut self, start: i32, delta: i32) {
        let history = start == 0
            && self.region.end == self.rows as i32
            && !self.term.mode().contains(TermMode::ALT_SCREEN);
        self.graphics.scroll(start, self.region.end, delta, history);
    }
    fn line_scroll(&mut self) {
        if self.term.grid().cursor.point.line.0 + 1 == self.region.end {
            self.scroll(self.region.start, -1);
        }
    }
}
impl Handler for Tracking<'_> {
    fn set_title(&mut self, a0: Option<String>) {
        self.term.set_title(a0);
    }
    fn set_cursor_style(&mut self, a0: Option<CursorStyle>) {
        self.term.set_cursor_style(a0);
    }
    fn set_cursor_shape(&mut self, a0: CursorShape) {
        self.term.set_cursor_shape(a0);
    }
    fn input(&mut self, c: char) {
        let cursor = &self.term.grid().cursor;
        let width = unicode_width::UnicodeWidthChar::width(c).unwrap_or(0);
        let line_wrap = self.term.mode().contains(TermMode::LINE_WRAP);
        let written = width > 0
            && (width == 1 || line_wrap || cursor.point.column.0 + 1 < self.cols as usize);
        // Alacritty writes a blank at the old margin before wrapping a wide
        // glyph. Erase that cell before any scroll moves its SIXEL pixels.
        if width == 2
            && line_wrap
            && !cursor.input_needs_wrap
            && cursor.point.column.0 + 1 >= self.cols as usize
        {
            self.graphics
                .overwrite_text(cursor.point.line.0, cursor.point.column.0, 1);
        }
        let wrap = width > 0
            && self.term.mode().contains(TermMode::LINE_WRAP)
            && (cursor.input_needs_wrap
                || (width == 2 && cursor.point.column.0 + 1 >= self.cols as usize));
        if wrap {
            self.line_scroll();
        }
        self.term.input(c);
        if written {
            let cursor = &self.term.grid().cursor;
            let end = cursor.point.column.0 + usize::from(cursor.input_needs_wrap);
            self.graphics
                .overwrite_text(cursor.point.line.0, end.saturating_sub(width), width);
        }
    }
    fn goto(&mut self, a0: i32, a1: usize) {
        self.term.goto(a0, a1);
    }
    fn goto_line(&mut self, a0: i32) {
        self.term.goto_line(a0);
    }
    fn goto_col(&mut self, a0: usize) {
        self.term.goto_col(a0);
    }
    fn insert_blank(&mut self, a0: usize) {
        self.term.insert_blank(a0);
    }
    fn move_up(&mut self, a0: usize) {
        self.term.move_up(a0);
    }
    fn move_down(&mut self, a0: usize) {
        self.term.move_down(a0);
    }
    fn identify_terminal(&mut self, a0: Option<char>) {
        self.term.identify_terminal(a0);
    }
    fn device_status(&mut self, a0: usize) {
        self.term.device_status(a0);
    }
    fn move_forward(&mut self, a0: usize) {
        self.term.move_forward(a0);
    }
    fn move_backward(&mut self, a0: usize) {
        self.term.move_backward(a0);
    }
    fn move_down_and_cr(&mut self, a0: usize) {
        self.term.move_down_and_cr(a0);
    }
    fn move_up_and_cr(&mut self, a0: usize) {
        self.term.move_up_and_cr(a0);
    }
    fn put_tab(&mut self, a0: u16) {
        self.term.put_tab(a0);
    }
    fn backspace(&mut self) {
        self.term.backspace();
    }
    fn carriage_return(&mut self) {
        self.term.carriage_return();
    }
    fn linefeed(&mut self) {
        self.line_scroll();
        self.term.linefeed();
    }
    fn bell(&mut self) {
        self.term.bell();
    }
    fn substitute(&mut self) {
        self.term.substitute();
    }
    fn newline(&mut self) {
        self.line_scroll();
        self.term.newline();
    }
    fn set_horizontal_tabstop(&mut self) {
        self.term.set_horizontal_tabstop();
    }
    fn scroll_up(&mut self, n: usize) {
        self.scroll(
            self.region.start,
            -(n.min((self.region.end - self.region.start) as usize) as i32),
        );
        self.term.scroll_up(n);
    }
    fn scroll_down(&mut self, n: usize) {
        self.scroll(
            self.region.start,
            n.min((self.region.end - self.region.start) as usize) as i32,
        );
        self.term.scroll_down(n);
    }
    fn insert_blank_lines(&mut self, n: usize) {
        let row = self.term.grid().cursor.point.line.0;
        if self.region.contains(&row) {
            self.scroll(row, n.min((self.region.end - row) as usize) as i32);
        }
        self.term.insert_blank_lines(n);
    }
    fn delete_lines(&mut self, n: usize) {
        let row = self.term.grid().cursor.point.line.0;
        if self.region.contains(&row) {
            self.scroll(row, -(n.min((self.region.end - row) as usize) as i32));
        }
        self.term.delete_lines(n);
    }
    fn erase_chars(&mut self, n: usize) {
        let p = self.term.grid().cursor.point;
        self.graphics
            .erase_line(p.line.0, p.column.0, p.column.0 + n.saturating_sub(1));
        self.term.erase_chars(n);
    }
    fn delete_chars(&mut self, a0: usize) {
        self.term.delete_chars(a0);
    }
    fn move_backward_tabs(&mut self, a0: u16) {
        self.term.move_backward_tabs(a0);
    }
    fn move_forward_tabs(&mut self, a0: u16) {
        self.term.move_forward_tabs(a0);
    }
    fn save_cursor_position(&mut self) {
        self.term.save_cursor_position();
    }
    fn restore_cursor_position(&mut self) {
        self.term.restore_cursor_position();
    }
    fn clear_line(&mut self, mode: LineClearMode) {
        let p = self.term.grid().cursor.point;
        let (start, end) = match mode {
            LineClearMode::Left => (0, p.column.0),
            LineClearMode::Right => (p.column.0, self.cols as usize),
            LineClearMode::All => (0, self.cols as usize),
        };
        self.graphics.erase_line(p.line.0, start, end);
        self.term.clear_line(mode);
    }
    fn clear_screen(&mut self, mode: ClearMode) {
        let p = self.term.grid().cursor.point;
        match mode {
            ClearMode::All => self
                .graphics
                .erase_rect(0., 0., f32::INFINITY, f32::INFINITY),
            ClearMode::Saved => self
                .graphics
                .erase_rect(0., f32::NEG_INFINITY, f32::INFINITY, 0.),
            ClearMode::Above => {
                for row in 0..p.line.0 {
                    self.graphics.erase_line(row, 0, self.cols as usize);
                }
                self.graphics.erase_line(p.line.0, 0, p.column.0);
            }
            ClearMode::Below => {
                self.graphics
                    .erase_line(p.line.0, p.column.0, self.cols as usize);
                for row in p.line.0 + 1..self.rows as i32 {
                    self.graphics.erase_line(row, 0, self.cols as usize);
                }
            }
        }
        self.term.clear_screen(mode);
    }
    fn clear_tabs(&mut self, a0: TabulationClearMode) {
        self.term.clear_tabs(a0);
    }
    fn set_tabs(&mut self, a0: u16) {
        self.term.set_tabs(a0);
    }
    fn reset_state(&mut self) {
        *self.region = 0..self.rows as i32;
        self.graphics.clear();
        self.term.reset_state();
    }
    fn reverse_index(&mut self) {
        if self.term.grid().cursor.point.line.0 == self.region.start {
            self.scroll(self.region.start, 1);
        }
        self.term.reverse_index();
    }
    fn terminal_attribute(&mut self, a0: Attr) {
        self.term.terminal_attribute(a0);
    }
    fn set_mode(&mut self, a0: Mode) {
        self.term.set_mode(a0);
    }
    fn unset_mode(&mut self, a0: Mode) {
        self.term.unset_mode(a0);
    }
    fn report_mode(&mut self, a0: Mode) {
        self.term.report_mode(a0);
    }
    fn set_private_mode(&mut self, a0: PrivateMode) {
        self.term.set_private_mode(a0);
    }
    fn unset_private_mode(&mut self, a0: PrivateMode) {
        self.term.unset_private_mode(a0);
    }
    fn report_private_mode(&mut self, a0: PrivateMode) {
        self.term.report_private_mode(a0);
    }
    fn set_scrolling_region(&mut self, top: usize, bottom: Option<usize>) {
        let end = bottom.unwrap_or(self.rows as usize);
        if top < end {
            *self.region = top.saturating_sub(1).min(self.rows as usize) as i32
                ..end.min(self.rows as usize) as i32;
        }
        self.term.set_scrolling_region(top, bottom);
    }
    fn set_keypad_application_mode(&mut self) {
        self.term.set_keypad_application_mode();
    }
    fn unset_keypad_application_mode(&mut self) {
        self.term.unset_keypad_application_mode();
    }
    fn set_active_charset(&mut self, a0: CharsetIndex) {
        self.term.set_active_charset(a0);
    }
    fn configure_charset(&mut self, a0: CharsetIndex, a1: StandardCharset) {
        self.term.configure_charset(a0, a1);
    }
    fn set_color(&mut self, a0: usize, a1: Rgb) {
        self.term.set_color(a0, a1);
    }
    fn dynamic_color_sequence(&mut self, a0: String, a1: usize, a2: &str) {
        self.term.dynamic_color_sequence(a0, a1, a2);
    }
    fn reset_color(&mut self, a0: usize) {
        self.term.reset_color(a0);
    }
    fn clipboard_store(&mut self, a0: u8, a1: &[u8]) {
        self.term.clipboard_store(a0, a1);
    }
    fn clipboard_load(&mut self, a0: u8, a1: &str) {
        self.term.clipboard_load(a0, a1);
    }
    fn decaln(&mut self) {
        self.term.decaln();
    }
    fn push_title(&mut self) {
        self.term.push_title();
    }
    fn pop_title(&mut self) {
        self.term.pop_title();
    }
    fn text_area_size_pixels(&mut self) {
        self.term.text_area_size_pixels();
    }
    fn text_area_size_chars(&mut self) {
        self.term.text_area_size_chars();
    }
    fn set_hyperlink(&mut self, a0: Option<Hyperlink>) {
        self.term.set_hyperlink(a0);
    }
    fn set_mouse_cursor_icon(&mut self, a0: CursorIcon) {
        self.term.set_mouse_cursor_icon(a0);
    }
    fn report_keyboard_mode(&mut self) {
        self.term.report_keyboard_mode();
    }
    fn push_keyboard_mode(&mut self, a0: KeyboardModes) {
        self.term.push_keyboard_mode(a0);
    }
    fn pop_keyboard_modes(&mut self, a0: u16) {
        self.term.pop_keyboard_modes(a0);
    }
    fn set_keyboard_mode(&mut self, a0: KeyboardModes, a1: KeyboardModesApplyBehavior) {
        self.term.set_keyboard_mode(a0, a1);
    }
    fn set_modify_other_keys(&mut self, a0: ModifyOtherKeys) {
        self.term.set_modify_other_keys(a0);
    }
    fn report_modify_other_keys(&mut self) {
        self.term.report_modify_other_keys();
    }
    fn set_scp(&mut self, a0: ScpCharPath, a1: ScpUpdateMode) {
        self.term.set_scp(a0, a1);
    }
}

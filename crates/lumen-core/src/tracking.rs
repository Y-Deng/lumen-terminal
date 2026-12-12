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
    pub saved_primary:
        &'a mut Option<alacritty_terminal::grid::Grid<alacritty_terminal::term::cell::Cell>>,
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
// Delegate VT operations that do not change image positions or coverage.
macro_rules! forward_to_term {
    ($(fn $method:ident($($arg:ident: $ty:ty),*);)*) => {
        $(fn $method(&mut self $(, $arg: $ty)*) {
            self.term.$method($($arg),*);
        })*
    };
}

impl Handler for Tracking<'_> {
    forward_to_term! {
        fn set_title(title: Option<String>);
        fn set_cursor_style(style: Option<CursorStyle>);
        fn set_cursor_shape(shape: CursorShape);
        fn goto(line: i32, column: usize);
        fn goto_line(line: i32);
        fn goto_col(column: usize);
        fn insert_blank(count: usize);
        fn move_up(count: usize);
        fn move_down(count: usize);
        fn identify_terminal(intermediate: Option<char>);
        fn device_status(request: usize);
        fn move_forward(count: usize);
        fn move_backward(count: usize);
        fn move_down_and_cr(count: usize);
        fn move_up_and_cr(count: usize);
        fn put_tab(count: u16);
        fn backspace();
        fn carriage_return();
        fn bell();
        fn substitute();
        fn set_horizontal_tabstop();
        fn delete_chars(count: usize);
        fn move_backward_tabs(count: u16);
        fn move_forward_tabs(count: u16);
        fn save_cursor_position();
        fn restore_cursor_position();
        fn clear_tabs(mode: TabulationClearMode);
        fn set_tabs(count: u16);
        fn terminal_attribute(attribute: Attr);
        fn set_mode(mode: Mode);
        fn unset_mode(mode: Mode);
        fn report_mode(mode: Mode);
        fn unset_private_mode(mode: PrivateMode);
        fn report_private_mode(mode: PrivateMode);
        fn set_keypad_application_mode();
        fn unset_keypad_application_mode();
        fn set_active_charset(index: CharsetIndex);
        fn configure_charset(index: CharsetIndex, charset: StandardCharset);
        fn set_color(index: usize, color: Rgb);
        fn dynamic_color_sequence(prefix: String, index: usize, terminator: &str);
        fn reset_color(index: usize);
        fn clipboard_store(selection: u8, data: &[u8]);
        fn clipboard_load(selection: u8, terminator: &str);
        fn decaln();
        fn push_title();
        fn pop_title();
        fn text_area_size_pixels();
        fn text_area_size_chars();
        fn set_hyperlink(link: Option<Hyperlink>);
        fn set_mouse_cursor_icon(icon: CursorIcon);
        fn report_keyboard_mode();
        fn push_keyboard_mode(mode: KeyboardModes);
        fn pop_keyboard_modes(count: u16);
        fn set_keyboard_mode(mode: KeyboardModes, behavior: KeyboardModesApplyBehavior);
        fn set_modify_other_keys(mode: ModifyOtherKeys);
        fn report_modify_other_keys();
        fn set_scp(path: ScpCharPath, update: ScpUpdateMode);
    }

    fn set_private_mode(&mut self, mode: PrivateMode) {
        // Snapshot history for image reflow only on an actual screen swap.
        // Cursor visibility and bracketed paste change on almost every edit.
        if matches!(
            mode,
            PrivateMode::Named(NamedPrivateMode::SwapScreenAndSetRestoreCursor)
        ) && !self.term.mode().contains(TermMode::ALT_SCREEN)
            && !self.graphics.pictures.is_empty()
        {
            *self.saved_primary = Some(self.term.grid().clone());
        }
        self.term.set_private_mode(mode);
    }
    fn input(&mut self, c: char) {
        if self.graphics.pictures.is_empty() {
            self.term.input(c);
            return;
        }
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
    fn linefeed(&mut self) {
        self.line_scroll();
        self.term.linefeed();
    }
    fn newline(&mut self) {
        self.line_scroll();
        self.term.newline();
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
    fn set_scrolling_region(&mut self, top: usize, bottom: Option<usize>) {
        let end = bottom.unwrap_or(self.rows as usize);
        if top < end {
            *self.region = top.saturating_sub(1).min(self.rows as usize) as i32
                ..end.min(self.rows as usize) as i32;
        }
        self.term.set_scrolling_region(top, bottom);
    }
}

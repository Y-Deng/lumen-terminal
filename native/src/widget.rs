use crate::{app::Message, core::Core, layout::Id};
use alacritty_terminal::{term::cell::Flags, vte::ansi::CursorShape};
use iced::advanced::Renderer as _;
use iced::{
    advanced::{
        image::{self, Renderer as _},
        input_method,
        layout::{self, Layout},
        renderer,
        text::{self, Renderer as _},
        widget::{tree, Tree},
        Clipboard, Shell, Widget,
    },
    alignment, mouse, Color, Element, Event, Font, Length, Point, Rectangle, Renderer, Size, Theme,
};

pub const CELL_W: f32 = 9.;
pub const CELL_H: f32 = 20.;
pub struct TerminalView<'a> {
    pub id: Id,
    pub core: &'a Core,
    pub focused: bool,
}
#[derive(Default)]
struct State {
    selecting: bool,
    preedit: Option<input_method::Preedit>,
}
impl Widget<Message, Theme, Renderer> for TerminalView<'_> {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.resolve(Length::Fill, Length::Fill, Size::ZERO))
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let s = tree.state.downcast_mut::<State>();
        if matches!(
            event,
            Event::Window(iced::window::Event::RedrawRequested(_))
        ) {
            let cols = ((bounds.width - 8.) / CELL_W).floor().clamp(2., 500.) as u16;
            let rows = ((bounds.height - 8.) / CELL_H).floor().clamp(2., 300.) as u16;
            if (cols, rows) != (self.core.cols, self.core.rows) {
                shell.publish(Message::Resize(self.id, cols, rows));
            }
            if self.focused {
                let point = self.core.term.grid().cursor.point;
                shell.request_input_method(&input_method::InputMethod::Enabled {
                    cursor: Rectangle {
                        x: bounds.x + 4. + point.column.0 as f32 * CELL_W,
                        y: bounds.y + 4. + point.line.0.max(0) as f32 * CELL_H,
                        width: CELL_W,
                        height: CELL_H,
                    },
                    purpose: input_method::Purpose::Terminal,
                    preedit: s.preedit.clone(),
                });
            }
        }
        match event {
            Event::Keyboard(e) if self.focused => {
                if s.preedit.as_ref().is_none_or(|p| p.content.is_empty()) {
                    shell.publish(Message::Key(e.clone()));
                }
                shell.capture_event();
            }
            Event::InputMethod(input_method::Event::Preedit(content, selection))
                if self.focused =>
            {
                s.preedit = Some(input_method::Preedit {
                    content: content.clone(),
                    selection: selection.clone(),
                    text_size: Some(14.into()),
                });
                shell.request_redraw();
                shell.capture_event();
            }
            Event::InputMethod(input_method::Event::Commit(text)) if self.focused => {
                s.preedit = None;
                shell.publish(Message::Write(self.id, text.as_bytes().to_vec()));
                shell.capture_event();
            }
            Event::InputMethod(input_method::Event::Closed) => {
                s.preedit = None;
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
                if cursor.is_over(bounds) =>
            {
                shell.publish(Message::Focus(self.id));
                if let Some(p) = cursor.position_in(bounds) {
                    shell.publish(Message::Select(
                        self.id,
                        (p.x - 4.) / CELL_W,
                        (p.y - 4.) / CELL_H,
                        true,
                    ));
                    s.selecting = true;
                }
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) if s.selecting => {
                if let Some(p) = cursor.position() {
                    shell.publish(Message::Select(
                        self.id,
                        (p.x - bounds.x - 4.) / CELL_W,
                        (p.y - bounds.y - 4.) / CELL_H,
                        false,
                    ));
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                s.selecting = false;
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) if cursor.is_over(bounds) => {
                let lines = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => *y as i32,
                    mouse::ScrollDelta::Pixels { y, .. } => (*y / 20.) as i32,
                };
                shell.publish(Message::Scroll(self.id, lines));
                shell.capture_event();
            }
            _ => {}
        }
    }
    fn draw(
        &self,
        _: &Tree,
        renderer: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let Some(clip) = bounds.intersection(viewport) else {
            return;
        };
        let background = Color::from_rgb8(20, 24, 27);
        renderer.fill_quad(
            renderer::Quad {
                bounds,
                ..Default::default()
            },
            background,
        );
        let content = self.core.term.renderable_content();
        let origin = Point::new(bounds.x + 4., bounds.y + 4.);
        // Initial native layer compositing: negative images under glyphs, positive over.
        let draw_images = |renderer: &mut Renderer, negative: bool| {
            if content.display_offset != 0 {
                return;
            }
            for im in &self.core.graphics.pictures {
                if (im.z < 0) != negative {
                    continue;
                }
                let mut w = if im.columns > 0 {
                    im.columns as f32 * CELL_W
                } else {
                    im.width as f32
                };
                let mut h = if im.rows > 0 {
                    im.rows as f32 * CELL_H
                } else {
                    im.height as f32
                };
                if im.columns > 0 && im.rows == 0 {
                    h = w * im.height as f32 / im.width as f32;
                }
                if im.rows > 0 && im.columns == 0 {
                    w = h * im.width as f32 / im.height as f32;
                }
                renderer.draw_image(
                    image::Image::new(im.handle.clone()),
                    Rectangle {
                        x: origin.x + im.column as f32 * CELL_W,
                        y: origin.y + im.row as f32 * CELL_H,
                        width: w,
                        height: h,
                    },
                    clip,
                );
            }
        };
        draw_images(renderer, true);
        for indexed in content.display_iter {
            let cell = indexed.cell;
            let line = indexed.point.line.0 + content.display_offset as i32;
            if line < 0 || line >= self.core.rows as i32 {
                continue;
            }
            let x = origin.x + indexed.point.column.0 as f32 * CELL_W;
            let y = origin.y + line as f32 * CELL_H;
            let mut fg = self.core.color(cell.fg);
            let mut bg = self.core.color(cell.bg);
            if cell.flags.contains(Flags::INVERSE) {
                std::mem::swap(&mut fg, &mut bg);
            }
            if content
                .selection
                .as_ref()
                .is_some_and(|s| s.contains(indexed.point))
            {
                bg = Color::from_rgb8(58, 83, 74);
            }
            if bg != background {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: Rectangle {
                            x,
                            y,
                            width: CELL_W,
                            height: CELL_H,
                        },
                        ..Default::default()
                    },
                    bg,
                );
            }
            if cell.c == ' '
                || cell
                    .flags
                    .intersects(Flags::WIDE_CHAR_SPACER | Flags::HIDDEN)
            {
                continue;
            }
            let mut value = cell.c.to_string();
            if let Some(extra) = cell.zerowidth() {
                value.extend(extra);
            }
            let font = Font {
                family: iced::font::Family::Name("Cascadia Mono"),
                weight: if cell.flags.contains(Flags::BOLD) {
                    iced::font::Weight::Bold
                } else {
                    iced::font::Weight::Normal
                },
                ..Font::MONOSPACE
            };
            let width = if cell.flags.contains(Flags::WIDE_CHAR) {
                CELL_W * 2.
            } else {
                CELL_W
            };
            renderer.fill_text(
                text::Text {
                    content: value,
                    bounds: Size::new(width + 1., CELL_H),
                    size: 14.into(),
                    line_height: text::LineHeight::Absolute(CELL_H.into()),
                    font,
                    align_x: text::Alignment::Left,
                    align_y: alignment::Vertical::Top,
                    shaping: text::Shaping::Advanced,
                    wrapping: text::Wrapping::None,
                },
                Point::new(x, y),
                fg,
                clip,
            );
            if cell.flags.contains(Flags::UNDERLINE) {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: Rectangle {
                            x,
                            y: y + CELL_H - 2.,
                            width,
                            height: 1.,
                        },
                        ..Default::default()
                    },
                    fg,
                );
            }
        }
        draw_images(renderer, false);
        if self.focused
            && content.display_offset == 0
            && content.cursor.shape != CursorShape::Hidden
        {
            let p = content.cursor.point;
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle {
                        x: origin.x + p.column.0 as f32 * CELL_W,
                        y: origin.y + p.line.0 as f32 * CELL_H,
                        width: 2.,
                        height: CELL_H,
                    },
                    ..Default::default()
                },
                Color::from_rgb8(168, 215, 181),
            );
        }
    }
    fn mouse_interaction(
        &self,
        _: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Rectangle,
        _: &Renderer,
    ) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) {
            mouse::Interaction::Text
        } else {
            mouse::Interaction::None
        }
    }
}
impl<'a> From<TerminalView<'a>> for Element<'a, Message> {
    fn from(value: TerminalView<'a>) -> Self {
        Element::new(value)
    }
}

use crate::{app::Message, core::Core, layout::Id};
use alacritty_terminal::{
    term::cell::{Cell, Flags},
    vte::ansi::CursorShape,
};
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

fn image_layer(z: i32) -> u8 {
    if z < i32::MIN / 2 {
        0
    } else if z < 0 {
        1
    } else {
        2
    }
}

fn image_fit(width: f32, height: f32, pixels_w: u32, pixels_h: u32) -> (f32, f32) {
    let scale = (width / pixels_w.max(1) as f32).min(height / pixels_h.max(1) as f32);
    (pixels_w as f32 * scale, pixels_h as f32 * scale)
}

// The scale belongs to the selected source rectangle, not the full texture.
// Shift the shared texture behind that rectangle; cropping never copies pixels.
fn image_placement(im: &lumen_core::graphics::Picture) -> Option<(Rectangle, Rectangle)> {
    let [sx, sy, sw, sh] = im.source_rect();
    if sw == 0 || sh == 0 {
        return None;
    }
    let (w, h) = image_fit(im.cell_width() * CELL_W, im.cell_height() * CELL_H, sw, sh);
    let scale = w / sw as f32;
    Some((
        Rectangle {
            x: -(sx as f32) * scale,
            y: -(sy as f32) * scale,
            width: im.width as f32 * scale,
            height: im.height as f32 * scale,
        },
        Rectangle {
            x: 0.,
            y: 0.,
            width: w,
            height: h,
        },
    ))
}

pub const CELL_W: f32 = 9.;
pub const CELL_H: f32 = 20.;
pub struct TerminalView<'a> {
    pub id: Id,
    pub core: &'a Core,
    pub focused: bool,
    pub workspace_size: Size,
    pub zoom_shortcuts: bool,
    pub chinese_font: Option<&'static str>,
}
#[derive(Default)]
struct State {
    selecting: bool,
    workspace_size: Option<Size>,
    pressed: Option<u8>,
    preedit: Option<input_method::Preedit>,
    modifiers: iced::keyboard::Modifiers,
    wheel_remainder: f32,
    images: std::cell::RefCell<crate::render_cache::ImageCache>,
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
            if s.workspace_size != Some(self.workspace_size) {
                s.workspace_size = Some(self.workspace_size);
                shell.publish(Message::Area(self.workspace_size));
            }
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
            Event::Keyboard(iced::keyboard::Event::ModifiersChanged(m)) => {
                s.modifiers = *m;
            }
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
            Event::Mouse(mouse::Event::ButtonPressed(button)) if cursor.is_over(bounds) => {
                shell.publish(Message::Focus(self.id));
                if let Some(p) = cursor.position_in(bounds) {
                    let code = match button {
                        mouse::Button::Left => 0,
                        mouse::Button::Middle => 1,
                        mouse::Button::Right => 2,
                        _ => return,
                    };
                    if let Some(bytes) = crate::input::pointer(
                        *self.core.term.mode(),
                        ((p.x - 4.) / CELL_W).clamp(0., (self.core.cols - 1) as f32) as u16,
                        ((p.y - 4.) / CELL_H).clamp(0., (self.core.rows - 1) as f32) as u16,
                        code,
                        false,
                        false,
                        s.modifiers,
                    ) {
                        s.pressed = Some(code);
                        shell.publish(Message::Write(self.id, bytes));
                        shell.capture_event();
                        return;
                    }
                    if *button != mouse::Button::Left {
                        return;
                    }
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
            Event::Mouse(mouse::Event::CursorMoved { .. }) if s.pressed.is_some() => {
                if let Some(p) = cursor.position() {
                    if let Some(bytes) = crate::input::pointer(
                        *self.core.term.mode(),
                        ((p.x - bounds.x - 4.) / CELL_W).clamp(0., (self.core.cols - 1) as f32)
                            as u16,
                        ((p.y - bounds.y - 4.) / CELL_H).clamp(0., (self.core.rows - 1) as f32)
                            as u16,
                        s.pressed.unwrap(),
                        false,
                        true,
                        s.modifiers,
                    ) {
                        shell.publish(Message::Write(self.id, bytes));
                        shell.capture_event();
                    }
                }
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
            Event::Mouse(mouse::Event::ButtonReleased(_)) => {
                if let Some(code) = s.pressed.take() {
                    let p = cursor.position().unwrap_or(bounds.position());
                    if let Some(bytes) = crate::input::pointer(
                        *self.core.term.mode(),
                        ((p.x - bounds.x - 4.) / CELL_W).clamp(0., (self.core.cols - 1) as f32)
                            as u16,
                        ((p.y - bounds.y - 4.) / CELL_H).clamp(0., (self.core.rows - 1) as f32)
                            as u16,
                        code,
                        true,
                        false,
                        s.modifiers & !iced::keyboard::Modifiers::SHIFT,
                    ) {
                        shell.publish(Message::Write(self.id, bytes));
                        shell.capture_event();
                    }
                }
                s.selecting = false;
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) if cursor.is_over(bounds) => {
                s.wheel_remainder += match delta {
                    mouse::ScrollDelta::Lines { y, .. } => *y,
                    mouse::ScrollDelta::Pixels { y, .. } => *y / CELL_H,
                };
                let lines = s.wheel_remainder as i32;
                s.wheel_remainder -= lines as f32;
                if s.modifiers.control() && self.zoom_shortcuts {
                    if lines != 0 {
                        shell.publish(Message::DisplayZoom(lines.signum()));
                    }
                    shell.capture_event();
                    return;
                }
                if let Some(p) = cursor.position_in(bounds) {
                    shell.publish(Message::MouseWheel(
                        self.id,
                        ((p.x - 4.) / CELL_W).max(0.) as u16,
                        ((p.y - 4.) / CELL_H).max(0.) as u16,
                        lines,
                        s.modifiers,
                    ));
                }
                shell.capture_event();
            }
            _ => {}
        }
    }
    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State>();
        let mut images = state.images.borrow_mut();
        images.prune();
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
        let grid_clip = Rectangle {
            x: origin.x,
            y: origin.y,
            width: self.core.cols as f32 * CELL_W,
            height: self.core.rows as f32 * CELL_H,
        }
        .intersection(&clip)
        .unwrap_or_default();
        // Kitty: deep negative images, cell backgrounds, negative images, glyphs, positive images.
        let mut draw_images = |renderer: &mut Renderer, layer: u8| {
            for im in &self.core.graphics.pictures {
                if image_layer(im.z) != layer {
                    continue;
                }
                let Some((texture, visible)) = image_placement(im) else {
                    continue;
                };
                let x = origin.x + im.column as f32 * CELL_W;
                let y = origin.y + (im.row + content.display_offset as i32) as f32 * CELL_H;
                let slice = Rectangle {
                    x: origin.x + (im.column as f32 + im.left) * CELL_W,
                    y: y + im.top * CELL_H,
                    width: (im.right.min(im.cell_width()) - im.left) * CELL_W,
                    height: (im.bottom.min(im.cell_height()) - im.top) * CELL_H,
                };
                let Some(image_clip) = slice
                    .intersection(&grid_clip)
                    .and_then(|r| r.intersection(&Rectangle { x, y, ..visible }))
                else {
                    continue;
                };
                renderer.with_layer(image_clip, |renderer| {
                    renderer.draw_image(
                        image::Image::new(images.get(&im.handle)),
                        Rectangle {
                            x: x + texture.x,
                            y: y + texture.y,
                            width: texture.width,
                            height: texture.height,
                        },
                        image_clip,
                    )
                });
            }
        };
        draw_images(renderer, 0);
        renderer.with_layer(clip, |renderer| {
            for indexed in self.core.term.renderable_content().display_iter {
                let cell = indexed.cell;
                let line = indexed.point.line.0 + content.display_offset as i32;
                if line < 0 || line >= self.core.rows as i32 {
                    continue;
                }
                let x = origin.x + indexed.point.column.0 as f32 * CELL_W;
                let y = origin.y + line as f32 * CELL_H;
                let mut bg = crate::render_cache::color(self.core.color(
                    if cell.flags.contains(Flags::INVERSE) {
                        cell.fg
                    } else {
                        cell.bg
                    },
                ));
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
                            snap: true,
                            ..Default::default()
                        },
                        bg,
                    );
                }
            }
        });
        draw_images(renderer, 1);
        renderer.with_layer(clip, |renderer| {
            for indexed in content.display_iter {
                let cell = indexed.cell;
                let line = indexed.point.line.0 + content.display_offset as i32;
                if line < 0 || line >= self.core.rows as i32 {
                    continue;
                }
                let x = origin.x + indexed.point.column.0 as f32 * CELL_W;
                let y = origin.y + line as f32 * CELL_H;
                let fg = crate::render_cache::color(self.core.color(
                    if cell.flags.contains(Flags::INVERSE) {
                        cell.bg
                    } else {
                        cell.fg
                    },
                ));
                if cell.c == ' '
                    || self.core.formulas.hides_cell(cell.c, cell.fg)
                    || cell
                        .flags
                        .intersects(Flags::WIDE_CHAR_SPACER | Flags::HIDDEN)
                {
                    continue;
                }
                draw_glyph(
                    renderer,
                    cell,
                    Point::new(x, y),
                    fg,
                    clip,
                    self.chinese_font,
                );
                if cell.flags.contains(Flags::UNDERLINE) {
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: Rectangle {
                                x,
                                y: y + CELL_H - 2.,
                                width: cell_width(cell),
                                height: 1.,
                            },
                            ..Default::default()
                        },
                        fg,
                    );
                }
            }
        });
        draw_images(renderer, 2);
        if content.display_offset == 0 {
            for placement in self.core.formulas.placements(&self.core.term) {
                let overlay = placement.overlay;
                let i = &overlay.item;
                let area = Rectangle {
                    x: origin.x + placement.col as f32 * CELL_W,
                    y: origin.y + placement.row as f32 * CELL_H,
                    width: i.width as f32 * CELL_W,
                    height: placement.height as f32 * CELL_H,
                };
                let slice = Rectangle {
                    x: origin.x + placement.clip_col as f32 * CELL_W,
                    y: area.y - placement.above as f32 * CELL_H,
                    width: placement.clip_width as f32 * CELL_W,
                    height: area.height + placement.above as f32 * CELL_H,
                };
                let Some(math_clip) = slice.intersection(&grid_clip) else {
                    continue;
                };
                for math_clip in preview_clips(math_clip, origin, i.clips.as_deref()) {
                    let raster = &overlay.raster;
                    if i.kind == "image" && i.content_rows > 0 {
                        let full_height = i.content_rows as f32 * CELL_H;
                        let fit = ((area.width - 12.) / raster.width as f32)
                            .min((full_height - 6.) / raster.height as f32);
                        let scale = if i.viewer { fit * i.zoom } else { fit.min(1.) };
                        if scale <= 0. {
                            continue;
                        }
                        let w = raster.width as f32 * scale;
                        let h = raster.height as f32 * scale;
                        let x = area.x + 6. + (area.width - 12. - w).min(0.) * i.pan_x;
                        let y = area.y - i.clip_top as f32 * CELL_H
                            + 3.
                            + (full_height - 6. - h).min(0.) * i.pan_y;
                        renderer.with_layer(math_clip, |renderer| {
                            renderer.fill_quad(
                                renderer::Quad {
                                    bounds: area,
                                    ..Default::default()
                                },
                                crate::render_cache::color(overlay.background),
                            );
                            renderer.draw_image(
                                image::Image::new(images.get(&raster.handle)),
                                Rectangle {
                                    x,
                                    y,
                                    width: w,
                                    height: h,
                                },
                                math_clip,
                            );
                        });
                        continue;
                    }
                    let Some(mut raster_bounds) = measured_preview_bounds(
                        Rectangle {
                            // A partial row reservation clips the image; it must not
                            // change the font size or vertically re-center the fragment.
                            height: if i.raster_scale.is_some() {
                                i.height as f32 * CELL_H
                            } else {
                                area.height
                            },
                            ..area
                        },
                        Size::new(raster.width as f32, raster.height as f32),
                        &i.kind,
                        i.inline,
                        i.raster_scale,
                        i.baseline,
                        i.baseline_offset,
                    ) else {
                        continue;
                    };
                    if i.align_left {
                        raster_bounds.x = area.x + 6.;
                    }
                    renderer.with_layer(math_clip, |renderer| {
                        renderer.fill_quad(
                            renderer::Quad {
                                bounds: slice,
                                ..Default::default()
                            },
                            crate::render_cache::color(overlay.background),
                        );
                        renderer.draw_image(
                            image::Image::new(images.get(&raster.handle)),
                            raster_bounds,
                            math_clip,
                        );
                    });
                }
            }
        }
        if self.focused
            && content.display_offset == 0
            && content.cursor.shape != CursorShape::Hidden
        {
            let p = content.cursor.point;
            let cell = &self.core.term.grid()[p];
            let position = Point::new(
                origin.x + p.column.0 as f32 * CELL_W,
                origin.y + p.line.0 as f32 * CELL_H,
            );
            let area = Rectangle::new(position, Size::new(cell_width(cell), CELL_H));
            if let Some(bounds) = cursor_bounds(content.cursor.shape, area) {
                let bg = if content.selection.as_ref().is_some_and(|s| s.contains(p)) {
                    Color::from_rgb8(58, 83, 74)
                } else if cell.flags.contains(Flags::INVERSE) {
                    crate::render_cache::color(self.core.color(cell.fg))
                } else {
                    crate::render_cache::color(self.core.color(cell.bg))
                };
                let (fill, ink) = cursor_colors(bg);
                // Keep the cursor steady and above media, but strictly within its pane.
                // Application hide/show and shape requests still take precedence.
                renderer.with_layer(grid_clip, |renderer| {
                    let hollow = content.cursor.shape == CursorShape::HollowBlock;
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds,
                            border: iced::Border {
                                width: if hollow { 2. } else { 0. },
                                color: fill,
                                ..Default::default()
                            },
                            ..Default::default()
                        },
                        if hollow { Color::TRANSPARENT } else { fill },
                    );
                    // An opaque block must redraw its glyph, not erase the character.
                    // Reuse the normal shaping path for CJK and combining characters.
                    if content.cursor.shape == CursorShape::Block
                        && cell.c != ' '
                        && !self.core.formulas.hides_cell(cell.c, cell.fg)
                        && !cell
                            .flags
                            .intersects(Flags::WIDE_CHAR_SPACER | Flags::HIDDEN)
                    {
                        draw_glyph(renderer, cell, position, ink, grid_clip, self.chinese_font);
                    }
                });
            }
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

/// Position against Neovim's full text area, not the visible clip: clipping or
/// scrolling must not recenter a raster. Inline slots and legacy images retain
/// their original left alignment; a display equation includes its rendered tag.
pub(crate) fn rich_preview_bounds(
    area: Rectangle,
    raster: Size,
    kind: &str,
    inline: bool,
    raster_scale: Option<f32>,
) -> Option<Rectangle> {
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
    Some(Rectangle {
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
pub(crate) fn measured_preview_bounds(
    area: Rectangle,
    raster: Size,
    kind: &str,
    inline: bool,
    raster_scale: Option<f32>,
    baseline: Option<f32>,
    baseline_offset: f32,
) -> Option<Rectangle> {
    let mut bounds = rich_preview_bounds(area, raster, kind, inline, raster_scale)?;
    if inline && kind == "math" {
        if let Some(baseline) = baseline {
            bounds.y =
                area.y + TEXT_BASELINE + baseline_offset - baseline * bounds.height / raster.height;
        }
    }
    Some(bounds)
}

pub(crate) const TEXT_BASELINE: f32 = 15.;

fn preview_clips(
    clip: Rectangle,
    origin: Point,
    regions: Option<&[crate::formula::ClipRect]>,
) -> Vec<Rectangle> {
    let Some(regions) = regions else {
        return vec![clip];
    };
    regions
        .iter()
        .filter_map(|r| {
            clip.intersection(&Rectangle {
                x: origin.x + r.col as f32 * CELL_W,
                y: origin.y + r.row as f32 * CELL_H,
                width: r.width as f32 * CELL_W,
                height: r.height as f32 * CELL_H,
            })
        })
        .collect()
}

fn cell_width(cell: &Cell) -> f32 {
    CELL_W
        * if cell.flags.contains(Flags::WIDE_CHAR) {
            2.
        } else {
            1.
        }
}

fn draw_glyph(
    renderer: &mut Renderer,
    cell: &Cell,
    position: Point,
    color: Color,
    clip: Rectangle,
    chinese_font: Option<&'static str>,
) {
    let mut value = cell.c.to_string();
    if let Some(extra) = cell.zerowidth() {
        value.extend(extra);
    }
    renderer.fill_text(
        text::Text {
            content: value,
            bounds: Size::new(cell_width(cell) + 1., CELL_H),
            size: 14.into(),
            line_height: text::LineHeight::Absolute(CELL_H.into()),
            font: Font {
                family: iced::font::Family::Name(if matches!(cell.c as u32, 0x2e80..=0x9fff | 0xf900..=0xfaff | 0xff00..=0xffef | 0x20000..=0x323af) {
                    chinese_font.unwrap_or(lumen_platform::MONOSPACE_FONT)
                } else { lumen_platform::MONOSPACE_FONT }),
                weight: if cell.flags.contains(Flags::BOLD) {
                    iced::font::Weight::Bold
                } else {
                    iced::font::Weight::Normal
                },
                ..Font::MONOSPACE
            },
            align_x: text::Alignment::Left,
            align_y: alignment::Vertical::Top,
            shaping: text::Shaping::Advanced,
            wrapping: text::Wrapping::None,
        },
        position,
        color,
        clip,
    );
}

fn cursor_bounds(shape: CursorShape, cell: Rectangle) -> Option<Rectangle> {
    Some(match shape {
        CursorShape::Hidden => return None,
        CursorShape::Block | CursorShape::HollowBlock => cell,
        CursorShape::Beam => Rectangle { width: 3., ..cell },
        CursorShape::Underline => Rectangle {
            y: cell.y + cell.height - 3.,
            height: 3.,
            ..cell
        },
    })
}

fn luminance(color: Color) -> f32 {
    let linear = |v: f32| {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(color.r) + 0.7152 * linear(color.g) + 0.0722 * linear(color.b)
}

fn contrast(a: Color, b: Color) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn cursor_colors(background: Color) -> (Color, Color) {
    let amber = Color::from_rgb8(255, 216, 102);
    let dark = Color::from_rgb8(20, 24, 27);
    if contrast(amber, background) >= contrast(dark, background) {
        (amber, dark)
    } else {
        (dark, amber)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cropped_kitty_rows_keep_the_original_glyph_scale() {
        use base64::Engine;
        let mut graphics = lumen_core::graphics::Graphics::default();
        let pixels = base64::engine::general_purpose::STANDARD.encode(vec![255u8; 8 * 8 * 4]);
        graphics.kitty(
            format!("a=T,i=7,f=32,s=8,v=8,c=4,r=2,x=2,y=1,w=4,h=4;{pixels}").as_bytes(),
            0,
            0,
        );
        let handle = graphics.pictures[0].handle.clone();
        let (whole, visible) = image_placement(&graphics.pictures[0]).unwrap();
        assert_eq!(visible.size(), Size::new(36., 36.));
        graphics.kitty(b"a=p,i=7,c=4,r=1,x=2,y=3,w=4,h=2", 0, 0);
        let (clipped, visible) = image_placement(&graphics.pictures[0]).unwrap();
        assert_eq!(visible.size(), Size::new(36., 18.));
        assert_eq!(whole.size(), clipped.size()); // no squashing the whole table into one row
        assert_eq!(clipped.position(), Point::new(-18., -27.));
        assert_eq!(graphics.pictures[0].handle, handle); // no per-placement pixel copy
    }

    #[test]
    fn kitty_letterboxing_preserves_glyph_proportions_and_layer_order() {
        assert_eq!(image_fit(990., 20., 990, 12), (990., 12.));
        assert_eq!(image_fit(90., 100., 180, 100), (90., 50.));
        assert_eq!(image_layer(-1073741825), 0);
        assert_eq!(image_layer(-1073741823), 1);
        assert_eq!(image_layer(0), 2);
    }

    #[test]
    fn compact_descender_fits_single_row_without_scaling_or_clipping() {
        let b = measured_preview_bounds(
            Rectangle::new(Point::new(100., 200.), Size::new(27., 20.)),
            Size::new(30., 29.),
            "math",
            true,
            Some(2. / 3.),
            Some(18.441),
            -2.039334,
        )
        .unwrap();
        assert!((b.width - 20.).abs() < 0.0001);
        assert!(b.y >= 200. && b.y + b.height <= 220.0001);
    }

    #[test]
    fn inline_baseline_is_stable_across_padding_clipping_and_panes() {
        for (height, baseline) in [
            (23., 20.8197),
            (28., 20.8197),
            (57., 37.517),
            (73., 43.0466),
        ] {
            for (x, y, width) in [(0., 40., 600.), (580., 60., 360.), (240., -20., 500.)] {
                for rows in [3., 7.] {
                    let area = Rectangle::new(Point::new(x, y), Size::new(width, rows * CELL_H));
                    let b = measured_preview_bounds(
                        area,
                        Size::new(200., height),
                        "math",
                        true,
                        Some(2. / 3.),
                        Some(baseline),
                        0.,
                    )
                    .unwrap();
                    assert!((b.y + baseline * 2. / 3. - (y + TEXT_BASELINE)).abs() < 0.0001);
                    assert!((b.height - height * 2. / 3.).abs() < 0.0001);
                    assert!(b.y >= y - CELL_H && b.y + b.height <= y + rows * CELL_H);
                }
            }
        }
    }

    #[test]
    fn popup_clips_keep_previews_outside_occluded_cells() {
        use crate::formula::ClipRect;
        let clip = Rectangle::new(Point::new(4., 4.), Size::new(900., 400.));
        let regions = [
            ClipRect {
                row: 0,
                col: 0,
                width: 30,
                height: 20,
            },
            ClipRect {
                row: 0,
                col: 70,
                width: 30,
                height: 20,
            },
        ];
        let visible = preview_clips(clip, Point::new(4., 4.), Some(&regions));
        assert_eq!(visible.len(), 2);
        assert_eq!(visible[0].width, 270.);
        assert_eq!(visible[1].x, 634.);
        assert!(preview_clips(clip, Point::ORIGIN, Some(&[])).is_empty());
        assert_eq!(preview_clips(clip, Point::ORIGIN, None), vec![clip]);
    }

    #[test]
    fn math_em_is_independent_of_formula_height_and_reserved_rows() {
        // Short symbol, radical and tall sum share exactly the same pixel scale.
        for (width, height) in [(30.0_f32, 24.0_f32), (320., 46.), (610., 90.)] {
            let scale = 2. / 3.;
            let rows = ((height * scale + 2.) / CELL_H).ceil();
            for extra in [0., 3.] {
                let area = Rectangle::new(
                    Point::ORIGIN,
                    Size::new(
                        ((width * scale + 2.) / CELL_W).ceil() * CELL_W,
                        (rows + extra) * CELL_H,
                    ),
                );
                let bounds =
                    rich_preview_bounds(area, Size::new(width, height), "math", true, Some(scale))
                        .unwrap();
                assert!((bounds.width / width - scale).abs() < 0.0001);
                assert!((bounds.height / height - scale).abs() < 0.0001);
                assert!(bounds.y >= area.y && bounds.y + bounds.height <= area.height);
            }
        }
    }

    #[test]
    fn clipped_measured_math_keeps_its_font_size() {
        let area = Rectangle::new(Point::new(10., -20.), Size::new(500., 80.));
        let bounds =
            rich_preview_bounds(area, Size::new(500., 90.), "math", true, Some(2. / 3.)).unwrap();
        let clip = Rectangle::new(Point::new(10., 0.), Size::new(500., 20.));
        assert_eq!(bounds.height, 60.);
        assert!(bounds.intersection(&clip).is_some());
        assert_eq!(bounds.y, -10.);
    }

    #[test]
    fn display_math_centers_within_each_text_window_after_resize() {
        // Full window, two Neovim splits, and a narrower floating terminal.
        for (x, width) in [(67., 1368.), (67., 648.), (787., 648.), (220., 450.)] {
            let area = Rectangle {
                x,
                y: 40.,
                width,
                height: 100.,
            };
            let bounds =
                rich_preview_bounds(area, Size::new(240., 64.), "math", false, None).unwrap();
            assert_eq!(bounds.center_x(), area.center_x());
            assert_eq!(bounds.center_y(), area.center_y());
            assert_eq!(bounds.size(), Size::new(240., 64.));
        }
    }

    #[test]
    fn inline_math_and_legacy_images_keep_their_left_alignment() {
        let area = Rectangle::new(Point::new(60., 40.), Size::new(500., 100.));
        for (kind, inline, padding) in [("math", true, 1.), ("image", false, 6.)] {
            let bounds =
                rich_preview_bounds(area, Size::new(120., 40.), kind, inline, None).unwrap();
            assert_eq!(bounds.x, area.x + padding);
            assert_eq!(bounds.center_y(), area.center_y());
            assert_eq!(bounds.size(), Size::new(120., 40.));
        }
    }

    #[test]
    fn wide_display_math_scales_inside_its_own_pane() {
        let area = Rectangle::new(Point::new(787., 40.), Size::new(648., 100.));
        let bounds =
            rich_preview_bounds(area, Size::new(1272., 100.), "math", false, None).unwrap();
        assert_eq!(bounds.center_x(), area.center_x());
        assert_eq!(bounds.x, area.x + 6.);
        assert_eq!(bounds.width, area.width - 12.);
        assert_eq!(bounds.height, 50.);
        assert_eq!(bounds.center_y(), area.center_y());
        assert!(rich_preview_bounds(
            Rectangle::default(),
            Size::new(100., 40.),
            "math",
            false,
            None
        )
        .is_none());
        assert!(rich_preview_bounds(area, Size::ZERO, "math", false, None).is_none());
    }

    #[test]
    fn clipped_display_math_does_not_shift_to_the_clip_center() {
        let area = Rectangle::new(Point::new(67., -20.), Size::new(648., 100.));
        let bounds = rich_preview_bounds(area, Size::new(240., 80.), "math", false, None).unwrap();
        let clip = Rectangle::new(Point::new(67., 0.), Size::new(400., 60.));
        let visible = bounds.intersection(&clip).unwrap();
        assert_eq!(bounds.center_x(), area.center_x());
        assert_eq!(bounds.y, -10.);
        assert_eq!(visible.x, bounds.x);
        assert_eq!(visible.y, 0.);
        assert!(visible.width < bounds.width);
    }

    #[test]
    fn cursor_shapes_have_distinct_visible_geometry() {
        let cell = Rectangle::new(Point::new(13., 24.), Size::new(CELL_W, CELL_H));
        assert_eq!(cursor_bounds(CursorShape::Block, cell), Some(cell));
        assert_eq!(cursor_bounds(CursorShape::HollowBlock, cell), Some(cell));
        assert_eq!(
            cursor_bounds(CursorShape::Beam, cell),
            Some(Rectangle { width: 3., ..cell })
        );
        assert_eq!(
            cursor_bounds(CursorShape::Underline, cell),
            Some(Rectangle {
                y: 41.,
                height: 3.,
                ..cell
            })
        );
    }

    #[test]
    fn wide_character_block_and_underline_cover_both_cells() {
        let mut cell = Cell::default();
        cell.flags.insert(Flags::WIDE_CHAR);
        let area = Rectangle::new(Point::ORIGIN, Size::new(cell_width(&cell), CELL_H));
        for shape in [CursorShape::Block, CursorShape::Underline] {
            assert_eq!(cursor_bounds(shape, area).unwrap().width, CELL_W * 2.);
        }
        assert_eq!(cursor_bounds(CursorShape::Beam, area).unwrap().width, 3.);
    }

    #[test]
    fn application_hidden_cursor_has_no_geometry() {
        assert_eq!(
            cursor_bounds(CursorShape::Hidden, Rectangle::default()),
            None
        );
    }

    #[test]
    fn cursor_and_its_glyph_contrast_on_dark_light_and_colored_backgrounds() {
        for bg in [
            Color::BLACK,
            Color::WHITE,
            Color::from_rgb8(255, 216, 102),
            Color::from_rgb8(120, 120, 120),
            Color::from_rgb8(58, 83, 74),
        ] {
            let (fill, ink) = cursor_colors(bg);
            assert!(contrast(fill, bg) > 3.);
            assert!(contrast(fill, ink) > 10.);
        }
    }
}

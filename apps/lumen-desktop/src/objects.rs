//! Keyboard selection never moves the PTY cursor. Snapshot pixels and source as
//! one unit so a streaming redraw cannot retarget an action to a different item.
use super::{App, Message};
use crate::{
    core::Core,
    layout::Id,
    render_cache::ImageCache,
    widget::{iced_rect, model_rect, visible_picture, CELL_H, CELL_W},
};
use iced::{
    advanced::{
        image::{self, Renderer as _},
        renderer,
        text::{self, Renderer as _},
        Renderer as _,
    },
    alignment,
    keyboard::{key::Named, Key},
    Color, Font, Point, Rectangle, Renderer, Size, Task,
};
use lumen_core::raster::Image;
use lumen_protocol::ObjectInfo;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const PAGE: usize = 26;
struct Entry {
    bounds: Rectangle,
    image: Image,
    info: Option<Arc<ObjectInfo>>,
}
struct Target {
    pane: Id,
    description: String,
    root: PathBuf,
    owner: String,
    cwd: String,
    inbox: PathBuf,
    action: Action,
}
#[derive(Copy, Clone)]
enum Action {
    Draft,
    Scratch,
    Register,
}
pub(crate) struct Picker {
    pub pane: Id,
    items: Vec<Entry>,
    index: usize,
    selected: bool,
    samples: Vec<lumen_media::show::Sample>,
    sample: usize,
    source_lines: Vec<String>,
    source_top: usize,
    source_size: (usize, usize),
    zoom: f32,
    pan: Point,
    targets: Vec<Target>,
    destination: usize,
}
type Index = HashMap<String, Option<Arc<ObjectInfo>>>;
fn json_file<T: serde::de::DeserializeOwned>(path: &Path, limit: u64) -> Option<T> {
    use std::io::Read;
    let meta = path.symlink_metadata().ok()?;
    if !meta.is_file() || meta.len() > limit {
        return None;
    }
    let mut data = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(limit + 1)
        .read_to_end(&mut data)
        .ok()?;
    if data.len() as u64 > limit {
        return None;
    }
    serde_json::from_slice(&data).ok()
}
fn semantic_index(core: &Core) -> Option<Index> {
    if !core.presentation.capture_keys {
        return None;
    }
    let root = core.formulas.media_dir.as_ref()?.path();
    let map: HashMap<String, Option<ObjectInfo>> =
        json_file(&root.join("display-objects.json"), 1200000)?;
    if map.len() > 512 {
        return None;
    }
    Some(
        map.into_iter()
            .map(|(key, value)| (key, value.filter(ObjectInfo::valid).map(Arc::new)))
            .collect(),
    )
}
impl Picker {
    pub(crate) fn open(pane: Id, core: &Core) -> Option<Self> {
        let grid = Rectangle {
            x: 0.,
            y: 0.,
            width: f32::from(core.cols) * CELL_W,
            height: f32::from(core.rows) * CELL_H,
        };
        let offset = core.term.grid().display_offset();
        let index = semantic_index(core);
        let mut items = Vec::new();
        let mut hashes = HashMap::new();
        for im in &core.graphics.pictures {
            let Some((_, bounds)) = visible_picture(im, offset, grid) else {
                continue;
            };
            let info = im.object.clone().or_else(|| {
                let index = index.as_ref()?;
                let key = hashes.entry(im.handle.id()).or_insert_with(|| {
                    format!(
                        "{}-{}-{}",
                        im.width,
                        im.height,
                        crc32fast::hash(im.handle.pixels())
                    )
                });
                index.get(key).cloned().flatten()
            });
            items.push(Entry {
                bounds,
                image: im.handle.clone(),
                info,
            });
        }
        if offset == 0 {
            for p in core.formulas.placements(&core.term) {
                let Some(geo) = p.geometry(
                    lumen_core::preview_layout::Point { x: 0., y: 0. },
                    model_rect(grid),
                ) else {
                    continue;
                };
                let Some(bounds) = geo
                    .clips
                    .iter()
                    .filter_map(|c| iced_rect(geo.image).intersection(&iced_rect(*c)))
                    .max_by(|a, b| (a.width * a.height).total_cmp(&(b.width * b.height)))
                else {
                    continue;
                };
                items.push(Entry {
                    bounds,
                    image: p.overlay.raster.handle.clone(),
                    info: p.overlay.item.object.clone().map(Arc::new),
                });
            }
        }
        items.sort_by(|a, b| {
            a.bounds
                .y
                .total_cmp(&b.bounds.y)
                .then(a.bounds.x.total_cmp(&b.bounds.x))
        });
        if items.is_empty() {
            return None;
        }
        Some(Self {
            pane,
            items,
            index: 0,
            selected: false,
            samples: Vec::new(),
            sample: 0,
            source_lines: Vec::new(),
            source_top: 0,
            source_size: (
                usize::from(core.cols).saturating_sub(5).max(1),
                usize::from(core.rows).saturating_sub(2).max(1),
            ),
            zoom: 1.,
            pan: Point::ORIGIN,
            targets: vec![],
            destination: 0,
        })
    }
    #[cfg(windows)]
    pub(crate) fn sources(&self) -> impl Iterator<Item = &ObjectInfo> {
        self.items.iter().filter_map(|entry| entry.info.as_deref())
    }
    pub fn hint(&self) -> String {
        if let Some(target) = self.targets.get(self.destination) {
            let action = match target.action {
                Action::Draft => "Lcode 草稿",
                Action::Register => "Neovim 寄存器 l",
                Action::Scratch => "Neovim 临时窗口",
            };
            return format!(
                "← →  选择    Enter  确认    Esc  取消     {}  {}/{}  ·  窗格 {}  {}",
                action,
                self.destination + 1,
                self.targets.len(),
                target.pane,
                target.description
            );
        }
        if !self.selected {
            let end = (self.items.len() - self.index).min(PAGE);
            let pages = if self.items.len() > PAGE {
                format!(
                    "    PgUp / PgDn  {}/{}",
                    self.index / PAGE + 1,
                    self.items.len().div_ceil(PAGE)
                )
            } else {
                String::new()
            };
            return format!(
                "A–{}  选取对象    Enter  首项{pages}    Esc  退出",
                char::from(b'A' + end as u8 - 1)
            );
        }
        let item = &self.items[self.index];
        let actions = if item.info.is_some() {
            "V 源码    Y 复制    C 草稿    E 临时编辑    I 寄存器    "
        } else {
            ""
        };
        let view = if let Some(pt) = self
            .samples
            .get(self.sample)
            .filter(|_| self.source_lines.is_empty())
        {
            format!(
                "← → 数据点 {}/{}    x = {}    y = {}    +/- 缩放",
                self.sample + 1,
                self.samples.len(),
                pt.x,
                pt.y
            )
        } else if self.source_lines.is_empty() {
            "+/- 缩放    HJKL 移动    0 适应".to_owned()
        } else {
            format!(
                "J/K 滚动    {}/{}",
                self.source_top + 1,
                self.source_lines.len()
            )
        };
        format!(
            "{}/{}    {}S 保存 PNG    Tab 切换    {view}    Esc 退出",
            self.index + 1,
            self.items.len(),
            actions
        )
    }
    fn reset(&mut self) {
        self.sample = 0;
        self.samples.clear();
        if self.selected {
            if let Some(info) = self.items[self.index]
                .info
                .as_ref()
                .filter(|s| s.kind == lumen_protocol::ObjectKind::Plot)
            {
                self.samples = lumen_media::show::plot_samples(&info.source).unwrap_or_default();
            }
        }
        self.source_lines.clear();
        self.source_top = 0;
        self.zoom = 1.;
        self.pan = Point::ORIGIN;
    }
    pub fn wheel(&mut self, delta: i32) {
        if self.selected && self.targets.is_empty() {
            if !self.source_lines.is_empty() {
                self.source_top = self
                    .source_top
                    .saturating_add_signed(delta.saturating_neg() as isize)
                    .min(self.source_lines.len().saturating_sub(self.source_size.1));
                return;
            }
            self.zoom = (self.zoom * 1.25_f32.powi(delta.signum())).clamp(0.25, 16.);
        }
    }
    pub fn draw(
        &self,
        renderer: &mut Renderer,
        clip: Rectangle,
        origin: Point,
        cache: &mut ImageCache,
    ) {
        if clip.width < 1. || clip.height < 1. {
            return;
        }
        renderer.with_layer(clip, |renderer| {
            let bg = Color::from_rgb8(16, 22, 26);
            if self.selected {
                let pixels = &self.items[self.index].image;
                let (w, h) = (pixels.width() as f32, pixels.height() as f32);
                let scale = (clip.width * 0.94 / w).min(clip.height * 0.90 / h).min(2.) * self.zoom;
                let (w, h) = (w * scale, h * scale);
                let rect = Rectangle {
                    x: (clip.center_x() - w / 2. + self.pan.x.clamp(-w * 0.5, w * 0.5)).round(),
                    y: (clip.center_y() - h / 2. + self.pan.y.clamp(-h * 0.5, h * 0.5)).round(),
                    width: w,
                    height: h,
                };
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: clip,
                        ..Default::default()
                    },
                    bg,
                );
                if self.source_lines.is_empty() {
                    renderer.draw_image(image::Image::new(cache.get(pixels)), rect, clip);
                    if let Some(pt) = self.samples.get(self.sample) {
                        // wgpu batches quads before images inside each layer.
                        renderer.with_layer(clip, |renderer| {
                            let x = (rect.x + rect.width * pt.position[0]).round();
                            let y = (rect.y + rect.height * pt.position[1]).round();
                            let accent = Color::from_rgb8(255, 212, 127);
                            renderer.fill_quad(
                                renderer::Quad {
                                    bounds: Rectangle {
                                        x,
                                        y: rect.y,
                                        width: 1.,
                                        height: rect.height,
                                    },
                                    ..Default::default()
                                },
                                Color { a: 0.5, ..accent },
                            );
                            renderer.fill_quad(
                                renderer::Quad {
                                    bounds: Rectangle {
                                        x: x - 5.,
                                        y: y - 5.,
                                        width: 10.,
                                        height: 10.,
                                    },
                                    border: iced::Border {
                                        width: 2.,
                                        color: bg,
                                        radius: 5.into(),
                                    },
                                    ..Default::default()
                                },
                                accent,
                            );
                        });
                    }
                } else {
                    for (i, line) in self
                        .source_lines
                        .iter()
                        .skip(self.source_top)
                        .take(self.source_size.1)
                        .enumerate()
                    {
                        renderer.fill_text(
                            text::Text {
                                content: line.clone(),
                                bounds: Size::new(clip.width, CELL_H),
                                size: lumen_protocol::FONT_SIZE.into(),
                                line_height: text::LineHeight::Absolute(CELL_H.into()),
                                font: Font {
                                    family: iced::font::Family::Name(
                                        lumen_platform::MONOSPACE_FONT,
                                    ),
                                    ..Font::MONOSPACE
                                },
                                align_x: text::Alignment::Left,
                                align_y: alignment::Vertical::Top,
                                shaping: text::Shaping::Advanced,
                                wrapping: text::Wrapping::None,
                            },
                            Point::new(clip.x + 2. * CELL_W, clip.y + (i + 1) as f32 * CELL_H),
                            Color::from_rgb8(213, 232, 227),
                            clip,
                        );
                    }
                }
            } else {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: clip,
                        ..Default::default()
                    },
                    Color::from_rgba(0., 0., 0., 0.28),
                );
                let mut labels: Vec<Rectangle> = vec![];
                for (i, item) in self.items.iter().skip(self.index).take(PAGE).enumerate() {
                    let bounds = Rectangle {
                        x: origin.x + item.bounds.x,
                        y: origin.y + item.bounds.y,
                        ..item.bounds
                    };
                    let accent = Color::from_rgb8(148, 235, 200);
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds,
                            border: iced::Border {
                                color: accent,
                                width: 1.,
                                radius: 2.into(),
                            },
                            ..Default::default()
                        },
                        Color::TRANSPARENT,
                    );
                    let mut tag = Rectangle {
                        x: (bounds.x - 19.)
                            .max(clip.x)
                            .min(clip.x + (clip.width - 19.).max(0.))
                            .round(),
                        y: bounds.y.min(clip.y + (clip.height - 19.).max(0.)).round(),
                        width: 18.,
                        height: 18.,
                    };
                    for _ in 0..PAGE {
                        if !labels.iter().any(|l| l.intersection(&tag).is_some()) {
                            break;
                        }
                        tag.x += 19.;
                        if tag.x + 18. > clip.x + clip.width {
                            tag.x = clip.x;
                            tag.y += 19.;
                        }
                        if tag.y + 18. > clip.y + clip.height {
                            tag.y = clip.y;
                        }
                    }
                    labels.push(tag);
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: tag,
                            border: iced::Border::default().rounded(3),
                            ..Default::default()
                        },
                        accent,
                    );
                    renderer.fill_text(
                        text::Text {
                            content: char::from(b'A' + i as u8).to_string(),
                            bounds: Size::new(18., 18.),
                            size: 14.into(),
                            line_height: text::LineHeight::Absolute(18.into()),
                            font: Font {
                                weight: iced::font::Weight::Bold,
                                ..Font::MONOSPACE
                            },
                            align_x: text::Alignment::Center,
                            align_y: alignment::Vertical::Center,
                            shaping: text::Shaping::Basic,
                            wrapping: text::Wrapping::None,
                        },
                        tag.center(),
                        bg,
                        clip,
                    );
                }
            }
        });
    }
}

impl App {
    pub(super) fn toggle_objects(&mut self) {
        self.mode = ' ';
        self.status.clear();
        if self.objects.take().is_some() {
            return;
        }
        self.objects = self
            .focus()
            .and_then(|id| Picker::open(id, &self.panes.get(&id)?.core));
        if self.objects.is_none() {
            self.status = "此窗格当前没有可选的图像或公式".into();
        }
    }
    pub(crate) fn object_key(&mut self, key: Key<&str>, c: &str, shift: bool) -> Task<Message> {
        let Some(mut p) = self.objects.take() else {
            return Task::none();
        };
        self.status.clear();
        let count = p.items.len();
        if matches!(key, Key::Named(Named::Escape)) {
            if !p.targets.is_empty() {
                p.targets.clear();
                self.objects = Some(p);
            }
            return Task::none();
        }
        if !p.targets.is_empty() {
            let n = p.targets.len();
            match key {
                Key::Named(Named::Enter) => {
                    let target = p.targets.swap_remove(p.destination);
                    let info = p.items[p.index].info.clone().unwrap();
                    self.status = "正在发送…".into();
                    return background(move || target.send(&info));
                }
                Key::Named(Named::ArrowLeft) => p.destination = (p.destination + n - 1) % n,
                Key::Named(Named::ArrowRight | Named::Tab) => {
                    p.destination = (p.destination + 1) % n
                }
                _ => (),
            }
        } else if !p.selected {
            let pages = count.div_ceil(PAGE);
            match key {
                Key::Named(Named::PageDown) => p.index = (p.index / PAGE + 1) % pages * PAGE,
                Key::Named(Named::PageUp) => p.index = (p.index / PAGE + pages - 1) % pages * PAGE,
                Key::Named(Named::Enter | Named::Tab) => p.selected = true,
                _ if c.len() == 1 && c.as_bytes()[0].is_ascii_lowercase() => {
                    let chosen = p.index + (c.as_bytes()[0] - b'a') as usize;
                    if chosen < count {
                        p.index = chosen;
                        p.selected = true;
                    }
                }
                _ => (),
            }
            if p.selected {
                p.reset();
            }
        } else {
            let item = &p.items[p.index];
            match key {
                Key::Named(Named::ArrowLeft | Named::ArrowRight | Named::Home | Named::End)
                    if !p.samples.is_empty() && p.source_lines.is_empty() =>
                {
                    p.sample = match key {
                        Key::Named(Named::Home) => 0,
                        Key::Named(Named::End) => p.samples.len() - 1,
                        Key::Named(Named::ArrowLeft) => p.sample.saturating_sub(1),
                        _ => (p.sample + 1).min(p.samples.len() - 1),
                    };
                }
                Key::Named(Named::Backspace) => {
                    p.selected = false;
                    p.index = p.index / PAGE * PAGE;
                    p.reset();
                }
                Key::Named(Named::Tab) => {
                    p.index = (p.index + if shift { count - 1 } else { 1 }) % count;
                    p.reset();
                }
                _ => match c {
                    "v" => {
                        if let Some(info) = &item.info {
                            if p.source_lines.is_empty() {
                                p.source_lines = wrap_source(&info.source, p.source_size.0);
                            } else {
                                p.source_lines.clear();
                            }
                            p.source_top = 0;
                        }
                    }
                    "j" if !p.source_lines.is_empty() => p.wheel(-1),
                    "k" if !p.source_lines.is_empty() => p.wheel(1),
                    "+" | "=" => p.wheel(1),
                    "-" => p.wheel(-1),
                    "0" => p.reset(),
                    "h" => p.pan.x -= 40.,
                    "j" => p.pan.y += 40.,
                    "k" => p.pan.y -= 40.,
                    "l" => p.pan.x += 40.,
                    "s" => {
                        let image = item.image.clone();
                        let directory = self.state_file.with_file_name("exports");
                        self.status = "正在导出 PNG…".into();
                        return background(move || save_png(&image, directory));
                    }
                    "y" | "c" | "e" | "i" => {
                        if let Some(info) = &item.info {
                            if c == "y" {
                                self.status = "已复制对象源内容".into();
                                return iced::clipboard::write(info.source.clone());
                            }
                            let action = match c {
                                "c" => Action::Draft,
                                "e" => Action::Scratch,
                                _ => Action::Register,
                            };
                            p.destination = 0;
                            p.targets = self
                                .workspace()
                                .ids()
                                .into_iter()
                                .filter_map(|id| {
                                    let session = self.panes.get(&id)?.session.as_ref()?;
                                    Target::find(id, session.media_dir.path(), action)
                                })
                                .collect();
                            if p.targets.is_empty() {
                                self.status = if c == "c" {
                                    "请先在本工作区打开 Lcode 输入框"
                                } else {
                                    "请先在本工作区打开 Neovim"
                                }
                                .into();
                            }
                        } else {
                            self.status = "仅有图像，可按 S 保存".into();
                        }
                    }
                    _ => (),
                },
            }
        }
        self.objects = Some(p);
        Task::none()
    }
}

fn wrap_source(source: &str, columns: usize) -> Vec<String> {
    use unicode_width::UnicodeWidthChar;
    let mut lines = Vec::new();
    for raw in source.lines() {
        let mut line = String::new();
        let mut used = 0;
        for ch in raw.replace('\t', "    ").chars() {
            let width = ch.width().unwrap_or(0);
            if used > 0 && used + width > columns {
                lines.push(std::mem::take(&mut line));
                used = 0;
            }
            used += width;
            line.push(ch);
        }
        lines.push(line);
    }
    lines
}

fn background(job: impl FnOnce() -> Result<String, String> + Send + 'static) -> Task<Message> {
    let (tx, rx) = iced::futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = tx.send(job());
    });
    Task::perform(
        async move {
            rx.await
                .unwrap_or_else(|_| Err("操作中断".into()))
                .unwrap_or_else(|e| format!("操作失败 · {e}"))
        },
        Message::ObjectResult,
    )
}

fn save_png(image: &Image, directory: PathBuf) -> Result<String, String> {
    std::fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
    let mut output = tempfile::Builder::new()
        .prefix("Lumen-")
        .suffix(".png")
        .tempfile_in(directory)
        .map_err(|e| e.to_string())?;
    ::image::write_buffer_with_format(
        &mut output,
        image.pixels(),
        image.width(),
        image.height(),
        ::image::ColorType::Rgba8,
        ::image::ImageFormat::Png,
    )
    .map_err(|e| e.to_string())?;
    let (_, path) = output.keep().map_err(|e| e.to_string())?;
    Ok(format!("已保存 {}", path.display()))
}

impl Target {
    fn find(pane: Id, root: &Path, action: Action) -> Option<Self> {
        let name = if matches!(action, Action::Draft) {
            "lcode"
        } else {
            "nvim"
        };
        let value: serde_json::Value = json_file(&root.join(format!("{name}-editor.json")), 16384)?;
        let owner = value["id"].as_str()?;
        let inbox = format!("{name}-editor-{owner}");
        if value["v"] != 1
            || value["scope"].as_str()?.parse::<u32>().ok()? != std::process::id()
            || value["inbox"] != inbox
            || owner.len() != 32
            || !owner.bytes().all(|b| b.is_ascii_hexdigit())
            || (matches!(action, Action::Draft) && value["ready"] != true)
        {
            return None;
        }
        let inbox = root.join(inbox);
        if !inbox.symlink_metadata().ok()?.is_dir() {
            return None;
        }
        let cwd = value["cwd"].as_str()?.to_owned();
        let label = value["title"]
            .as_str()
            .or(value["file"].as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(&cwd);
        let description = label
            .chars()
            .filter(|c| !c.is_control())
            .rev()
            .take(52)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        Some(Self {
            pane,
            root: root.to_owned(),
            inbox,
            cwd,
            owner: owner.into(),
            action,
            description,
        })
    }
    fn send(&self, info: &ObjectInfo) -> Result<String, String> {
        use std::io::Write;
        let current = Self::find(self.pane, &self.root, self.action).ok_or("目标已关闭或忙碌")?;
        if current.owner != self.owner || current.cwd != self.cwd {
            return Err("目标已切换，请重新选择".into());
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| e.to_string())?;
        let id = format!("{:032x}", now.as_nanos());
        let (action, success) = match self.action {
            Action::Draft => ("draft", "已添入 Lcode 草稿，未发送"),
            Action::Scratch => ("scratch", "已在 Neovim 临时窗口打开"),
            Action::Register => ("register", "已放入 Neovim 寄存器 l，使用 \"lp 粘贴"),
        };
        let request = serde_json::json!({"v":1,"id":id,"target":self.owner,"createdAt":now.as_millis() as u64,
            "cwd":self.cwd,"selection":"object","action":action,"filetype":info.kind,"source":info.source});
        let data = serde_json::to_vec(&request).map_err(|e| e.to_string())?;
        if data.len() > 256 * 1024 {
            return Err("对象内容过长".into());
        }
        let file = self.inbox.join(format!("{id}.json"));
        let mut temp = tempfile::NamedTempFile::new_in(&self.inbox).map_err(|e| e.to_string())?;
        temp.write_all(&data).map_err(|e| e.to_string())?;
        drop(temp.persist_noclobber(&file).map_err(|e| e.to_string())?);
        let ack = self.inbox.join(format!("{id}.ack.json"));
        for _ in 0..100 {
            std::thread::sleep(Duration::from_millis(40));
            if let Some(result) = json_file::<serde_json::Value>(&ack, 8192) {
                let _ = std::fs::remove_file(&ack);
                if result["ok"] == true {
                    return Ok(format!("窗格 {} · {success}", self.pane));
                }
                return Err(result["error"]
                    .as_str()
                    .unwrap_or("目标拒绝接收")
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(90)
                    .collect());
            }
        }
        let _ = std::fs::remove_file(file);
        Err("未收到确认，请检查目标窗格".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_wrapping_counts_wide_characters_and_keeps_blank_lines() {
        assert_eq!(wrap_source("中A文\r\n\nB", 3), vec!["中A", "文", "", "B"]);
    }
    #[test]
    fn target_cannot_redirect_a_transfer_or_escape_process_scope() {
        let temp = tempfile::tempdir().unwrap();
        let id = "a".repeat(32);
        let inbox = format!("lcode-editor-{id}");
        std::fs::create_dir(temp.path().join(&inbox)).unwrap();
        let descriptor = temp.path().join("lcode-editor.json");
        let scope = std::process::id().to_string();
        let write = |value: &str, dir: &str| {
            std::fs::write(
                &descriptor,
                serde_json::json!({"v":1,"scope":value,"cwd":".","inbox":dir,"id":id,"ready":true})
                    .to_string(),
            )
            .unwrap();
        };
        write("another", &inbox);
        assert!(Target::find(1, temp.path(), Action::Draft).is_none());
        write(&scope, "../other");
        assert!(Target::find(1, temp.path(), Action::Draft).is_none());
        write(&scope, &inbox);
        assert!(Target::find(1, temp.path(), Action::Draft).is_some());
    }
    #[test]
    fn repeated_png_exports_keep_their_original_pixels_without_overwriting() {
        let temp = tempfile::tempdir().unwrap();
        let data = Image::from_rgba(1, 1, vec![29, 31, 17, 127]);
        for _ in 0..2 {
            save_png(&data, temp.path().to_owned()).unwrap();
        }
        let entries: Vec<_> = temp.path().read_dir().unwrap().collect();
        assert_eq!(entries.len(), 2);
        for item in entries {
            assert_eq!(
                ::image::open(item.unwrap().path())
                    .unwrap()
                    .to_rgba8()
                    .as_raw(),
                data.pixels()
            );
        }
    }
}

use crate::app::Message;
use iced::{
    widget::{button, column, container, image, pick_list, row, scrollable, text},
    Element, Length,
};
use lumen_media::document::{self, Block};
use lumen_platform::opencode::{self, Session};
use std::{
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};

#[derive(Clone)]
struct Raster {
    block: Block,
    handle: Option<image::Handle>,
    width: f32,
    height: f32,
    error: Option<String>,
}
struct Request {
    generation: u64,
    selected: Option<String>,
    font: Option<&'static str>,
    width: u32,
}
struct Reply {
    generation: u64,
    sessions: Vec<Session>,
    source: String,
    rasters: Vec<Raster>,
    error: Option<String>,
}
pub struct Preview {
    pub open: bool,
    pub selected: Option<Session>,
    pub source: String,
    choices: Vec<Session>,
    rasters: Vec<Raster>,
    pub error: Option<String>,
    sender: Option<mpsc::SyncSender<Request>>,
    receiver: Option<mpsc::Receiver<Reply>>,
    generation: u64,
    busy: bool,
    updated: Instant,
    width: u32,
    last_font: Option<&'static str>,
}
impl Default for Preview {
    fn default() -> Self {
        Self {
            open: false,
            selected: None,
            source: String::new(),
            choices: vec![],
            rasters: vec![],
            error: None,
            sender: None,
            receiver: None,
            generation: 0,
            busy: false,
            updated: Instant::now(),
            width: 440,
            last_font: None,
        }
    }
}
impl Preview {
    pub fn invalidate(&mut self) {
        self.generation += 1;
        self.updated = Instant::now() - Duration::from_secs(10);
    }
    #[cfg(windows)]
    pub fn ready(&self) -> bool {
        !self.rasters.is_empty()
            && self.rasters.iter().all(|r| r.handle.is_some())
            && self.error.is_none()
    }
    pub fn select(&mut self, session: Session) {
        self.selected = Some(session);
        self.source.clear();
        self.rasters.clear();
        self.error = None;
        self.invalidate();
    }
    pub fn width(&mut self, width: f32) {
        let width = (width.max(180.) as u32 / 32 * 32).clamp(180, 1000);
        if width != self.width {
            self.width = width;
            self.invalidate();
        }
    }
    pub fn toggle(&mut self) {
        self.open = !self.open;
        self.invalidate();
        if !self.open {
            self.sender = None;
            self.receiver = None;
            self.busy = false;
        }
    }
    pub fn tick(&mut self, cwd: &std::path::Path, font: Option<&'static str>) {
        if !self.open {
            return;
        }
        if self.last_font != font {
            self.last_font = font;
            self.invalidate();
        }
        if self.sender.is_none() {
            let (send, requests) = mpsc::sync_channel(1);
            let (replies, receive) = mpsc::sync_channel(1);
            let cwd = cwd.to_path_buf();
            std::thread::spawn(move || worker(cwd, requests, replies));
            self.sender = Some(send);
            self.receiver = Some(receive);
            self.updated = Instant::now() - Duration::from_secs(10);
        }
        if let Some(reply) = self.receiver.as_ref().and_then(|r| r.try_recv().ok()) {
            self.busy = false;
            if reply.generation == self.generation {
                self.error = reply.error;
                self.choices = reply.sessions;
                if let Some(s) = &self.selected {
                    if !self.choices.iter().any(|c| c.id == s.id) {
                        self.choices.push(s.clone());
                    }
                }
                if self.error.is_none() {
                    self.source = reply.source;
                    self.rasters = reply.rasters;
                }
            }
        }
        if !self.busy && self.updated.elapsed() > Duration::from_secs(1) {
            let request = Request {
                generation: self.generation,
                selected: self.selected.as_ref().map(|s| s.id.clone()),
                font,
                width: self.width,
            };
            if self.sender.as_ref().unwrap().try_send(request).is_ok() {
                self.busy = true;
                self.updated = Instant::now();
            }
        }
    }
    pub fn view(&self) -> Element<'_, Message> {
        let mut content = column![].spacing(12);
        if self.selected.is_none() {
            content = content.push(
                text("选择与 TUI 相同的会话，同步预览最新回复。输入、审批和工具操作仍在左侧进行。")
                    .size(14),
            );
        } else if self.source.is_empty() {
            content = content.push(text("等待助手回复…").size(14));
        }
        for raster in &self.rasters {
            if let Some(handle) = &raster.handle {
                content = content.push(
                    image(handle.clone())
                        .width(raster.width)
                        .height(raster.height),
                );
            } else {
                content = content.push(
                    text(format!(
                        "预览未渲染：{}",
                        raster.error.as_deref().unwrap_or("unknown")
                    ))
                    .size(12),
                );
                content = content.push(text(&raster.block.source).size(14));
            }
        }
        let mut body = column![
            row![
                text("OpenCode · 回复预览").size(15),
                button("复制原文").on_press(Message::CopyPreview),
                button("关闭").on_press(Message::TogglePreview)
            ]
            .spacing(8)
            .wrap(),
            pick_list(
                self.choices.as_slice(),
                self.selected.as_ref(),
                Message::PreviewSession
            )
            .placeholder("选择会话 · OpenCode v2")
            .width(Length::Fill),
            row![
                text("仅同步所选会话的最新助手回复").size(11),
                button("刷新").on_press(Message::RefreshPreview)
            ]
            .spacing(6)
            .wrap()
        ]
        .spacing(8);
        if let Some(error) = &self.error {
            body = body.push(
                text(error)
                    .size(12)
                    .color(iced::Color::from_rgb8(255, 177, 125)),
            );
        }
        body = body.push(
            scrollable(content.width(Length::Fill))
                .height(Length::Fill)
                .direction(scrollable::Direction::Both {
                    vertical: scrollable::Scrollbar::new(),
                    horizontal: scrollable::Scrollbar::new(),
                }),
        );
        container(body)
            .padding(12)
            .height(Length::Fill)
            .style(container::rounded_box)
            .into()
    }
    #[cfg(windows)]
    pub fn fixture(&mut self, source: &str, font: Option<&'static str>) {
        // Explicit native self-test only: exercises the same renderer without a model call.
        self.open = true;
        self.source = source.into();
        self.rasters = render(source, self.width, font, &[]);
        self.selected = Some(Session {
            id: "ses_fixture".into(),
            title: "验收示例".into(),
        });
        self.choices = vec![self.selected.clone().unwrap()];
        self.error = None;
    }
}
fn render(
    source: &str,
    width: u32,
    font: Option<&'static str>,
    previous: &[Raster],
) -> Vec<Raster> {
    let blocks = match document::parse(source) {
        Ok(blocks) => blocks,
        Err(e) => {
            return vec![Raster {
                block: Block {
                    kind: document::Kind::Paragraph,
                    source: source.into(),
                },
                handle: None,
                width: 0.,
                height: 0.,
                error: Some(e),
            }]
        }
    };
    let mut total = 0usize;
    blocks
        .into_iter()
        .map(|block| {
            if let Some(old) = previous.iter().find(|r| r.block == block) {
                total +=
                    (old.width * 1.5).round() as usize * (old.height * 1.5).round() as usize * 4;
                if total <= 32 * 1024 * 1024 {
                    return old.clone();
                }
                return Raster {
                    block,
                    handle: None,
                    width: 0.,
                    height: 0.,
                    error: Some("Preview raster memory limit".into()),
                };
            }
            let raster = document::render(&block, width, font).and_then(|rgba| {
                total += rgba.len();
                if total > 32 * 1024 * 1024 {
                    return Err("Preview raster memory limit".into());
                }
                Ok(rgba)
            });
            match raster {
                Ok(rgba) => Raster {
                    width: rgba.width() as f32 / 1.5,
                    height: rgba.height() as f32 / 1.5,
                    handle: Some(image::Handle::from_rgba(
                        rgba.width(),
                        rgba.height(),
                        rgba.into_raw(),
                    )),
                    block,
                    error: None,
                },
                Err(e) => Raster {
                    block,
                    handle: None,
                    width: 0.,
                    height: 0.,
                    error: Some(e),
                },
            }
        })
        .collect()
}
fn worker(cwd: PathBuf, requests: mpsc::Receiver<Request>, replies: mpsc::SyncSender<Reply>) {
    let mut cache = vec![];
    let mut last_source = String::new();
    let mut last_format = (0, None);
    while let Ok(request) = requests.recv() {
        let mut reply = Reply {
            generation: request.generation,
            sessions: vec![],
            source: String::new(),
            rasters: vec![],
            error: None,
        };
        let result = (|| -> Result<(), String> {
            reply.sessions = opencode::sessions(&opencode::read_api(
                "/api/session?limit=30&order=desc",
                &cwd,
            )?)?;
            if let Some(id) = request.selected {
                if !opencode::valid_id(&id) {
                    return Err("Invalid session ID".into());
                }
                reply.source = opencode::latest_reply(&opencode::read_api(
                    &format!("/api/session/{id}/message?limit=10&order=desc&type=assistant"),
                    &cwd,
                )?)?;
            }
            let format = (request.width, request.font);
            if reply.source != last_source || format != last_format {
                cache = render(
                    &reply.source,
                    request.width,
                    request.font,
                    if format == last_format { &cache } else { &[] },
                );
                last_source = reply.source.clone();
                last_format = format;
            }
            reply.rasters = cache.clone();
            Ok(())
        })();
        if let Err(e) = result {
            reply.error = Some(e)
        }
        if replies.send(reply).is_err() {
            break;
        }
    }
}

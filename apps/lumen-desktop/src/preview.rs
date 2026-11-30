//! Full-width native OpenCode client with a terminal-style composer.
use crate::app::Message;
use iced::{
    keyboard::{self, key::Named, Key},
    widget::{
        button, column, container, image, operation, pick_list, row, scrollable, text, text_editor,
        text_input,
    },
    Element, Length, Task,
};
use lumen_media::document::{self, Block};
use lumen_platform::opencode::{self, Action, Session};
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};

const INPUT: &str = "opencode-input";
const HISTORY: &str = "opencode-history";
const HELP:&str="Enter 发送 · Shift+Enter 换行 · Alt+↑/↓ 输入历史 · PgUp/PgDn 滚动\n/new [绝对项目路径] 新会话 · /sessions 会话列表 · /model 提供商/模型 · /agent 名称\n/stop 中断 · /allow 允许一次 · /deny 拒绝 · /copy 复制回复 · /terminal 终端 · /help 帮助";
#[derive(Clone, Debug)]
pub enum Event {
    Edit(text_editor::Action),
    Send,
    New,
    Stop,
    History(i32),
    Scroll(f32),
    Bottom,
    Scrolled(bool),
    Sessions,
    Select(Session),
    Command(String),
    Copy(String),
    Width(f32),
    Permission(String, bool),
    FormInput(String, String, String),
    FormReply(String),
}
fn msg(event: Event) -> Message {
    Message::Native(event)
}
#[derive(Clone)]
struct Raster {
    block: Block,
    handle: Option<image::Handle>,
    width: f32,
    height: f32,
    error: Option<String>,
}
#[derive(Clone)]
struct Card {
    message: opencode::ChatMessage,
    rasters: Vec<Raster>,
}
struct Poll {
    generation: u64,
    selected: Option<String>,
    font: Option<&'static str>,
    width: u32,
}
struct Reply {
    generation: u64,
    choices: Vec<Session>,
    cards: Vec<Card>,
    permissions: Vec<opencode::Permission>,
    forms: Vec<opencode::Form>,
    status: String,
    error: Option<String>,
}
struct Completed {
    action: Action,
    result: Result<serde_json::Value, String>,
}
pub struct Preview {
    pub open: bool,
    pub selected: Option<Session>,
    pub source: String,
    pub error: Option<String>,
    connection_error: Option<String>,
    pub composer: text_editor::Content,
    choices: Vec<Session>,
    cards: Vec<Card>,
    permissions: Vec<opencode::Permission>,
    forms: Vec<opencode::Form>,
    answers: BTreeMap<(String, String), String>,
    sender: Option<mpsc::SyncSender<Poll>>,
    receiver: Option<mpsc::Receiver<Reply>>,
    commands: Option<mpsc::SyncSender<Action>>,
    completed: Option<mpsc::Receiver<Completed>>,
    generation: u64,
    poll_busy: bool,
    action_busy: bool,
    updated: Instant,
    width: u32,
    last_font: Option<&'static str>,
    directory: PathBuf,
    status: String,
    show_sessions: bool,
    follow: bool,
    history: Vec<String>,
    history_index: usize,
    retry: Option<(String, String, String)>,
    help: bool,
}
impl Default for Preview {
    fn default() -> Self {
        Self {
            open: false,
            selected: None,
            source: String::new(),
            error: None,
            connection_error: None,
            composer: text_editor::Content::new(),
            choices: vec![],
            cards: vec![],
            permissions: vec![],
            forms: vec![],
            answers: BTreeMap::new(),
            sender: None,
            receiver: None,
            commands: None,
            completed: None,
            generation: 0,
            poll_busy: false,
            action_busy: false,
            updated: Instant::now(),
            width: 900,
            last_font: None,
            directory: PathBuf::new(),
            status: "输入 /new 开始，或 /sessions 打开已有会话".into(),
            show_sessions: false,
            follow: true,
            history: vec![],
            history_index: 0,
            retry: None,
            help: false,
        }
    }
}
impl Preview {
    pub fn invalidate(&mut self) {
        self.generation += 1;
        self.updated = Instant::now() - Duration::from_secs(10)
    }
    pub fn width(&mut self, width: f32) {
        let width = (width.max(240.) as u32 / 32 * 32).clamp(240, 1600);
        if width != self.width {
            self.width = width;
            self.invalidate()
        }
    }
    pub fn toggle(&mut self) {
        self.open = !self.open;
        self.invalidate()
    }
    pub fn select(&mut self, session: Session) {
        if self.action_busy {
            return;
        }
        self.selected = Some(session);
        self.cards.clear();
        self.source.clear();
        self.permissions.clear();
        self.forms.clear();
        self.answers.clear();
        self.error = None;
        self.show_sessions = false;
        self.retry = None;
        self.follow = true;
        self.invalidate()
    }
    #[cfg(any(windows, test))]
    pub fn ready(&self) -> bool {
        !self.cards.is_empty()
            && self
                .cards
                .iter()
                .flat_map(|c| &c.rasters)
                .all(|r| r.handle.is_some())
            && self.error.is_none()
            && self.connection_error.is_none()
    }
    fn start(&mut self, cwd: &std::path::Path) {
        if self.sender.is_some() {
            return;
        }
        self.directory = cwd.to_path_buf();
        let (send, requests) = mpsc::sync_channel(1);
        let (replies, receive) = mpsc::sync_channel(1);
        let directory = cwd.to_path_buf();
        std::thread::spawn(move || worker(directory, requests, replies));
        self.sender = Some(send);
        self.receiver = Some(receive);
        let (send, requests) = mpsc::sync_channel(1);
        let (replies, receive) = mpsc::sync_channel(1);
        let directory = cwd.to_path_buf();
        std::thread::spawn(move || {
            while let Ok(action) = requests.recv() {
                let result = opencode::act(&action, &directory);
                if replies.send(Completed { action, result }).is_err() {
                    break;
                }
            }
        });
        self.commands = Some(send);
        self.completed = Some(receive);
    }
    pub fn tick(&mut self, cwd: &std::path::Path, font: Option<&'static str>) -> Task<Message> {
        if self.open {
            self.start(cwd)
        }
        let mut scroll = false;
        if let Some(done) = self.completed.as_ref().and_then(|r| r.try_recv().ok()) {
            self.action_busy = false;
            match done.result {
                Err(e) => self.error = Some(e),
                Ok(v) => {
                    self.error = None;
                    match done.action {
                        Action::Create { id, .. } => self.select(Session {
                            id,
                            title: v["data"]["title"].as_str().unwrap_or("新会话").into(),
                        }),
                        Action::Prompt { session, text, .. } => {
                            if self.selected.as_ref().is_some_and(|s| s.id == session) {
                                if self.composer.text().trim_end_matches('\n') == text {
                                    self.composer = text_editor::Content::new()
                                }
                                self.history.push(text);
                                if self.history.len() > 100 {
                                    self.history.remove(0);
                                }
                                self.history_index = self.history.len();
                                self.retry = None;
                                self.follow = true;
                                self.status = "已发送，等待回复…".into();
                            }
                        }
                        _ => {}
                    }
                    self.invalidate();
                }
            }
        }
        if let Some(reply) = self.receiver.as_ref().and_then(|r| r.try_recv().ok()) {
            self.poll_busy = false;
            if reply.generation == self.generation {
                if let Some(e) = reply.error {
                    self.connection_error = Some(e)
                } else {
                    self.connection_error = None;
                    self.choices = reply.choices;
                    if let Some(s) = &self.selected {
                        if !self.choices.iter().any(|c| c.id == s.id) {
                            self.choices.push(s.clone())
                        }
                    }
                    scroll = self.follow
                        && self
                            .cards
                            .iter()
                            .map(|c| &c.message)
                            .ne(reply.cards.iter().map(|c| &c.message));
                    self.source = reply
                        .cards
                        .iter()
                        .rev()
                        .find(|c| c.message.role == "assistant")
                        .map(|c| c.message.text.clone())
                        .unwrap_or_default();
                    self.cards = reply.cards;
                    self.permissions = reply.permissions;
                    self.forms = reply.forms;
                    self.status = reply.status;
                    for f in &self.forms {
                        for field in &f.fields {
                            if let Some(k) = field["key"].as_str() {
                                self.answers
                                    .entry((f.id.clone(), k.into()))
                                    .or_insert_with(|| {
                                        field["default"]
                                            .as_str()
                                            .map(String::from)
                                            .unwrap_or_default()
                                    });
                            }
                        }
                    }
                }
            }
        }
        if !self.open {
            return Task::none();
        }
        if self.last_font != font {
            self.last_font = font;
            self.invalidate()
        }
        if !self.poll_busy && self.updated.elapsed() > Duration::from_millis(700) {
            let request = Poll {
                generation: self.generation,
                selected: self.selected.as_ref().map(|s| s.id.clone()),
                font,
                width: self.width,
            };
            if self.sender.as_ref().unwrap().try_send(request).is_ok() {
                self.poll_busy = true;
                self.updated = Instant::now()
            }
        }
        if scroll {
            operation::snap_to_end(HISTORY)
        } else {
            Task::none()
        }
    }
    fn submit(&mut self, action: Action) {
        if self.action_busy {
            return;
        }
        if self
            .commands
            .as_ref()
            .is_some_and(|s| s.try_send(action).is_ok())
        {
            self.action_busy = true;
            self.error = None
        } else {
            self.error = Some("服务正在连接，请稍后重试；输入已保留".into())
        }
    }
    fn session(&self) -> Option<String> {
        self.selected.as_ref().map(|s| s.id.clone())
    }
    pub fn update(&mut self, event: Event) -> Task<Message> {
        match event {
            Event::Edit(action) => {
                self.composer.perform(action);
                self.history_index = self.history.len()
            }
            Event::Width(w) => self.width(w),
            Event::Select(s) => {
                self.select(s);
                return operation::focus(INPUT);
            }
            Event::Sessions => self.show_sessions = !self.show_sessions,
            Event::New => self.command("/new"),
            Event::Stop => {
                if let Some(session) = self.session() {
                    self.submit(Action::Interrupt { session })
                }
            }
            Event::Command(c) => self.command(&c),
            Event::Send => {
                if self.action_busy {
                    return Task::none();
                }
                let input = self.composer.text().trim_end_matches('\n').to_string();
                if input.trim() == "/copy" {
                    self.composer = text_editor::Content::new();
                    return iced::clipboard::write(self.source.clone());
                }
                if input.trim().starts_with('/') {
                    self.command(input.trim());
                    if self.error.is_none() {
                        self.composer = text_editor::Content::new()
                    }
                } else if let Some(session) = self.session() {
                    if input.trim().is_empty() {
                        return Task::none();
                    }
                    let id = match &self.retry {
                        Some((s, t, id)) if *s == session && *t == input => id.clone(),
                        _ => opencode::fresh_id("msg"),
                    };
                    self.retry = Some((session.clone(), input.clone(), id.clone()));
                    self.submit(Action::Prompt {
                        session,
                        id,
                        text: input,
                    });
                } else {
                    self.error =
                        Some("请先用 /new 创建会话，或用 /sessions 选择会话。输入已保留".into())
                }
            }
            Event::History(step) => {
                self.history_index =
                    (self.history_index as i32 + step).clamp(0, self.history.len() as i32) as usize;
                self.composer = text_editor::Content::with_text(
                    self.history
                        .get(self.history_index)
                        .map(String::as_str)
                        .unwrap_or(""),
                );
            }
            Event::Scroll(y) => {
                self.follow = false;
                return operation::scroll_by(HISTORY, scrollable::AbsoluteOffset { x: 0., y });
            }
            Event::Bottom => {
                self.follow = true;
                return operation::snap_to_end(HISTORY);
            }
            Event::Scrolled(bottom) => self.follow = bottom,
            Event::Copy(s) => return iced::clipboard::write(s),
            Event::Permission(id, allow) => {
                if self.permissions.iter().any(|p| p.id == id) {
                    if let Some(session) = self.session() {
                        self.submit(Action::Permission { session, id, allow })
                    }
                }
            }
            Event::FormInput(id, key, value) => {
                self.answers.insert((id, key), value);
            }
            Event::FormReply(id) => {
                if let Some(f) = self.forms.iter().find(|f| f.id == id) {
                    match form_answer(f, &self.answers) {
                        Ok(answer) => {
                            if let Some(session) = self.session() {
                                self.submit(Action::Form {
                                    session,
                                    id,
                                    answer,
                                })
                            }
                        }
                        Err(e) => self.error = Some(e),
                    }
                }
            }
        }
        Task::none()
    }
    fn command(&mut self, input: &str) {
        self.error = None;
        let (cmd, arg) = input.split_once(' ').unwrap_or((input, ""));
        let arg = arg.trim();
        match cmd {
            "/new" => {
                let directory = if arg.is_empty() {
                    self.directory.clone()
                } else {
                    PathBuf::from(arg)
                };
                self.submit(Action::Create {
                    id: opencode::fresh_id("ses"),
                    directory,
                })
            }
            "/sessions" => self.show_sessions = true,
            "/help" => self.help = !self.help,
            "/terminal" => self.open = false,
            "/stop" => {
                if let Some(session) = self.session() {
                    self.submit(Action::Interrupt { session })
                }
            }
            "/allow" | "/deny" => {
                if let (Some(session), Some(p)) = (self.session(), self.permissions.first()) {
                    self.submit(Action::Permission {
                        session,
                        id: p.id.clone(),
                        allow: cmd == "/allow",
                    })
                } else {
                    self.error = Some("当前没有待确认的权限请求".into())
                }
            }
            "/model" => {
                if let (Some(session), Some((provider, model))) =
                    (self.session(), arg.split_once('/'))
                {
                    self.submit(Action::Model {
                        session,
                        provider: provider.into(),
                        model: model.into(),
                    })
                } else {
                    self.error = Some("用法：/model 提供商/模型；先选择一个会话".into())
                }
            }
            "/agent" if !arg.is_empty() => {
                if let Some(session) = self.session() {
                    self.submit(Action::Agent {
                        session,
                        agent: arg.into(),
                    })
                }
            }
            _ => self.error = Some("未知命令。输入 /help 查看可用命令".into()),
        }
    }
    pub fn key(&mut self, event: keyboard::Event) -> Task<Message> {
        if let keyboard::Event::KeyPressed { key, modifiers, .. } = event {
            match key.as_ref() {
                Key::Named(Named::PageUp) => return self.update(Event::Scroll(-500.)),
                Key::Named(Named::PageDown) => return self.update(Event::Scroll(500.)),
                Key::Named(Named::End) if modifiers.control() => return self.update(Event::Bottom),
                Key::Character("i") | Key::Named(Named::Enter) => return operation::focus(INPUT),
                Key::Character("/") => {
                    self.composer = text_editor::Content::with_text("/");
                    return operation::focus(INPUT);
                }
                _ => {}
            }
        }
        Task::none()
    }
    pub fn view(&self) -> Element<'_, Message> {
        let mut transcript = column![].spacing(24);
        if self.cards.is_empty() {
            transcript = transcript
                .push(text("Lumen / OpenCode").size(30))
                .push(text("键盘操作，原生排版").size(18))
                .push(
                    text("在这里输入、阅读和操作会话。公式、表格和代码直接显示在回复里。").size(15),
                )
                .push(text(HELP).size(14));
        }
        for card in &self.cards {
            let mut content = column![row![
                text(if card.message.role == "user" {
                    "› 你"
                } else {
                    "◆ OpenCode"
                })
                .size(14),
                button("复制")
                    .style(button::text)
                    .on_press(msg(Event::Copy(card.message.text.clone())))
            ]]
            .spacing(10);
            for r in &card.rasters {
                content = if let Some(handle) = &r.handle {
                    content.push(image(handle.clone()).width(r.width).height(r.height))
                } else {
                    content.push(
                        text(format!(
                            "{}\n{}",
                            r.error.as_deref().unwrap_or(""),
                            r.block.source
                        ))
                        .size(15),
                    )
                };
            }
            for tool in &card.message.tools {
                content = content.push(text(tool).size(13));
            }
            transcript = transcript.push(content);
        }
        let mut body = column![row![
            text(
                self.selected
                    .as_ref()
                    .map(|s| s.title.as_str())
                    .unwrap_or("OpenCode")
            )
            .size(15),
            button("会话 /sessions").on_press(msg(Event::Sessions)),
            button("新建 /new").on_press_maybe((!self.action_busy).then_some(msg(Event::New))),
            button("终端").on_press(Message::TogglePreview)
        ]
        .spacing(10)
        .wrap()]
        .spacing(8);
        if self.show_sessions {
            body = body.push(
                pick_list(self.choices.as_slice(), self.selected.as_ref(), |s| {
                    msg(Event::Select(s))
                })
                .placeholder("选择会话")
                .width(Length::Fill),
            );
        }
        if self.help {
            body = body.push(text(HELP).size(13));
        }
        body = body.push(
            scrollable(container(transcript).padding([18, 12]).width(Length::Fill))
                .id(HISTORY)
                .on_scroll(|v| msg(Event::Scrolled(v.relative_offset().y >= 0.98)))
                .height(Length::Fill)
                .direction(scrollable::Direction::Both {
                    vertical: scrollable::Scrollbar::new(),
                    horizontal: scrollable::Scrollbar::new(),
                }),
        );
        if !self.permissions.is_empty() || !self.forms.is_empty() {
            let mut prompts = column![].spacing(8);
            for p in &self.permissions {
                prompts = prompts.push(
                    container(column![
                        text(format!("需要你的确认 · {}", p.action)).size(16),
                        text(p.resources.join("\n")).size(13),
                        row![
                            button("允许一次 /allow").on_press_maybe(
                                (!self.action_busy)
                                    .then(|| msg(Event::Permission(p.id.clone(), true)))
                            ),
                            button("拒绝 /deny").on_press_maybe(
                                (!self.action_busy)
                                    .then(|| msg(Event::Permission(p.id.clone(), false)))
                            )
                        ]
                        .spacing(8)
                    ])
                    .padding(10)
                    .style(container::bordered_box),
                );
            }
            for f in &self.forms {
                let mut fields = column![text(&f.title).size(16)].spacing(6);
                for field in &f.fields {
                    let Some(key) = field["key"].as_str() else {
                        continue;
                    };
                    let form = f.id.clone();
                    let key_string = key.to_string();
                    let value = self
                        .answers
                        .get(&(f.id.clone(), key.into()))
                        .map(String::as_str)
                        .unwrap_or("");
                    fields = fields.push(text(field["title"].as_str().unwrap_or(key)).size(14));
                    if let Some(description) = field["description"].as_str() {
                        fields = fields.push(text(description).size(12));
                    }
                    if let Some(options) = field["options"].as_array() {
                        let mut choices = row![].spacing(6);
                        for o in options {
                            if let (Some(label), Some(value)) =
                                (o["label"].as_str(), o["value"].as_str())
                            {
                                choices = choices.push(button(text(label).size(13)).on_press(msg(
                                    Event::FormInput(f.id.clone(), key.into(), value.into()),
                                )));
                            }
                        }
                        fields = fields.push(choices.wrap());
                    }
                    let hint = match field["type"].as_str() {
                        Some("boolean") => "true / false",
                        Some("multiselect") => "多个值用逗号分隔",
                        Some("integer" | "number") => "输入数字",
                        _ => "输入回答",
                    };
                    fields = fields.push(text_input(hint, value).on_input(move |s| {
                        msg(Event::FormInput(form.clone(), key_string.clone(), s))
                    }));
                }
                fields = fields.push(button("提交回答").on_press_maybe(
                    (!self.action_busy).then(|| msg(Event::FormReply(f.id.clone()))),
                ));
                prompts =
                    prompts.push(container(fields).padding(10).style(container::bordered_box));
            }
            body = body.push(scrollable(prompts).height(Length::Fixed(220.)));
        }
        if let Some(e) = &self.error {
            body = body.push(
                text(e)
                    .size(13)
                    .color(iced::Color::from_rgb8(255, 180, 125)),
            );
        }
        if let Some(e) = &self.connection_error {
            body = body.push(
                text(e)
                    .size(13)
                    .color(iced::Color::from_rgb8(255, 180, 125)),
            );
        }
        body = body.push(
            row![
                text(if self.action_busy {
                    "正在提交…"
                } else {
                    &self.status
                })
                .size(12),
                button("↓ 最新")
                    .style(button::text)
                    .on_press(msg(Event::Bottom)),
                button("中断 /stop").style(button::text).on_press_maybe(
                    (!self.action_busy && self.selected.is_some()).then_some(msg(Event::Stop))
                )
            ]
            .spacing(8)
            .wrap(),
        );
        let input = text_editor(&self.composer)
            .id(INPUT)
            .placeholder("› 输入消息或 /help")
            .height(Length::Fixed(88.))
            .on_action(|a| msg(Event::Edit(a)))
            .key_binding(binding);
        body = body.push(input).push(
            row![
                text("Enter 发送 · Shift+Enter 换行 · Alt+↑/↓ 历史 · Esc 阅读 · i 输入").size(12),
                button("发送 ↵").on_press_maybe((!self.action_busy).then_some(msg(Event::Send)))
            ]
            .spacing(12),
        );
        container(body)
            .padding([10, 18])
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
    #[cfg(windows)]
    pub fn fixture(&mut self, source: &str, font: Option<&'static str>) {
        self.open = true;
        self.source = source.into();
        self.cards = vec![Card {
            message: opencode::ChatMessage {
                id: "msg_fixture".into(),
                role: "assistant".into(),
                text: source.into(),
                tools: vec![],
            },
            rasters: render(source, self.width, font, &[], &mut 0),
        }];
        self.error = None;
    }
}
pub fn binding(key: text_editor::KeyPress) -> Option<text_editor::Binding<Message>> {
    use text_editor::Binding as B;
    if !matches!(key.status, text_editor::Status::Focused { .. }) {
        return None;
    }
    let c = match key.key.as_ref() {
        Key::Character(s) => s.to_ascii_lowercase(),
        _ => String::new(),
    };
    let event = match key.key.as_ref() {
        Key::Named(Named::Enter) if !key.modifiers.shift() => Some(Event::Send),
        Key::Named(Named::ArrowUp) if key.modifiers.alt() => Some(Event::History(-1)),
        Key::Named(Named::ArrowDown) if key.modifiers.alt() => Some(Event::History(1)),
        Key::Named(Named::PageUp) => Some(Event::Scroll(-500.)),
        Key::Named(Named::PageDown) => Some(Event::Scroll(500.)),
        _ => None,
    };
    if let Some(e) = event {
        return Some(B::Custom(msg(e)));
    }
    if key.modifiers.control() {
        match c.as_str() {
            "r" if key.modifiers.shift() => return Some(B::Custom(Message::TogglePreview)),
            "," => return Some(B::Custom(Message::Settings)),
            "+" | "=" => return Some(B::Custom(Message::DisplayZoom(1))),
            "-" => return Some(B::Custom(Message::DisplayZoom(-1))),
            "0" => return Some(B::Custom(Message::DisplayZoom(0))),
            _ => {}
        }
    }
    B::from_key_press(key)
}
fn form_answer(
    f: &opencode::Form,
    answers: &BTreeMap<(String, String), String>,
) -> Result<serde_json::Value, String> {
    let mut result = serde_json::Map::new();
    for field in &f.fields {
        let key = field["key"].as_str().ok_or("问题缺少字段名称")?;
        let value = answers
            .get(&(f.id.clone(), key.into()))
            .map(|s| s.trim())
            .unwrap_or("");
        if value.is_empty() {
            if field["required"].as_bool() == Some(true) {
                return Err(format!(
                    "请填写：{}",
                    field["title"].as_str().unwrap_or(key)
                ));
            }
            continue;
        }
        let value = match field["type"].as_str() {
            Some("string") => serde_json::json!(value),
            Some("boolean") => {
                serde_json::json!(value.parse::<bool>().map_err(|_| "请填写 true 或 false")?)
            }
            Some("integer") => serde_json::json!(value.parse::<i64>().map_err(|_| "请填写整数")?),
            Some("number") => {
                let n = value.parse::<f64>().map_err(|_| "请填写数字")?;
                if !n.is_finite() {
                    return Err("数字必须有限".into());
                }
                serde_json::json!(n)
            }
            Some("multiselect") => serde_json::json!(value
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()),
            _ => return Err("当前问题类型尚不支持，请在 OpenCode 原客户端处理此问题".into()),
        };
        result.insert(key.into(), value);
    }
    Ok(serde_json::Value::Object(result))
}
fn render(
    source: &str,
    width: u32,
    font: Option<&'static str>,
    previous: &[Raster],
    total: &mut usize,
) -> Vec<Raster> {
    let blocks = document::parse(source).unwrap_or_else(|_| {
        vec![Block {
            kind: document::Kind::Paragraph,
            source: source.into(),
        }]
    });
    blocks
        .into_iter()
        .map(|block| {
            if let Some(old) = previous.iter().find(|r| r.block == block) {
                *total +=
                    (old.width * 1.5).round() as usize * (old.height * 1.5).round() as usize * 4;
                if *total <= 96 * 1024 * 1024 {
                    return old.clone();
                }
            }
            let raster = if *total >= 96 * 1024 * 1024 {
                Err("内容较长：显示原文".into())
            } else {
                document::render(&block, width, font).and_then(|rgba| {
                    *total += rgba.len();
                    if *total > 96 * 1024 * 1024 {
                        Err("内容较长：显示原文".into())
                    } else {
                        Ok(rgba)
                    }
                })
            };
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
fn worker(cwd: PathBuf, requests: mpsc::Receiver<Poll>, replies: mpsc::SyncSender<Reply>) {
    let mut cache: Vec<Card> = vec![];
    let mut format = (0, None);
    while let Ok(request) = requests.recv() {
        let mut reply = Reply {
            generation: request.generation,
            choices: vec![],
            cards: vec![],
            permissions: vec![],
            forms: vec![],
            status: "输入 /new 开始，或选择已有会话".into(),
            error: None,
        };
        let result = (|| -> Result<(), String> {
            reply.choices = opencode::sessions(&opencode::read_api(
                "/api/session?limit=30&order=desc",
                &cwd,
            )?)?;
            if let Some(id) = request.selected {
                let snapshot = opencode::snapshot(&id, &cwd)?;
                reply.permissions = snapshot.permissions;
                reply.forms = snapshot.forms;
                reply.status = snapshot.status;
                let next_format = (request.width, request.font);
                let mut total = 0;
                for message in snapshot.messages {
                    let previous = if format == next_format {
                        cache
                            .iter()
                            .find(|c| c.message.id == message.id)
                            .map(|c| c.rasters.as_slice())
                            .unwrap_or(&[])
                    } else {
                        &[]
                    };
                    let rasters = render(
                        &message.text,
                        request.width,
                        request.font,
                        previous,
                        &mut total,
                    );
                    reply.cards.push(Card { message, rasters });
                }
                format = next_format;
                cache = reply.cards.clone();
            }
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

#[cfg(test)]
mod tests {
    use super::*;
    fn press(key: Key, modifiers: keyboard::Modifiers) -> text_editor::KeyPress {
        text_editor::KeyPress {
            modified_key: key.clone(),
            key,
            modifiers,
            text: None,
            physical_key: keyboard::key::Physical::Unidentified(
                keyboard::key::NativeCode::Unidentified,
            ),
            status: text_editor::Status::Focused { is_hovered: false },
        }
    }
    #[test]
    fn native_composer_keeps_newline_history_and_reading_distinct() {
        use text_editor::Binding as B;
        assert!(matches!(
            binding(press(
                Key::Named(Named::Enter),
                keyboard::Modifiers::empty()
            )),
            Some(B::Custom(Message::Native(Event::Send)))
        ));
        assert!(matches!(
            binding(press(Key::Named(Named::Enter), keyboard::Modifiers::SHIFT)),
            Some(B::Enter)
        ));
        assert!(matches!(
            binding(press(
                Key::Named(Named::Escape),
                keyboard::Modifiers::empty()
            )),
            Some(B::Unfocus)
        ));
        assert!(matches!(
            binding(press(Key::Named(Named::ArrowUp), keyboard::Modifiers::ALT)),
            Some(B::Custom(Message::Native(Event::History(-1))))
        ));
        assert!(matches!(
            binding(press(
                Key::Named(Named::PageUp),
                keyboard::Modifiers::empty()
            )),
            Some(B::Custom(Message::Native(Event::Scroll(_))))
        ));
    }
    #[test]
    fn failed_send_retains_input_and_retry_id_without_auto_resubmitting() {
        let mut p = Preview::default();
        p.select(Session {
            id: "ses_test".into(),
            title: "test".into(),
        });
        p.composer = text_editor::Content::with_text("hello\nworld");
        let _ = p.update(Event::Send);
        let id = p.retry.clone().unwrap();
        assert!(p.error.is_some());
        assert_eq!(p.composer.text(), "hello\nworld");
        let _ = p.update(Event::Send);
        assert_eq!(p.retry, Some(id));
    }
    #[test]
    fn stale_poll_cannot_replace_selected_session() {
        let mut p = Preview::default();
        let (tx, rx) = mpsc::sync_channel(1);
        p.receiver = Some(rx);
        p.select(Session {
            id: "ses_new".into(),
            title: "new".into(),
        });
        tx.send(Reply {
            generation: p.generation - 1,
            choices: vec![],
            cards: vec![],
            permissions: vec![],
            forms: vec![],
            status: "wrong".into(),
            error: Some("stale".into()),
        })
        .unwrap();
        let _ = p.tick(std::path::Path::new("."), None);
        assert!(p.connection_error.is_none());
        assert_ne!(p.status, "wrong");
    }
    #[test]
    fn approval_requires_visible_request_and_explicit_action() {
        let mut p = Preview::default();
        p.select(Session {
            id: "ses_test".into(),
            title: "test".into(),
        });
        let (tx, rx) = mpsc::sync_channel(1);
        p.commands = Some(tx);
        let _ = p.update(Event::Permission("per_unknown".into(), true));
        assert!(rx.try_recv().is_err());
        p.permissions.push(opencode::Permission {
            id: "per_test".into(),
            action: "write".into(),
            resources: vec!["fixture".into()],
        });
        assert!(rx.try_recv().is_err());
        let _ = p.update(Event::Permission("per_test".into(), false));
        assert!(matches!(
            rx.try_recv(),
            Ok(Action::Permission { allow: false, .. })
        ));
    }
    #[test]
    fn form_validation_preserves_types_and_requires_answers() {
        let f = opencode::Form {
            id: "form_test".into(),
            title: "Question".into(),
            fields: vec![serde_json::json!({"key":"n","type":"integer","required":true})],
        };
        let mut answers = BTreeMap::new();
        assert!(form_answer(&f, &answers).is_err());
        answers.insert((f.id.clone(), "n".into()), "three".into());
        assert!(form_answer(&f, &answers).is_err());
        answers.insert((f.id.clone(), "n".into()), "3".into());
        assert_eq!(form_answer(&f, &answers).unwrap()["n"], 3);
    }
    #[test]
    #[ignore = "requires isolated local fixture provider"]
    fn live_native_composer_to_reply() {
        let cwd = PathBuf::from(std::env::var_os("LUMEN_NATIVE_TEST_DIR").unwrap());
        assert!(cwd.ends_with("native-opencode-test/project"));
        assert_eq!(
            std::env::var("LUMEN_OPENCODE_SERVER").unwrap(),
            "http://127.0.0.1:41966"
        );
        let id = std::fs::read_to_string(cwd.join("acceptance-session.txt")).unwrap();
        let info = opencode::read_api(&format!("/api/session/{id}"), &cwd).unwrap();
        assert_eq!(info["data"]["model"]["providerID"], "lumen-fixture");
        let mut p = Preview {
            open: true,
            ..Preview::default()
        };
        p.start(&cwd);
        p.select(Session {
            id,
            title: "GUI acceptance".into(),
        });
        p.composer = text_editor::Content::with_text("Native composer\nsecond line");
        let _ = p.update(Event::Send);
        let deadline = Instant::now() + Duration::from_secs(45);
        loop {
            let _ = p.tick(&cwd, None);
            assert!(p.error.is_none(), "{:?}", p.error);
            if p.history.len() == 1
                && p.ready()
                && p.cards.last().is_some_and(|c| {
                    c.message.role == "assistant"
                        && c.message.text.trim()
                            == include_str!("../../../examples/opencode-preview.md").trim()
                })
            {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "GUI reply timeout: {:?}",
                p.connection_error
            );
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(p.composer.text(), "");
        let _ = p.update(Event::History(-1));
        assert_eq!(p.composer.text(), "Native composer\nsecond line");
        assert!(p
            .cards
            .iter()
            .any(|c| c.message.role == "user" && c.message.text == "Native composer\nsecond line"));
        assert!(p.cards.last().unwrap().rasters.len() >= 4);
        println!("PASS: native composer dispatch, multiline prompt, retained history, API timeline and rendered rich reply");
    }
}

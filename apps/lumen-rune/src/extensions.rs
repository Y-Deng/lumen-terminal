//! Settings and activation never put a registry call on the input/render path.
//! One bounded request per window; no polling timer or persistent plugin daemon.
use super::{Axis, MAX_PANES, Mode, Panel, State, terminal::PluginLaunch};
use lumen_plugin_host::{
    activation,
    plugins::{self, Plugin},
};
use lumen_tools::POLICY;
use std::{
    collections::BTreeMap,
    path::Path,
    sync::{Arc, Mutex, mpsc},
};

type Bindings = BTreeMap<char, Plugin>;
fn bindings<'a>(items: impl Iterator<Item = &'a Plugin>) -> Bindings {
    items
        .filter(|p| p.enabled && p.error.is_none())
        .filter_map(|p| Some((p.keybinding.as_ref()?.chars().last()?, p.clone())))
        .collect()
}

#[derive(Default)]
pub(super) struct Manager {
    pub rows: Vec<(Plugin, Option<i32>)>,
    pub available: Vec<Plugin>,
    pub message: String,
    pub confirm: Option<Vec<String>>,
    pending: Option<mpsc::Receiver<Answer>>,
    shortcuts: Arc<Mutex<Bindings>>,
}
impl Manager {
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }
}

enum Answer {
    Catalog {
        rows: Vec<(Plugin, Option<i32>)>,
        available: Vec<Plugin>,
        message: String,
        confirm: Option<Vec<String>>,
    },
    Error(String),
}

fn catalog(root: &Path, mut args: Vec<String>, preview: bool) -> Answer {
    let mut confirm = None;
    let message = if preview {
        let check = if matches!(args[0].as_str(), "install" | "update")
            && Path::new(&args[1]).is_absolute()
        {
            plugins::prepare_install(POLICY, &mut args)
        } else {
            Ok(match args[0].as_str() {
                "config" => format!("更改 {} 的 {} 设置？", args[1], args[2]),
                "remove" => format!(
                    "卸载 {}？保留插件个人数据。安装程序提供的文件可通过安装程序移除。",
                    args[1]
                ),
                _ => format!("确认执行 {}？", args.join(" ")),
            })
        };
        match check {
            Ok(note) => {
                confirm = Some(args);
                note
            }
            Err(e) => e,
        }
    } else if args.is_empty() {
        String::new()
    } else {
        plugins::manage(POLICY, root, &args).unwrap_or_else(|e| e)
    };
    match plugins::list(POLICY, root) {
        Ok(entries) => Answer::Catalog {
            available: plugins::restorable(POLICY, root).unwrap_or_default(),
            rows: entries
                .into_iter()
                .map(|p| {
                    let code = activation::last_exit(&p.id);
                    (p, code)
                })
                .collect(),
            message,
            confirm,
        },
        Err(e) => Answer::Error(e),
    }
}

impl State {
    fn plugin_task(&mut self, job: impl FnOnce(&Path) -> Answer + Send + 'static) {
        if self.plugins.busy() {
            return;
        }
        let Some(wake) = self.wake.clone() else {
            return;
        };
        let root = self.conf.root.clone();
        let (tx, rx) = mpsc::sync_channel(1);
        self.plugins.pending = Some(rx);
        self.plugins.confirm = None;
        std::thread::spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job(&root)))
                .unwrap_or_else(|_| Answer::Error("插件请求失败".into()));
            if tx.send(result).is_ok() {
                wake()
            }
        });
    }
    pub(super) fn plugin_manage(&mut self, args: Vec<String>, preview: bool) {
        if self.panel != Panel::Plugins {
            return;
        }
        self.plugin_task(move |root| catalog(root, args, preview))
    }
    pub(super) fn plugin_paste(&mut self, action: &'static str, id: &str, value: &str) {
        if self.panel != Panel::Plugins || self.plugins.busy() {
            return;
        }
        let val = value.trim().trim_matches('"');
        if val.len() > 4096 || val.contains(char::is_control) {
            self.plugins.message = "剪贴板内容过长或包含控制符".into();
            return;
        }
        let args = if action == "config" {
            let Some((key, value)) = val.split_once('=') else {
                self.plugins.message = "请先复制 键=值".into();
                return;
            };
            vec![
                action.to_string(),
                id.into(),
                key.trim().into(),
                value.into(),
            ]
        } else {
            if !Path::new(val).is_absolute() {
                self.plugins.message = "请先复制包含 plugin.json 的插件目录绝对路径".into();
                return;
            }
            vec![action.to_string(), val.into()]
        };
        self.plugin_manage(args, true)
    }
    // Unbound chords must reach the PTY in order. Build the immutable
    // shortcut snapshot off-thread and replace it with a single swap.
    pub(super) fn watch_shortcuts(&self) {
        if self.conf.testing && std::env::var_os("LUMEN_PLUGIN_STATE").is_none() {
            return;
        }
        let root = self.conf.root.clone();
        let weak = Arc::downgrade(&self.plugins.shortcuts);
        std::thread::spawn(move || {
            let refresh = || {
                let Some(index) = weak.upgrade() else {
                    return false;
                };
                let rows = plugins::list(POLICY, &root).unwrap_or_default();
                let next = bindings(rows.iter());
                if let Ok(mut guard) = index.lock() {
                    *guard = next;
                }
                true
            };
            #[cfg(windows)]
            lumen_plugin_host::watch_registry(refresh, || weak.strong_count() > 0);
            #[cfg(not(windows))]
            refresh();
        });
    }
    pub(super) fn plugin_shortcut(&mut self, key: &rune::KeyEvent, ch: char) -> bool {
        if !key.mods.shift
            || !ch.is_ascii_lowercase()
            || "nfdzhjkl".contains(ch)
            || self.reading
            || self.mode != Mode::Normal
        {
            return false;
        }
        let Some(p) = self
            .plugins
            .shortcuts
            .try_lock()
            .ok()
            .and_then(|rows| rows.get(&ch).cloned())
        else {
            return false;
        };
        self.launch_plugin(p);
        true
    }
    pub(super) fn poll_plugins(&mut self) -> bool {
        let Some(rx) = self.plugins.pending.as_ref() else {
            return false;
        };
        let answer = match rx.try_recv() {
            Ok(a) => a,
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(_) => Answer::Error("插件管理进程已停止".into()),
        };
        self.plugins.pending = None;
        match answer {
            Answer::Catalog {
                rows,
                available,
                message,
                confirm,
            } => {
                self.plugins.available = available;
                let next = bindings(rows.iter().map(|(p, _)| p));
                if let Ok(mut guard) = self.plugins.shortcuts.lock() {
                    *guard = next
                }
                self.plugins.rows = rows;
                self.plugins.message = message;
                if self.panel == Panel::Plugins {
                    self.plugins.confirm = confirm;
                }
            }
            Answer::Error(e) => {
                self.plugins.available.clear();
                self.plugins.rows.clear();
                if let Ok(mut guard) = self.plugins.shortcuts.lock() {
                    guard.clear()
                }
                self.plugins.message = e;
            }
        }
        true
    }
    pub(super) fn launch_plugin(&mut self, p: Plugin) {
        if !p.enabled || p.error.is_some() || self.tabs.is_empty() {
            return;
        }
        if self.panes.get_mut().len() >= MAX_PANES {
            self.note = Some("已达到 32 个会话上限".into());
            return;
        }
        let origin = self
            .active()
            .filter(|p| p.alt_screen() && !p.core.presentation.capture_keys)
            .and_then(|p| p.media_dir().map(Path::to_path_buf));
        let id = self.launch_session(Some(PluginLaunch {
            id: p.id,
            command: p.command,
            origin,
        }));
        let tab = &mut self.tabs[self.current];
        tab.zoom = false;
        match p.pane.as_str() {
            "float" => tab.ws.add_float(id),
            "right" | "down" => {
                tab.focus(tab.tile);
                tab.ws.insert(
                    id,
                    if p.pane == "right" {
                        Axis::Vertical
                    } else {
                        Axis::Horizontal
                    },
                );
            }
            // Never type into a running application. A menu launch of a
            // current-pane command gets a fresh, user-requested terminal tab.
            _ => {
                self.current = self.tabs.len();
                self.tabs
                    .push(super::Tab::from(super::Workspace::new(p.name, id)));
            }
        }
        self.tabs[self.current].focus(id);
        self.select(self.current);
    }
}

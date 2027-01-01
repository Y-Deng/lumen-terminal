//! Declarative GUI v1. The host interprets a closed vocabulary, never plugin
//! code. Data is local to a pane; no path, URL, process or editor operation
//! can be expressed by an action.
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
};

pub const LIMIT: usize = 1024 * 1024;
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct View {
    pub v: u8,
    pub title: String,
    pub pages: Vec<Page>,
}
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Page {
    pub name: String,
    pub body: Vec<Widget>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Widget {
    Text {
        value: String,
    },
    Math {
        tex: String,
    },
    Image {
        png: String,
    },
    Table {
        columns: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    Input {
        placeholder: String,
    },
    Button {
        label: String,
        action: Action,
    },
    List {
        items: Vec<String>,
    },
}
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Next,
    Previous,
    Reset,
    Close,
}

fn valid(v: &str, max: usize) -> bool {
    v.len() <= max && !v.chars().any(char::is_control)
}
fn caption(v: &str, max: usize) -> bool {
    !v.trim().is_empty() && valid(v, max)
}
pub fn parse(bytes: &[u8]) -> Result<View, String> {
    if bytes.len() > LIMIT {
        return Err("GUI 超过 1 MiB".into());
    }
    let view: View = serde_json::from_slice(bytes)
        .map_err(|e| format!("GUI JSON: {e}").replace(char::is_control, " "))?;
    if view.v != 1 || !caption(&view.title, 120) || !(1..=8).contains(&view.pages.len()) {
        return Err("GUI 需要 v=1、标题和 1–8 个页面".into());
    }
    let mut images = 0;
    let mut formulas = 0;
    for page in &view.pages {
        if !caption(&page.name, 48) || !(1..=32).contains(&page.body.len()) {
            return Err("GUI 页面名称或控件数量无效".into());
        }
        let mut inputs = 0;
        let mut rows_count = 0;
        for item in &page.body {
            let ok = match item {
                Widget::Text { value } => valid(value, 2048),
                Widget::Math { tex } => {
                    formulas += 1;
                    formulas <= 32 && caption(tex, 2048) && !tex.contains('$')
                }
                Widget::Image { png } => {
                    images += 1;
                    images <= 4
                        && png.starts_with("iVBORw0KGgo")
                        && png.len() <= 524288
                        && png
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b))
                }
                Widget::Input { placeholder } => {
                    inputs += 1;
                    inputs == 1 && caption(placeholder, 120)
                }
                Widget::Button { label, .. } => caption(label, 80),
                Widget::List { items } => {
                    rows_count += items.len();
                    !items.is_empty() && items.iter().all(|v| caption(v, 256))
                }
                Widget::Table { columns, rows } => {
                    rows_count += rows.len();
                    (1..=8).contains(&columns.len())
                        && columns.iter().all(|s| caption(s, 80))
                        && rows.iter().all(|row| {
                            row.len() == columns.len() && row.iter().all(|v| valid(v, 256))
                        })
                }
            };
            if !ok || rows_count > 200 {
                return Err(format!("GUI 页面 {} 控件或容量无效", page.name));
            }
        }
    }
    Ok(view)
}
pub fn load(path: &Path) -> Result<View, String> {
    let meta = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.len() > LIMIT as u64 {
        return Err("GUI 文件无效或过大".into());
    }
    let mut b = Vec::new();
    fs::File::open(path)
        .and_then(|f| f.take((LIMIT + 1) as u64).read_to_end(&mut b))
        .map_err(|e| e.to_string())?;
    parse(&b)
}

// Only the small, pane-authenticated ID crosses ConPTY. Keep the package
// lease until the view closes. No keystroke is ever injected into a shell.
pub fn present(doc: &View) -> Result<i32, String> {
    use std::time::{Duration, Instant};
    let dir = std::env::var_os("LUMEN_MEDIA_DIR")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or("需要在 Lumen 窗格内运行")?;
    let token = fs::read_to_string(dir.join(".navigation")).map_err(|e| e.to_string())?;
    let id = lumen_platform::nonce()?;
    let name = dir.join(format!("gui-{id}.json"));
    let mut file = tempfile::NamedTempFile::new_in(&dir).map_err(|e| e.to_string())?;
    serde_json::to_writer(&mut file, doc).map_err(|e| e.to_string())?;
    file.into_temp_path()
        .persist_noclobber(&name)
        .map_err(|e| e.to_string())?;
    let done = name.with_extension("done");
    let ack = name.with_extension("ack");
    let packet = serde_json::json!({"control":"gui-view","navToken":token,"session":id});
    let result = (|| {
        print!("\x1b[?1049h\x1b]777;lumen;{packet}\x07");
        std::io::stdout().flush().map_err(|e| e.to_string())?;
        let start = Instant::now();
        while !done.is_file() {
            if !name.exists() || (start.elapsed() > Duration::from_secs(10) && !ack.is_file()) {
                return Err("GUI 窗格没有响应".into());
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        Ok(0)
    })();
    print!("\x1b[?1049l");
    for p in [name, done, ack] {
        let _ = fs::remove_file(p);
    }
    result
}

/// Per-instance grant verification also applies to non-Python callers.
pub(crate) fn from_stdin() -> Result<i32, String> {
    let denied = "GUI 需要当前窗格的 display 授权";
    let env = |key| std::env::var(key).map_err(|_| denied);
    let session = env("LUMEN_PLUGIN_SESSION")?;
    let dir = std::path::PathBuf::from(env("LUMEN_MEDIA_DIR")?);
    if !dir.is_absolute() || session.len() != 32 || !session.bytes().all(|v| v.is_ascii_hexdigit())
    {
        return Err(denied.into());
    }
    let grant: serde_json::Value = serde_json::from_reader(
        fs::File::open(dir.join(format!("plugin-{session}.json")))
            .map_err(|_| denied)?
            .take(65536),
    )
    .map_err(|_| denied)?;
    if grant["v"] != 1
        || grant["id"] != env("LUMEN_PLUGIN_ID")?
        || grant["scope"] != env("LUMEN_EDITOR_SCOPE")?
        || !grant["permissions"]
            .as_array()
            .is_some_and(|caps| caps.iter().any(|c| c == "display"))
    {
        return Err(denied.into());
    }
    let mut bytes = Vec::new();
    std::io::stdin()
        .take((LIMIT + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    present(&parse(&bytes)?)
}

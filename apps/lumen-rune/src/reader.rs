//! A snapshot belongs to one pane and one request. Never infer a file name
//! from terminal text or reopen an editor path (it may have unsaved changes).
use crate::terminal::Terminal;
use rune::{Image, ImageCache, Waker};
use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    path::Path,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

const LIMIT: usize = 1024 * 1024;
const PAGE: usize = 160;
type Picture = (String, u32, u32, Vec<u8>);
#[derive(Default)]
struct Reply {
    title: String,
    source: String,
    line: usize,
    literal: bool,
    pictures: Vec<Picture>,
}
#[derive(Default)]
pub struct Reader {
    pub title: String,
    pub page: usize,
    pub pages: Vec<String>,
    pub pictures: BTreeMap<String, Image>,
    pub version: u64,
    pub pending: bool,
    rx: Option<mpsc::Receiver<Option<Reply>>>,
}
fn code(text: &str) -> String {
    let n = text
        .split(|ch| ch != '~')
        .map(str::len)
        .max()
        .unwrap_or_default();
    let fence = "~".repeat(3.max(n + 1));
    format!("{fence}\n{text}\n{fence}")
}
fn typeset(format: &str, body: &str) -> String {
    match format {
        "markdown" | "md" | "quarto" | "rmd" => body.to_string(),
        "plaintex" | "tex" | "latex" => body
            .lines()
            .map(|line| {
                let trimmed = line.trim();
                if matches!(
                    trimmed,
                    "\\["
                        | "\\]"
                        | "\\begin{equation}"
                        | "\\end{equation}"
                        | "\\begin{equation*}"
                        | "\\end{equation*}"
                ) {
                    return "$$".into();
                }
                for (tag, prefix) in [
                    ("\\section{", "# "),
                    ("\\subsection{", "## "),
                    ("\\subsubsection{", "### "),
                ] {
                    if let Some(t) = trimmed.strip_prefix(tag).and_then(|s| s.strip_suffix('}')) {
                        return format!("{prefix}{t}");
                    }
                }
                line.into()
            })
            .collect::<Vec<String>>()
            .join("\n"),
        _ => body.into(),
    }
}
fn screen(t: &Terminal) -> String {
    use alacritty_terminal::term::cell::Flags;
    let mut text = String::new();
    let mut y = None;
    for cell in t.core.term.grid().display_iter() {
        if y != Some(cell.point.line) {
            if y.is_some() {
                text.truncate(text.trim_end_matches(' ').len());
                text.push('\n');
            }
            y = Some(cell.point.line);
        }
        if cell
            .flags
            .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
        {
            continue;
        }
        if cell.flags.contains(Flags::HIDDEN) {
            text.push(' ');
            continue;
        }
        text.push(cell.c);
        if let Some(extra) = cell.zerowidth() {
            text.extend(extra);
        }
    }
    text.trim_end().to_string()
}
fn request(root: &Path, version: u64) -> Option<Reply> {
    let dir = root.join("rune-reader");
    if !fs::symlink_metadata(&dir).ok()?.is_dir() {
        return None;
    }
    let path = dir.join(format!("{version}.req"));
    let output = dir.join(format!("{version}.req.json"));
    fs::File::create_new(&path).ok()?;
    let start = Instant::now();
    while !output.exists() && start.elapsed() < Duration::from_millis(1500) {
        thread::sleep(Duration::from_millis(6));
    }
    let _ = fs::remove_file(&path);
    let bytes = (|| {
        if !fs::symlink_metadata(&output).ok()?.is_file() {
            return None;
        }
        let mut data = Vec::new();
        fs::File::open(&output)
            .ok()?
            .take((LIMIT * 6 + 65536) as u64)
            .read_to_end(&mut data)
            .ok()?;
        Some(data)
    })();
    let _ = fs::remove_file(&output);
    let doc: serde_json::Value = serde_json::from_slice(&bytes?).ok()?;
    let mut result = Reply {
        title: doc["title"]
            .as_str()?
            .chars()
            .filter(|c| !c.is_control())
            .take(110)
            .collect(),
        source: doc["text"].as_str().unwrap_or_default().into(),
        line: doc["line"].as_u64().unwrap_or(1) as usize,
        pictures: vec![],
        literal: false,
    };
    if result.source.len() > LIMIT {
        return None;
    }
    let format = doc["format"].as_str().unwrap_or_default();
    if let Some(images) = doc["images"].as_object() {
        let mut budget = 64 * 1024 * 1024;
        for (name, id) in images.iter().take(16) {
            let Some(id) = id.as_str() else { continue };
            let Ok(media) = lumen_media::media::read_cache(root, id) else {
                continue;
            };
            let (Some(frame), Some(rgba)) =
                (media.info.frames.first(), media.pixels.into_iter().next())
            else {
                continue;
            };
            if rgba.len() > budget {
                continue;
            }
            budget -= rgba.len();
            result
                .pictures
                .push((name.clone(), frame.width, frame.height, rgba));
        }
    }
    if format == "media" {
        result.source = if result.pictures.is_empty() {
            "当前预览已更新，请重新进入阅读模式。"
        } else {
            "![预览](current)"
        }
        .into();
    } else if matches!(
        format,
        "markdown" | "md" | "quarto" | "rmd" | "tex" | "plaintex" | "latex"
    ) {
        result.source = typeset(format, &result.source);
    } else {
        result.literal = true;
    }
    Some(result)
}

impl Reader {
    pub fn supplied(&mut self, body: String) {
        self.version += 1;
        self.title = "Markdown 文档".into();
        self.pages = vec![body];
    }
    pub fn open(&mut self, t: &Terminal, wake: Waker) {
        self.reset();
        self.title = "当前终端画面".into();
        self.pages = vec![code(&screen(t))];
        let Some(root) = t.core.formulas.media_dir.clone() else {
            return;
        };
        if !t.alt_screen() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.pending = true;
        let version = self.version;
        thread::spawn(move || {
            if tx.send(request(root.path(), version)).is_ok() {
                wake();
            }
        });
    }
    pub fn reset(&mut self) {
        *self = Self {
            version: self.version + 1,
            ..Self::default()
        };
    }
    pub fn poll(&mut self, wake: Waker) -> bool {
        let Some(rx) = &self.rx else { return false };
        let reply = match rx.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(_) => None,
        };
        self.rx = None;
        self.version += 1;
        self.pending = false;
        if let Some(reply) = reply {
            self.title = reply.title;
            let cache = ImageCache::new(wake);
            for (name, w, h, rgba) in reply.pictures {
                self.pictures.insert(name, cache.rgba(w, h, rgba));
            }
            (self.pages, self.page) = paginate(&reply.source, reply.line, reply.literal);
        }
        true
    }
    pub fn shift(&mut self, forward: bool) {
        let index = if forward {
            self.page + 1
        } else {
            self.page.saturating_sub(1)
        };
        if index < self.pages.len() && self.page != index {
            self.page = index;
            self.version += 1;
        }
    }
}

// Keep ordinary fenced code, display math and pipe tables on one page.
// Bound an unclosed or exceptionally long block so it cannot stall layout.
fn paginate(text: &str, cursor: usize, literal: bool) -> (Vec<String>, usize) {
    let lines: Vec<_> = text.split('\n').collect();
    let mut pages = Vec::new();
    let (mut start, mut selected) = (0, 0);
    let mut fence: Option<&str> = None;
    let mut table = false;
    let mut block_start = 0;
    for (i, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        let pipe = !literal && trimmed.contains('|') && !trimmed.starts_with("$$");
        if i - start >= PAGE {
            let in_block = fence.is_some() || (table && pipe);
            let end = if in_block && block_start > start {
                block_start
            } else if !in_block || i - start >= PAGE * 2 {
                i
            } else {
                start
            };
            if end > start {
                let chunk = lines[start..end].join("\n");
                pages.push(if literal { code(&chunk) } else { chunk });
                start = end;
                if cursor > end {
                    selected = pages.len();
                }
            }
        }
        if literal {
            continue;
        }
        if let Some(marker) = fence {
            if trimmed == marker {
                fence = None;
            }
        } else {
            if trimmed == "$$" || trimmed.starts_with("```") || trimmed.starts_with("~~~") {
                let c = trimmed.as_bytes()[0];
                fence = Some(&trimmed[..trimmed.bytes().take_while(|b| *b == c).count()]);
                block_start = i;
            } else if pipe && !table {
                block_start = i;
            }
            table = pipe && fence.is_none();
        }
    }
    let chunk = lines[start..].join("\n");
    pages.push(if literal { code(&chunk) } else { chunk });
    (pages, selected)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blocks_move_together_and_cursor_follows() {
        for block in [
            "$$\nx+y\n$$",
            "```rust\nfn f(){}\n```",
            "| a |\n|---|\n| x |",
        ] {
            let text = format!("{}{block}\nend", "test\n".repeat(PAGE - 1));
            let (pages, selected) = paginate(&text, PAGE, false);
            assert_eq!(pages.join("\n"), text);
            assert_eq!(selected, 1);
            assert!(pages[1].starts_with(block));
        }
    }
    #[test]
    fn code_is_literal_and_paging_keeps_all_lines() {
        let lines: Vec<_> = (1..=481).map(|n| format!("# {n} ~~~ $$")).collect();
        let (pages, selected) = paginate(&lines.join("\n"), 161, true);
        assert_eq!(selected, 1);
        assert_eq!(pages.len(), 4);
        for (page, chunk) in pages.iter().zip(lines.chunks(PAGE)) {
            assert_eq!(page, &code(&chunk.join("\n")));
        }
        assert_eq!(
            typeset("tex", "\\section{S}\n\\[\nx\n\\]"),
            "# S\n$$\nx\n$$"
        );
    }
}

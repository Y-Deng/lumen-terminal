//! Command-line publisher. Paths come from explicit arguments only.
use crate::{document, show::Display};
use std::{
    io::{IsTerminal, Read},
    path::Path,
};

const HELP: &str = r#"Lumen · 窗格内预览
  lumen show FILE [--page N]       PNG / JPEG / WebP / GIF 首帧 / PDF / MD / CSV / TSV
  lumen math '\int_0^1 x^2 dx'     LaTeX 公式
  lumen markdown [FILE]            Markdown 文档
  lumen table [FILE]               CSV 或 TSV
  lumen plot [FILE]                单列 y 或两列 x,y，支持表头
  lumen diff [FILE]                彩色统一差异
  lumen plugin help                  插件管理与启动
  lumen demo                       查看示例

省略文件名或传入 - 可读取 UTF-8 管道文本。Ctrl+Shift+O 选择、放大、复制或导出。"#;
const DEMO: &str = include_str!("../../../../examples/lumen-show.md");

fn read(input: impl Read) -> Result<String, String> {
    let mut data = Vec::new();
    input
        .take(65537)
        .read_to_end(&mut data)
        .map_err(|e| e.to_string())?;
    if data.len() > 65536 {
        return Err("Text input exceeds 64 KiB".into());
    }
    let text = std::str::from_utf8(data.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&data))
        .map_err(|_| "Expected UTF-8 input")?;
    if text.trim().is_empty() {
        return Err("Empty input".into());
    }
    if text
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\r' | '\n' | '\t'))
    {
        return Err("Unexpected control characters in text".into());
    }
    Ok(text.to_owned())
}
fn diff(text: &str) {
    for line in text.lines() {
        let color = if line.starts_with("@@") {
            "96"
        } else if line.starts_with('+') {
            "92"
        } else if line.starts_with('-') {
            "91"
        } else if line.starts_with("diff ") {
            "1"
        } else {
            "0"
        };
        println!("\x1b[{color}m{line}\x1b[0m");
    }
}
// Only follow paths in an explicitly opened Markdown file. Piped text,
// terminal escapes and remote links cannot request filesystem access.
fn local_image(origin: &str, reference: &str) -> Option<std::path::PathBuf> {
    if reference.contains([':', '\\'])
        || Path::new(reference).components().any(|part| {
            !matches!(
                part,
                std::path::Component::Normal(_) | std::path::Component::CurDir
            )
        })
    {
        return None;
    }
    let file = Path::new(origin).canonicalize().ok()?;
    let base = file.parent()?;
    let image = base.join(reference).canonicalize().ok()?;
    if !image.starts_with(base) || !image.is_file() {
        return None;
    }
    let ext = image.extension()?.to_str()?.to_ascii_lowercase();
    matches!(ext.as_str(), "png" | "jpeg" | "jpg" | "webp" | "gif").then_some(image)
}
fn run() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let mut command = args.first().map(String::as_str).unwrap_or("help");
    if matches!(command, "help" | "--help" | "-h") {
        println!("{HELP}");
        return Ok(());
    }
    if matches!(command, "--version" | "-V") {
        println!("Lumen {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if !matches!(
        command,
        "show" | "demo" | "markdown" | "math" | "plot" | "table" | "diff"
    ) {
        return Err(HELP.into());
    }
    let display = Display::current()?;
    let _limit = lumen_platform::memory_limit()?;
    let arg = args.get(1).filter(|s| s.as_str() != "-");
    let mut delimiter = b',';
    if command == "show" && arg.is_none() && !std::io::stdin().is_terminal() {
        command = "markdown";
    }
    if command == "show" {
        let file = Path::new(arg.ok_or("Usage: lumen show FILE [--page N]")?);
        let ext = file
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        command = match ext.as_str() {
            "png" | "jpg" | "jpeg" | "webp" | "gif" | "pdf" => {
                let page = match &args[2..] {
                    [] => 1,
                    [flag, value] if flag == "--page" && ext == "pdf" => value
                        .parse::<u32>()
                        .ok()
                        .filter(|n| *n > 0)
                        .ok_or("Expected a positive PDF page number")?,
                    _ => return Err("Usage: lumen show FILE.pdf [--page N]".into()),
                };
                return display.image(file, page);
            }
            "csv" | "tsv" => "table",
            "md" | "markdown" => "markdown",
            "diff" | "patch" => "diff",
            _ => return Err("Unsupported file type. Try lumen --help".into()),
        };
    }
    if args.len() > 2 || (command == "demo" && args.len() != 1) {
        return Err(HELP.into());
    }
    let mut origin = None;
    let source = match (command, arg) {
        ("demo", _) => DEMO.to_owned(),
        ("math", Some(value)) => read(value.as_bytes())?,
        (_, Some(path)) => {
            let file = std::fs::File::open(path).map_err(|e| format!("{path} · {e}"))?;
            if !file.metadata().map_err(|e| e.to_string())?.is_file() {
                return Err("Expected a regular file".into());
            }
            origin = Some(path.clone());
            read(file)?
        }
        (_, None) if std::io::stdin().is_terminal() => {
            return Err("Provide a file, formula or UTF-8 text on stdin".into())
        }
        (_, None) => read(std::io::stdin().lock())?,
    };
    match command {
        "math" => display.math(source.trim()),
        "markdown" | "demo" => {
            let mut failed = false;
            for block in document::parse(&source)? {
                let asset = if block.kind == document::Kind::Paragraph {
                    origin
                        .as_deref()
                        .zip(document::image_reference(&block.source))
                        .and_then(|(o, p)| local_image(o, p))
                } else {
                    None
                };
                let result = match asset {
                    Some(path) => display.image(&path, 1),
                    None => display.block(&block, origin.clone()),
                };
                if let Err(err) = result {
                    eprintln!("Lumen · {err}");
                    println!("{}", block.source);
                    failed = true;
                }
            }
            if command == "demo" {
                display.data("z,D\n0,0\n0.1,0.324\n0.2,0.512\n0.3,0.588\n0.4,0.576\n0.5,0.50\n0.6,0.384\n0.7,0.252\n0.8,0.128\n0.9,0.036\n1,0",b',',true,None)?;
            }
            if failed {
                return Err("Some blocks were shown as source".into());
            }
            Ok(())
        }
        "diff" => {
            diff(&source);
            Ok(())
        }
        _ => {
            if source.lines().next().is_some_and(|s| s.contains('\t'))
                || origin
                    .as_deref()
                    .is_some_and(|s| s.to_lowercase().ends_with(".tsv"))
            {
                delimiter = b'\t';
            }
            display.data(&source, delimiter, command == "plot", origin)
        }
    }
}

pub fn main() {
    if let Err(error) = run() {
        eprintln!("Lumen · {error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn markdown_images_only_resolve_beneath_the_explicit_file() {
        let root = tempfile::tempdir().unwrap();
        let sub = root.path().join("docs");
        std::fs::create_dir(&sub).unwrap();
        let file = sub.join("doc.md");
        let img = sub.join("原图 1.png");
        std::fs::write(&file, "").unwrap();
        std::fs::write(&img, "").unwrap();
        let file = file.to_str().unwrap();
        let source = "Before\n![title](<原图 1.png>)\nAfter";
        let blocks = document::parse(source).unwrap();
        assert_eq!(blocks.len(), 3);
        let path = document::image_reference(&blocks[1].source).unwrap();
        assert_eq!(local_image(file, path), Some(img.canonicalize().unwrap()));
        for bad in [
            "../docs/原图 1.png",
            "https://example.org/foo.png",
            "//host/share/foo.png",
            "doc.md",
        ] {
            assert!(local_image(file, bad).is_none());
        }
    }
    #[test]
    fn accepts_utf8_bom_and_rejects_unsafe_or_oversized_pipes() {
        assert_eq!(read("\u{feff}积分\r\n".as_bytes()).unwrap(), "积分\r\n");
        assert!(read(&[0xffu8][..]).is_err());
        assert!(read(b"\x1b]777;lumen;show;abc\x07".as_slice()).is_err());
        assert!(read("x".repeat(65536).as_bytes()).is_ok());
        assert!(read("x".repeat(65537).as_bytes()).is_err());
    }
}

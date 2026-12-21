//! Sandboxed math rasterizer shared by the Neovim-owned renderer and legacy protocol.
use std::sync::{Arc, Mutex, OnceLock};
use typst::LibraryExt;
use typst::{
    diag::{FileError, FileResult},
    foundations::{Bytes, Datetime},
    layout::PagedDocument,
    syntax::{FileId, Source},
    text::{Font, FontBook},
    utils::LazyHash,
    Library, World,
};

struct Assets {
    library: LazyHash<Library>,
    book: LazyHash<FontBook>,
    fonts: Vec<Font>,
}
fn assets() -> &'static Assets {
    static ASSETS: OnceLock<Assets> = OnceLock::new();
    ASSETS.get_or_init(|| {
        let mut fonts: Vec<_> = typst_assets::fonts()
            .flat_map(|f| Font::iter(Bytes::new(f)))
            .collect();
        // Only known font assets are readable; document input cannot name files.
        if let Some(root) = std::env::var_os("LUMEN_HOME") {
            if let Ok(data) =
                std::fs::read(std::path::Path::new(&root).join("fonts/NotoSansCJKsc-Regular.otf"))
            {
                fonts.extend(Font::iter(Bytes::new(data)));
            }
        }
        #[cfg(windows)]
        if let Some(root) = std::env::var_os("WINDIR") {
            if let Ok(data) = std::fs::read(std::path::Path::new(&root).join("Fonts/msyh.ttc")) {
                fonts.extend(Font::iter(Bytes::new(data)));
            }
        }
        Assets {
            book: LazyHash::new(FontBook::from_fonts(&fonts)),
            fonts,
            library: LazyHash::new(Library::default()),
        }
    })
}
struct MathWorld {
    source: Source,
    custom: Option<Arc<Assets>>,
}
impl MathWorld {
    fn assets(&self) -> &Assets {
        self.custom.as_deref().unwrap_or_else(|| assets())
    }
}
fn custom_assets(font: Option<&str>) -> Option<Arc<Assets>> {
    let name = lumen_platform::fonts::resolve(font?)?;
    static CACHE: OnceLock<Mutex<std::collections::BTreeMap<String, Arc<Assets>>>> =
        OnceLock::new();
    let mut cache = CACHE.get_or_init(Mutex::default).lock().ok()?;
    if let Some(a) = cache.get(name) {
        return Some(a.clone());
    }
    let mut fonts = assets().fonts.clone();
    for bytes in lumen_platform::fonts::bytes(name) {
        fonts.extend(Font::iter(Bytes::new(bytes)));
    }
    let a = Arc::new(Assets {
        library: LazyHash::new(Library::default()),
        book: LazyHash::new(FontBook::from_fonts(&fonts)),
        fonts,
    });
    if cache.len() >= 3 {
        cache.clear();
    }
    cache.insert(name.to_string(), a.clone());
    Some(a)
}
impl World for MathWorld {
    fn library(&self) -> &LazyHash<Library> {
        &self.assets().library
    }
    fn book(&self) -> &LazyHash<FontBook> {
        &self.assets().book
    }
    fn main(&self) -> FileId {
        self.source.id()
    }
    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.main() {
            Ok(self.source.clone())
        } else {
            Err(FileError::AccessDenied)
        }
    }
    fn file(&self, _: FileId) -> FileResult<Bytes> {
        Err(FileError::AccessDenied)
    }
    fn font(&self, index: usize) -> Option<Font> {
        self.assets().fonts.get(index).cloned()
    }
    fn today(&self, _: Option<i64>) -> Option<Datetime> {
        None
    }
}
fn color(s: &str) -> Option<[u8; 3]> {
    if s.len() != 7 || !s.starts_with('#') || !s[1..].bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some([
        u8::from_str_radix(&s[1..3], 16).ok()?,
        u8::from_str_radix(&s[3..5], 16).ok()?,
        u8::from_str_radix(&s[5..7], 16).ok()?,
    ])
}
// Extract only a top-level explicit equation tag. Never rewrite the editor buffer.
// A small balanced scanner avoids regex truncation of tags such as \tag{\text{A.1}}.
fn equation_tag(source: &str) -> Result<(String, Option<(String, bool)>), String> {
    let bytes = source.as_bytes();
    let (mut at, mut depth, mut tag) = (0, 0, None);
    let mut body = String::new();
    let mut copied = 0;
    while at < bytes.len() {
        match bytes[at] {
            b'\\' => {
                let start = at;
                at += 1;
                if at < bytes.len() && !bytes[at].is_ascii_alphabetic() {
                    at += 1;
                    continue;
                }
                while at < bytes.len() && bytes[at].is_ascii_alphabetic() {
                    at += 1;
                }
                if &source[start..at] != "\\tag" {
                    continue;
                }
                if depth != 0 || tag.is_some() {
                    return Err("Only one top-level equation tag is supported".into());
                }
                let starred = bytes.get(at) == Some(&b'*');
                if starred {
                    at += 1;
                }
                while bytes.get(at).is_some_and(u8::is_ascii_whitespace) {
                    at += 1;
                }
                if bytes.get(at) != Some(&b'{') {
                    return Err("Equation tag needs braces".into());
                }
                at += 1;
                let label_start = at;
                let mut braces = 1;
                while at < bytes.len() && braces > 0 {
                    match bytes[at] {
                        b'\\' => {
                            at += 1;
                        }
                        b'{' => braces += 1,
                        b'}' => braces -= 1,
                        _ => {}
                    }
                    at += 1;
                }
                if braces != 0 {
                    return Err("Unbalanced equation tag".into());
                }
                let label = &source[label_start..at - 1];
                if label.trim().is_empty() || label.len() > 128 {
                    return Err("Equation tag must contain 1..128 bytes".into());
                }
                body.push_str(&source[copied..start]);
                copied = at;
                tag = Some((label.to_owned(), starred));
            }
            b'{' => {
                depth += 1;
                at += 1;
            }
            b'}' => {
                depth -= 1;
                at += 1;
            }
            _ => at += 1,
        }
    }
    body.push_str(&source[copied..]);
    Ok((body, tag))
}

fn normalize_commands(source: &str) -> String {
    // Match complete control words, never substrings or escaped backslashes.
    // MiTeX 0.2.4 ignores the custom conversion spec after parsing, so normalize
    // this small set of standard aliases before its unmodified parser.
    let mut out = String::new();
    let mut chars = source.chars().peekable();
    while let Some(c) = chars.next() {
        out.push(c);
        if c != '\\' {
            continue;
        }
        let mut command = String::new();
        while chars.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
            command.push(chars.next().unwrap());
        }
        if command.is_empty() {
            if let Some(c) = chars.next() {
                out.push(c);
            }
            continue;
        }
        out.push_str(match command.as_str() {
            "mathscr" => "mathcal",
            _ => &command,
        });
    }
    out
}

pub(crate) fn convert(source: &str) -> Result<String, String> {
    if source.is_empty() || source.len() > 4096 {
        return Err("Math input limit".into());
    }
    // Macro expansion is disabled. Disallow code escapes and resource/execution commands
    // before conversion; World additionally denies ALL external file/package access.
    if source.contains(['#', '$', '\0']) {
        return Err("Math code escape is not supported".into());
    }
    let mut depth = 0i32;
    for c in source.chars() {
        if c == '{' {
            depth += 1;
        }
        if c == '}' {
            depth -= 1;
        }
        if !(0..=48).contains(&depth) {
            return Err("Math nesting limit".into());
        }
    }
    if depth != 0 {
        return Err("Unbalanced braces".into());
    }
    for word in [
        "\\def",
        "\\newcommand",
        "\\renewcommand",
        "\\input",
        "\\include",
        "\\write",
        "\\loop",
        "\\catcode",
        "\\csname",
        "\\usepackage",
        "\\hspace",
        "\\vspace",
        "\\rule",
    ] {
        if source.contains(word) {
            return Err("Unsupported math command".into());
        }
    }
    let (body, tag) = equation_tag(source)?;
    let mut converted = mitex::convert_math_no_macro(&normalize_commands(&body), None)?;
    if let Some((label, starred)) = tag {
        let label = if let Some(text) = label
            .strip_prefix("\\text{")
            .and_then(|s| s.strip_suffix('}'))
        {
            if text.contains(['\\', '{', '}']) {
                return Err("Nested commands in text tags are not supported".into());
            }
            serde_json::to_string(text).map_err(|e| e.to_string())?
        } else {
            mitex::convert_math_no_macro(&normalize_commands(&label), None)?
        };
        let label = if starred {
            format!("upright({label})")
        } else {
            format!("upright(lr(\\( {label} \\)))")
        };
        converted.push_str(&format!(" quad {label}"));
    }
    // MiTeX emits these literal text-mode nodes inside math. No input '#'
    // reaches the converter; every other generated code escape stays rejected.
    let mut escapes = converted.clone();
    for name in ["textmath", "textbf", "textit", "textrm", "textnormal"] {
        escapes = escapes.replace(&format!("#{name}["), "");
    }
    if converted.len() > 32768 || escapes.contains('#') {
        return Err("Converted math limit".into());
    }
    Ok(converted)
}

pub fn render(source: &str, foreground: &str, inline: bool) -> Result<image::RgbaImage, String> {
    render_document(source, foreground, inline, false).and_then(rasterize)
}

pub fn render_document(
    source: &str,
    foreground: &str,
    inline: bool,
    measured: bool,
) -> Result<String, String> {
    if color(foreground).is_none() {
        return Err("Invalid foreground".into());
    }
    let converted = convert(source)?;
    let converted = if measured {
        // Zero-width transparent text has an actual shaped-text baseline.
        // Page/box frames may discard their baseline, so read this marker's
        // position instead. The marker never paints or consumes formula width.
        format!("#box(width: 0pt, text(fill: rgb(\"#00000000\"), \"LUMENBASELINE\")) {converted}")
    } else {
        converted
    };
    let margin = if inline { 0 } else { 5 };
    let math = if inline {
        // Keep text-style math metrics, but use a block's full vertical bounds:
        // inline paragraphs on auto-height pages may clip fraction descenders.
        format!("$ inline({converted}) $")
    } else {
        format!("$ {converted} $")
    };
    Ok(format!("#set page(width: auto, height: auto, margin: {margin}pt, fill: none)\n#set text(size: 18pt, fill: rgb(\"{foreground}\"))\n#let aligned(body) = body\n{math}"))
}

pub struct MeasuredMath {
    pub rgba: image::RgbaImage,
    pub baseline: f32,
}
pub fn render_measured(
    source: &str,
    foreground: &str,
    compact: bool,
) -> Result<MeasuredMath, String> {
    render_measured_scaled(source, foreground, compact, None, 1.5)
}

pub(crate) fn render_measured_scaled(
    source: &str,
    foreground: &str,
    compact: bool,
    font: Option<&str>,
    scale: f64,
) -> Result<MeasuredMath, String> {
    let (rgba, baseline) = rasterize_with_assets(
        render_document(source, foreground, compact, true)?,
        custom_assets(font),
        scale,
    )?;
    let baseline = baseline.ok_or("Math baseline is missing")?;
    let mut left = rgba.width();
    let mut top = rgba.height();
    let (mut right, mut bottom) = (0, 0);
    for (x, y, p) in rgba.enumerate_pixels() {
        if p.0[3] > 0 {
            left = left.min(x);
            top = top.min(y);
            right = right.max(x + 1);
            bottom = bottom.max(y + 1);
        }
    }
    if right == 0 {
        return Err("Formula has no visible content".into());
    }
    // Drop page/line padding, not glyph pixels, and keep the baseline in this
    // tight image's coordinate system. It may lie just below the ink.
    Ok(MeasuredMath {
        rgba: image::imageops::crop_imm(&rgba, left, top, right - left, bottom - top).to_image(),
        baseline: baseline - top as f32,
    })
}
pub fn render_table(source: &str, foreground: &str) -> Result<image::RgbaImage, String> {
    render_table_with_font(source, foreground, None)
}
pub fn render_table_with_font(
    source: &str,
    foreground: &str,
    font: Option<&str>,
) -> Result<image::RgbaImage, String> {
    rasterize_font(table_document(source, foreground, font, false)?, font)
}

pub fn table_document(
    source: &str,
    foreground: &str,
    font: Option<&str>,
    roomy: bool,
) -> Result<String, String> {
    #[derive(serde::Deserialize)]
    struct Table {
        align: Vec<String>,
        rows: Vec<Vec<String>>,
        #[serde(default)]
        markdown: bool,
    }
    if source.len() > 4096 || color(foreground).is_none() {
        return Err("Table input limit".into());
    }
    let table: Table = serde_json::from_str(source).map_err(|e| e.to_string())?;
    if table.align.is_empty()
        || table.align.len() > 12
        || table.rows.is_empty()
        || table.rows.len() > 40
        || table.rows.iter().any(|r| r.len() != table.align.len())
    {
        return Err("Table shape limit".into());
    }
    let align = table
        .align
        .iter()
        .map(|s| match s.as_str() {
            "l" => Ok("left"),
            "c" => Ok("center"),
            "r" => Ok("right"),
            _ => Err("Unsupported table alignment"),
        })
        .collect::<Result<Vec<_>, _>>()?
        .join(",");
    let mut cells = String::new();
    let plain = |s: &str| {
        if table.markdown {
            Ok(s.to_string())
        } else {
            table_text(s)
        }
    };
    for row in table.rows {
        for cell in row {
            if cell.len() > 512 {
                return Err("Table cell limit".into());
            }
            if table.markdown {
                cells.push_str(&format!("[{}],", inline_markup(&cell, roomy)?));
                continue;
            }
            // Only explicit math delimiters enter the math converter. All other text
            // is quoted, so neither Typst syntax nor TeX macros can execute here.
            let mut content = String::new();
            let mut start = 0;
            let mut math = false;
            for (at, c) in cell.char_indices() {
                if c != '$' || cell[..at].bytes().rev().take_while(|b| *b == b'\\').count() % 2 == 1
                {
                    continue;
                }
                let part = &cell[start..at];
                if math {
                    content.push_str(&format!("$inline({})$", convert(part)?));
                } else {
                    content.push_str(&format!(
                        "#text({})",
                        serde_json::to_string(&plain(part)?).map_err(|e| e.to_string())?
                    ));
                }
                math = !math;
                start = at + 1;
            }
            if math {
                return Err("Unclosed table-cell math".into());
            }
            content.push_str(&format!(
                "#text({})",
                serde_json::to_string(&plain(&cell[start..])?).map_err(|e| e.to_string())?
            ));
            cells.push_str(&format!("[{content}],"));
        }
    }
    let style = if table.markdown {
        format!("font: {}, size: 12pt", text_fonts(font))
    } else {
        "size: 16pt".into()
    };
    let inset = if roomy && cells.contains("$display(") {
        "(x: 5pt, y: 8pt)"
    } else {
        "5pt"
    };
    Ok(format!("#set page(width: auto, height: auto, margin: 5pt, fill: none)\n#set text({style}, fill: rgb(\"{foreground}\"))\n#let aligned(body) = body\n#table(columns: {}, align: ({align},), inset: {inset}, stroke: 0.5pt + rgb(\"{foreground}\"), {cells})",table.align.len()))
}

pub fn render_heading(source: &str, foreground: &str) -> Result<image::RgbaImage, String> {
    render_heading_with_font(source, foreground, None)
}
pub fn render_heading_with_font(
    source: &str,
    foreground: &str,
    font: Option<&str>,
) -> Result<image::RgbaImage, String> {
    rasterize_font(heading_document(source, foreground, font)?, font)
}

pub fn heading_document(
    source: &str,
    foreground: &str,
    font: Option<&str>,
) -> Result<String, String> {
    #[derive(serde::Deserialize)]
    struct Heading {
        level: usize,
        text: String,
    }
    if source.len() > 4096 || color(foreground).is_none() {
        return Err("Heading input limit".into());
    }
    let h: Heading = serde_json::from_str(source).map_err(|e| e.to_string())?;
    if !(1..=6).contains(&h.level) {
        return Err("Invalid heading level".into());
    }
    let size = [24, 21, 18, 16, 15, 14][h.level - 1];
    let text = inline_content(&h.text)?;
    Ok(format!("#set page(width: auto, height: auto, margin: 3pt, fill: none)\n#set text(font: {}, size: {size}pt, weight: \"bold\", fill: rgb(\"{foreground}\"))\n#let aligned(body) = body\n{text}", text_fonts(font)))
}

pub fn text_fonts(font: Option<&str>) -> String {
    let preferred = font
        .and_then(lumen_platform::fonts::resolve)
        .map(|s| format!("{},", serde_json::to_string(s).unwrap()))
        .unwrap_or_default();
    format!("({preferred}\"DejaVu Sans\", \"Noto Sans CJK SC\", \"Microsoft YaHei\")")
}

/// Only explicit math/code/strong spans become markup; user text is JSON quoted.
/// Escaped delimiters and code spans never enter the LaTeX converter.
pub fn inline_content(source: &str) -> Result<String, String> {
    inline_markup(source, false)
}

pub(crate) fn inline_markup(source: &str, roomy: bool) -> Result<String, String> {
    fn plain(s: &str) -> String {
        format!("#text({})", serde_json::to_string(s).unwrap())
    }
    let mut out = String::new();
    let mut literal = String::new();
    let mut at = 0;
    while at < source.len() {
        let tail = &source[at..];
        if tail.starts_with("\\$")
            || tail.starts_with("\\`")
            || tail.starts_with("\\*")
            || tail.starts_with("\\\\")
        {
            literal.push(tail.as_bytes()[1] as char);
            at += 2;
            continue;
        }
        let (open, close, kind) = if tail.starts_with('`') {
            let n = tail.bytes().take_while(|b| *b == b'`').count();
            (&tail[..n], &tail[..n], 1)
        } else if tail.starts_with("\\(") {
            ("\\(", "\\)", 0)
        } else if tail.starts_with("**") {
            ("**", "**", 2)
        } else if tail.starts_with('$') {
            ("$", "$", 0)
        } else {
            ("", "", 3)
        };
        let closing = if open.is_empty() {
            None
        } else {
            tail[open.len()..]
                .match_indices(close)
                .find(|(pos, _)| {
                    let p = open.len() + pos;
                    tail[..p].bytes().rev().take_while(|b| *b == b'\\').count() % 2 == 0
                })
                .map(|(p, _)| open.len() + p)
        };
        if let Some(end) = closing.filter(|end| *end > open.len()) {
            out.push_str(&plain(&literal));
            literal.clear();
            let part = &tail[open.len()..end];
            match kind {
                0 => {
                    // Allow vertically tall constructs to use full-size math
                    // without moving them into a separate paragraph.
                    let style = if roomy
                        && [r"\frac", r"\dfrac", r"\int", r"\sum", r"\prod", r"\binom"]
                            .iter()
                            .any(|cmd| part.contains(cmd))
                    {
                        "display"
                    } else {
                        "inline"
                    };
                    out.push_str(&format!("${style}({})$", convert(part)?))
                }
                1 => out.push_str(&format!("#raw({})", serde_json::to_string(part).unwrap())),
                _ => out.push_str(&format!("#strong[{}]", plain(part))),
            }
            at += end + close.len();
        } else {
            let c = tail.chars().next().unwrap();
            literal.push(c);
            at += c.len_utf8();
        }
    }
    out.push_str(&plain(&literal));
    Ok(out)
}

fn table_text(source: &str) -> Result<String, String> {
    let mut out = String::new();
    let mut chars = source.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            let mut command = String::new();
            while chars.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
                command.push(chars.next().unwrap());
            }
            if command.is_empty() {
                let escaped = chars.next().ok_or("Incomplete table escape")?;
                if !"%&_$#{}".contains(escaped) {
                    return Err("Unsupported table escape".into());
                }
                out.push(escaped);
            } else if !["textbf", "textit", "emph", "textrm", "text", "textnormal"]
                .contains(&command.as_str())
            {
                return Err(format!("Unsupported table text command: {command}"));
            }
        } else if !matches!(c, '{' | '}') {
            out.push(c);
        }
    }
    Ok(out)
}

fn rasterize(document: String) -> Result<image::RgbaImage, String> {
    rasterize_measured(document).map(|(rgba, _)| rgba)
}
pub(crate) fn rasterize_font(
    document: String,
    font: Option<&str>,
) -> Result<image::RgbaImage, String> {
    rasterize_with_assets(document, custom_assets(font), 1.5).map(|(rgba, _)| rgba)
}
pub(crate) fn rasterize_scaled(
    document: String,
    font: Option<&str>,
    scale: f64,
) -> Result<image::RgbaImage, String> {
    rasterize_with_assets(document, custom_assets(font), scale).map(|(rgba, _)| rgba)
}
fn rasterize_measured(document: String) -> Result<(image::RgbaImage, Option<f32>), String> {
    rasterize_with_assets(document, None, 1.5)
}
fn rasterize_with_assets(
    document: String,
    custom: Option<Arc<Assets>>,
    scale: f64,
) -> Result<(image::RgbaImage, Option<f32>), String> {
    let result = compile_document(document, custom)?;
    let page = &result.pages[0];
    let baseline = baseline(&page.frame, 0.);
    let size = page.frame.size();
    if size.x.to_pt() > (if scale > 1.5 { 2731. } else { 1365. }) || size.y.to_pt() > 682. {
        return Err("Math raster limit".into());
    }
    rasterize_page(page, scale, baseline)
}

/// Compile only documents assembled by the trusted builders above.
pub fn layout_document(document: String, font: Option<&str>) -> Result<PagedDocument, String> {
    compile_document(document, custom_assets(font))
}
fn compile_document(
    document: String,
    custom: Option<Arc<Assets>>,
) -> Result<PagedDocument, String> {
    let world = MathWorld {
        source: Source::detached(format!("{}\n{document}", include_str!("latex.typ"))),
        custom,
    };
    let result = typst::compile::<PagedDocument>(&world)
        .output
        .map_err(|errors| {
            errors
                .iter()
                .map(|e| e.message.to_string())
                .collect::<Vec<_>>()
                .join("; ")
        })?;
    if result.pages.len() != 1 {
        return Err("Math page limit".into());
    }
    Ok(result)
}
pub fn baseline(frame: &typst::layout::Frame, y: f64) -> Option<f32> {
    for (pos, item) in frame.items() {
        if let typst::layout::FrameItem::Group(group) = item {
            if let Some(b) = baseline(&group.frame, y + pos.y.to_pt()) {
                return Some(b);
            }
        } else if let typst::layout::FrameItem::Text(text) = item {
            if text.text == "LUMENBASELINE" {
                return Some((y + pos.y.to_pt()) as f32);
            }
        }
    }
    None
}
fn rasterize_page(
    page: &typst::layout::Page,
    scale: f64,
    baseline: Option<f32>,
) -> Result<(image::RgbaImage, Option<f32>), String> {
    let size = page.frame.size();
    // Cap before allocation; the Kitty receiver allows four million pixels.
    let scale =
        scale.min((4_000_000. / (size.x.to_pt().ceil() * size.y.to_pt().ceil()).max(1.)).sqrt());
    let baseline = baseline.map(|b| b * scale as f32);
    let pixmap = typst_render::render(page, scale as f32);
    let (width, height) = (pixmap.width(), pixmap.height());
    let mut rgba = pixmap.data().to_vec();
    for p in rgba.chunks_exact_mut(4) {
        let a = p[3] as u32;
        if a > 0 {
            for c in &mut p[..3] {
                *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    image::RgbaImage::from_raw(width, height, rgba)
        .map(|rgba| (rgba, baseline))
        .ok_or_else(|| "Invalid math raster".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn common_latex_corpus_renders() {
        let cases: Vec<(String, String)> =
            serde_json::from_str(include_str!("../../../tests/opencode/math-corpus.json")).unwrap();
        let mut failures = vec![];
        for (name, source) in cases {
            if let Err(error) = render(&source, "#ffffff", false) {
                failures.push(format!(
                    "{name}: {error}; conversion={:?}",
                    convert(&source)
                ));
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }
    #[test]
    fn latex_extensions_preserve_indices_text_and_reject_code() {
        assert_ne!(
            render(r"\sqrt[3]{x}", "#ffffff", false).unwrap(),
            render(r"\sqrt[4]{x}", "#ffffff", false).unwrap()
        );
        assert!(
            render(r"\text{two words}", "#ffffff", false)
                .unwrap()
                .width()
                > render(r"\text{twowords}", "#ffffff", false)
                    .unwrap()
                    .width()
        );
        for source in [
            r#"\text{#read("secret")}"#,
            r"\input{secret}",
            r"\newcommand{\x}{1}\x",
            r"\unknownLumen{x}",
        ] {
            assert!(render(source, "#ffffff", false).is_err());
        }
        assert_eq!(
            normalize_commands(r"\mathscr{A} \mathscrExtra \\mathscr"),
            r"\mathcal{A} \mathscrExtra \\mathscr"
        );
    }
    #[test]
    fn measured_math_carries_the_typesetter_baseline() {
        for (source, compact) in [
            (r"e^+e^-\to\pi^+\pi^-+X", true),
            (r"\sigma(e^+e^-\to\pi^+\pi^-+X)", true),
            (r"\frac{a+b}{c}", false),
            (r"\int_0^1 x\,dx", false),
            (r"\sum_q e_q^2D_q", false),
        ] {
            let m = render_measured(source, "#ffffff", compact).unwrap();
            assert!(
                m.baseline.is_finite()
                    && m.baseline > 0.
                    && m.baseline < m.rgba.height() as f32 + 5.
            );
        }
        let reaction = render_measured(r"e^+e^-\to\pi^+\pi^-+X", "#ffffff", true).unwrap();
        let sigma = render_measured(r"\sigma(e^+e^-\to\pi^+\pi^-+X)", "#ffffff", true).unwrap();
        assert!((reaction.baseline - sigma.baseline).abs() < 0.01);
        assert!(sigma.rgba.height() > reaction.rgba.height()); // descenders, not a lower baseline
    }
    #[test]
    fn aligned_tex_environments_render_without_external_packages() {
        let image = render(
            r"\begin{aligned}a &= b+c\\d &= \frac{1}{2}\end{aligned}",
            "#ffffff",
            false,
        )
        .unwrap();
        assert!(image.height() > 40 && image.width() > 40);
    }
    #[test]
    fn native_tables_render_quoted_text_and_math_and_reject_commands() {
        let source = serde_json::json!({"align":["l","c"],"rows":[["Name","Value"],["\\textbf{Mass}","$\\frac{a}{b}$"]]});
        let image = render_table(&source.to_string(), "#ffffff").unwrap();
        assert!(image.width() > 100 && image.height() > 50);
        assert!(
            image.width() > image.height(),
            "Table-cell math must not create display blocks"
        );
        assert!(table_text(r"\input{secret}").is_err());
        let malicious = serde_json::json!({"align":["l"],"rows":[["#read(\"secret\")"]]});
        assert!(render_table(&malicious.to_string(), "#ffffff").is_ok()); // literal text, never a file read
        assert!(render_table(r#"{"align":["eval"],"rows":[["x"]]}"#, "#ffffff").is_err());
    }
    #[test]
    fn markdown_headers_and_tables_render_without_executing_text() {
        let h1 = render_heading(
            r##"{"level":1,"text":"Heading #read(\"private\")"}"##,
            "#ffffff",
        )
        .unwrap();
        let h6 = render_heading(
            r##"{"level":6,"text":"Heading #read(\"private\")"}"##,
            "#ffffff",
        )
        .unwrap();
        assert!(h1.height() > h6.height());
        assert!(h1.pixels().any(|p| p.0[3] > 0));
        assert!(render_heading(r#"{"level":7,"text":"bad"}"#, "#ffffff").is_err());
        let table = serde_json::json!({"align":["l","r"],"markdown":true,"rows":[["Name","Value"],["C:\\path\\file","$x^2$"]]});
        assert!(
            render_table(&table.to_string(), "#ffffff")
                .unwrap()
                .height()
                > 20
        );
    }
    #[test]
    fn numbered_equations_and_starred_text_tags_render() {
        let base = render(r"\frac{a+b}{c}", "#ffffff", false).unwrap();
        for tag in [r"\tag{2}", r"\tag{A.1}", r"\tag{\text{B.2}}", r"\tag*{3}"] {
            let numbered = render(&format!("\\frac{{a+b}}{{c}} {tag}"), "#ffffff", false).unwrap();
            assert!(numbered.width() > base.width() + 20);
            assert!(numbered.height() >= base.height());
        }
    }
    #[test]
    fn tag_parser_is_balanced_and_rejects_ambiguous_numbering() {
        assert_eq!(
            equation_tag(r"x\tag{\text{A.1}} + y").unwrap(),
            ("x + y".into(), Some((r"\text{A.1}".into(), false)))
        );
        for bad in [
            r"x\tag{}",
            r"x\tag 1",
            r"x\tag{1}\tag{2}",
            r"\frac{\tag{1}}{x}",
        ] {
            assert!(equation_tag(bad).is_err(), "{bad}");
        }
        assert!(render(r"x\tag{\input{secret}}", "#ffffff", false).is_err());
    }
}

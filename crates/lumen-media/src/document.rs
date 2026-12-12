//! Bounded, literal-safe Markdown blocks for rich terminal output.
use crate::math;
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Paragraph,
    Code,
    Heading(usize),
    Table,
    Math,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub kind: Kind,
    pub source: String,
}

/// Recognize a standalone image reference, without fetching or opening it.
pub fn image_reference(line: &str) -> Option<&str> {
    let (_, path) = line.trim().strip_prefix("![")?.split_once("](")?;
    let path = path.strip_suffix(')')?.trim();
    let path = path
        .strip_prefix('<')
        .and_then(|p| p.strip_suffix('>'))
        .unwrap_or(path);
    (!path.is_empty() && !path.contains('\n')).then_some(path)
}

fn cells(line: &str) -> Option<Vec<String>> {
    let line = line.trim();
    if !line.contains('|') {
        return None;
    }
    let mut result = vec![];
    let mut cell = String::new();
    let mut code = false;
    let mut chars = line.chars().peekable();
    if chars.peek() == Some(&'|') {
        chars.next();
    }
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'|') => {
                cell.push('|');
                chars.next();
            }
            '`' => {
                code = !code;
                cell.push(c);
            }
            '|' if !code => {
                result.push(cell.trim().to_string());
                cell.clear();
            }
            _ => cell.push(c),
        }
    }
    if !cell.is_empty() || !line.ends_with('|') {
        result.push(cell.trim().to_string());
    }
    Some(result)
}
fn table(lines: &[&str]) -> Option<(Block, usize)> {
    let header = cells(lines.first()?)?;
    let separator = cells(lines.get(1)?)?;
    if header.is_empty() || header.len() != separator.len() {
        return None;
    }
    let mut align = vec![];
    for c in separator {
        if c.trim_matches(':').is_empty() || !c.trim_matches(':').chars().all(|c| c == '-') {
            return None;
        }
        align.push(if c.starts_with(':') && c.ends_with(':') {
            "c"
        } else if c.ends_with(':') {
            "r"
        } else {
            "l"
        });
    }
    let columns = header.len();
    let mut rows = vec![header];
    let mut n = 2;
    while n < lines.len() {
        let Some(row) = cells(lines[n]) else { break };
        if row.len() != columns {
            break;
        }
        rows.push(row);
        n += 1;
    }
    Some((
        Block {
            kind: Kind::Table,
            source: serde_json::json!({"align":align,"rows":rows,"markdown":true}).to_string(),
        },
        n,
    ))
}
pub fn parse(source: &str) -> Result<Vec<Block>, String> {
    if source.len() > 64 * 1024 {
        return Err("Document exceeds 64 KiB".into());
    }
    let lines: Vec<_> = source.lines().collect();
    let mut blocks = vec![];
    let mut at = 0;
    while at < lines.len() {
        if blocks.len() >= 256 {
            return Err("Document exceeds 256 blocks".into());
        }
        let line = lines[at].trim();
        if line.is_empty() {
            at += 1;
            continue;
        }
        if line.starts_with("```") || line.starts_with("~~~") {
            let fence = &line[..3];
            let start = at + 1;
            at += 1;
            while at < lines.len() && !lines[at].trim().starts_with(fence) {
                at += 1
            }
            blocks.push(Block {
                kind: Kind::Code,
                source: lines[start..at].join("\n"),
            });
            if at < lines.len() {
                at += 1
            }
            continue;
        }
        if let Some((block, count)) = table(&lines[at..]) {
            blocks.push(block);
            at += count;
            continue;
        }
        let hashes = line.bytes().take_while(|b| *b == b'#').count();
        if (1..=6).contains(&hashes) && line.as_bytes().get(hashes) == Some(&b' ') {
            blocks.push(Block {
                kind: Kind::Heading(hashes),
                source: line[hashes..]
                    .trim()
                    .trim_end_matches('#')
                    .trim_end()
                    .into(),
            });
            at += 1;
            continue;
        }
        let close = if line.starts_with("$$") {
            Some("$$")
        } else if line.starts_with("\\[") {
            Some("\\]")
        } else {
            None
        };
        if let Some(close) = close {
            let mut math = line[2..].to_string();
            at += 1;
            while !math.ends_with(close) && at < lines.len() {
                math.push('\n');
                math.push_str(lines[at]);
                at += 1;
            }
            if let Some(body) = math.strip_suffix(close) {
                blocks.push(Block {
                    kind: Kind::Math,
                    source: body.trim().into(),
                })
            } else {
                blocks.push(Block {
                    kind: Kind::Paragraph,
                    source: format!("{}{math}", &line[..2]),
                })
            }
            continue;
        }
        // Preserve lists and separate physical paragraphs; wrapping is native typesetting.
        let mut text = lines[at].to_string();
        at += 1;
        if image_reference(&text).is_some() {
            blocks.push(Block {
                kind: Kind::Paragraph,
                source: text,
            });
            continue;
        }
        while at < lines.len()
            && !lines[at].trim().is_empty()
            && text.len() + lines[at].len() < 1500
        {
            let next = lines[at].trim();
            if next.starts_with(['#', '|', '-', '*', '>'])
                || image_reference(next).is_some()
                || next.starts_with("```")
                || next.starts_with("~~~")
                || next.starts_with("$$")
                || next.starts_with("\\[")
                || table(&lines[at..]).is_some()
            {
                break;
            }
            text.push(' ');
            text.push_str(next);
            at += 1;
        }
        blocks.push(Block {
            kind: Kind::Paragraph,
            source: text,
        });
        if blocks.len() > 256 {
            return Err("Document exceeds 256 blocks".into());
        }
    }
    Ok(blocks)
}
pub fn render(block: &Block, width: u32, font: Option<&str>) -> Result<image::RgbaImage, String> {
    let foreground = "#d9dfeb";
    match &block.kind {
        Kind::Heading(level) => math::render_heading_with_font(
            &serde_json::json!({"level":level,"text":block.source}).to_string(),
            foreground,
            font,
        ),
        Kind::Table => math::render_table_with_font(&block.source, foreground, font),
        Kind::Math => math::render(&block.source, foreground, false),
        Kind::Code | Kind::Paragraph => {
            if block.source.len() > 8192 {
                return Err("Block exceeds 8 KiB".into());
            }
            let body = if block.kind == Kind::Code {
                format!(
                    "#raw({}, block: true)",
                    serde_json::to_string(&block.source).unwrap()
                )
            } else {
                math::inline_content(&block.source)?
            };
            math::rasterize_font(format!("#set page(width: {}pt,height:auto,margin:4pt,fill:none)\n#set text(font:{},size:14pt,fill:rgb(\"{foreground}\"))\n#let aligned(body) = body\n{body}",width.clamp(180,1000),math::text_fonts(font)),font)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reply_markdown_renders_heading_table_math_and_literal_code() {
        let source="# 标题 $E=mc^2$\n\n正文 $\\frac{1}{2}$ end.\n\n| 参数 | 值 |\n| --- | ---: |\n| `$code$` | $x^2$ |\n\n$$\\int_0^1 x dx$$\n\n```rust\n#read(\"secret\") $raw$\n```";
        let blocks = parse(source).unwrap();
        assert_eq!(blocks.len(), 5);
        for b in blocks {
            let raster = render(&b, 400, None).unwrap();
            assert!(raster.width() > 10 && raster.height() > 10);
        }
        let markup = math::inline_content(r"price \$5, `$x$`, \(x^2\) and $y$").unwrap();
        assert_eq!(markup.matches("$inline(").count(), 2);
        assert!(math::inline_content(r"$\input{secret}$").is_err());
    }
}

//! Bounded, one-shot typesetting worker for the bundled OpenCode TUI.
//! JSON input; PNG output, or measured inline PNG/metrics JSON; never evaluate model text.

#[derive(serde::Deserialize)]
pub struct Request {
    source: String,
    kind: String,
    width: u32,
    cell_height: f64,
    foreground: String,
    background: Option<String>,
    font: Option<String>,
    #[serde(default = "default_density")]
    pixel_ratio: f64,
}
fn default_density() -> f64 {
    lumen_protocol::RICH_PIXEL_RATIO as f64
}

/// Prose stays in OpenTUI's native text grid. Only an inline formula is rasterized,
/// with the same measured ink bounds/baseline used by the Neovim integration.
pub fn output(request: Request) -> Result<Vec<u8>, String> {
    use base64::Engine;
    if request.kind == "inline" {
        if request.source.len() > 32_768 || !(1.0..=6.0).contains(&request.pixel_ratio) {
            return Err("Inline formula exceeds supported limits".into());
        }
        let mut measured = crate::math::render_measured_scaled(
            &request.source,
            &request.foreground,
            true,
            request.font.as_deref(),
            1.5 * lumen_protocol::MATH_RASTER_SCALE as f64 * request.pixel_ratio,
        )?;
        // Kitty placeholder cells can have the terminal's default background.
        // Flatten only this formula against its actual Markdown background so
        // transparent ink pixels do not reveal a different-colored rectangle.
        if let Some(background) = request.background {
            if background.len() != 7
                || !background.starts_with('#')
                || !background[1..].bytes().all(|c| c.is_ascii_hexdigit())
            {
                return Err("Invalid background color".into());
            }
            let rgb = [1, 3, 5].map(|i| u8::from_str_radix(&background[i..i + 2], 16).unwrap());
            for pixel in measured.rgba.pixels_mut() {
                let alpha = pixel[3] as u32;
                for channel in 0..3 {
                    pixel[channel] = ((pixel[channel] as u32 * alpha
                        + rgb[channel] as u32 * (255 - alpha)
                        + 127)
                        / 255) as u8;
                }
                pixel[3] = 255;
            }
        }
        let mut png = std::io::Cursor::new(Vec::new());
        measured
            .rgba
            .write_to(&mut png, image::ImageFormat::Png)
            .map_err(|e| e.to_string())?;
        return serde_json::to_vec(&serde_json::json!({
            "png": base64::engine::general_purpose::STANDARD.encode(png.into_inner()),
            "width": measured.rgba.width() as f64 / request.pixel_ratio,
            "height": measured.rgba.height() as f64 / request.pixel_ratio,
            "baseline": measured.baseline as f64 / request.pixel_ratio,
            "density": request.pixel_ratio,
        }))
        .map_err(|e| e.to_string());
    }
    let mut png = std::io::Cursor::new(Vec::new());
    render(request)?
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(png.into_inner())
}

pub fn render(request: Request) -> Result<image::RgbaImage, String> {
    let doc = build_document(&request, false)?;
    let font = request.font.as_deref().unwrap_or("Cascadia Mono");
    let width = request.width.clamp(24, 4096) as f64 / 1.5;
    let rendered = crate::math::rasterize_scaled(doc, Some(font), 1.5 * request.pixel_ratio)?;
    pad(rendered, request, width)
}

/// Produce the same safe, width-constrained markup for vector and PNG targets.
pub fn build_document(request: &Request, roomy: bool) -> Result<String, String> {
    use crate::{document, math};
    if request.source.len() > 32_768
        || !(8.0..=128.0).contains(&request.cell_height)
        || !(1.0..=6.0).contains(&request.pixel_ratio)
    {
        return Err("Rich block exceeds the supported limits".into());
    }
    let color = &request.foreground;
    if color.len() != 7
        || !color.starts_with('#')
        || !color[1..].bytes().all(|c| c.is_ascii_hexdigit())
    {
        return Err("Invalid foreground color".into());
    }
    let size = request.cell_height * 0.8 / 1.5;
    let fill = match request.background.as_deref() {
        Some(c)
            if c.len() == 7
                && c.starts_with('#')
                && c[1..].bytes().all(|b| b.is_ascii_hexdigit()) =>
        {
            format!("rgb(\"{c}\")")
        }
        None => "none".into(),
        _ => return Err("Invalid background color".into()),
    };
    let width = request.width.clamp(24, 4096) as f64 / 1.5;
    let body = match request.kind.as_str() {
        "math" => format!("#align(center)[$ {} $]", math::convert(&request.source)?),
        "heading" => format!("#strong[{}]", math::inline_markup(&request.source, roomy)?),
        "paragraph" => math::inline_markup(&request.source, roomy)?,
        "table" => {
            let block = document::parse(&request.source)?
                .into_iter()
                .find(|b| b.kind == document::Kind::Table)
                .ok_or("Incomplete Markdown table")?;
            let table: serde_json::Value =
                serde_json::from_str(&block.source).map_err(|e| e.to_string())?;
            let rows = table["rows"].as_array().ok_or("Missing table rows")?;
            let columns = rows.first().and_then(|r| r.as_array()).map_or(0, Vec::len);
            if columns == 0 || columns > 24 || rows.len() > 128 {
                return Err("Table exceeds supported dimensions".into());
            }
            let mut cells = String::new();
            for (r, row) in rows.iter().enumerate() {
                for value in row.as_array().ok_or("Invalid table row")? {
                    let cell = math::inline_markup(value.as_str().ok_or("Invalid cell")?, roomy)?;
                    cells.push_str(&if r == 0 {
                        format!("[#strong[{cell}]],")
                    } else {
                        format!("[{cell}],")
                    });
                }
            }
            let inset = if roomy && cells.contains("$display(") {
                "(x: 4pt, y: 7pt)"
            } else {
                "4pt"
            };
            format!("#table(columns: ({columns}), inset: {inset}, stroke: 0.4pt + rgb(\"{color}\"), {cells})")
        }
        _ => return Err("Unsupported rich block".into()),
    };
    let font = request.font.as_deref().unwrap_or("Cascadia Mono");
    Ok(format!("#set page(width:{width}pt,height:auto,margin:0pt,fill:{fill})\n#set text(font:{},size:{size}pt,fill:rgb(\"{color}\"))\n#set par(leading:0.55em)\n#let aligned(body)=body\n{body}",math::text_fonts(Some(font))))
}
fn pad(
    rendered: image::RgbaImage,
    request: Request,
    width: f64,
) -> Result<image::RgbaImage, String> {
    // OpenTUI reserves whole cell rows. Fill that exact area so image holes do
    // not expose the terminal's default background and glyphs never stretch.
    if let Some(bg) = request.background {
        let cell_height = request.cell_height * rendered.width() as f64 / (width * 1.5);
        let height = ((rendered.height() as f64 / cell_height).ceil() * cell_height).round() as u32;
        if rendered.width() as u64 * height as u64 > 4 * 1024 * 1024 {
            return Err("Rich block exceeds pixel budget".into());
        }
        let rgb = [
            u8::from_str_radix(&bg[1..3], 16).unwrap(),
            u8::from_str_radix(&bg[3..5], 16).unwrap(),
            u8::from_str_radix(&bg[5..7], 16).unwrap(),
            255,
        ];
        let mut padded = image::RgbaImage::from_pixel(rendered.width(), height, image::Rgba(rgb));
        image::imageops::overlay(&mut padded, &rendered, 0, 0);
        Ok(padded)
    } else {
        Ok(rendered)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inline_output_matches_neovim_measured_ink_and_baseline_at_high_density() {
        use base64::Engine;
        for source in [r"x^2", r"\frac{\sum_{i=1}^{n}a_i}{\int_0^1 f(x)dx}"] {
            let original = crate::math::render_measured(source, "#ffffff", true).unwrap();
            let mut input = request("inline", source);
            input.pixel_ratio = 3.;
            input.background = Some("#080808".into());
            let result: serde_json::Value =
                serde_json::from_slice(&output(input).unwrap()).unwrap();
            let png = base64::engine::general_purpose::STANDARD
                .decode(result["png"].as_str().unwrap())
                .unwrap();
            let image = image::load_from_memory(&png).unwrap();
            assert!(image.to_rgba8().pixels().all(|p| p[3] == 255));
            assert!(image.to_rgba8().pixels().any(|p| p.0 == [8, 8, 8, 255]));
            let scale = lumen_protocol::MATH_RASTER_SCALE as f64;
            assert!(
                (result["width"].as_f64().unwrap() - original.rgba.width() as f64 * scale).abs()
                    < 1.5
            );
            assert!(
                (result["height"].as_f64().unwrap() - original.rgba.height() as f64 * scale).abs()
                    < 1.5
            );
            assert!(
                (result["baseline"].as_f64().unwrap() - original.baseline as f64 * scale).abs()
                    < 1.5
            );
            assert_eq!(image.width() as f64, result["width"].as_f64().unwrap() * 3.);
            assert_eq!(
                image.height() as f64,
                result["height"].as_f64().unwrap() * 3.
            );
            if source.contains("frac") {
                assert!(result["height"].as_f64().unwrap() > 20.);
            }
        }
    }
    fn request(kind: &str, source: &str) -> Request {
        Request {
            source: source.into(),
            kind: kind.into(),
            width: 600,
            cell_height: 20.,
            foreground: "#ffffff".into(),
            background: None,
            font: None,
            pixel_ratio: 1.,
        }
    }
    #[test]
    fn supersampling_keeps_layout_and_adds_real_glyph_detail() {
        let mut low = request(
            "paragraph",
            r"中文和分式 $\frac{a+b}{c}+\operatorname{sgn}(x)$",
        );
        low.background = Some("#080808".into());
        let low = render(low).unwrap();
        let mut high = request(
            "paragraph",
            r"中文和分式 $\frac{a+b}{c}+\operatorname{sgn}(x)$",
        );
        high.background = Some("#080808".into());
        high.pixel_ratio = 3.;
        let high = render(high).unwrap();
        assert_eq!(high.width(), low.width() * 3);
        assert_eq!(high.height(), low.height() * 3);
        let enlarged = image::imageops::resize(
            &low,
            high.width(),
            high.height(),
            image::imageops::FilterType::Triangle,
        );
        assert_ne!(
            high.as_raw(),
            enlarged.as_raw(),
            "Rasterize outlines at higher density; do not upscale the old bitmap"
        );
    }
    #[cfg(windows)]
    #[test]
    fn installed_cjk_font_changes_paragraph_heading_and_table_pixels() {
        assert!(lumen_platform::fonts::resolve("SimSun").is_some());
        assert!(lumen_platform::fonts::resolve("Microsoft YaHei").is_some());
        for (kind, source) in [
            ("paragraph", "中文字体测试 $x^2$"),
            ("heading", "中文标题 $x^2$"),
            ("table", "| 中文 | 字体 |\n|---|---|\n|公式|$x^2$|"),
        ] {
            let mut a = request(kind, source);
            a.font = Some("SimSun".into());
            let mut b = request(kind, source);
            b.font = Some("Microsoft YaHei".into());
            assert_ne!(
                render(a).unwrap().as_raw(),
                render(b).unwrap().as_raw(),
                "{kind}"
            );
        }
    }
    #[test]
    fn native_reply_blocks_are_bounded_literal_and_wrap() {
        for (kind, source) in [
            ("math", r"\frac{1}{2}+\int_0^1 x dx"),
            ("paragraph", r"文字 $E=mc^2$ and **text**"),
            ("heading", r"Result $x^2$"),
            ("table", "| A | B |\n| --- | --- |\n| 中文 | $x^2$ |"),
        ] {
            let image = render(request(kind, source)).unwrap();
            assert_eq!(image.width(), 600);
            assert!(image.height() > 5 && image.height() < 1000);
        }
        assert!(render(request("math", r"\input{secret}")).is_err());
        let mut bad = request("paragraph", "text");
        bad.foreground = "#fff\")".into();
        assert!(render(bad).is_err());
        let long = "words ".repeat(100);
        let wide = render(request("paragraph", &long)).unwrap();
        let mut narrow = request("paragraph", &long);
        narrow.width = 180;
        assert!(render(narrow).unwrap().height() > wide.height());
        let mut padded = request("paragraph", "Inline $x^2$ text");
        padded.background = Some("#080808".into());
        let image = render(padded).unwrap();
        assert_eq!(image.height() % 20, 0);
        assert_eq!(
            image.get_pixel(image.width() - 1, image.height() - 1).0,
            [8, 8, 8, 255]
        );
    }
}

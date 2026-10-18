//! Native rich previews. Decode supplied image bytes; never open paths or URLs.
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::Deserialize;
use std::sync::{mpsc, OnceLock};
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
        let fonts: Vec<_> = typst_assets::fonts()
            .flat_map(|f| Font::iter(Bytes::new(f)))
            .collect();
        Assets {
            book: LazyHash::new(FontBook::from_fonts(&fonts)),
            fonts,
            library: LazyHash::new(Library::default()),
        }
    })
}
struct MathWorld {
    source: Source,
}
impl World for MathWorld {
    fn library(&self) -> &LazyHash<Library> {
        &assets().library
    }
    fn book(&self) -> &LazyHash<FontBook> {
        &assets().book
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
        assets().fonts.get(index).cloned()
    }
    fn today(&self, _: Option<i64>) -> Option<Datetime> {
        None
    }
}
#[derive(Clone)]
pub struct Raster {
    pub width: u32,
    pub height: u32,
    pub handle: iced::advanced::image::Handle,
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
pub fn render(source: &str, foreground: &str, inline: bool) -> Result<Raster, String> {
    if source.is_empty() || source.len() > 4096 || color(foreground).is_none() {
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
    let mut converted = mitex::convert_math_no_macro(source, None)?;
    for (name, delim) in [
        ("pmatrix", "("),
        ("bmatrix", "["),
        ("Bmatrix", "{"),
        ("vmatrix", "|"),
        ("Vmatrix", "||"),
    ] {
        converted = converted.replace(&format!("{name}("), &format!("mat(delim: \"{delim}\", "));
    }
    converted = converted.replace("matrix(", "mat(delim: none, ");
    converted = converted
        .replace("mitexsqrt(", "sqrt(")
        .replace("mitexdisplay(", "display(");
    if converted.len() > 32768 || converted.contains('#') {
        return Err("Converted math limit".into());
    }
    let margin = if inline { 0 } else { 5 };
    let math = if inline {
        // Keep text-style math metrics, but use a block's full vertical bounds:
        // inline paragraphs on auto-height pages may clip fraction descenders.
        format!("$ inline({converted}) $")
    } else {
        format!("$ {converted} $")
    };
    let document = format!("#set page(width: auto, height: auto, margin: {margin}pt, fill: none)\n#set text(size: 18pt, fill: rgb(\"{foreground}\"))\n{math}");
    let world = MathWorld {
        source: Source::detached(document),
    };
    let result = typst::compile::<PagedDocument>(&world)
        .output
        .map_err(|e| format!("{converted}: {e:?}"))?;
    if result.pages.len() != 1 {
        return Err("Math page limit".into());
    }
    let page = &result.pages[0];
    let size = page.frame.size();
    if size.x.to_pt() > 1365. || size.y.to_pt() > 682. {
        return Err("Math raster limit".into());
    }
    let pixmap = typst_render::render(page, 1.5);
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
    Ok(Raster {
        width,
        height,
        handle: iced::advanced::image::Handle::from_rgba(width, height, rgba),
    })
}

#[derive(Clone, Deserialize)]
pub struct Item {
    pub kind: String,
    pub row: u16,
    pub col: u16,
    pub width: u16,
    pub height: u16,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub inline: bool,
    #[serde(default)]
    pub image: Option<usize>,
}
#[derive(Deserialize)]
struct Frame {
    v: u8,
    owner: String,
    cols: u16,
    rows: u16,
    foreground: String,
    background: String,
    items: Vec<Item>,
    #[serde(default)]
    images: Vec<String>,
}

fn render_image(encoded: &str) -> Result<Raster, String> {
    if encoded.len() > 2_796_204 {
        return Err("Image byte limit".into());
    }
    let bytes = STANDARD.decode(encoded).map_err(|e| e.to_string())?;
    if bytes.len() > 2 * 1024 * 1024 {
        return Err("Image byte limit".into());
    }
    let format = image::guess_format(&bytes).map_err(|e| e.to_string())?;
    if !matches!(
        format,
        image::ImageFormat::Png | image::ImageFormat::Jpeg | image::ImageFormat::WebP
    ) {
        return Err("Only PNG, JPEG and WebP are supported".into());
    }
    let (width, height) = image::ImageReader::with_format(std::io::Cursor::new(&bytes), format)
        .into_dimensions()
        .map_err(|e| e.to_string())?;
    if width == 0
        || height == 0
        || width > 4096
        || height > 4096
        || width as u64 * height as u64 > 8 * 1024 * 1024
    {
        return Err("Image dimension limit".into());
    }
    let mut reader = image::ImageReader::with_format(std::io::Cursor::new(bytes), format);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(32 * 1024 * 1024);
    reader.limits(limits);
    let rgba = reader.decode().map_err(|e| e.to_string())?.into_rgba8();
    if rgba.len() > 32 * 1024 * 1024 {
        return Err("Image pixel limit".into());
    }
    Ok(Raster {
        width: rgba.width(),
        height: rgba.height(),
        handle: iced::advanced::image::Handle::from_rgba(
            rgba.width(),
            rgba.height(),
            rgba.into_raw(),
        ),
    })
}
#[derive(Clone)]
pub struct Overlay {
    pub item: Item,
    pub raster: Raster,
    pub background: iced::Color,
}
type Job = (u64, Frame);
type ResultFrame = (u64, Vec<Overlay>, usize);
struct Worker {
    tx: mpsc::SyncSender<Job>,
    rx: mpsc::Receiver<ResultFrame>,
}
#[derive(Default)]
pub struct Formulas {
    pub overlays: Vec<Overlay>,
    pub errors: usize,
    generation: u64,
    worker: Option<Worker>,
    pending: Option<Job>,
}
impl Formulas {
    pub fn close_session(&mut self) {
        self.clear();
        // Closing both channels releases the worker and its bounded decoded cache.
        self.worker = None;
    }
    pub fn clear(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.overlays.clear();
        self.pending = None;
    }
    pub fn receive(&mut self, bytes: &[u8], cols: u16, rows: u16) {
        self.clear();
        let parsed = (|| -> Option<Frame> {
            if bytes.len() > 6 * 1024 * 1024 {
                return None;
            }
            let data = STANDARD.decode(bytes).ok()?;
            let f: Frame = serde_json::from_slice(&data).ok()?;
            if f.v != 1
                || f.owner != "nvim"
                || (f.cols, f.rows) != (cols, rows)
                || f.items.len() > 24
                || f.images.len() > 8
                || f.images.iter().map(String::len).sum::<usize>() > 3 * 1024 * 1024
                || color(&f.foreground).is_none()
                || color(&f.background).is_none()
            {
                return None;
            }
            if f.items.iter().any(|i| {
                !matches!(i.kind.as_str(), "math" | "image")
                    || i.source.len() > 4096
                    || i.width == 0
                    || i.height == 0
                    || (i.inline && (i.kind != "math" || i.height > 8))
                    || (i.kind == "image" && i.image.is_none_or(|n| n >= f.images.len()))
                    || i.col as u32 + i.width as u32 > cols as u32
                    || i.row as u32 + i.height as u32 > rows as u32
            }) {
                return None;
            }
            Some(f)
        })();
        let Some(frame) = parsed else {
            self.errors += 1;
            return;
        };
        if frame.items.is_empty() {
            return;
        }
        if self.worker.is_none() {
            let (tx, jobs) = mpsc::sync_channel::<Job>(1);
            let (results, rx) = mpsc::sync_channel(1);
            std::thread::Builder::new()
                .name("native-rich-preview".into())
                .spawn(move || {
                    let mut cache: Vec<(String, String, bool, Raster)> = Vec::new();
                    while let Ok((generation, frame)) = jobs.recv() {
                        let mut overlays = Vec::new();
                        let mut errors = 0;
                        let mut image_handles = std::collections::HashSet::new();
                        let mut image_bytes = 0usize;
                        let [r, g, b] = color(&frame.background).unwrap();
                        for item in frame.items {
                            let is_image = item.kind == "image";
                            let source = if is_image {
                                &frame.images[item.image.unwrap()]
                            } else {
                                &item.source
                            };
                            let cache_color = if is_image { "image" } else { &frame.foreground };
                            // Expanded inline slots use display-style fractions and integrals.
                            let compact = item.inline && item.height == 1;
                            let raster = cache
                                .iter()
                                .find(|(s, c, inline, _)| {
                                    s == source && c == cache_color && *inline == compact
                                })
                                .map(|(_, _, _, r)| r.clone());
                            let result = raster.map(Ok).unwrap_or_else(|| {
                                if is_image {
                                    render_image(source)
                                } else {
                                    render(source, &frame.foreground, compact)
                                }
                            });
                            match result {
                                Ok(raster) => {
                                    if is_image && !image_handles.contains(&raster.handle.id()) {
                                        let bytes =
                                            raster.width as usize * raster.height as usize * 4;
                                        if image_bytes + bytes > 32 * 1024 * 1024 {
                                            errors += 1;
                                            continue;
                                        }
                                        image_bytes += bytes;
                                        image_handles.insert(raster.handle.id());
                                    }
                                    cache.retain(|(s, c, inline, _)| {
                                        s != source || c != cache_color || *inline != compact
                                    });
                                    while !cache.is_empty()
                                        && (cache.len() >= 16
                                            || cache
                                                .iter()
                                                .map(|(s, _, _, r)| {
                                                    s.len()
                                                        + r.width as usize * r.height as usize * 4
                                                })
                                                .sum::<usize>()
                                                + source.len()
                                                + raster.width as usize
                                                    * raster.height as usize
                                                    * 4
                                                > 32 * 1024 * 1024)
                                    {
                                        cache.remove(0);
                                    }
                                    cache.push((
                                        source.clone(),
                                        cache_color.to_owned(),
                                        compact,
                                        raster.clone(),
                                    ));
                                    overlays.push(Overlay {
                                        item,
                                        raster,
                                        background: iced::Color::from_rgb8(r, g, b),
                                    });
                                }
                                Err(_) => errors += 1,
                            }
                        }
                        comemo::evict(2);
                        if results.send((generation, overlays, errors)).is_err() {
                            break;
                        }
                    }
                })
                .expect("Native math worker");
            self.worker = Some(Worker { tx, rx });
        }
        self.pending = Some((self.generation, frame));
        self.poll();
    }
    pub fn poll(&mut self) {
        if let Some(worker) = &self.worker {
            while let Ok((generation, overlays, errors)) = worker.rx.try_recv() {
                if generation == self.generation {
                    self.overlays = overlays;
                    self.errors += errors;
                }
            }
            if let Some(job) = self.pending.take() {
                if let Err(mpsc::TrySendError::Full(job)) = worker.tx.try_send(job) {
                    self.pending = Some(job);
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn png() -> String {
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(24, 16, image::Rgba([240, 40, 30, 255]))
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        STANDARD.encode(bytes.into_inner())
    }
    #[test]
    fn local_image_decoder_and_limits() {
        let raster = render_image(&png()).unwrap();
        assert_eq!((raster.width, raster.height), (24, 16));
        assert!(render_image(&STANDARD.encode(b"not an image")).is_err());
        assert!(render_image(&"A".repeat(2_796_205)).is_err());
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::RgbImage::new(4097, 1)
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        assert!(render_image(&STANDARD.encode(bytes.into_inner())).is_err());
    }
    #[test]
    fn jpeg_and_webp_decode_without_external_tools() {
        for format in [image::ImageFormat::Jpeg, image::ImageFormat::WebP] {
            let mut bytes = std::io::Cursor::new(Vec::new());
            image::RgbImage::from_pixel(30, 20, image::Rgb([30, 220, 60]))
                .write_to(&mut bytes, format)
                .unwrap();
            assert_eq!(
                render_image(&STANDARD.encode(bytes.into_inner()))
                    .unwrap()
                    .height,
                20
            );
        }
    }
    fn image_frame() -> serde_json::Value {
        serde_json::json!({"v":1,"owner":"nvim","cols":80,"rows":24,
            "foreground":"#ffffff","background":"#14181b","images":[png()],
            "items":[{"kind":"image","row":1,"col":1,"width":30,"height":8,"image":0},
            {"kind":"image","row":1,"col":41,"width":30,"height":8,"image":0}]})
    }
    #[test]
    fn image_frame_deduplicates_and_closes_worker() {
        let mut f = Formulas::default();
        f.receive(
            STANDARD.encode(image_frame().to_string()).as_bytes(),
            80,
            24,
        );
        for _ in 0..100 {
            f.poll();
            if f.overlays.len() == 2 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(f.overlays.len(), 2);
        assert_eq!(f.errors, 0);
        assert_eq!(
            f.overlays[0].raster.handle.id(),
            f.overlays[1].raster.handle.id()
        );
        f.close_session();
        assert!(f.worker.is_none() && f.overlays.is_empty());
    }
    #[test]
    fn rejects_missing_image_asset_and_stale_geometry() {
        let mut f = Formulas::default();
        let mut frame = image_frame();
        frame["items"][0]["image"] = 9.into();
        f.receive(STANDARD.encode(frame.to_string()).as_bytes(), 80, 24);
        f.receive(
            STANDARD.encode(image_frame().to_string()).as_bytes(),
            40,
            24,
        );
        assert_eq!(f.errors, 2);
        assert!(f.worker.is_none());
    }
    #[test]
    fn expanded_fraction_and_integral_fit_readable_slot() {
        for source in [r"\frac{a+b}{c}", r"\int_0^1 x\,dx"] {
            let r = render(source, "#ffffff", false).unwrap();
            let scale = (78. / r.height as f32).min(160. / r.width as f32).min(1.);
            assert!(scale >= 0.8, "Readable scale for {source}: {scale}");
        }
    }
    #[test]
    fn native_fraction_integral_sum_matrix() {
        for s in [
            r"\frac{a+b}{c}",
            r"\int_0^\infty e^{-x^2}\,dx",
            r"\int_0^\infty e^{-x^2}\,dx = \frac{\sqrt{\pi}}{2}",
            r"\sum_{n=1}^{\infty}\frac{1}{n^2}",
            r"\begin{pmatrix}a&b\\c&d\end{pmatrix}",
        ] {
            let r = render(s, "#d6dedc", false).unwrap_or_else(|e| panic!("{s}: {e}"));
            assert!(r.width > 10 && r.height > 10);
        }
    }
    #[test]
    fn rejects_code_macro_and_excessive_depth() {
        for s in [
            "#read(\"secret\")",
            r"\input{secret}",
            r"\def\x{\x}\x",
            &"{".repeat(80),
        ] {
            assert!(render(s, "#d6dedc", false).is_err());
        }
        assert!(render("x", "red", false).is_err());
    }
    #[test]
    fn inline_math_uses_compact_text_style() {
        let inline = render(r"\sum_{n=1}^{N}x_n", "#ffffff", true).unwrap();
        let display = render(r"\sum_{n=1}^{N}x_n", "#ffffff", false).unwrap();
        assert!(inline.height < display.height);
        assert!(inline.width > 10);
    }
    #[test]
    fn inline_fraction_keeps_pixels_below_fraction_bar() {
        let r = render(r"\frac{a+b}{c}", "#ffffff", true).unwrap();
        let iced::advanced::image::Handle::Rgba { pixels, .. } = &r.handle else {
            panic!("RGBA expected")
        };
        let ink: Vec<_> = pixels
            .chunks_exact(r.width as usize * 4)
            .map(|row| row.chunks_exact(4).filter(|p| p[3] > 32).count())
            .collect();
        let bar = ink.iter().enumerate().max_by_key(|(_, n)| *n).unwrap().0;
        let bottom = ink.iter().rposition(|&n| n > 0).unwrap();
        if let Some(dir) = std::env::var_os("LUMEN_MATH_DEBUG_DIR") {
            image::save_buffer(
                std::path::Path::new(&dir).join("inline-fraction.png"),
                pixels,
                r.width,
                r.height,
                image::ColorType::Rgba8,
            )
            .unwrap();
        }
        assert!(
            bottom > bar + 3,
            "Denominator clipped: bar={bar} bottom={bottom} size={}x{} converted={}",
            r.width,
            r.height,
            mitex::convert_math_no_macro(r"\frac{a+b}{c}", None).unwrap()
        );
    }
    #[test]
    fn stale_results_never_restore_cleared_overlay() {
        let mut f = Formulas::default();
        let data = STANDARD.encode(r##"{"v":1,"owner":"nvim","cols":80,"rows":24,"foreground":"#d6dedc","background":"#14181b","items":[{"kind":"math","row":1,"col":1,"width":60,"height":5,"source":"x^2"}]}"##);
        f.receive(data.as_bytes(), 80, 24);
        f.clear();
        for _ in 0..50 {
            f.poll();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(f.overlays.is_empty());
    }
}

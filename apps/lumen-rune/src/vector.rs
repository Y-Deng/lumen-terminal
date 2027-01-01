//! Typst's page is converted in the child. Only bounded path commands and
//! coordinates, plus inert copy text for applications. No fonts or executable markup.
use bincode::Options;
use lumen_media::{math, media, rich};
use serde::{Deserialize, Serialize};
use std::path::Path;
use ttf_parser::{GlyphId, OutlineBuilder};
use typst::{
    layout::{Frame, FrameItem, Point, Transform},
    visualize::{CurveItem, Geometry, Paint},
};

type P = [f32; 2];
const LIMIT: usize = 2 * 1024 * 1024;
// A zero-sized page is invalid. Reserve this prefix for a versioned reply
// containing the original block followed by an ordinary bounded vector page.
const REPLY_V1: &[u8] = b"\0\0LC1";
const MAX_COPY: usize = 32768;
const MAX_OPS: usize = 100_000;

#[derive(Clone, Copy, Serialize, Deserialize, Debug)]
pub enum Cmd {
    Move(P),
    Line(P),
    Quad(P, P),
    Cubic(P, P, P),
    Close,
}
#[derive(Serialize, Deserialize, Debug)]
pub struct Ink {
    pub rgba: [u8; 4],
    pub stroke: f32,
    pub even: bool,
    pub path: Vec<Cmd>,
}
#[derive(Serialize, Deserialize, Debug)]
pub struct Page {
    pub width: u32,
    pub height: u32,
    pub origin: P,
    pub baseline: Option<f32>,
    pub layers: Vec<Ink>,
}
impl Cmd {
    fn points(&self) -> [Option<P>; 3] {
        match *self {
            Self::Move(p) | Self::Line(p) => [Some(p), None, None],
            Self::Quad(a, p) => [Some(a), Some(p), None],
            Self::Cubic(a, b, p) => [Some(a), Some(b), Some(p)],
            Self::Close => [None; 3],
        }
    }
}

impl Page {
    fn bounds(&self) -> Result<[f32; 4], String> {
        if !(1..=8192).contains(&self.width)
            || !(1..=4096).contains(&self.height)
            || self
                .baseline
                .is_some_and(|v| !v.is_finite() || v.abs() > 8192.)
            || self.layers.is_empty()
            || self.layers.len() > 4096
            || self
                .origin
                .iter()
                .any(|x| x.abs() > 8192. || !x.is_finite())
        {
            return Err("Vector extent".into());
        }
        let mut remaining = MAX_OPS;
        let (mut x, mut y, mut u, mut v) = (
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        );
        for ink in &self.layers {
            remaining = remaining
                .checked_sub(ink.path.len())
                .ok_or("Vector complexity")?;
            if !(0.0..=64.).contains(&ink.stroke)
                || ink.path.len() > 8192
                || !matches!(ink.path.first(), Some(Cmd::Move(_)))
            {
                return Err("Invalid contour".into());
            }
            let r = ink.stroke * 0.5;
            for p in ink.path.iter().flat_map(Cmd::points).flatten() {
                if !p.iter().all(|a| a.abs() <= 16384.) {
                    return Err("Invalid vector point".into());
                }
                x = x.min(p[0] - r);
                y = y.min(p[1] - r);
                u = u.max(p[0] + r);
                v = v.max(p[1] + r);
            }
        }
        if x >= u || y >= v {
            return Err("No visible outlines".into());
        }
        Ok([x, y, u, v])
    }
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.bounds()?;
        bincode::DefaultOptions::new()
            .with_limit(LIMIT as u64)
            .serialize(self)
            .map_err(|e| e.to_string())
    }
    pub fn decode(data: &[u8]) -> Result<Self, String> {
        if data.len() > LIMIT {
            return Err("Vector byte limit".into());
        }
        let page: Self = bincode::DefaultOptions::new()
            .with_limit(LIMIT as u64)
            .reject_trailing_bytes()
            .deserialize(data)
            .map_err(|e| e.to_string())?;
        page.bounds()?;
        Ok(page)
    }

    pub fn decode_reply(data: &[u8]) -> Result<(Self, Option<&str>), String> {
        let Some(body) = data.strip_prefix(REPLY_V1) else {
            return Self::decode(data).map(|p| (p, None));
        };
        if data.len() > LIMIT || body.len() < 2 {
            return Err("Invalid reply length".into());
        }
        let len = u16::from_le_bytes([body[0], body[1]]) as usize;
        if len > MAX_COPY || len + 2 > body.len() {
            return Err("Invalid reply text".into());
        }
        let text = std::str::from_utf8(&body[2..2 + len]).map_err(|_| "Invalid reply encoding")?;
        Ok((Self::decode(&body[2 + len..])?, Some(text)))
    }
}

// The client keeps its selectable native fallback when composition fails. Never
// replace it with a vector that cannot carry the complete source.
fn reply_data(page: &[u8], source: &str) -> Result<Vec<u8>, String> {
    if source.is_empty()
        || source.len() > MAX_COPY
        || REPLY_V1.len() + 2 + source.len() + page.len() > LIMIT
    {
        return Err("Reply exceeds lossless vector limits".into());
    }
    Ok([
        REPLY_V1,
        &(source.len() as u16).to_le_bytes(),
        source.as_bytes(),
        page,
    ]
    .concat())
}
fn color(paint: &Paint) -> Result<[u8; 4], String> {
    let Paint::Solid(c) = paint else {
        return Err("Non-solid vector paint".into());
    };
    let (r, g, b, a) = c.to_rgb().into_format::<u8, u8>().into_components();
    Ok([r, g, b, a])
}

#[derive(Clone, Copy)]
struct Matrix {
    tr: Transform,
    zoom: f32,
}
impl Matrix {
    fn xy(self, x: f32, y: f32) -> P {
        let tr = self.tr;
        [
            (tr.sx.get() as f32 * x + tr.kx.get() as f32 * y + tr.tx.to_pt() as f32) * self.zoom,
            (tr.ky.get() as f32 * x + tr.sy.get() as f32 * y + tr.ty.to_pt() as f32) * self.zoom,
        ]
    }
    fn map(self, p: Point) -> P {
        self.xy(p.x.to_pt() as f32, p.y.to_pt() as f32)
    }
}
struct Glyph {
    mat: Matrix,
    x: f32,
    y: f32,
    em: f32,
    path: Vec<Cmd>,
}
impl Glyph {
    fn at(&self, x: f32, y: f32) -> P {
        self.mat.xy(self.x + x * self.em, self.y - y * self.em)
    }
}
impl OutlineBuilder for Glyph {
    fn move_to(&mut self, x: f32, y: f32) {
        self.path.push(Cmd::Move(self.at(x, y)))
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.path.push(Cmd::Line(self.at(x, y)))
    }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        self.path.push(Cmd::Quad(self.at(a, b), self.at(x, y)))
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        self.path
            .push(Cmd::Cubic(self.at(a, b), self.at(c, d), self.at(x, y)))
    }
    fn close(&mut self) {
        self.path.push(Cmd::Close)
    }
}
struct Builder {
    items: Vec<Ink>,
    remaining: usize,
}
impl Builder {
    fn add(&mut self, ink: Ink) -> Result<(), String> {
        if ink.rgba[3] == 0 || ink.path.is_empty() {
            return Ok(());
        }
        if self.items.len() >= 4096 {
            return Err("Too many glyphs".into());
        }
        self.remaining = self
            .remaining
            .checked_sub(ink.path.len())
            .ok_or("Vector command budget")?;
        self.items.push(ink);
        Ok(())
    }
    fn visit(&mut self, frame: &Frame, parent: Matrix, depth: u16) -> Result<(), String> {
        if depth > 64 {
            return Err("Typeset depth".into());
        }
        for (pos, item) in frame.items() {
            let m = Matrix {
                tr: parent.tr.pre_concat(Transform::translate(pos.x, pos.y)),
                ..parent
            };
            match item {
                FrameItem::Group(g) => {
                    if g.clip.is_some() {
                        return Err("Nested clip".into());
                    }
                    self.visit(
                        &g.frame,
                        Matrix {
                            tr: m.tr.pre_concat(g.transform),
                            ..m
                        },
                        depth + 1,
                    )?;
                }
                FrameItem::Text(text) => {
                    let rgba = color(&text.fill)?;
                    if rgba[3] == 0 {
                        continue;
                    }
                    if text.stroke.is_some() {
                        return Err("Text stroke".into());
                    }
                    let (mut x, mut y) = (0., 0.);
                    for g in &text.glyphs {
                        let mut glyph = Glyph {
                            mat: m,
                            em: (text.size.to_pt() / text.font.units_per_em()) as f32,
                            x: x + g.x_offset.at(text.size).to_pt() as f32,
                            y: -(y + g.y_offset.at(text.size).to_pt() as f32),
                            path: vec![],
                        };
                        if text
                            .font
                            .ttf()
                            .outline_glyph(GlyphId(g.id), &mut glyph)
                            .is_some()
                        {
                            self.add(Ink {
                                rgba,
                                stroke: 0.,
                                even: false,
                                path: glyph.path,
                            })?;
                        } else if text
                            .font
                            .ttf()
                            .glyph_raster_image(GlyphId(g.id), 64)
                            .is_some()
                            || text.font.ttf().glyph_svg_image(GlyphId(g.id)).is_some()
                        {
                            return Err("Embedded image glyph".into());
                        }
                        x += g.x_advance.at(text.size).to_pt() as f32;
                        y += g.y_advance.at(text.size).to_pt() as f32;
                    }
                }
                FrameItem::Shape(shape, _) => {
                    let path = match &shape.geometry {
                        Geometry::Line(p) => vec![Cmd::Move(m.xy(0., 0.)), Cmd::Line(m.map(*p))],
                        Geometry::Rect(size) => {
                            let w = size.x.to_pt() as f32;
                            let h = size.y.to_pt() as f32;
                            vec![
                                Cmd::Move(m.xy(0., 0.)),
                                Cmd::Line(m.xy(w, 0.)),
                                Cmd::Line(m.xy(w, h)),
                                Cmd::Line(m.xy(0., h)),
                                Cmd::Close,
                            ]
                        }
                        Geometry::Curve(c) => {
                            c.0.iter()
                                .map(|v| match *v {
                                    CurveItem::Move(p) => Cmd::Move(m.map(p)),
                                    CurveItem::Line(p) => Cmd::Line(m.map(p)),
                                    CurveItem::Cubic(a, b, p) => {
                                        Cmd::Cubic(m.map(a), m.map(b), m.map(p))
                                    }
                                    CurveItem::Close => Cmd::Close,
                                })
                                .collect()
                        }
                    };
                    if let Some(p) = &shape.fill {
                        self.add(Ink {
                            path: path.clone(),
                            rgba: color(p)?,
                            stroke: 0.,
                            even: matches!(shape.fill_rule, typst::visualize::FillRule::EvenOdd),
                        })?;
                    }
                    if let Some(s) = &shape.stroke {
                        if s.dash.is_some() {
                            return Err("Dashed shape".into());
                        }
                        self.add(Ink {
                            path,
                            rgba: color(&s.paint)?,
                            stroke: s.thickness.to_pt() as f32 * m.zoom,
                            even: false,
                        })?;
                    }
                }
                FrameItem::Image(..) => return Err("Embedded image".into()),
                FrameItem::Tag(..) | FrameItem::Link(..) => {}
            }
        }
        Ok(())
    }
}

pub fn compose(doc: String, font: Option<&str>, tight: bool) -> Result<Page, String> {
    let document = math::layout_document(doc, font)?;
    let frame = &document.pages[0].frame;
    let size = frame.size();
    let zoom = 1.5;
    let width = (size.x.to_pt() as f32 * zoom).ceil().max(1.) as u32;
    let height = (size.y.to_pt() as f32 * zoom).ceil().max(1.) as u32;
    if width > 4608 || height > 2400 {
        return Err("Document block too large".into());
    }
    let mut builder = Builder {
        items: vec![],
        remaining: MAX_OPS,
    };
    builder.visit(
        frame,
        Matrix {
            tr: Transform::identity(),
            zoom,
        },
        0,
    )?;
    let mut page = Page {
        width,
        height,
        layers: builder.items,
        origin: [0., 0.],
        baseline: None,
    };
    let [l, t, r, b] = page.bounds()?;
    if tight {
        page.origin = [l.floor(), t.floor()];
        page.width = (r.ceil() - page.origin[0]) as u32;
        page.height = (b.ceil() - page.origin[1]) as u32;
        page.baseline = Some(
            math::baseline(frame, 0.).ok_or("Missing formula baseline")? * zoom - page.origin[1],
        );
    } else {
        page.origin = [l.floor().min(0.), t.floor().min(0.)];
        page.width = (r.ceil().max(width as f32) - page.origin[0]) as u32;
        page.height = (b.ceil().max(height as f32) - page.origin[1]) as u32;
    }
    Ok(page)
}

use serde_json::{Value, json};
struct Encoded {
    data: Vec<u8>,
    width: u32,
    height: u32,
    baseline: Option<f32>,
    paths: usize,
}
// Per worker and short lived. The cache never owns filenames or editor IDs.
// A revisited paragraph gets its own quota-checked asset, even on a cache hit.
type Key = (String, Option<String>, bool, bool);
type Entries = linked_hash_map::LinkedHashMap<Key, std::rc::Rc<Encoded>>;
thread_local! {static RECENT: std::cell::RefCell<Entries>=Default::default();}
fn cost((doc, font, _, _): &Key, e: &Encoded) -> usize {
    doc.capacity() + font.as_ref().map_or(0, String::capacity) + e.data.capacity() + 128
}
fn prepare(
    doc: String,
    font: Option<&str>,
    tight: bool,
    reply: bool,
) -> Result<std::rc::Rc<Encoded>, String> {
    let key = (doc, font.map(str::to_owned), tight, reply);
    let cached = RECENT.with(|cache| cache.borrow_mut().get_refresh(&key).cloned());
    let encoded = if let Some(hit) = cached {
        hit
    } else {
        let mut page = compose(key.0.clone(), font, tight)?;
        if reply {
            page.origin[1] -= 2.;
            page.height += 4;
        }
        let entry = std::rc::Rc::new(Encoded {
            data: page.encode()?,
            width: page.width,
            height: page.height,
            baseline: page.baseline,
            paths: page.layers.len(),
        });
        RECENT.with(|recent| {
            let mut cache = recent.borrow_mut();
            cache.insert(key, entry.clone());
            let mut total: usize = cache.iter().map(|(k, e)| cost(k, e)).sum();
            while total > 8 * 1024 * 1024 || cache.len() > 128 {
                if let Some((k, e)) = cache.pop_front() {
                    total -= cost(&k, &e)
                } else {
                    break;
                }
            }
        });
        entry
    };
    Ok(encoded)
}
fn response(encoded: &Encoded, write: media::CacheWrite) -> Result<Value, String> {
    let (width, height) = (encoded.width, encoded.height);
    match write {
        media::CacheWrite::Full { required, deficit } => Ok(
            json!({"error":"Vector cache budget reached","cache_required":required,"cache_deficit":deficit}),
        ),
        media::CacheWrite::Stored { id, bytes } => Ok(
            json!({"id":id,"width":width,"height":height,"baseline":encoded.baseline,"bytes":bytes,"vector":true,"paths":encoded.paths}),
        ),
    }
}
pub fn ticket_name(ticket: &str) -> Result<String, String> {
    if ticket.len() != 6 || !ticket.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("Invalid block identifier".into());
    }
    Ok(format!("asset-0000000000000000V7{ticket}.lmp"))
}
pub fn reply(root: &Path, line: &[u8]) -> Result<Value, String> {
    let request: rich::Request = serde_json::from_slice(line).map_err(|e| e.to_string())?;
    let value: Value = serde_json::from_slice(line).map_err(|e| e.to_string())?;
    let ticket = value["ticket"].as_str().ok_or("Missing block ID")?;
    let name = ticket_name(ticket)?;
    let page = prepare(
        rich::build_document(&request, true)?,
        value["font"].as_str(),
        false,
        true,
    )?;
    let write = media::store_vector(
        root,
        "0000000000000000",
        page.width,
        page.height,
        &reply_data(&page.data, value["source"].as_str().unwrap_or_default())?,
        Some(&name),
    )?;
    response(&page, write)
}

fn editor_item(r: &Value) -> Result<std::rc::Rc<Encoded>, String> {
    let source = r["source"].as_str().ok_or("Missing source")?;
    let fg = r["foreground"].as_str().ok_or("Missing color")?;
    let font = r["font"].as_str();
    let format = r["format"].as_str().unwrap_or("math");
    let doc = match format {
        "math" => math::render_document(source, fg, r["compact"].as_bool().unwrap_or(false), true)?,
        "table" => math::table_document(source, fg, font, true)?,
        "heading" => math::heading_document(source, fg, font)?,
        "paragraph" => {
            let v: Value = serde_json::from_str(source).map_err(|e| e.to_string())?;
            let req = serde_json::from_value(
                json!({"kind":"paragraph","source":v["text"],"width":v["width"],
                "font":font,"cell_height":20,"foreground":fg}),
            )
            .map_err(|e| e.to_string())?;
            rich::build_document(&req, true)?
        }
        _ => return Err("Unknown vector format".into()),
    };
    prepare(doc, font, format == "math", false)
}
pub fn editor(root: &Path, line: &[u8]) -> Result<Value, String> {
    let owner = std::env::var("LUMEN_MATH_OWNER").unwrap_or_default();
    if owner.is_empty() || std::env::var_os("LUMEN_RASTER_ONLY").is_some() {
        return lumen_media::preview::render_math(root, line);
    }
    let requests: Vec<Value> = serde_json::from_slice(line).map_err(|e| e.to_string())?;
    if requests.is_empty() || requests.len() > 64 {
        return Err("Preview batch size".into());
    }
    let mut results = vec![Value::Null; requests.len()];
    let mut pending = vec![];
    let mut bytes = 0;
    for (index, r) in requests.into_iter().enumerate() {
        match editor_item(&r) {
            Ok(page) => {
                bytes += page.data.len();
                pending.push((index, page));
                if bytes >= 8 * 1024 * 1024 {
                    flush_vectors(root, &owner, &mut pending, &mut results);
                    bytes = 0;
                }
            }
            Err(e) if r["format"] == "paragraph" => results[index] = json!({"error":e}),
            Err(_) => {
                // Unsupported paints and oversized outlines still get an
                // independent bounded raster fallback, never a batch failure.
                let batch = serde_json::to_vec(&[r]).unwrap();
                results[index] = match lumen_media::preview::render_math(root, &batch) {
                    Ok(mut v) => v["results"][0].take(),
                    Err(e) => json!({"error":e}),
                }
            }
        }
    }
    flush_vectors(root, &owner, &mut pending, &mut results);
    Ok(json!({"results":results}))
}

fn flush_vectors(
    root: &Path,
    owner: &str,
    pending: &mut Vec<(usize, std::rc::Rc<Encoded>)>,
    results: &mut [Value],
) {
    if pending.is_empty() {
        return;
    }
    let assets: Vec<_> = pending
        .iter()
        .map(|(_, e)| media::VectorAsset {
            width: e.width,
            height: e.height,
            data: &e.data,
        })
        .collect();
    match media::store_vectors(root, owner, &assets) {
        Ok(writes) => {
            for ((index, e), write) in pending.drain(..).zip(writes) {
                results[index] = write
                    .and_then(|w| response(&e, w))
                    .unwrap_or_else(|err| json!({"error":err}));
            }
        }
        Err(e) => {
            for (index, _) in pending.drain(..) {
                results[index] = json!({"error":e});
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_are_scoped_to_their_tex_group_and_reach_vector_ink() {
        let ink = |src| {
            let page = compose(
                math::render_document(src, "#d0d0d0", true, true).unwrap(),
                None,
                true,
            )
            .unwrap();
            page.layers.into_iter().map(|g| g.rgba).collect::<Vec<_>>()
        };
        let red = [255, 0, 0, 255];
        let base = [208, 208, 208, 255];
        for src in [
            r"\color{red}{x}",
            r"\color{red}x",
            r"\textcolor{red}{x}",
            r"\color[RGB]{255,0,0}x",
            r"\textcolor[rgb]{1,0,0}{x}",
            r"\textcolor[HTML]{FF0000}{x}",
            r"\textcolor{#f00}{x}",
        ] {
            assert_eq!(ink(src), [red], "{src}");
        }
        assert_eq!(ink(r"a{\color{red}x}b"), [base, red, base]);
        assert_eq!(
            ink(r"\color{red}a\textcolor{blue}{x}b"),
            [red, [0, 0, 255, 255], red]
        );
        assert_eq!(ink(r"\textcolor[HTML]{4c8cfa}{x}"), [[76, 140, 250, 255]]);
        for src in [
            r"\color{BADCODE}x",
            r"\color[RGB]{256,0,0}x",
            r"\color[rgb]{-1,2,0}x",
            r"\color{#123456}#eval(x)",
            r"\textcolor{red}{\input{bad}}",
            r"\color{#0000gg}x",
        ] {
            assert!(
                math::render_document(src, "#d0d0d0", true, true).is_err(),
                "{src}"
            );
        }
    }

    #[test]
    fn latex_and_tabular_keep_paths_baselines_and_geometry() {
        for src in [
            r"\frac{z_1-z_2}{z}",
            r"\int_0^1 x^2 \,dx=\frac{1}{3}\tag{12}",
            r"\sum_{k=1}^N a_k",
        ] {
            let p = compose(
                math::render_document(src, "#d0d0d0", false, true).unwrap(),
                None,
                true,
            )
            .unwrap();
            let b = p.encode().unwrap();
            let q = Page::decode(&b).unwrap();
            let reply = reply_data(&b, src).unwrap();
            assert_eq!(Page::decode_reply(&reply).unwrap().1, Some(src));
            assert!(Page::decode_reply(&b).unwrap().1.is_none());
            assert!(reply_data(&b, &"界".repeat(MAX_COPY)).is_err());
            assert!(reply_data(&vec![0; LIMIT], src).is_err());
            let at_limit = "x".repeat(MAX_COPY);
            let reply = reply_data(&b, &at_limit).unwrap();
            assert_eq!(
                Page::decode_reply(&reply).unwrap().1,
                Some(at_limit.as_str())
            );
            assert!(Page::decode_reply(b"\0\0LC1\xff\xff").is_err());
            assert!(Page::decode_reply(b"\0\0LC1\x01\0\xff").is_err());
            assert!(q.baseline.is_some_and(|y| y > 0. && y <= q.height as f32));
            assert!(q.layers.iter().any(|g| {
                g.path
                    .iter()
                    .any(|command| matches!(command, Cmd::Cubic(..) | Cmd::Quad(..)))
            }));
            assert_eq!(
                (q.width, q.height, q.layers.len()),
                (p.width, p.height, p.layers.len())
            );
            assert!(Page::decode(&b[..b.len() - 1]).is_err());
        }
        let src = json!({"align":["l","c"],"rows":[["Name","Value"],["mass",r"$\frac{a}{b}$"]]})
            .to_string();
        let table = compose(
            math::table_document(&src, "#ffffff", None, true).unwrap(),
            None,
            false,
        )
        .unwrap();
        assert!(table.layers.iter().any(|ink| ink.stroke > 0.));
        assert!(table.layers.iter().any(|ink| ink.stroke == 0.));
    }
    #[test]
    fn text_is_literal_and_tall_math_grows_inline() {
        let layout = |src: &str| {
            let input=serde_json::from_value(json!({"kind":"paragraph","source":src,"width":768,"cell_height":20,"foreground":"#ffffff"})).unwrap();
            let doc = rich::build_document(&input, true).unwrap();
            compose(doc, None, false).unwrap()
        };
        let text = layout("English words and 中文 #read(\"missing-file\")");
        let tall = layout(r"Inline $\frac{1+x}{y}$ at the baseline.");
        assert!(tall.height > text.height && text.layers.len() > 10);
        assert!(math::render_document(r"\input{forbidden}", "#ffffff", true, true).is_err());
    }
    #[test]
    fn corrupt_and_oversized_scenes_are_rejected() {
        for ticket in ["../abc", "12", "1f23f4ff", "/00000", "00000x"] {
            assert!(ticket_name(ticket).is_err());
        }
        assert!(Page::decode(&[255; 32]).is_err());
        assert!(Page::decode(&vec![0; LIMIT + 1]).is_err());
        let mut p = compose(
            math::render_document("x", "#ffffff", true, true).unwrap(),
            None,
            true,
        )
        .unwrap();
        p.origin[1] = f32::NAN;
        assert!(p.encode().is_err());
        p.origin[1] = 0.;
        p.layers[0].path[0] = Cmd::Move([0., f32::INFINITY]);
        assert!(p.encode().is_err());
    }
}

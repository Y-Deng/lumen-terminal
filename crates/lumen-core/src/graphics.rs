//! Bounded native Kitty/SIXEL stream, placements, scroll clipping and animation.
use base64::{engine::general_purpose::STANDARD, Engine};
use std::{
    collections::HashMap,
    io::{Cursor, Read},
    time::Instant,
};

const MAX_SEQUENCE: usize = 12 * 1024 * 1024;
const MAX_PIXELS: usize = 4 * 1024 * 1024;
const MAX_STORE: usize = 64 * 1024 * 1024;
const MAX_PICTURE_SLICES: usize = 256;
pub enum Token {
    Ansi(Vec<u8>),
    Kitty(Vec<u8>),
    Sixel(Vec<u8>),
    Rich(Vec<u8>),
    Prepared(Box<Prepared>),
}
#[path = "decoder.rs"]
mod decoder;
pub use decoder::{Batch, Decoder, Prepared};
#[derive(Default)]
pub struct Stream {
    state: u8,
    sequence: Vec<u8>,
    escaped: bool,
    overflow: bool,
}
impl Stream {
    pub(crate) fn is_idle(&self) -> bool {
        self.state == 0
    }
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Token> {
        let mut tokens = Vec::new();
        let mut text = Vec::new();
        for &b in bytes {
            if self.state == 0 {
                if b == 27 {
                    if !text.is_empty() {
                        tokens.push(Token::Ansi(std::mem::take(&mut text)));
                    }
                    self.state = 1;
                    self.sequence.push(b);
                } else {
                    text.push(b);
                }
                continue;
            }
            if self.sequence.len() < MAX_SEQUENCE {
                self.sequence.push(b);
            } else {
                self.overflow = true;
            }
            let complete = match self.state {
                1 => {
                    self.state = match b {
                        b'_' => 3,
                        b'P' => 4,
                        b']' => 5,
                        b'[' => 2,
                        _ => 0,
                    };
                    self.state == 0
                }
                2 => (0x40..=0x7e).contains(&b),
                _ => {
                    (self.escaped && b == b'\\')
                        || (self.state == 5 && b == 7)
                        || b == 24
                        || b == 26
                }
            };
            if complete {
                let seq = std::mem::take(&mut self.sequence);
                if !self.overflow {
                    if self.state == 3 && seq.get(2) == Some(&b'G') && seq.ends_with(b"\x1b\\") {
                        tokens.push(Token::Kitty(seq[3..seq.len() - 2].to_vec()));
                    } else if self.state == 4 && seq.ends_with(b"\x1b\\") {
                        if let Some(q) = seq.iter().position(|b| *b == b'q') {
                            if seq[2..q].iter().all(|b| b.is_ascii_digit() || *b == b';') {
                                tokens.push(Token::Sixel(seq[q + 1..seq.len() - 2].to_vec()));
                            } else {
                                tokens.push(Token::Ansi(seq));
                            }
                        } else {
                            tokens.push(Token::Ansi(seq));
                        }
                    } else if self.state == 5 && seq.starts_with(b"\x1b]777;lumen;") {
                        let end = seq.len() - if seq.ends_with(b"\x1b\\") { 2 } else { 1 };
                        if seq.ends_with(b"\x1b\\") || seq.ends_with(&[7]) {
                            tokens.push(Token::Rich(seq[12..end].to_vec()));
                        }
                    } else {
                        tokens.push(Token::Ansi(seq));
                    }
                }
                self.state = 0;
                self.escaped = false;
                self.overflow = false;
            } else {
                self.escaped = b == 27;
            }
        }
        if !text.is_empty() {
            tokens.push(Token::Ansi(text));
        }
        tokens
    }
}

#[derive(Clone)]
pub struct Picture {
    pub id: u32,
    /// Shell objects share cell scrolling/erasure with SIXEL. They do not
    /// consume Kitty image ids or animation slots.
    pub object: Option<std::sync::Arc<lumen_protocol::ObjectInfo>>,
    pub handle: crate::raster::Image,
    pub width: u32,
    pub height: u32,
    pub column: usize,
    pub row: i32,
    pub columns: u32,
    pub rows: u32,
    pub z: i32,
    pub placement: u32,
    /// Kitty source rectangle, in original image pixels (zero extent means full).
    pub crop: Option<[u32; 4]>,
    /// Visible slice in cell rows, relative to the original image anchor.
    pub top: f32,
    pub bottom: f32,
    pub left: f32,
    pub right: f32,
}
impl Picture {
    pub fn source_rect(&self) -> [u32; 4] {
        let [x, y, w, h] = self.crop.unwrap_or([0, 0, 0, 0]);
        let x = x.min(self.width);
        let y = y.min(self.height);
        [
            x,
            y,
            (if w == 0 { self.width } else { w }).min(self.width - x),
            (if h == 0 { self.height } else { h }).min(self.height - y),
        ]
    }
    pub fn cell_width(&self) -> f32 {
        let [_, _, width, height] = self.source_rect();
        if self.columns > 0 {
            self.columns as f32
        } else if self.rows > 0 {
            self.rows as f32 * 20. * width as f32 / height.max(1) as f32 / 9.
        } else {
            width as f32 / 9.
        }
    }
    pub fn cell_height(&self) -> f32 {
        let [_, _, width, height] = self.source_rect();
        if self.rows > 0 {
            self.rows as f32
        } else if self.columns > 0 {
            self.columns as f32 * 9. * height as f32 / width.max(1) as f32 / 20.
        } else {
            height as f32 / 20.
        }
    }
}
#[derive(Default)]
pub struct Graphics {
    pub pictures: Vec<Picture>,
    images: HashMap<u32, crate::animation::Animation>,
    pending: Option<(HashMap<String, String>, Vec<u8>)>,
    next_id: u32,
    pub errors: usize,
}
pub(crate) fn number(p: &HashMap<String, String>, key: &str, default: u32) -> u32 {
    p.get(key).and_then(|v| v.parse().ok()).unwrap_or(default)
}
impl Graphics {
    pub fn show(
        &mut self,
        packet: &[u8],
        root: &std::path::Path,
        last_row: i32,
    ) -> Result<(), String> {
        if packet.len() > 600_000 {
            return Err("Object metadata too large".into());
        }
        let bytes = STANDARD.decode(packet).map_err(|e| e.to_string())?;
        let packet: lumen_protocol::ShowPacket =
            serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        if packet.v != 1
            || !packet.object.valid()
            || !(1..=500).contains(&packet.columns)
            || !(1..=300).contains(&packet.rows)
        {
            return Err("Unsupported display packet".into());
        }
        let mut media = lumen_media::media::take_transfer(root, &packet.asset)?;
        let pixels = media.pixels.remove(0);
        let frame = &media.info.frames[0];
        // Bound scrollback retention without evicting another producer's images.
        let mut retained = pixels.len();
        let mut count = 1;
        self.pictures.reverse();
        self.pictures.retain(|picture| {
            if picture.object.is_none() {
                return true;
            }
            count += 1;
            retained += picture.handle.pixels().len();
            count <= 64 && retained <= MAX_STORE
        });
        self.pictures.reverse();
        self.pictures.push(Picture {
            id: 0,
            object: Some(std::sync::Arc::new(packet.object)),
            handle: crate::raster::Image::from_rgba(frame.width, frame.height, pixels),
            width: frame.width,
            height: frame.height,
            column: 2,
            row: last_row + 1 - i32::from(packet.rows),
            columns: packet.columns.into(),
            rows: packet.rows.into(),
            z: 0,
            placement: 0,
            crop: None,
            top: 0.,
            bottom: f32::INFINITY,
            left: 0.,
            right: f32::INFINITY,
        });
        self.pictures.sort_by_key(|picture| picture.z);
        Ok(())
    }

    pub(crate) fn is_animating(&self) -> bool {
        self.images.values().any(|im| im.is_animating())
    }
    pub fn tick(&mut self, now: Instant) {
        let mut changed = Vec::new();
        for (&id, im) in &mut self.images {
            if im.tick(now) {
                changed.push(id);
            }
        }
        for id in changed {
            self.refresh(id);
        }
    }
    fn refresh(&mut self, id: u32) {
        if let Some(image) = self.images.get(&id) {
            for p in &mut self.pictures {
                if p.id == id {
                    p.handle = image.handle();
                    p.width = image.width;
                    p.height = image.height;
                }
            }
        }
    }
    /// Split at scrolling margins; full main-screen scroll retains history.
    pub fn scroll(&mut self, start: i32, end: i32, delta: i32, history: bool) {
        if delta == 0 || start >= end || self.pictures.is_empty() {
            return;
        }
        if history && delta < 0 {
            // A full-viewport scroll translates every slice equally, preserving z order.
            self.pictures.retain_mut(|im| {
                im.row += delta;
                im.row as f32 + im.bottom.min(im.cell_height()) > -5000.
            });
            return;
        }
        let mut out = Vec::new();
        for im in self.pictures.drain(..) {
            let height = im.cell_height();
            let top = im.row as f32 + im.top;
            let bottom = im.row as f32 + im.bottom.min(height);
            let lo = top.max(start as f32);
            let hi = bottom.min(end as f32);
            if lo >= hi {
                out.push(im);
                continue;
            }
            if top < lo {
                let mut part = im.clone();
                part.bottom = lo - im.row as f32;
                out.push(part);
            }
            if bottom > hi {
                let mut part = im.clone();
                part.top = hi - im.row as f32;
                part.bottom = bottom - im.row as f32;
                out.push(part);
            }
            let mut moved = im;
            moved.top = lo - moved.row as f32;
            moved.bottom = hi - moved.row as f32;
            moved.row += delta;
            moved.top = moved.top.max(start as f32 - moved.row as f32);
            moved.bottom = moved.bottom.min(end as f32 - moved.row as f32);
            if moved.top < moved.bottom {
                out.push(moved);
            }
        }
        if out.len() > MAX_PICTURE_SLICES {
            out.drain(..out.len() - MAX_PICTURE_SLICES);
        }
        out.sort_by_key(|im| im.z);
        self.pictures = out;
    }
    pub fn clear(&mut self) {
        self.pictures.clear();
        self.images.clear();
        self.pending = None;
    }
    pub fn erase_line(&mut self, row: i32, start: usize, end: usize) {
        self.erase_rect(
            start as f32,
            row as f32,
            end.saturating_add(1) as f32,
            row as f32 + 1.,
        );
    }
    /// Subtract a cell rectangle, retaining un-erased slices without stretching.
    pub fn erase_rect(&mut self, left: f32, top: f32, right: f32, bottom: f32) {
        self.erase_rect_inner(left, top, right, bottom, false);
    }
    /// SIXEL pixels share the text surface: printing even a blank cell replaces
    /// them. Kitty placements have an independent lifetime and must survive.
    pub fn overwrite_text(&mut self, row: i32, column: usize, width: usize) {
        if width == 0 || self.pictures.is_empty() {
            return;
        }
        self.erase_rect_inner(
            column as f32,
            row as f32,
            (column + width) as f32,
            row as f32 + 1.,
            true,
        );
    }
    /// An alternate-screen resize discards text outside the new viewport.
    /// Discard the corresponding SIXEL pixels too: a client cannot erase those
    /// cells on its next redraw. Kitty placements retain their own lifetime.
    pub(crate) fn clip_sixel_viewport(&mut self, cols: u16, rows: u16) {
        self.pictures.retain_mut(|im| {
            if im.id != 0 {
                return true;
            }
            let (x, y) = (im.column as f32, im.row as f32);
            im.left = im.left.max(-x);
            im.top = im.top.max(-y);
            im.right = im.right.min(im.cell_width()).min(cols as f32 - x);
            im.bottom = im.bottom.min(im.cell_height()).min(rows as f32 - y);
            im.left < im.right && im.top < im.bottom
        });
    }
    fn erase_rect_inner(&mut self, left: f32, top: f32, right: f32, bottom: f32, only_sixel: bool) {
        // Normally the images are already in scrollback or in a different pane
        // of the TUI. Do not drain and reallocate the slice list per character.
        if !self.pictures.iter().any(|im| {
            let (x, y) = (im.column as f32, im.row as f32);
            (!only_sixel || im.id == 0)
                && y + im.top < bottom
                && y + im.bottom.min(im.cell_height()) > top
                && x + im.left < right
                && x + im.right.min(im.cell_width()) > left
        }) {
            return;
        }
        let mut out = Vec::new();
        for im in self.pictures.drain(..) {
            if only_sixel && im.id != 0 {
                out.push(im);
                continue;
            }
            let x = im.column as f32;
            let y = im.row as f32;
            let (l, r) = (x + im.left, x + im.right.min(im.cell_width()));
            let (t, b) = (y + im.top, y + im.bottom.min(im.cell_height()));
            let (il, ir, it, ib) = (l.max(left), r.min(right), t.max(top), b.min(bottom));
            if il >= ir || it >= ib {
                out.push(im);
                continue;
            }
            for (l, t, r, b) in [
                (l, t, r, it),
                (l, ib, r, b),
                (l, it, il, ib),
                (ir, it, r, ib),
            ] {
                if l < r && t < b {
                    let mut part = im.clone();
                    part.left = l - x;
                    part.right = r - x;
                    part.top = t - y;
                    part.bottom = b - y;
                    out.push(part);
                }
            }
        }
        if out.len() > MAX_PICTURE_SLICES {
            let mut excess = out.len() - MAX_PICTURE_SLICES;
            // An ordinary text write can spend only the SIXEL slice budget.
            // Preserve every independent Kitty placement and its paint order.
            out.retain(|picture| {
                if excess == 0 || (only_sixel && picture.id != 0) {
                    true
                } else {
                    excess -= 1;
                    false
                }
            });
        }
        self.pictures = out;
    }
    pub fn kitty(&mut self, bytes: &[u8], column: usize, row: i32) -> Option<Vec<u8>> {
        self.kitty_ready(bytes, column, row, None)
    }
    pub(crate) fn kitty_ready(
        &mut self,
        bytes: &[u8],
        column: usize,
        row: i32,
        pixels: Option<Decoded>,
    ) -> Option<Vec<u8>> {
        let pixels = if self.pending.is_some() { None } else { pixels };
        let text = std::str::from_utf8(bytes).ok()?;
        let (header, payload) = text.split_once(';').unwrap_or((text, ""));
        let p: HashMap<String, String> = header
            .split(',')
            .filter_map(|x| x.split_once('='))
            .map(|(k, v)| (k.into(), v.into()))
            .collect();
        let action = p.get("a").map(String::as_str).unwrap_or("t").to_owned();
        let id = number(&p, "i", 0);
        let quiet = number(&p, "q", 0);
        if action == "a"
            || action == "c"
            || (action == "d" && p.get("d").is_some_and(|s| s == "f" || s == "F"))
        {
            let result = (|| -> Result<(), String> {
                let image = self.images.get_mut(&id).ok_or("ENOENT:image")?;
                if action == "a" {
                    image.control(&p, Instant::now())?;
                } else if action == "c" {
                    image.compose(&p)?;
                } else if image.delete_frame(number(&p, "r", 1) as usize)?
                    && p.get("d").is_some_and(|s| s == "F")
                {
                    self.images.remove(&id);
                    self.pictures.retain(|im| im.id != id);
                }
                self.refresh(id);
                Ok(())
            })();
            if result.is_err() {
                self.errors += 1;
            }
            return if quiet >= 2 || (quiet == 1 && result.is_ok()) {
                None
            } else {
                Some(
                    format!(
                        "\x1b_Gi={id};{}\x1b\\",
                        result.err().unwrap_or_else(|| "OK".into())
                    )
                    .into_bytes(),
                )
            };
        }
        if action == "d" {
            match p.get("d").map(String::as_str).unwrap_or("a") {
                "a" | "A" => {
                    self.pictures.retain(|p| p.object.is_some());
                    if p.get("d").is_some_and(|d| d == "A") {
                        self.images.clear();
                    }
                }
                "i" | "I" => {
                    self.pictures.retain(|im| {
                        im.object.is_some()
                            || im.id != id
                            || (number(&p, "p", 0) != 0 && im.placement != number(&p, "p", 0))
                    });
                    if p.get("d").is_some_and(|d| d == "I")
                        && !self.pictures.iter().any(|im| im.id == id)
                    {
                        self.images.remove(&id);
                    }
                }
                _ => {
                    return if quiet < 2 {
                        Some(format!("\x1b_Gi={id};ENOTSUP:delete selector\x1b\\").into_bytes())
                    } else {
                        None
                    }
                }
            }
            return None;
        }
        let mut p = p;
        let mut data = std::borrow::Cow::Borrowed(payload.as_bytes());
        if let Some((original, mut old)) = self.pending.take() {
            old.extend_from_slice(&data);
            let more = number(&p, "m", 0);
            p = original;
            p.insert("m".into(), more.to_string());
            data = std::borrow::Cow::Owned(old);
        }
        if data.len() > MAX_SEQUENCE {
            self.errors += 1;
            return None;
        }
        if number(&p, "m", 0) == 1 {
            self.pending = Some((p, data.into_owned()));
            return None;
        }
        let action = p.get("a").map(String::as_str).unwrap_or("t");
        let mut id = number(&p, "i", 0);
        let quiet = number(&p, "q", 0);
        let result = (|| -> Result<(), String> {
            if !matches!(action, "t" | "T" | "q" | "p" | "f") {
                return Err("ENOTSUP:action".into());
            }
            if number(&p, "U", 0) != 0
                || p.get("o").is_some_and(|s| s != "z")
                || p.get("t").is_some_and(|v| v != "d")
            {
                return Err("ENOTSUP:transport/compression/placeholders".into());
            }
            if action != "p" {
                let (w, h, rgba) = pixels.unwrap_or_else(|| decode_kitty(&p, &data))?;
                if action == "q" {
                    return Ok(());
                }
                if id == 0 {
                    if action == "f" {
                        return Err("ENOENT:frame requires image id".into());
                    }
                    loop {
                        self.next_id = self.next_id.wrapping_add(1).max(1);
                        if !self.images.contains_key(&self.next_id) {
                            break;
                        }
                    }
                    id = self.next_id;
                }
                let total: usize = self.images.values().map(|im| im.bytes()).sum();
                if action == "f" {
                    let image = self.images.get_mut(&id).ok_or("ENOENT:image")?;
                    if total + image.width as usize * image.height as usize * 8 > MAX_STORE {
                        return Err("ENOMEM:frame limit".into());
                    }
                    image.add(&p, w, h, rgba)?;
                    self.refresh(id);
                } else {
                    let old = self.images.get(&id).map_or(0, |im| im.bytes());
                    if total - old + rgba.len() * 2 > MAX_STORE
                        || (!self.images.contains_key(&id) && self.images.len() >= 64)
                    {
                        return Err("ENOMEM:image limit".into());
                    }
                    self.images
                        .insert(id, crate::animation::Animation::new(w, h, rgba));
                    self.refresh(id);
                }
            }
            if matches!(action, "T" | "p") {
                let image = self.images.get(&id).ok_or("ENOENT:image")?;
                let (w, h) = (image.width, image.height);
                self.pictures
                    .retain(|im| im.id != id || im.placement != number(&p, "p", 0));
                if self.pictures.iter().filter(|p| p.object.is_none()).count() >= 64 {
                    return Err("ENOMEM:placement limit".into());
                }
                self.pictures.push(Picture {
                    id,
                    object: None,
                    handle: image.handle(),
                    width: w,
                    height: h,
                    column,
                    row,
                    columns: number(&p, "c", 0),
                    rows: number(&p, "r", 0),
                    z: p.get("z").and_then(|v| v.parse().ok()).unwrap_or(0),
                    placement: number(&p, "p", 0),
                    crop: ["x", "y", "w", "h"]
                        .iter()
                        .any(|key| p.contains_key(*key))
                        .then(|| {
                            [
                                number(&p, "x", 0),
                                number(&p, "y", 0),
                                number(&p, "w", 0),
                                number(&p, "h", 0),
                            ]
                        }),
                    top: 0.,
                    bottom: f32::INFINITY,
                    left: 0.,
                    right: f32::INFINITY,
                });
                self.pictures.sort_by_key(|im| im.z);
            }
            Ok(())
        })();
        if result.is_err() {
            self.errors += 1;
        }
        if quiet >= 2 || (quiet == 1 && result.is_ok()) {
            return None;
        }
        let status = result.err().unwrap_or_else(|| "OK".into());
        Some(format!("\x1b_Gi={id};{status}\x1b\\").into_bytes())
    }
    pub fn sixel(&mut self, bytes: &[u8], column: usize, row: i32) {
        self.sixel_ready(decode_sixel(bytes), column, row);
    }
    pub(crate) fn sixel_ready(&mut self, pixels: Decoded, column: usize, row: i32) {
        match pixels {
            Ok((w, h, pixels)) => {
                // Client-driven SIXEL animation replaces the previous frame at this anchor.
                self.pictures
                    .retain(|im| im.id != 0 || im.row != row || im.column != column);
                if self
                    .pictures
                    .iter()
                    .filter(|im| im.id == 0 && im.object.is_none())
                    .count()
                    >= 8
                {
                    if let Some(first) = self
                        .pictures
                        .iter()
                        .position(|im| im.id == 0 && im.object.is_none())
                    {
                        self.pictures.remove(first);
                    }
                }
                self.pictures.push(Picture {
                    id: 0,
                    object: None,
                    handle: crate::raster::Image::from_rgba(w, h, pixels),
                    width: w,
                    height: h,
                    column,
                    row,
                    columns: 0,
                    rows: 0,
                    z: 0,
                    placement: 0,
                    crop: None,
                    top: 0.,
                    bottom: f32::INFINITY,
                    left: 0.,
                    right: f32::INFINITY,
                });
            }
            Err(_) => self.errors += 1,
        }
    }
}
fn checked_pixels(w: u32, h: u32) -> Result<usize, String> {
    let size = (w as usize).checked_mul(h as usize).ok_or("E2BIG:image")?;
    if w == 0 || h == 0 || w > 16384 || h > 16384 || size > MAX_PIXELS {
        Err("E2BIG:image".into())
    } else {
        Ok(size)
    }
}
type Decoded = Result<(u32, u32, Vec<u8>), String>;
fn decode_kitty(p: &HashMap<String, String>, data: &[u8]) -> Decoded {
    let mut raw = STANDARD.decode(data).map_err(|_| "EINVAL:base64")?;
    if p.get("o").is_some_and(|s| s == "z") {
        let mut decoded = Vec::new();
        flate2::read::ZlibDecoder::new(raw.as_slice())
            .take((MAX_PIXELS * 4 + 1) as u64)
            .read_to_end(&mut decoded)
            .map_err(|_| "EINVAL:zlib")?;
        if decoded.len() > MAX_PIXELS * 4 {
            return Err("E2BIG:zlib".into());
        }
        raw = decoded;
    }
    let (w, h, rgba) = match number(p, "f", 32) {
        100 => decode_image(&raw)?,
        f @ (24 | 32) => {
            let w = number(p, "s", 0);
            let h = number(p, "v", 0);
            let pixels = checked_pixels(w, h)?;
            if raw.len() != pixels * (f as usize / 8) {
                return Err("EINVAL:pixel count".into());
            }
            let rgba = if f == 32 {
                raw
            } else {
                raw.chunks_exact(3)
                    .flat_map(|p| [p[0], p[1], p[2], 255])
                    .collect()
            };
            (w, h, rgba)
        }
        _ => return Err("ENOTSUP:pixel format".into()),
    };
    Ok((w, h, rgba))
}
fn decode_image(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let mut limits = image::Limits::default();
    // Wide high-DPI text strips can exceed 4096 on one axis. Keep the
    // four-million-pixel and 32 MiB decoder budgets unchanged.
    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    limits.max_alloc = Some(32 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().map_err(|e| e.to_string())?;
    checked_pixels(image.width(), image.height())?;
    Ok((image.width(), image.height(), image.into_rgba8().into_raw()))
}
pub fn decode_sixel(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let mut palette = [[0u8, 0, 0, 255]; 256];
    let mut selected = 0usize;
    let mut i = 0usize;
    let (mut x, mut y) = (0usize, 0usize);
    let (mut width, mut height) = (0usize, 0usize);
    // Sparse scan first, then allocate exact bounded dimensions. Commands carry runs,
    // not one allocation per pixel; malformed dimensions/repeats are rejected.
    let mut runs = Vec::new();
    while i < bytes.len() {
        let mut repeat = 1usize;
        let mut b = bytes[i];
        i += 1;
        if b == b'!' {
            repeat = read_number(bytes, &mut i)?.unwrap_or(1);
            b = *bytes.get(i).ok_or("Truncated repeat")?;
            i += 1;
        }
        match b {
            b'?'..=b'~' => {
                if repeat > 4096 || x + repeat > 4096 || y + 6 > 4096 || runs.len() >= 1_000_000 {
                    return Err("SIXEL allocation limit".into());
                }
                runs.push((x, y, repeat, b - 63, palette[selected]));
                x += repeat;
                width = width.max(x);
                height = height.max(y + 6);
            }
            b'$' => x = 0,
            b'-' => {
                x = 0;
                y += 6;
            }
            b'#' | b'"' => {
                let mut args = Vec::new();
                loop {
                    args.push(read_number(bytes, &mut i)?.unwrap_or(0));
                    if bytes.get(i) != Some(&b';') {
                        break;
                    }
                    i += 1;
                }
                if b == b'#' {
                    selected = args[0];
                    if selected >= 256 {
                        return Err("Palette index".into());
                    }
                    if args.len() >= 5 && args[1] == 2 {
                        for c in 0..3 {
                            palette[selected][c] = (args[c + 2].min(100) * 255 / 100) as u8;
                        }
                    } else if args.len() > 1 {
                        return Err("Unsupported SIXEL palette mode".into());
                    }
                } else if args.len() >= 4 {
                    width = width.max(args[2]);
                    height = height.max(args[3]);
                }
            }
            _ => {}
        }
    }
    let pixels = checked_pixels(width as u32, height as u32)?;
    let mut out = vec![0; pixels * 4];
    for (x, y, n, bits, color) in runs {
        for dy in 0..6 {
            if bits & (1 << dy) != 0 {
                for dx in 0..n {
                    let pos = ((y + dy) * width + x + dx) * 4;
                    out[pos..pos + 4].copy_from_slice(&color);
                }
            }
        }
    }
    Ok((width as u32, height as u32, out))
}
fn read_number(bytes: &[u8], i: &mut usize) -> Result<Option<usize>, String> {
    let mut value = 0usize;
    let start = *i;
    while let Some(b'0'..=b'9') = bytes.get(*i) {
        value = value
            .checked_mul(10)
            .and_then(|x| x.checked_add((bytes[*i] - b'0') as usize))
            .ok_or("Integer overflow")?;
        if value > 1_000_000 {
            return Err("Parameter limit".into());
        }
        *i += 1;
    }
    Ok((*i > start).then_some(value))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn object_packet(root: &std::path::Path, index: usize) -> lumen_protocol::ShowPacket {
        let rgba = image::RgbaImage::from_pixel(9, 20, image::Rgba([10, 20, 30, 255]));
        lumen_protocol::ShowPacket {
            v: 1,
            columns: 1,
            rows: 1,
            asset: lumen_media::media::transfer(root, rgba).unwrap(),
            object: lumen_protocol::ObjectInfo {
                kind: lumen_protocol::ObjectKind::Plot,
                source: index.to_string(),
                origin: None,
            },
        }
    }
    fn encode(packet: &lumen_protocol::ShowPacket) -> String {
        STANDARD.encode(serde_json::to_vec(packet).unwrap())
    }
    #[test]
    fn show_only_consumes_valid_single_use_assets_in_its_own_directory() {
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        let mut graphics = Graphics::default();
        let mut packet = object_packet(a.path(), 1);
        let good = encode(&packet);
        assert!(graphics.show(good.as_bytes(), b.path(), 1).is_err());
        packet.v = 2;
        assert!(graphics
            .show(encode(&packet).as_bytes(), a.path(), 1)
            .is_err());
        packet.v = 1;
        packet.object.source = "A".repeat(65537);
        assert!(graphics
            .show(encode(&packet).as_bytes(), a.path(), 1)
            .is_err());
        packet.object.source = "data".into();
        for name in ["../asset-show-X.lmp", "asset-abc.lmp", "display-font.json"] {
            packet.asset = name.into();
            assert!(graphics
                .show(encode(&packet).as_bytes(), a.path(), 1)
                .is_err());
        }
        assert!(graphics.pictures.is_empty());
        graphics.show(good.as_bytes(), a.path(), 1).unwrap();
        assert!(graphics.show(good.as_bytes(), a.path(), 1).is_err());
        assert_eq!(std::fs::read_dir(a.path()).unwrap().count(), 0);
    }
    #[test]
    fn shell_object_budget_and_history_preserve_kitty_assets() {
        let root = tempfile::tempdir().unwrap();
        let mut g = Graphics::default();
        g.kitty(b"a=T,i=17,f=24,s=1,v=1,q=2;/wAA", 8, 1);
        for i in 0..70 {
            g.scroll(0, 24, -1, true);
            g.show(
                encode(&object_packet(root.path(), i)).as_bytes(),
                root.path(),
                20,
            )
            .unwrap();
        }
        assert!(g.pictures.iter().any(|p| p.id == 17));
        let items: Vec<_> = g
            .pictures
            .iter()
            .filter_map(|p| p.object.as_ref().map(|o| (p.row, o.source.as_str())))
            .collect();
        assert_eq!(items.len(), 64);
        assert_eq!(items[0], (-43, "6"));
        assert_eq!(items[63], (20, "69"));
        g.kitty(b"a=d,d=A,q=2;", 0, 0);
        assert_eq!(g.pictures.len(), 64);
        g.overwrite_text(20, 2, 1);
        assert_eq!(g.pictures.len(), 63);
        g.clear();
        assert!(g.pictures.is_empty());
    }
    #[test]
    fn shell_osc_round_trips_at_every_boundary_without_exposing_payload_as_text() {
        let bytes = b"x\x1b]777;lumen;show;YWJj\x07y";
        for split in 0..=bytes.len() {
            let mut stream = Stream::default();
            let mut out = stream.feed(&bytes[..split]);
            out.extend(stream.feed(&bytes[split..]));
            let mut ansi = vec![];
            let mut frames = vec![];
            for token in out {
                match token {
                    Token::Rich(v) => frames.push(v),
                    Token::Ansi(v) => ansi.extend(v),
                    _ => panic!("unexpected token"),
                }
            }
            assert_eq!(ansi, b"xy");
            assert_eq!(frames, [b"show;YWJj"]);
        }
    }
    #[test]
    fn kitty_source_rectangle_intersects_and_survives_refresh() {
        let mut g = Graphics::default();
        let data = STANDARD.encode(vec![255u8; 8 * 8 * 4]);
        let upload = format!("a=t,i=7,f=32,s=8,v=8;{data}");
        g.kitty(upload.as_bytes(), 0, 0);
        g.kitty(b"a=p,i=7,x=6,y=3,w=10,h=2,r=1", 0, 0);
        assert_eq!(g.pictures[0].source_rect(), [6, 3, 2, 2]);
        assert!((g.pictures[0].cell_width() - 20. / 9.).abs() < 0.001);
        g.kitty(upload.as_bytes(), 0, 0);
        assert_eq!(g.pictures[0].source_rect(), [6, 3, 2, 2]);
        g.kitty(b"a=p,i=7,x=2,y=1", 0, 0);
        assert_eq!(g.pictures[0].source_rect(), [2, 1, 6, 7]);
        g.kitty(b"a=p,i=7,x=99,y=99", 0, 0);
        assert_eq!(g.pictures[0].source_rect(), [8, 8, 0, 0]);
        assert_eq!(g.errors, 0);
    }
    #[test]
    fn wide_text_rasters_decode_without_raising_the_pixel_budget() {
        let image = image::RgbaImage::from_pixel(5000, 10, image::Rgba([255, 255, 255, 255]));
        let mut png = std::io::Cursor::new(Vec::new());
        image.write_to(&mut png, image::ImageFormat::Png).unwrap();
        let (w, h, pixels) = decode_image(png.get_ref()).unwrap();
        assert_eq!((w, h, pixels.len()), (5000, 10, 5000 * 10 * 4));
        assert!(checked_pixels(3000, 2000).is_err());
        assert!(checked_pixels(16385, 1).is_err());
    }
    #[test]
    fn chunked_rich_frame_is_not_terminal_text() {
        let input = b"a\x1b]777;lumen;e30=\x07z";
        for cut in 0..input.len() {
            let mut stream = Stream::default();
            let mut t = stream.feed(&input[..cut]);
            t.extend(stream.feed(&input[cut..]));
            assert_eq!(
                t.iter()
                    .filter(|v| matches!(v,Token::Rich(v) if v==b"e30="))
                    .count(),
                1
            );
        }
    }
    #[test]
    fn animated_frames_chunking_control_delete_and_placements() {
        let mut g = Graphics::default();
        g.kitty(b"a=T,i=7,f=24,s=1,v=1,c=12,r=6;/wAA", 0, 0);
        let original = g.pictures[0].handle.clone();
        g.kitty(b"a=f,i=7,f=24,s=1,v=1,z=50,m=1;AP", 0, 0);
        g.kitty(b"a=f,m=0;8A", 0, 0);
        assert_eq!(g.images[&7].frames.len(), 2);
        g.kitty(b"a=p,i=7,p=2,c=10,r=5", 12, 0);
        assert_eq!(g.pictures.len(), 2);
        g.kitty(b"a=a,i=7,s=3,v=2", 0, 0);
        g.tick(Instant::now());
        assert_ne!(g.pictures[0].handle, original);
        assert_eq!(g.pictures[0].handle, g.pictures[1].handle);
        g.kitty(b"a=d,i=7,d=f,r=2", 0, 0);
        assert_eq!(g.images[&7].frames.len(), 1);
        g.kitty(b"a=d,i=7,d=I", 0, 0);
        assert!(g.pictures.is_empty());
        assert!(g.images.is_empty());
    }
    #[test]
    fn compressed_rgb_uses_bounded_inflate() {
        use std::io::Write;
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        z.write_all(&[255, 0, 0]).unwrap();
        let payload = STANDARD.encode(z.finish().unwrap());
        let mut g = Graphics::default();
        g.kitty(
            format!("a=T,i=1,f=24,s=1,v=1,o=z;{payload}").as_bytes(),
            0,
            0,
        );
        assert_eq!(g.pictures.len(), 1);
        assert_eq!(g.errors, 0);
    }
    #[test]
    fn every_split_preserves_graphics_and_utf8() {
        let sample = "中\x1b_Ga=q,i=42,f=24,s=1,v=1;AAAA\x1b\\后".as_bytes();
        for cut in 0..=sample.len() {
            let mut s = Stream::default();
            let mut t = s.feed(&sample[..cut]);
            t.extend(s.feed(&sample[cut..]));
            let mut text = Vec::new();
            let mut count = 0;
            for token in t {
                match token {
                    Token::Ansi(v) => text.extend(v),
                    Token::Kitty(_) => count += 1,
                    _ => panic!(),
                }
            }
            assert_eq!(text, "中后".as_bytes());
            assert_eq!(count, 1);
        }
    }
    #[test]
    fn kitty_query_and_unsupported_transport() {
        let mut g = Graphics::default();
        assert_eq!(
            g.kitty(b"a=q,i=42,f=24,s=1,v=1;AAAA", 0, 0).unwrap(),
            b"\x1b_Gi=42;OK\x1b\\"
        );
        assert!(
            String::from_utf8(g.kitty(b"a=q,i=9,t=f;AAAA", 0, 0).unwrap())
                .unwrap()
                .contains("ENOTSUP")
        );
        assert!(g.pictures.is_empty());
    }
    #[test]
    fn kitty_chunks_and_delete() {
        let mut g = Graphics::default();
        assert!(g.kitty(b"a=T,i=3,f=24,s=1,v=1,m=1;AA", 2, 4).is_none());
        g.kitty(b"m=0;AA", 2, 4);
        assert_eq!(g.pictures.len(), 1);
        g.kitty(b"a=d,d=I,i=3", 0, 0);
        assert!(g.pictures.is_empty());
        assert!(g.images.is_empty());
    }
    #[test]
    fn sixel_rgb_and_repeat() {
        let (w, h, p) = decode_sixel(b"#1;2;100;0;0!3~").unwrap();
        assert_eq!((w, h), (3, 6));
        assert!(p.chunks_exact(4).all(|p| p == [255, 0, 0, 255]));
    }
    #[test]
    fn reject_huge_sixel_and_pixels() {
        assert!(decode_sixel(b"!999999999999999~").is_err());
        assert!(decode_sixel(b"\"1;1;999999;999999~").is_err());
        assert!(checked_pixels(0, 1).is_err());
    }
}

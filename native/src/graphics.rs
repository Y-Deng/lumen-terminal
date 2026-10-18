//! Bounded, frontend-independent graphics stream. Initial static-image subset.
//! No file/shared-memory transport, animation or Unicode placeholder claims.
use base64::{engine::general_purpose::STANDARD, Engine};
use std::{collections::HashMap, io::Cursor};

const MAX_SEQUENCE: usize = 12 * 1024 * 1024;
const MAX_PIXELS: usize = 4 * 1024 * 1024;
const MAX_STORE: usize = 64 * 1024 * 1024;
pub enum Token {
    Ansi(Vec<u8>),
    Kitty(Vec<u8>),
    Sixel(Vec<u8>),
}
#[derive(Default)]
pub struct Stream {
    state: u8,
    sequence: Vec<u8>,
    escaped: bool,
    overflow: bool,
}
impl Stream {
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
    pub handle: iced::advanced::image::Handle,
    pub width: u32,
    pub height: u32,
    pub column: usize,
    pub row: i32,
    pub columns: u32,
    pub rows: u32,
    pub z: i32,
}
#[derive(Default)]
pub struct Graphics {
    pub pictures: Vec<Picture>,
    images: HashMap<u32, (u32, u32, Vec<u8>)>,
    pending: Option<(HashMap<String, String>, Vec<u8>)>,
    next_id: u32,
    pub errors: usize,
}
fn number(p: &HashMap<String, String>, key: &str, default: u32) -> u32 {
    p.get(key).and_then(|v| v.parse().ok()).unwrap_or(default)
}
impl Graphics {
    pub fn clear(&mut self) {
        self.pictures.clear();
        self.images.clear();
        self.pending = None;
    }
    pub fn erase_display(&mut self) {
        self.pictures.clear();
    }
    pub fn erase_line(&mut self, row: i32, start: usize, end: usize) {
        self.pictures.retain(|im| {
            let rows = if im.rows > 0 {
                im.rows
            } else {
                im.height.div_ceil(20)
            } as i32;
            let cols = if im.columns > 0 {
                im.columns
            } else {
                im.width.div_ceil(9)
            } as usize;
            !(row >= im.row && row < im.row + rows && end >= im.column && start < im.column + cols)
        });
    }
    pub fn kitty(&mut self, bytes: &[u8], column: usize, row: i32) -> Option<Vec<u8>> {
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
        if action == "d" {
            match p.get("d").map(String::as_str).unwrap_or("a") {
                "a" | "A" => {
                    self.pictures.clear();
                    if p.get("d").is_some_and(|d| d == "A") {
                        self.images.clear();
                    }
                }
                "i" | "I" => {
                    self.pictures.retain(|im| im.id != id);
                    if p.get("d").is_some_and(|d| d == "I") {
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
        let mut data = payload.as_bytes().to_vec();
        if let Some((original, mut old)) = self.pending.take() {
            old.extend_from_slice(&data);
            let more = number(&p, "m", 0);
            p = original;
            p.insert("m".into(), more.to_string());
            data = old;
        }
        if data.len() > MAX_SEQUENCE {
            self.errors += 1;
            return None;
        }
        if number(&p, "m", 0) == 1 {
            self.pending = Some((p, data));
            return None;
        }
        let action = p.get("a").map(String::as_str).unwrap_or("t");
        let mut id = number(&p, "i", 0);
        let quiet = number(&p, "q", 0);
        let result = (|| -> Result<(), String> {
            if !matches!(action, "t" | "T" | "q" | "p") {
                return Err("ENOTSUP:animation/action".into());
            }
            if number(&p, "U", 0) != 0
                || p.contains_key("o")
                || p.get("t").is_some_and(|v| v != "d")
            {
                return Err("ENOTSUP:transport/compression/placeholders".into());
            }
            if action != "p" {
                let raw = STANDARD.decode(&data).map_err(|_| "EINVAL:base64")?;
                let (w, h, rgba) = match number(&p, "f", 32) {
                    100 => decode_image(&raw)?,
                    f @ (24 | 32) => {
                        let w = number(&p, "s", 0);
                        let h = number(&p, "v", 0);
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
                if action == "q" {
                    return Ok(());
                }
                if id == 0 {
                    self.next_id = self.next_id.wrapping_add(1).max(1);
                    id = self.next_id;
                }
                let total: usize = self
                    .images
                    .iter()
                    .filter(|(i, _)| **i != id)
                    .map(|(_, (_, _, v))| v.len())
                    .sum();
                if total + rgba.len() > MAX_STORE
                    || (!self.images.contains_key(&id) && self.images.len() >= 64)
                {
                    return Err("ENOMEM:image limit".into());
                }
                self.images.insert(id, (w, h, rgba));
            }
            if matches!(action, "T" | "p") {
                let (w, h, rgba) = self.images.get(&id).ok_or("ENOENT:image")?;
                self.pictures.retain(|im| im.id != id);
                if self.pictures.len() >= 64 {
                    return Err("ENOMEM:placement limit".into());
                }
                self.pictures.push(Picture {
                    id,
                    handle: iced::advanced::image::Handle::from_rgba(*w, *h, rgba.clone()),
                    width: *w,
                    height: *h,
                    column,
                    row,
                    columns: number(&p, "c", 0),
                    rows: number(&p, "r", 0),
                    z: p.get("z").and_then(|v| v.parse().ok()).unwrap_or(0),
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
        match decode_sixel(bytes) {
            Ok((w, h, pixels)) => {
                // Initial sixel policy replaces an overlapping placement, bounded to 8.
                self.pictures
                    .retain(|im| im.row != row || im.column != column);
                if self.pictures.len() >= 8 {
                    self.pictures.remove(0);
                }
                self.pictures.push(Picture {
                    id: 0,
                    handle: iced::advanced::image::Handle::from_rgba(w, h, pixels),
                    width: w,
                    height: h,
                    column,
                    row,
                    columns: 0,
                    rows: 0,
                    z: 0,
                });
            }
            Err(_) => self.errors += 1,
        }
    }
}
fn checked_pixels(w: u32, h: u32) -> Result<usize, String> {
    let size = (w as usize).checked_mul(h as usize).ok_or("E2BIG:image")?;
    if w == 0 || h == 0 || w > 4096 || h > 4096 || size > MAX_PIXELS {
        Err("E2BIG:image".into())
    } else {
        Ok(size)
    }
}
fn decode_image(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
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
